use std::rc::Rc;
use core::cell::Cell;

use crate::ast::{
    Block, Call, Declaration, Expr, For, FunctionDecl, Ident, If, Infix, Node, Prefix, Stmt,
    VarDecl,
};
use crate::lexer::Token;
use crate::symbol_table::{Function, Type, Variable};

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
    index: usize,
}

fn get_infix_precedence(tok: &Token) -> Precedence {
    match tok {
        Token::ASSIGN => Precedence::ASSIGN,
        Token::PLUS | Token::DASH => Precedence::SUM,
        Token::ASTERISK | Token::SLASH => Precedence::PRODUCT,
        Token::LT | Token::LEQ | Token::GT | Token::GEQ | Token::EQ | Token::NEQ => {
            Precedence::CONDITIONAL
        }
        Token::LPAREN => Precedence::CALL,
        _ => Precedence::NONE,
    }
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        let mut parser = Parser {
            tokens,
            curr_token: Token::UNKNOWN,
            peek_token: Token::UNKNOWN,
            index: 0,
        };

        parser.advance();
        parser.advance();

        parser
    }

    fn advance(&mut self) {
        self.curr_token = self.peek_token.clone();
        self.peek_token = match self.tokens.get(self.index) {
            Some(token) => token.clone(),
            None => Token::EOF,
        };
        self.index += 1;
        println!("curr: {}, peek: {}", self.curr_token, self.peek_token);
    }

    fn consume(&mut self, tok: Token) {
        if self.curr_token == tok {
            self.advance();
        } else {
            panic!("Expected {}, got {}", tok, self.curr_token);
        }
    }

    pub fn parse(&mut self) -> Node {
        let mut decls = Vec::new();
        while self.curr_token != Token::EOF {
            decls.push(self.parse_decl());
        }

        Node::Program(decls)
    }

    fn parse_decl(&mut self) -> Declaration {
        match self.curr_token {
            Token::FN => self.parse_fn_decl(),
            Token::VAR => self.parse_var_decl_with_semicolon(true),
            _ => panic!("No matching declaration"),
        }
    }

    fn parse_fn_decl(&mut self) -> Declaration {
        self.consume(Token::FN);

        let name = match &self.curr_token {
            Token::IDENTIFIER(ident) => ident.clone(),
            _ => panic!("Expected identifier, got {}", self.curr_token),
        };
        self.advance();

        self.consume(Token::LPAREN);
        self.consume(Token::RPAREN);

        let block = self.parse_block_statement();
        let f = Function {
            id: Cell::new(None),
            name: name,
            params: Vec::new(),
            results: Vec::new(),
        };
        Declaration::FUNCTION(FunctionDecl { f: Rc::new(f), block })
    }

    fn parse_var_decl(&mut self, global: bool) -> Declaration {
        self.consume(Token::VAR);

        let name = match &self.curr_token {
            Token::IDENTIFIER(ident) => ident.clone(),
            _ => panic!("Expected identifier, got {}", self.curr_token),
        };
        self.advance();
        let type_name = self.parse_var_type_name();

        let var = match self.curr_token {
            Token::ASSIGN => {
                self.consume(Token::ASSIGN);
                let value = Some(self.parse_expr(Precedence::NONE));
                let var = Variable {
                    id: Cell::new(None),
                    name: name,
                    global,
                    type_name, 
                    var_type: None, //var_type,
                };
                Declaration::VAR(VarDecl { var: Rc::new(var), value })
            }
            Token::SEMICOLON => {
                let var = Variable {
                    id: Cell::new(None),
                    name: name,
                    global,
                    type_name,
                    var_type: None,
                };

                Declaration::VAR(VarDecl {
                    var: Rc::new(var),
                    value: None,
                })
            }
            _ => panic!("Expected \";\" or \"=\" but got {}", self.curr_token),
        };

        var
    }

    fn parse_var_decl_with_semicolon(&mut self, global: bool) -> Declaration {
        let decl = self.parse_var_decl(global);
        self.consume(Token::SEMICOLON);
        decl
    }

    fn parse_var_type(&mut self) -> Type {
        let mut dims = Vec::new();
        let mut depth = 0;
        while !matches!(self.curr_token, Token::IDENTIFIER(_)) {
            match self.curr_token {
                Token::ASTERISK => {
                    depth += 1;
                    self.consume(Token::ASTERISK);
                }
                Token::LBRACKET => {
                    self.consume(Token::LBRACKET);
                    let dim = match self.curr_token {
                        Token::NUMBER(n) => n,
                        _ => panic!("expecting size of array"),
                    };
                    dims.push(dim);
                    self.advance();
                    self.consume(Token::RBRACKET);
                }
                _ => (),
            };
        }

        let type_name = match &self.curr_token {
            Token::IDENTIFIER(ident) => String::from(ident),
            _ => {
                panic!("expecting variable type");
                // if pointer || array || array_size != 0 {
                //     panic!("expected *, [, or ident");
                // }
                // return None
            }
        };
        self.advance();
        Type {
            name: type_name,
            depth,
            dims,
            size: 8, // TODO: support sizes other than 8!
        }
    } 

    // TODO: PARSE THE TYPE NAME HERE AND THEN DO A LOOK UP IN THE RESOLVER
    // CREATING ANY TYPES NECESSARY TO SUPPORT THE TYPE e.g. **T should create
    // the types **T, *T, and T. Also figure out syntax for arrays of pointers.
    // ([10]*T for array of 10 pointers to T?)
    fn parse_var_type_name(&mut self) -> String {
        let mut s = String::new();
        if self.curr_token == Token::LBRACKET {
            while matches!(self.curr_token, Token::LBRACKET) {
                self.consume(Token::LBRACKET);
                let dim = match self.curr_token {
                    Token::NUMBER(n) => n,
                    _ => panic!("expecting size of array"),
                };
                self.consume(Token::RBRACKET);
                s = format!("{}[{}]", s, dim);
            }
        }
        if self.curr_token == Token::ASTERISK {
            while matches!(self.curr_token, Token::ASTERISK) {
                self.consume(Token::ASTERISK);
                s = format!("{}*", s);
            }
        }
        match &self.curr_token {
            Token::IDENTIFIER(ident) => format!("{}{}", s, ident),
            _ => panic!("expecting a type name!"),
        }
    } 

    fn parse_block_statement(&mut self) -> Stmt {
        self.consume(Token::LBRACE);
        let mut stmts: Vec<Stmt> = Vec::new();
        while self.curr_token != Token::RBRACE {
            stmts.push(self.parse_statement());
        }
        self.consume(Token::RBRACE);

        Stmt::BLOCK(Block { stmts })
    }

    fn parse_statement(&mut self) -> Stmt {
        match self.curr_token {
            Token::RETURN => self.parse_return_statement(),
            Token::FOR => self.parse_for_statement(),
            Token::IF => self.parse_if_statement(),
            Token::VAR => match self.parse_var_decl_with_semicolon(false) {
                Declaration::VAR(var) => Stmt::VAR(var),
                _ => panic!("Expected variable declaration"),
            },
            Token::LBRACE => self.parse_block_statement(),
            _ => self.parse_expr_statement(),
        }
    }

    fn parse_if_statement(&mut self) -> Stmt {
        self.consume(Token::IF);
        let cond = self.parse_expr(Precedence::NONE);
        let consequent = Box::new(self.parse_block_statement());
        let mut alternate: Option<Box<Stmt>> = None;
        if self.curr_token == Token::ELSE {
            self.consume(Token::ELSE);
            if self.curr_token == Token::IF || self.curr_token == Token::LBRACE {
                alternate = Some(Box::new(self.parse_statement()));
            }
        }

        return Stmt::IF(If {
            cond,
            consequent,
            alternate,
        });
    }

    fn parse_for_statement(&mut self) -> Stmt {
        self.consume(Token::FOR);
        // CHECK IF WE HAVE A VARIABLE DECLARATION BEFORE PARSING AN EXPRESSION
        let stmt: Stmt;
        if self.curr_token == Token::VAR {
            stmt = match self.parse_var_decl(false) {
                Declaration::VAR(var) => Stmt::VAR(var),
                _ => panic!("expecting variable declaration!"),
            }
        } else {
            stmt = Stmt::EXPR(self.parse_expr(Precedence::NONE));
        }

        match self.curr_token {
            Token::SEMICOLON => {
                let pre = Some(Box::new(stmt));
                self.consume(Token::SEMICOLON);
                let cond = self.parse_expr(Precedence::NONE);
                self.consume(Token::SEMICOLON);
                let post = Some(Box::new(self.parse_expr(Precedence::NONE)));
                let block = Box::new(self.parse_block_statement());
                return Stmt::FOR(For {
                    pre,
                    cond,
                    post,
                    block,
                });
            }
            Token::LBRACE => {
                let cond = match stmt {
                    Stmt::EXPR(expr) => expr,
                    _ => panic!("for condition must be an expression"),
                };
                let block = Box::new(self.parse_block_statement());
                return Stmt::FOR(For {
                    pre: None,
                    cond,
                    post: None,
                    block,
                });
            }
            _ => panic!(
                "Expected \";\" or \"LBRACE\" in for statement, got {}",
                self.curr_token
            ),
        }
    }

    fn parse_return_statement(&mut self) -> Stmt {
        self.consume(Token::RETURN);
        let expr = self.parse_expr(Precedence::NONE);
        self.consume(Token::SEMICOLON);
        Stmt::RETURN(expr)
    }

    fn parse_expr_statement(&mut self) -> Stmt {
        let expr = self.parse_expr(Precedence::NONE);
        self.consume(Token::SEMICOLON);
        Stmt::EXPR(expr)
    }

    fn parse_expr(&mut self, precedence: Precedence) -> Expr {
        let mut left = match self.curr_token {
            Token::IDENTIFIER(_) => self.parse_ident_expr(),
            Token::NUMBER(_) => self.parse_num_expr(),
            Token::TRUE | Token::FALSE => self.parse_bool_expr(),
            Token::DASH | Token::TILDE | Token::BANG | Token::ASTERISK | Token::AMPERSAND => {
                self.parse_prefix_expr()
            }
            _ => panic!("Expected prefix expression, got {}", self.curr_token),
        };
        while self.curr_token != Token::SEMICOLON
            && precedence < get_infix_precedence(&self.curr_token)
        {
            left = match self.curr_token {
                Token::ASSIGN
                | Token::PLUS
                | Token::DASH
                | Token::ASTERISK
                | Token::SLASH
                | Token::LT
                | Token::LEQ
                | Token::GT
                | Token::GEQ
                | Token::EQ
                | Token::NEQ
                | Token::LPAREN => self.parse_infix_expr(left),
                _ => panic!("Expected infix expression, got {}", self.curr_token),
            };
        }

        left
    }

    fn parse_ident_expr(&mut self) -> Expr {
        let ident = match &self.curr_token {
            Token::IDENTIFIER(s) => s.clone(),
            _ => panic!("Expected ident, got {}", self.curr_token),
        };

        self.advance();

        Expr::IDENT(Ident { lexeme: ident, sym: None })
    }

    fn parse_num_expr(&mut self) -> Expr {
        let num = match self.curr_token {
            Token::NUMBER(x) => x,
            _ => panic!("Expected number but got {}", self.curr_token),
        };
        self.advance();

        Expr::CONSTANT(num)
    }

    fn parse_bool_expr(&mut self) -> Expr {
        let b = match self.curr_token {
            Token::TRUE => true,
            Token::FALSE => false,
            _ => panic!("Expected number but got {}", self.curr_token),
        };
        self.advance();

        Expr::BOOL(b)
    }

    fn parse_prefix_expr(&mut self) -> Expr {
        let op = match self.curr_token {
            Token::DASH | Token::TILDE | Token::BANG | Token::ASTERISK | Token::AMPERSAND => {
                self.curr_token.clone()
            }
            _ => panic!("Expected prefix operator, got {}", self.curr_token),
        };
        self.advance();
        let operand = Box::new(self.parse_expr(Precedence::PREFIX));

        Expr::PREFIX(Prefix { op, operand })
    }

    fn parse_infix_expr(&mut self, left: Expr) -> Expr {
        match self.curr_token {
            Token::ASSIGN
            | Token::PLUS
            | Token::DASH
            | Token::ASTERISK
            | Token::SLASH
            | Token::LT
            | Token::LEQ
            | Token::GT
            | Token::GEQ
            | Token::EQ
            | Token::NEQ => {
                let op = self.curr_token.clone();
                self.advance();
                let right = self.parse_expr(get_infix_precedence(&op));

                Expr::INFIX(Infix {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                })
            }
            Token::LPAREN => {
                let name = match left {
                    Expr::IDENT(ident) => ident.lexeme.clone(),
                    _ => panic!("Expected ident for function call, got {}", left),
                };
                self.consume(Token::LPAREN);
                // parse expr_list here
                self.consume(Token::RPAREN);

                Expr::CALL(Call {
                    func: name,
                    args: Vec::new(),
                })
            }
            _ => panic!("Expected binary expression, got {}", self.curr_token),
        }
    }
}
