use std::fmt::{Display, Formatter, Result};
use std::rc::Rc;

use crate::lexer::{Token, Span};
use crate::symbol_table::{Symbol, Variable, Function, Type};

const INDENT: &str = "  ";

fn write_indent(f: &mut Formatter<'_>, depth: usize) -> Result {
    write!(f, "{}", INDENT.repeat(depth))
}

fn fmt_symbol(sym: &Symbol, f: &mut Formatter<'_>) -> Result {
    match sym {
        Symbol::VARIABLE(var) => {
            write!(f, "var${} {}", var.id, var.var_type)
        }
        Symbol::FUNCTION(func) => {
            let id = func.id.get().map(|i| i.to_string()).unwrap_or_else(|| String::from("?"));
            write!(f, "fn${} {}", id, func.name)
        }
        Symbol::TYPE(t) => write!(f, "type {} (size {})", t.to_string(), t.size())
    }
}

fn fmt_var_decl(var_decl: &VarDecl, f: &mut Formatter<'_>, depth: usize) -> Result {
    write_indent(f, depth)?;
    // var is None until the resolver runs
    let id = match var_decl.var.as_ref() {
        Some(var) => format!("{}", var.id),
        None => String::from("?"),
    };
    write!(f, "Var {} ${}: {}", var_decl.name, id, var_decl.type_expr)?;
    if let Some(value) = &var_decl.value {
        write!(f, " = {}", value)?;
    }
    writeln!(f)
}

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
                writeln!(f, "Program")?;
                for decl in decls {
                    decl.fmt_tree(f, 1)?;
                }
                Ok(())
            }
            Self::Declaration(decl) => decl.fmt_tree(f, 0),
        }
    }
}

// Create separate "top" level declarations and inside block declarations


#[derive(Clone, Debug)]
pub struct FunctionDecl {
    pub f: Rc<Function>,
    pub block_stmt: Stmt,
    pub name_span: Span,
}

#[derive(Clone, Debug)]
pub struct TypeDecl {
    pub t: Rc<Type>,
}

#[derive(Clone, Debug)]
pub struct VarDecl {
    pub name: String,
    pub type_expr: TypeExpr,
    pub value: Option<Expr>,
    pub var: Option<Rc<Variable>>,
    pub name_span: Span,
    pub type_span: Span,
}

#[derive(Clone, Debug)]
pub enum Declaration {
    FUNCTION(FunctionDecl),
    VAR(VarDecl),
    ERROR,
}

impl Declaration {
    fn fmt_tree(&self, f: &mut Formatter<'_>, depth: usize) -> Result {
        match self {
            Self::FUNCTION(func) => {
                write_indent(f, depth)?;
                let id = func.f.id.get().map(|i| i.to_string()).unwrap_or_else(|| String::from("?"));
                let params: Vec<String> = func.f.params.iter().map(|p| p.to_string()).collect();
                let results: Vec<String> = func.f.results.iter().map(|r| r.to_string()).collect();
                writeln!(f, "Function {} ${} ({}) -> ({})", func.f.name, id, params.join(", "), results.join(", "))?;
                func.block_stmt.fmt_tree(f, depth + 1)
            }
            Self::VAR(var_decl) => fmt_var_decl(var_decl, f, depth),
            Self::ERROR => writeln!(f, "Declaration ERROR")
        }
    }
}

impl Display for Declaration {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        self.fmt_tree(f, 0)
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
    ERROR,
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

impl Stmt {
    fn fmt_tree(&self, f: &mut Formatter<'_>, depth: usize) -> Result {
        match self {
            Self::RETURN(expr) => {
                write_indent(f, depth)?;
                writeln!(f, "Return {}", expr)
            }
            Self::EXPR(expr) => {
                write_indent(f, depth)?;
                writeln!(f, "ExprStmt {}", expr)
            }
            Self::VAR(var_decl) => fmt_var_decl(var_decl, f, depth),
            Self::FOR(for_stmt) => {
                write_indent(f, depth)?;
                writeln!(f, "For")?;
                if let Some(pre) = &for_stmt.pre {
                    write_indent(f, depth + 1)?;
                    writeln!(f, "pre:")?;
                    pre.fmt_tree(f, depth + 2)?;
                }
                write_indent(f, depth + 1)?;
                writeln!(f, "cond: {}", for_stmt.cond)?;
                if let Some(post) = &for_stmt.post {
                    write_indent(f, depth + 1)?;
                    writeln!(f, "post: {}", post)?;
                }
                write_indent(f, depth + 1)?;
                writeln!(f, "body:")?;
                for_stmt.block.fmt_tree(f, depth + 2)
            }
            Self::IF(if_stmt) => {
                write_indent(f, depth)?;
                writeln!(f, "If")?;
                write_indent(f, depth + 1)?;
                writeln!(f, "cond: {}", if_stmt.cond)?;
                write_indent(f, depth + 1)?;
                writeln!(f, "then:")?;
                if_stmt.consequent.fmt_tree(f, depth + 2)?;
                if let Some(alternate) = &if_stmt.alternate {
                    write_indent(f, depth + 1)?;
                    writeln!(f, "else:")?;
                    alternate.fmt_tree(f, depth + 2)?;
                }
                Ok(())
            }
            Self::BLOCK(block) => {
                write_indent(f, depth)?;
                writeln!(f, "Block")?;
                for stmt in &block.stmts {
                    stmt.fmt_tree(f, depth + 1)?;
                }
                Ok(())
            }
            Self::ERROR => writeln!(f, "Statement ERROR"),
        }
    }
}

impl Display for Stmt {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        self.fmt_tree(f, 0)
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
pub enum TypeExpr {
    Named(String),
    Pointer(Box<TypeExpr>),
    Array(u64, Box<TypeExpr>),
}

impl Display for TypeExpr {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::Named(s) => write!(f, "{s}"),
            Self::Pointer(p) => write!(f, "*{}", p),
            Self::Array(dim, elem_type) => write!(f, "[{}]{}", dim, elem_type),
        }
    }
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    IDENT(Ident),
    CONSTANT(u64),
    BOOL(bool),
    PREFIX(Prefix),
    INFIX(Infix),
    CALL(Call),
    TYPE(TypeExpr),
    ERROR,
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Display for Expr {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match &self.kind {
            ExprKind::IDENT(ident) => {
                write!(f, "Ident({}", ident.lexeme)?;
                if let Some(sym) = &ident.sym {
                    write!(f, " -> ")?;
                    fmt_symbol(sym, f)?;
                }
                write!(f, ")")
            }
            ExprKind::CONSTANT(num) => write!(f, "{}", num),
            ExprKind::BOOL(b) => write!(f, "{}", b),
            ExprKind::PREFIX(prefix) => write!(f, "PrefixExpr({}, {})", prefix.op, prefix.operand),
            ExprKind::INFIX(infix) => write!(f, "InfixExpr({}, {}, {})", infix.op, infix.left, infix.right),
            ExprKind::CALL(call) => {
                write!(f, "CALL {}(", call.func).unwrap();
                call.args
                    .iter()
                    .for_each(|arg| write!(f, "{},", arg).unwrap());
                write!(f, ")").unwrap();

                Ok(())
            }
            ExprKind::TYPE(type_expr) => write!(f, "TypeExpr({})", type_expr),
            ExprKind::ERROR => write!(f, "EMPTY")
        }
    }
}
