use core::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write;
use std::rc::Rc;
use std::sync::LazyLock;

use crate::ast::{
    Block, Call, Declaration, Expr, For, FunctionDecl, Ident, If, Infix, Node, Prefix, Stmt,
    VarDecl,
};
use crate::lexer::{Token, TokenType};
use crate::symbol_table::{Function, Type, Variable};

// TokenType and if it should be consumed or not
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

#[derive(Debug)]
enum ParserErrorType {
    Expected(TokenType),
    ExpectedExpr,
    ExpectedIdent,
    ExpectedDecl,
    ExpectedType,
    ExpectedFor,
}

#[derive(Debug)]
struct ParserError {
    error_type: ParserErrorType,
    tok: Token,
}

impl ParserError {
    fn message(&self) -> String {
        let got = self.tok.token_type.describe();
        match &self.error_type {
            ParserErrorType::Expected(t) => format!("expected {}, got {got}", t.describe()),
            ParserErrorType::ExpectedExpr => format!("expected expression, got {got}"),
            ParserErrorType::ExpectedIdent => format!("expected identifier, got {got}"),
            ParserErrorType::ExpectedDecl => format!("expected 'fn' or 'var', got {got}"),
            ParserErrorType::ExpectedType => format!("expected a type name, got {got}"),
            ParserErrorType::ExpectedFor => format!("expected ';' or '{{', got {got}"),
        }
    }

    fn render(&self, lines: &[&str]) -> String {
        let tok = &self.tok;
        let line = lines.get(tok.line as usize - 1).copied().unwrap_or("");
        let mut out = String::new();
        let pad: String = line
            .chars()
            .take(tok.start_col as usize - 1)
            .map(|c| if c == '\t' { '\t' } else { ' ' })
            .collect();
        let carets = "^".repeat((tok.end_col - tok.start_col).max(1) as usize);

        let line_num = tok.line.to_string();
        let gutter = " ".repeat(line_num.len());
        writeln!(out, "error: {}", self.message());
        writeln!(
            out,
            "{gutter}--> {}:{}:{}",
            tok.file_path, tok.line, tok.start_col
        )
        .unwrap();
        writeln!(out, "{gutter} |").unwrap();
        writeln!(out, "{line_num} | {line}").unwrap();
        writeln!(out, "{gutter} | {pad}{carets}").unwrap();
        out
    }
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
                line: 0,
                start_col: 0,
                end_col: 0,
                file_path: Rc::new("".to_string()),
            },
            peek_token: Token {
                token_type: TokenType::UNKNOWN,
                line: 0,
                start_col: 0,
                end_col: 0,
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

    pub fn print_errors(&self, source_lines: &[&str]) {
        for err in self.errors.iter() {
            println!("{}", err.render(source_lines));
        }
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
        println!("Parser is panicking!");
        // Need to pop this since we error over the code in which would occur
        // Eat tokens until we hit a token in the sync set, or the end of the token stream.
        while self.curr_token.token_type != TokenType::EOF {
            for pair in sync_set.iter() {
                if pair.0 == self.curr_token.token_type {
                    println!("Recovered on {}", self.curr_token);
                    if pair.1 {
                        self.advance();
                    }
                    return;
                }
            }
            println!("panicking over {}", self.curr_token);
            self.advance();
        }
        if self.curr_token.token_type == TokenType::EOF {
            panic!("failed to recover during parsing! Your code is really messed up!");
        }
    }

    fn advance(&mut self) {
        self.curr_token = self.peek_token.clone();
        self.peek_token = match self.tokens.get(self.next_index) {
            Some(token) => token.clone(),
            None => Token {
                token_type: TokenType::EOF,
                line: u64::MAX,
                start_col: u64::MAX,
                end_col: u64::MAX,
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
                    self.errors.push(parser_error);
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
            TokenType::VAR => self.parse_var_decl_with_semicolon(true),
            _ => Err(self.make_error(ParserErrorType::ExpectedDecl)),
        };
        self.prod_indices.pop();
        decl
    }

    fn parse_fn_decl(&mut self) -> Result<Declaration, ParserError> {
        self.consume(TokenType::FN)?;

        let name = match &self.curr_token.token_type {
            TokenType::IDENTIFIER(ident) => ident.clone(),
            _ => panic!("Expected identifier, got {}", self.curr_token.token_type),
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
        }))
    }

    fn parse_var_decl(&mut self, global: bool) -> Result<Declaration, ParserError> {
        self.consume(TokenType::VAR)?;

        let name = match &self.curr_token.token_type {
            TokenType::IDENTIFIER(ident) => ident.clone(),
            _ => panic!("Expected identifier, got {}", self.curr_token.token_type),
        };
        self.advance();
        let var_type = self.parse_var_type()?;

        let var = match self.curr_token.token_type {
            TokenType::ASSIGN => {
                self.consume(TokenType::ASSIGN)?;
                let value = Some(self.parse_expr(Precedence::NONE)?);
                let var = Variable {
                    id: Cell::new(None),
                    name: name,
                    global,
                    var_type: Rc::new(RefCell::new(var_type)),
                };
                Declaration::VAR(VarDecl {
                    var: Rc::new(var),
                    value,
                })
            }
            TokenType::SEMICOLON => {
                let var = Variable {
                    id: Cell::new(None),
                    name: name,
                    global,
                    var_type: Rc::new(RefCell::new(var_type)),
                };

                Declaration::VAR(VarDecl {
                    var: Rc::new(var),
                    value: None,
                })
            }
            _ => panic!(
                "Expected \";\" or \"=\" but got {}",
                self.curr_token.token_type
            ),
        };

        Ok(var)
    }

    fn parse_var_decl_with_semicolon(&mut self, global: bool) -> Result<Declaration, ParserError> {
        let decl = self.parse_var_decl(global)?;
        self.consume(TokenType::SEMICOLON)?;
        Ok(decl)
    }

    fn parse_var_type(&mut self) -> Result<Type, ParserError> {
        let mut s = String::new();
        if self.curr_token.token_type == TokenType::LBRACKET {
            while matches!(self.curr_token.token_type, TokenType::LBRACKET) {
                self.consume(TokenType::LBRACKET)?;
                let dim = match self.curr_token.token_type {
                    TokenType::NUMBER(n) => n,
                    _ => panic!("expecting size of array"),
                };
                self.advance();
                self.consume(TokenType::RBRACKET)?;
                s = format!("{}[{}]", s, dim);
            }
        }
        if self.curr_token.token_type == TokenType::ASTERISK {
            while matches!(self.curr_token.token_type, TokenType::ASTERISK) {
                self.consume(TokenType::ASTERISK)?;
                s = format!("{}*", s);
            }
        }
        let base = match &self.curr_token.token_type {
            TokenType::IDENTIFIER(ident) => ident.clone(),
            _ => panic!("expecting a type name!"),
        };
        s = format!("{}{}", s, base.clone());
        self.advance();
        Ok(Type {
            id: None,
            name: s,
            base_name: base,
            size: None,
            kind: None,
        })
    }

    fn parse_block_statement(&mut self) -> Result<Stmt, ParserError> {
        self.consume(TokenType::LBRACE)?;
        let mut stmts: Vec<Stmt> = Vec::new();
        while self.curr_token.token_type != TokenType::RBRACE {
            match self.parse_statement() {
                Ok(stmt) => stmts.push(stmt),
                Err(parser_error) => {
                    self.errors.push(parser_error);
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
            TokenType::VAR => match self.parse_var_decl_with_semicolon(false)? {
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
            stmt = match self.parse_var_decl(false)? {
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
                    _ => panic!("for condition must be an expression"),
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
                self.advance();

                Expr::IDENT(Ident { lexeme, sym: None })
            }
            TokenType::NUMBER(x) => {
                let x = *x;
                self.advance();
                Expr::CONSTANT(x)
            }
            TokenType::TRUE => {
                self.advance();
                Expr::BOOL(true)
            }
            TokenType::FALSE => {
                self.advance();
                Expr::BOOL(false)
            }
            TokenType::DASH
            | TokenType::TILDE
            | TokenType::BANG
            | TokenType::ASTERISK
            | TokenType::AMPERSAND => {
                let op = self.curr_token.clone();
                self.advance();
                let operand = Box::new(self.parse_expr(Precedence::PREFIX)?);

                Expr::PREFIX(Prefix { op, operand })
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

                Ok(Expr::INFIX(Infix {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                }))
            }
            TokenType::LPAREN => {
                let name = match left {
                    Expr::IDENT(ident) => ident.lexeme.clone(),
                    _ => panic!("Expected ident for function call, got {}", left),
                };
                self.consume(TokenType::LPAREN)?;
                // parse expr_list here
                self.consume(TokenType::RPAREN)?;

                Ok(Expr::CALL(Call {
                    func: name,
                    args: Vec::new(),
                }))
            }
            _ => return Err(self.make_error(ParserErrorType::ExpectedExpr)),
        }
    }
}
