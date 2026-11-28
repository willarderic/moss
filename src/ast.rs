use std::fmt::{Display, Formatter, Result};
use std::rc::Rc;

use crate::lexer::Token;
use crate::symbol_table::{Symbol, Variable, Function, Type};

/*
program     → decl_list EOF
decl       → fn_decl
            | type_decl ";"
            | var_decl ";" ;
decl_list  → epsilon
            | decl decl_list ;
fn_decl     → "fn" IDENT "(" ")" fn_return block ;
block       → stmt_list;

decl_list   → decl decl_list ;
var_decl    → "var" IDENT var_type "=" expr
            | "var" IDENT var_type
            | "var" IDENT "=" expr ;
short_var_decl → IDENT "=" expr ;
var_type    → epsilon
            | IDENT
            | "[" NUMBER "]" IDENT;
            | "*" IDENT
stmt        → var_decl ";"
            | for_stmt
            | if_stmt
            | expr ";"
            | return_stmt ";" ;
stmt_list   → epsilon
            | stmt stmt_list ;
for_stmt    → "for" expr block
            | "for" expr ";" expr ";" expr block ;
if_stmt     → "if" expr block then_arm ;
then_arm    → "else" block ;
return_stmt → "return" expr_list;
expr        → literal
            | unary
            | binary
            | grouping
            | call ;
expr_list   → epsilon
            | expr "," expr_list
literal     → NUMBER | BOOL | STRING | IDENT | "true" | "false" | "null" ;
grouping    → "(" expr ")" ;
unary       → ( "-" | "~" | "!" | "*" | "&" ) expr ;
binary      → expr op expr ;
op          → "==" | "!=" | "<" | "<=" | ">" | ">="
               | "+"  | "-"  | "*" | "/" ;
call        → IDENT "(" expr_list ")" ;
*/
#[derive(Clone, Debug)]
pub enum Node {
    Program(Vec<Declaration>),
    Declaration(Declaration),
}

impl Display for Node {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Program(decls) => {
                write!(f, "PROGRAM\n").unwrap();
                decls
                    .iter()
                    .for_each(|decl| write!(f, "{}\n", decl).unwrap());

                Ok(())
            }
            Self::Declaration(decl) => write!(f, "{}", decl),
        }
    }
}

// Create separate "top" level declarations and inside block declarations


#[derive(Clone, Debug)]
pub struct FunctionDecl {
    pub f: Rc<Function>,
    pub block: Stmt,
}

#[derive(Clone, Debug)]
pub struct TypeDecl {
    pub t: Rc<Type>,
}

#[derive(Clone, Debug)]
pub struct VarDecl {
    pub var: Rc<Variable>,
    pub value: Option<Expr>,
}

#[derive(Clone, Debug)]
pub enum Declaration {
    FUNCTION(FunctionDecl),
    VAR(VarDecl),
}

impl Display for Declaration {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::FUNCTION(func) => {
                write!(f, "\tFUNCTION({})\n{}", func.f.name, func.block).unwrap();
                Ok(())
            }
            Self::VAR(var_decl) => {
                let s = match var_decl.var.id.get() {
                    Some(id) => format!("{}", id),
                    None => String::from("None"),
                };
                let s = format!("\tVAR({}, {}, {}", var_decl.var.name, s, var_decl.var.var_type);
                let s = match &var_decl.value {
                    Some(v) => format!("{}, {})", s, v),
                    None => format!("{}, None)", s),
                };
                write!(f, "{}", s)
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum Stmt {
    FOR(For),
    IF(If),
    RETURN(Expr),
    EXPR(Expr),
    VAR(VarDecl),
    BLOCK(Block),
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
}

#[derive(Clone, Debug)]
pub struct For {
    pub pre: Option<Box<Stmt>>,
    pub cond: Expr,
    pub post: Option<Box<Expr>>,
    pub block: Box<Stmt>,
}

#[derive(Clone, Debug)]
pub struct If {
    pub cond: Expr,
    pub consequent: Box<Stmt>,
    pub alternate: Option<Box<Stmt>>,
}

impl Display for Stmt {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::RETURN(expr) => write!(f, "\tRETURN({})", expr),
            Self::EXPR(expr) => write!(f, "\tEXPR({})", expr),
            Self::FOR(for_stmt) => {
                let mut s = String::from("\tFOR(");
                if let Some(pre) = &for_stmt.pre {
                    s = format!("{}PRE: {},", s, pre);
                };
                s = format!("{}, COND: {}", s, &for_stmt.cond);
                if let Some(post) = &for_stmt.post {
                    s = format!("{}, POST: {}", s, post);
                }
                let _ = write!(f, "{})\n{}", s, for_stmt.block);
                Ok(())
            }
            Self::VAR(var_decl) => {
                let s = match var_decl.var.id.get() {
                    Some(id) => format!("{}", id),
                    None => String::from("None"),
                };
                let s = format!("\tVAR({}, {}, {}", var_decl.var.name, s, var_decl.var.var_type);
                let s = match &var_decl.value {
                    Some(v) => format!("{}, {})", s, v),
                    None => format!("{}, None)", s),
                };
                write!(f, "{}", s)
            }
            Self::IF(if_stmt) => {
                let _ = write!(f, "\tIF({})\n{}", if_stmt.cond, if_stmt.consequent);
                if let Some(alternate) = &if_stmt.alternate {
                    let _ = write!(f, "\n\t\tELSE\n{}", alternate);
                }
                Ok(())
            }
            Self::BLOCK(block) => {
                write!(f, "\tBLOCK").unwrap();
                block
                    .stmts
                    .iter()
                    .for_each(|stmt| write!(f, "\n\t{}", stmt).unwrap());
                write!(f, "\n\tEND").unwrap();
                Ok(())
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Prefix {
    pub op: Token,
    pub operand: Box<Expr>,
}

#[derive(Clone, Debug)]
pub struct Infix {
    pub op: Token,
    pub left: Box<Expr>,
    pub right: Box<Expr>,
}

#[derive(Clone, Debug)]
pub struct Call {
    pub func: String,
    pub args: Vec<Expr>,
}

#[derive(Clone, Debug)]
pub struct Ident {
    // id for looking up identifier after it has been resolved
    // name of identifier
    pub lexeme: String,
    pub sym: Option<Symbol>,
}

#[derive(Clone, Debug)]
pub enum Expr {
    IDENT(Ident),
    CONSTANT(u64),
    BOOL(bool),
    PREFIX(Prefix),
    INFIX(Infix),
    CALL(Call),
}

impl Display for Expr {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::IDENT(ident) => write!(f, "{}", ident.lexeme),
            Self::CONSTANT(num) => write!(f, "{}", num),
            Self::BOOL(b) => write!(f, "{}", b),
            Self::PREFIX(prefix) => write!(f, "PrefixExpr({}, {})", prefix.op, prefix.operand),
            Self::INFIX(infix) => write!(f, "InfixExpr({}, {}, {})", infix.op, infix.left, infix.right),
            Self::CALL(call) => {
                write!(f, "CALL {}(", call.func).unwrap();
                call.args
                    .iter()
                    .for_each(|arg| write!(f, "{},", arg).unwrap());
                write!(f, ")").unwrap();

                Ok(())
            }
        }
    }
}
