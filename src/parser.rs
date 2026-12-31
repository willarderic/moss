use core::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::{Display, Formatter};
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

// TODO:: PARSER ERRORS!!
// Want:
//   - Token (lexeme, line, col)
//   - Text of the line where the error occurred?
#[derive(Debug)]
enum ParserErrorType {
    Num,
    Expr,
    Ident,
    Bool,
    Prefix,
    Infix,
    For,
    Decl,
    Var,
    Fn,
    If,
    Return,
    Token,
    Block,
}

#[derive(Debug)]
struct ParserError {
    error_type: ParserErrorType,
    tok: Token,
    start: usize,
    stop: usize,
    context: Vec<Token>,
}

impl ParserError {
    fn new(error_type: ParserErrorType, tok: Token) -> Self {
        ParserError {
            error_type,
            tok,
            start: 0,
            stop: 0,
            context: Vec::new(),
        }
    }

    fn fill_context(&mut self, tokens: &Vec<Token>) {
        for i in self.start..self.stop {
            self.context.push(tokens[i].clone());
        }
    }
}

impl Display for ParserError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let file_line_col = format!(
            "{}:{}:{}",
            self.tok.file_path, self.tok.line, self.tok.start_col
        );
        let mut context = String::new();
        let mut curr_col = self.context.first().unwrap().start_col;
        let mut hint = String::new();
        let mut hint_printed = false;
        // Maybe only show the line in which the error occurs?
        for _ in curr_col..self.tok.start_col {
            hint = format!("{} ", hint);
        }
        for _ in self.tok.start_col..self.tok.end_col {
            hint = format!("{}^", hint);
        }

        let mut curr_line = self.context.first().unwrap().line;
        for tok in self.context.iter() {
            if (self.tok.line + 1) == curr_line && !hint_printed {
                context = format!("{}\n{}", context, hint);
                hint_printed = true;
            }

            println!("tok.start_col: {}, curr_col: {}", tok.start_col, curr_col);
            if tok.line > curr_line {
                context = format!("{}\n", context);
                curr_col = tok.start_col;
                curr_line = tok.line;
            }
            let mut diff = tok.start_col - curr_col;
            if diff > 0 {
                while diff > 0 {
                    context = format!("{} ", context);
                    diff -= 1;
                }
            }
            context = match &tok.token_type {
                TokenType::IDENTIFIER(ident) => format!("{}{}", context, ident.clone()),
                TokenType::NUMBER(n) => format!("{}{}", context, n),
                TokenType::EOF => context,
                _ => format!("{}{}", context, tok.token_type.get_literal()),
            };
            curr_col = tok.end_col;
        }
        if !hint_printed {
            context = format!("{}\n{}", context, hint);
        }
        writeln!(f, "[{}] Error:\n{}\n", file_line_col, context)?;
        match &self.error_type {
            ParserErrorType::Num => {
                write!(f, "Expected number, got <{}>", self.tok.token_type)
            }
            ParserErrorType::Expr => {
                write!(
                    f,
                    "Expected Identifier, Constant (number/bool), or Prefix operator (-/~/!/*/&) , got <{}>",
                    self.tok.token_type
                )
            }

            ParserErrorType::Ident => {
                write!(f, "Expected Identifier, got <{}>", self.tok.token_type)
            }
            ParserErrorType::Bool => {
                write!(f, "Expected Bool, got <{}>", self.tok.token_type)
            }
            ParserErrorType::Prefix => {
                write!(
                    f,
                    "Prefix operator (-/~/!/*/&) , got <{}>",
                    self.tok.token_type
                )
            }
            ParserErrorType::Infix => {
                write!(
                    f,
                    "Expected Infix operator (+/-/*///>/</>=/<=/==/!=/()/) got <{}>",
                    self.tok.token_type
                )
            }
            ParserErrorType::For => {
                write!(
                    f,
                    "In For statement, expected '}}' or ';', got <{}>",
                    self.tok.token_type
                )
            }
            _ => {
                write!(f, "Parser error")
            }
        }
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

    pub fn print_errors(&self) {
        for err in self.errors.iter() {
            println!("{}", err);
        }
    }

    // Create function that eats tokens until we get to one that the parser
    // can begin parsing at again
    fn try_recover(&mut self, sync_set: Vec<(TokenType, bool)>) -> usize {
        println!("Parser is panicking!");
        // Need to pop this since we error over the code in which would occur
        self.prod_indices.pop();
        // Eat tokens until we hit a token in the sync set, or the end of the token stream.
        while self.curr_token.token_type != TokenType::EOF {
            for pair in sync_set.iter() {
                if pair.0 == self.curr_token.token_type {
                    println!("Recovered on {}", self.curr_token);
                    let stop_index = self.next_index - 1;
                    if pair.1 {
                        self.advance();
                    }
                    return stop_index;
                }
            }
            println!("panicking over {}", self.curr_token);
            self.advance();
        }
        if self.curr_token.token_type == TokenType::EOF {
            panic!("failed to recover during parsing! Your code is really messed up!");
        }
        return self.next_index;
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

    fn make_error(&self, error_type: ParserErrorType) -> ParserError {
        ParserError {
            error_type: error_type,
            tok: self.curr_token.clone(),
            start: *self.prod_indices.last().unwrap(),
            stop: 0,
            context: Vec::new(),
        }
    }

    fn consume(
        &mut self,
        token_type: TokenType,
        error_type: ParserErrorType,
    ) -> Result<(), ParserError> {
        if self.curr_token.token_type == token_type {
            self.advance();
            Ok(())
        } else {
            Err(self.make_error(error_type))
        }
    }

    pub fn parse(&mut self) -> Node {
        let mut decls = Vec::new();
        while self.curr_token.token_type != TokenType::EOF {
            match self.parse_decl() {
                Ok(decl) => decls.push(decl),
                Err(parser_error) => {
                    self.errors.push(parser_error);
                    self.errors.last_mut().unwrap().stop =
                        self.try_recover(SYNC_SETS.get("declaration").unwrap().to_vec());
                    self.errors.last_mut().unwrap().fill_context(&self.tokens);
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
            _ => Err(ParserError::new(
                ParserErrorType::Decl,
                self.curr_token.clone(),
            )),
        };
        self.prod_indices.pop();
        decl
    }

    fn parse_fn_decl(&mut self) -> Result<Declaration, ParserError> {
        self.consume(TokenType::FN, ParserErrorType::Fn)?;

        let name = match &self.curr_token.token_type {
            TokenType::IDENTIFIER(ident) => ident.clone(),
            _ => panic!("Expected identifier, got {}", self.curr_token.token_type),
        };
        self.advance();

        self.consume(TokenType::LPAREN, ParserErrorType::Fn)?;
        self.consume(TokenType::RPAREN, ParserErrorType::Fn)?;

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
        self.consume(TokenType::VAR, ParserErrorType::Var)?;

        let name = match &self.curr_token.token_type {
            TokenType::IDENTIFIER(ident) => ident.clone(),
            _ => panic!("Expected identifier, got {}", self.curr_token.token_type),
        };
        self.advance();
        let var_type = self.parse_var_type()?;

        let var = match self.curr_token.token_type {
            TokenType::ASSIGN => {
                self.consume(TokenType::ASSIGN, ParserErrorType::Var)?;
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
        self.consume(TokenType::SEMICOLON, ParserErrorType::Var)?;
        Ok(decl)
    }

    fn parse_var_type(&mut self) -> Result<Type, ParserError> {
        let mut s = String::new();
        if self.curr_token.token_type == TokenType::LBRACKET {
            while matches!(self.curr_token.token_type, TokenType::LBRACKET) {
                self.consume(TokenType::LBRACKET, ParserErrorType::Var)?;
                let dim = match self.curr_token.token_type {
                    TokenType::NUMBER(n) => n,
                    _ => panic!("expecting size of array"),
                };
                self.advance();
                self.consume(TokenType::RBRACKET, ParserErrorType::Var)?;
                s = format!("{}[{}]", s, dim);
            }
        }
        if self.curr_token.token_type == TokenType::ASTERISK {
            while matches!(self.curr_token.token_type, TokenType::ASTERISK) {
                self.consume(TokenType::ASTERISK, ParserErrorType::Var)?;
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
        self.consume(TokenType::LBRACE, ParserErrorType::Block)?;
        let mut stmts: Vec<Stmt> = Vec::new();
        while self.curr_token.token_type != TokenType::RBRACE {
            match self.parse_statement() {
                Ok(stmt) => stmts.push(stmt),
                Err(parser_error) => {
                    self.errors.push(parser_error);
                    self.errors.last_mut().unwrap().stop =
                        self.try_recover(SYNC_SETS.get("statement").unwrap().to_vec());
                    self.errors.last_mut().unwrap().fill_context(&self.tokens);
                }
            }
        }
        self.consume(TokenType::RBRACE, ParserErrorType::Block)?;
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
                _ => Err(self.make_error(ParserErrorType::Var)),
            },
            TokenType::LBRACE => self.parse_block_statement(),
            _ => self.parse_expr_statement(),
        };
        self.prod_indices.pop();
        stmt
    }

    fn parse_if_statement(&mut self) -> Result<Stmt, ParserError> {
        self.consume(TokenType::IF, ParserErrorType::If)?;
        let cond = self.parse_expr(Precedence::NONE)?;
        let consequent = Box::new(self.parse_block_statement()?);
        let mut alternate: Option<Box<Stmt>> = None;
        if self.curr_token.token_type == TokenType::ELSE {
            self.consume(TokenType::ELSE, ParserErrorType::If)?;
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
        self.consume(TokenType::FOR, ParserErrorType::For)?;
        // CHECK IF WE HAVE A VARIABLE DECLARATION BEFORE PARSING AN EXPRESSION
        let stmt: Stmt;
        if self.curr_token.token_type == TokenType::VAR {
            stmt = match self.parse_var_decl(false)? {
                Declaration::VAR(var) => Stmt::VAR(var),
                _ => return Err(self.make_error(ParserErrorType::Var)),
            }
        } else {
            stmt = Stmt::EXPR(self.parse_expr(Precedence::NONE)?);
        }

        match self.curr_token.token_type {
            TokenType::SEMICOLON => {
                let pre = Some(Box::new(stmt));
                self.consume(TokenType::SEMICOLON, ParserErrorType::For)?;
                let cond = self.parse_expr(Precedence::NONE)?;
                self.consume(TokenType::SEMICOLON, ParserErrorType::For)?;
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
            _ => Err(self.make_error(ParserErrorType::For)),
        }
    }

    fn parse_return_statement(&mut self) -> Result<Stmt, ParserError> {
        self.consume(TokenType::RETURN, ParserErrorType::Return)?;
        let expr = self.parse_expr(Precedence::NONE)?;
        self.consume(TokenType::SEMICOLON, ParserErrorType::Return)?;
        Ok(Stmt::RETURN(expr))
    }

    fn parse_expr_statement(&mut self) -> Result<Stmt, ParserError> {
        let expr = self.parse_expr(Precedence::NONE)?;
        self.consume(TokenType::SEMICOLON, ParserErrorType::Expr)?;
        Ok(Stmt::EXPR(expr))
    }

    fn parse_expr(&mut self, precedence: Precedence) -> Result<Expr, ParserError> {
        let mut left = match self.curr_token.token_type {
            TokenType::IDENTIFIER(_) => self.parse_ident_expr()?,
            TokenType::NUMBER(_) => self.parse_num_expr()?,
            TokenType::TRUE | TokenType::FALSE => self.parse_bool_expr()?,
            TokenType::DASH
            | TokenType::TILDE
            | TokenType::BANG
            | TokenType::ASTERISK
            | TokenType::AMPERSAND => self.parse_prefix_expr()?,
            _ => return Err(self.make_error(ParserErrorType::Expr)),
        };
        while self.curr_token.token_type != TokenType::SEMICOLON
            && precedence < get_infix_precedence(&self.curr_token)
        {
            left = match self.curr_token.token_type {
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
                | TokenType::NEQ
                | TokenType::LPAREN => self.parse_infix_expr(left)?,
                _ => panic!(
                    "Expected infix expression, got {}",
                    self.curr_token.token_type
                ),
            };
        }

        Ok(left)
    }

    fn parse_ident_expr(&mut self) -> Result<Expr, ParserError> {
        let ident = match &self.curr_token.token_type {
            TokenType::IDENTIFIER(s) => s.clone(),
            _ => return Err(self.make_error(ParserErrorType::Ident)),
        };

        self.advance();

        Ok(Expr::IDENT(Ident {
            lexeme: ident,
            sym: None,
        }))
    }

    fn parse_num_expr(&mut self) -> Result<Expr, ParserError> {
        let num = match self.curr_token.token_type {
            TokenType::NUMBER(x) => x,
            _ => return Err(self.make_error(ParserErrorType::Num)),
        };
        self.advance();

        Ok(Expr::CONSTANT(num))
    }

    fn parse_bool_expr(&mut self) -> Result<Expr, ParserError> {
        let b = match self.curr_token.token_type {
            TokenType::TRUE => true,
            TokenType::FALSE => false,
            _ => return Err(self.make_error(ParserErrorType::Bool)),
        };
        self.advance();

        Ok(Expr::BOOL(b))
    }

    fn parse_prefix_expr(&mut self) -> Result<Expr, ParserError> {
        let op = match self.curr_token.token_type {
            TokenType::DASH
            | TokenType::TILDE
            | TokenType::BANG
            | TokenType::ASTERISK
            | TokenType::AMPERSAND => self.curr_token.clone(),
            _ => return Err(self.make_error(ParserErrorType::Prefix)),
        };
        self.advance();
        let operand = Box::new(self.parse_expr(Precedence::PREFIX)?);

        Ok(Expr::PREFIX(Prefix { op, operand }))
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
                self.consume(TokenType::LPAREN, ParserErrorType::Infix)?;
                // parse expr_list here
                self.consume(TokenType::RPAREN, ParserErrorType::Infix)?;

                Ok(Expr::CALL(Call {
                    func: name,
                    args: Vec::new(),
                }))
            }
            _ => return Err(self.make_error(ParserErrorType::Infix)),
        }
    }
}
