use core::cell::Cell;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::rc::Rc;

use log::{debug, error};

use crate::ast::{
    Block, Call, Declaration, Expr, ExprKind, For, FunctionDecl, Ident, If, Infix, Node, Prefix,
    Stmt, TypeExpr, VarDecl,
};
use crate::lexer::{Span, Token, TokenType};
use crate::symbol_table::Function;
use crate::error::{ParserError, ParserErrorType, render_error};

// TokenType and if it should be consumed or not
// TODO: add EOF to sync sets?
static SYNC_SETS: LazyLock<HashMap<&str, Vec<(TokenType, bool)>>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    m.insert(
        "statement",
        vec![
            (TokenType::SEMICOLON, true),
            (TokenType::RBRACE, true),
            (TokenType::IF, false),
            (TokenType::FOR, false),
            (TokenType::RETURN, false),
            (TokenType::VAR, false),
        ],
    );

    m.insert(
        "declaration",
        vec![(TokenType::FN, false), (TokenType::VAR, false)],
    );

    m
});

#[derive(PartialOrd, Ord, PartialEq, Eq)]
enum Precedence {
    NONE = 0,
    ASSIGN = 1,
    CONDITIONAL = 2,
    SUM = 3,
    PRODUCT = 4,
    PREFIX = 5,
    POSTFIX = 6,
    CALL = 7,
}

pub struct Parser {
    tokens: Vec<Token>,
    curr_token: Token,
    peek_token: Token,
    next_index: usize,
    prod_indices: Vec<usize>,
    errors: Vec<ParserError>,
}

fn get_infix_precedence(tok: &Token) -> Precedence {
    match tok.token_type {
        TokenType::ASSIGN => Precedence::ASSIGN,
        TokenType::PLUS | TokenType::DASH => Precedence::SUM,
        TokenType::ASTERISK | TokenType::SLASH => Precedence::PRODUCT,
        TokenType::LT
        | TokenType::LEQ
        | TokenType::GT
        | TokenType::GEQ
        | TokenType::EQ
        | TokenType::NEQ => Precedence::CONDITIONAL,
        TokenType::LPAREN => Precedence::CALL,
        _ => Precedence::NONE,
    }
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        let mut parser = Parser {
            tokens,
            curr_token: Token {
                token_type: TokenType::UNKNOWN,
                span: Span {
                    start_line: 0,
                    end_line: 0,
                    start_col: 0,
                    end_col: 0,
                },
                file_path: Rc::new("".to_string()),
            },
            peek_token: Token {
                token_type: TokenType::UNKNOWN,
                span: Span {
                    start_line: 0,
                    end_line: 0,
                    start_col: 0,
                    end_col: 0,
                },
                file_path: Rc::new("".to_string()),
            },
            next_index: 0,
            prod_indices: Vec::new(),
            errors: Vec::new(),
        };

        parser.advance();
        parser.advance();

        parser
    }

    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    pub fn report_errors(&self, source_lines: &[&str]) {
        for err in self.errors.iter() {
            error!("{}", render_error(err, &err.tok.span, &err.tok.file_path, source_lines));
        }
    }

    fn push_error(&mut self, err: ParserError) {
        let at_eof = |e: &ParserError| e.tok.token_type == TokenType::EOF;
        if at_eof(&err) && self.errors.last().is_some_and(at_eof) {
            return;
        }
        self.errors.push(err);
    }

    fn make_error(&mut self, error_type: ParserErrorType) -> ParserError {
        ParserError {
            error_type,
            tok: self.curr_token.clone(),
        }
    }

    // Create function that eats tokens until we get to one that the parser
    // can begin parsing at again
    fn try_recover(&mut self, sync_set: Vec<(TokenType, bool)>) {
        debug!("Parser is panicking!");
        // Need to pop this since we error over the code in which would occur
        // Eat tokens until we hit a token in the sync set, or the end of the token stream.
        while self.curr_token.token_type != TokenType::EOF {
            for pair in sync_set.iter() {
                if pair.0 == self.curr_token.token_type {
                    debug!("Recovered on {}", self.curr_token);
                    if pair.1 {
                        self.advance();
                    }
                    return;
                }
            }
            debug!("panicking over {}", self.curr_token);
            self.advance();
        }
    }

    fn advance(&mut self) {
        self.curr_token = self.peek_token.clone();
        self.peek_token = match self.tokens.get(self.next_index) {
            Some(token) => token.clone(),
            None => Token {
                token_type: TokenType::EOF,
                span: Span {
                    start_line: u64::MAX,
                    end_line: u64::MAX,
                    start_col: u64::MAX,
                    end_col: u64::MAX,
                },
                file_path: Rc::new("".to_string()),
            },
        };
        self.next_index += 1;
    }

    fn consume(&mut self, expected: TokenType) -> Result<(), ParserError> {
        if self.curr_token.token_type == expected {
            self.advance();
            Ok(())
        } else {
            Err(self.make_error(ParserErrorType::Expected(expected)))
        }
    }

    pub fn parse(&mut self) -> Node {
        let mut decls = Vec::new();
        while self.curr_token.token_type != TokenType::EOF {
            match self.parse_decl() {
                Ok(decl) => decls.push(decl),
                Err(parser_error) => {
                    self.push_error(parser_error);
                    self.try_recover(SYNC_SETS.get("declaration").unwrap().to_vec());
                }
            }
        }

        Node::Program(decls)
    }

    fn parse_decl(&mut self) -> Result<Declaration, ParserError> {
        self.prod_indices.push(self.next_index - 1);
        let decl = match self.curr_token.token_type {
            TokenType::FN => self.parse_fn_decl(),
            TokenType::VAR => self.parse_var_decl_with_semicolon(),
            _ => Err(self.make_error(ParserErrorType::ExpectedDecl)),
        };
        self.prod_indices.pop();
        decl
    }

    fn parse_fn_decl(&mut self) -> Result<Declaration, ParserError> {
        self.consume(TokenType::FN)?;

        let name_span = self.curr_token.span;
        let name = match &self.curr_token.token_type {
            TokenType::IDENTIFIER(ident) => ident.clone(),
            _ => return Err(self.make_error(ParserErrorType::ExpectedIdent)),
        };
        self.advance();

        self.consume(TokenType::LPAREN)?;
        self.consume(TokenType::RPAREN)?;

        let block = self.parse_block_statement()?;
        let f = Function {
            id: Cell::new(None),
            name: name,
            params: Vec::new(),
            results: Vec::new(),
        };
        Ok(Declaration::FUNCTION(FunctionDecl {
            f: Rc::new(f),
            block_stmt: block,
            name_span,
        }))
    }

    fn parse_var_decl(&mut self) -> Result<Declaration, ParserError> {
        self.consume(TokenType::VAR)?;

        let name_span = self.curr_token.span;
        let name = match &self.curr_token.token_type {
            TokenType::IDENTIFIER(ident) => ident.clone(),
            _ => return Err(self.make_error(ParserErrorType::ExpectedIdent)),
        };
        self.advance();
        let expr = self.parse_type_expr()?;
        let type_span = expr.span;
        let type_expr = match expr.kind {
            ExprKind::TYPE(t) => t,
            _ => return Err(self.make_error(ParserErrorType::ExpectedTypeExpr))
        };

        let var = match self.curr_token.token_type {
            TokenType::ASSIGN => {
                self.consume(TokenType::ASSIGN)?;
                let value = Some(self.parse_expr(Precedence::NONE)?);

                Declaration::VAR(VarDecl {
                    name,
                    type_expr,
                    var: None,
                    value,
                    name_span,
                    type_span,
                })
            }
            TokenType::SEMICOLON => Declaration::VAR(VarDecl {
                name,
                type_expr,
                value: None,
                var: None,
                name_span,
                type_span,
            }),
            _ => return Err(self.make_error(ParserErrorType::ExpectedVarDecl)),
        };

        Ok(var)
    }

    fn parse_var_decl_with_semicolon(&mut self) -> Result<Declaration, ParserError> {
        let decl = self.parse_var_decl()?;
        self.consume(TokenType::SEMICOLON)?;
        Ok(decl)
    }

    fn parse_type_expr(&mut self) -> Result<Expr, ParserError> {
        match &self.curr_token.token_type {
            TokenType::LBRACKET => {
                let span = self.curr_token.span;
                self.advance();
                let dim = match self.curr_token.token_type {
                    TokenType::NUMBER(n) => n,
                    _ => return Err(self.make_error(ParserErrorType::ExpectedArrayDim)),
                };
                self.advance();
                self.consume(TokenType::RBRACKET)?;
                let elem = self.parse_type_expr()?;
                let span = span.to(elem.span);
                match elem.kind {
                    ExprKind::TYPE(type_expr) => Ok(Expr {
                        kind: ExprKind::TYPE(TypeExpr::Array(dim, Box::new(type_expr))),
                        span,
                    }),
                    _ => return Err(self.make_error(ParserErrorType::ExpectedTypeExpr)),
                }
            }
            TokenType::ASTERISK => {
                let span = self.curr_token.span;
                self.advance();
                let elem = self.parse_type_expr()?;
                let span = span.to(elem.span);
                match elem.kind {
                    ExprKind::TYPE(type_expr) => Ok(Expr {
                        kind: ExprKind::TYPE(TypeExpr::Pointer(Box::new(type_expr))),
                        span,
                    }),
                    _ => return Err(self.make_error(ParserErrorType::ExpectedTypeExpr)),
                }
            }
            TokenType::IDENTIFIER(ident) => {
                let span = self.curr_token.span;
                let name = ident.clone();
                self.advance();
                Ok(Expr {
                    kind: ExprKind::TYPE(TypeExpr::Named(name)),
                    span,
                })
            }
            _ => Err(self.make_error(ParserErrorType::ExpectedTypeExpr)),
        }
    }

    fn parse_block_statement(&mut self) -> Result<Stmt, ParserError> {
        self.consume(TokenType::LBRACE)?;
        let mut stmts: Vec<Stmt> = Vec::new();
        while self.curr_token.token_type != TokenType::RBRACE && self.curr_token.token_type != TokenType::EOF {
            match self.parse_statement() {
                Ok(stmt) => stmts.push(stmt),
                Err(parser_error) => {
                    self.push_error(parser_error);
                    self.try_recover(SYNC_SETS.get("statement").unwrap().to_vec());
                }
            }
        }
        self.consume(TokenType::RBRACE)?;
        Ok(Stmt::BLOCK(Block { stmts }))
    }

    fn parse_statement(&mut self) -> Result<Stmt, ParserError> {
        self.prod_indices.push(self.next_index - 1);
        let stmt = match self.curr_token.token_type {
            TokenType::RETURN => self.parse_return_statement(),
            TokenType::FOR => self.parse_for_statement(),
            TokenType::IF => self.parse_if_statement(),
            TokenType::VAR => match self.parse_var_decl_with_semicolon()? {
                Declaration::VAR(var) => Ok(Stmt::VAR(var)),
                _ => Err(self.make_error(ParserErrorType::Expected(TokenType::VAR))),
            },
            TokenType::LBRACE => self.parse_block_statement(),
            _ => self.parse_expr_statement(),
        };
        self.prod_indices.pop();
        stmt
    }

    fn parse_if_statement(&mut self) -> Result<Stmt, ParserError> {
        self.consume(TokenType::IF)?;
        let cond = self.parse_expr(Precedence::NONE)?;
        let consequent = Box::new(self.parse_block_statement()?);
        let mut alternate: Option<Box<Stmt>> = None;
        if self.curr_token.token_type == TokenType::ELSE {
            self.consume(TokenType::ELSE)?;
            if self.curr_token.token_type == TokenType::IF
                || self.curr_token.token_type == TokenType::LBRACE
            {
                alternate = Some(Box::new(self.parse_statement()?));
            }
        }

        Ok(Stmt::IF(If {
            cond,
            consequent,
            alternate,
        }))
    }

    fn parse_for_statement(&mut self) -> Result<Stmt, ParserError> {
        self.consume(TokenType::FOR)?;
        // CHECK IF WE HAVE A VARIABLE DECLARATION BEFORE PARSING AN EXPRESSION
        let stmt: Stmt;
        if self.curr_token.token_type == TokenType::VAR {
            stmt = match self.parse_var_decl()? {
                Declaration::VAR(var) => Stmt::VAR(var),
                _ => return Err(self.make_error(ParserErrorType::Expected(TokenType::VAR))),
            }
        } else {
            stmt = Stmt::EXPR(self.parse_expr(Precedence::NONE)?);
        }

        match self.curr_token.token_type {
            TokenType::SEMICOLON => {
                let pre = Some(Box::new(stmt));
                self.consume(TokenType::SEMICOLON)?;
                let cond = self.parse_expr(Precedence::NONE)?;
                self.consume(TokenType::SEMICOLON)?;
                let post = Some(Box::new(self.parse_expr(Precedence::NONE)?));
                let block = Box::new(self.parse_block_statement()?);
                return Ok(Stmt::FOR(For {
                    pre,
                    cond,
                    post,
                    block,
                }));
            }
            TokenType::LBRACE => {
                let cond = match stmt {
                    Stmt::EXPR(expr) => expr,
                    _ => return Err(self.make_error(ParserErrorType::ExpectedExpr)),
                };
                let block = Box::new(self.parse_block_statement()?);
                return Ok(Stmt::FOR(For {
                    pre: None,
                    cond,
                    post: None,
                    block,
                }));
            }
            _ => Err(self.make_error(ParserErrorType::ExpectedFor)),
        }
    }

    fn parse_return_statement(&mut self) -> Result<Stmt, ParserError> {
        self.consume(TokenType::RETURN)?;
        let expr = self.parse_expr(Precedence::NONE)?;
        self.consume(TokenType::SEMICOLON)?;
        Ok(Stmt::RETURN(expr))
    }

    fn parse_expr_statement(&mut self) -> Result<Stmt, ParserError> {
        let expr = self.parse_expr(Precedence::NONE)?;
        self.consume(TokenType::SEMICOLON)?;
        Ok(Stmt::EXPR(expr))
    }

    fn parse_expr(&mut self, precedence: Precedence) -> Result<Expr, ParserError> {
        let mut left = match &self.curr_token.token_type {
            TokenType::IDENTIFIER(ident) => {
                let lexeme = ident.clone();
                let span = self.curr_token.span;
                self.advance();

                Expr {
                    kind: ExprKind::IDENT(Ident { lexeme, sym: None }),
                    span,
                }
            }
            TokenType::NUMBER(x) => {
                let x = *x;
                let span = self.curr_token.span;
                self.advance();
                Expr {
                    kind: ExprKind::CONSTANT(x),
                    span,
                }
            }
            TokenType::TRUE => {
                let span = self.curr_token.span;
                self.advance();
                Expr {
                    kind: ExprKind::BOOL(true),
                    span,
                }
            }
            TokenType::FALSE => {
                let span = self.curr_token.span;
                self.advance();
                Expr {
                    kind: ExprKind::BOOL(false),
                    span,
                }
            }
            TokenType::DASH
            | TokenType::TILDE
            | TokenType::BANG
            | TokenType::ASTERISK
            | TokenType::AMPERSAND => {
                let op = self.curr_token.clone();
                let span = self.curr_token.span;
                self.advance();
                let operand = Box::new(self.parse_expr(Precedence::PREFIX)?);

                Expr {
                    kind: ExprKind::PREFIX(Prefix { op, operand }),
                    span,
                }
            }
            _ => return Err(self.make_error(ParserErrorType::ExpectedExpr)),
        };
        while self.curr_token.token_type != TokenType::SEMICOLON
            && precedence < get_infix_precedence(&self.curr_token)
        {
            left = self.parse_infix_expr(left)?;
        }

        Ok(left)
    }

    fn parse_infix_expr(&mut self, left: Expr) -> Result<Expr, ParserError> {
        match self.curr_token.token_type {
            TokenType::ASSIGN
            | TokenType::PLUS
            | TokenType::DASH
            | TokenType::ASTERISK
            | TokenType::SLASH
            | TokenType::LT
            | TokenType::LEQ
            | TokenType::GT
            | TokenType::GEQ
            | TokenType::EQ
            | TokenType::NEQ => {
                let op = self.curr_token.clone();
                self.advance();
                let right = self.parse_expr(get_infix_precedence(&op))?;
                let span = left.span.to(right.span);
                Ok(Expr {
                    kind: ExprKind::INFIX(Infix {
                        op,
                        left: Box::new(left),
                        right: Box::new(right),
                    }),
                    span,
                })
            }
            TokenType::LPAREN => {
                let name = match &left.kind {
                    ExprKind::IDENT(ident) => ident.lexeme.clone(),
                    _ => return Err(self.make_error(ParserErrorType::ExpectedIdent)),
                };
                self.consume(TokenType::LPAREN)?;
                // parse expr_list here
                // Needs to happen while parser it pointing at RPAREN token.
                let span = left.span.to(self.curr_token.span);
                self.consume(TokenType::RPAREN)?;
                Ok(Expr {
                    kind: ExprKind::CALL(Call {
                        func: name,
                        args: Vec::new(),
                    }),
                    span,
                })
            }
            _ => return Err(self.make_error(ParserErrorType::ExpectedExpr)),
        }
    }
}
