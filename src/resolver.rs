use std::rc::Rc;

use crate::ast::*;
use crate::symbol_table::{BuiltInTypes, Symbol, SymbolTable, Type, Variable};

use std::str::FromStr;
use strum::IntoEnumIterator;

fn is_numeric_type(type_name: &str) -> bool {
    let builtin_type = match BuiltInTypes::from_str(type_name) {
        Ok(t) => t,
        Err(_) => return false,
    };
    match builtin_type {
        BuiltInTypes::U8
        | BuiltInTypes::I8
        | BuiltInTypes::Char
        | BuiltInTypes::U16
        | BuiltInTypes::I16
        | BuiltInTypes::U32
        | BuiltInTypes::I32
        | BuiltInTypes::U64
        | BuiltInTypes::I64 => true,
        _ => false,
    }
}

fn is_bool_type(type_name: &str) -> bool {
    let builtin_type = match BuiltInTypes::from_str(type_name) {
        Ok(t) => t,
        Err(_) => return false,
    };
    match builtin_type {
        BuiltInTypes::Bool => true,
        _ => false,
    }
}

pub struct Resolver {
    next_sym_id: u64,
    scopes: Vec<SymbolTable>,
}

impl Resolver {
    pub fn new() -> Self {
        Self {
            next_sym_id: 0,
            scopes: Vec::new(),
        }
    }

    fn next_id(&mut self) -> u64 {
        let sym_id = self.next_sym_id;
        self.next_sym_id += 1;
        sym_id
    }

    fn global_scope(&self) -> &SymbolTable {
        self.scopes.first().unwrap()
    }

    fn global_scope_mut(&mut self) -> &mut SymbolTable {
        self.scopes.first_mut().unwrap()
    }

    fn new_scope(&mut self) {
        self.scopes.push(SymbolTable::new());
    }

    fn end_scope(&mut self) {
        self.scopes.pop();
    }

    fn add_builtins(&mut self) {
        for builtin_type in BuiltInTypes::iter() {
            let t = Rc::new(Type::Builtin(builtin_type));
            self.global_scope_mut().define_type(t);
        }
    }

    fn scope(&mut self) -> &mut SymbolTable {
        self.scopes.last_mut().unwrap()
    }

    fn search_scopes(&mut self, var_name: &str) -> Option<Rc<Variable>> {
        self.scopes
            .iter()
            .rev()
            .find(|scope| scope.get_variable(var_name).is_some())?
            .get_variable(var_name)
    }

    fn forward_declare(&mut self, ast: &mut Node) {
        if let Node::Program(decls) = ast {
            decls.iter_mut().for_each(|decl| match decl {
                Declaration::FUNCTION(fn_decl) => {
                    let f = fn_decl.f.clone();
                    f.id.set(Some(self.next_id()));
                    self.scope().define_function(f);
                }
                Declaration::VAR(var_decl) => {
                    if let Some(value) = var_decl.value.as_mut() {
                        self.resolve_expr(value);
                    }
                    let var_type = self.resolve_type_expr(&var_decl.type_expr);
                    let var = Rc::new(Variable {
                        id: self.next_id(),
                        name: var_decl.name.clone(),
                        global: true,
                        var_type,
                    });
                    self.scope().define_variable(Rc::clone(&var));
                    var_decl.var = Some(var);
                }
                _ => (),
            })
        }
    }

    pub fn resolve(&mut self, ast: &mut Node) {
        // Push a global scope
        self.new_scope();
        self.add_builtins();
        self.forward_declare(ast);
        self.resolve_node(ast);
    }

    fn resolve_node(&mut self, ast: &mut Node) {
        if let Node::Program(decls) = ast {
            decls.iter_mut().for_each(|decl| match decl {
                Declaration::FUNCTION(fn_decl) => {
                    self.resolve_stmt(&mut fn_decl.block_stmt);
                }
                _ => (),
            });
        }
    }

    fn resolve_type_expr(&mut self, type_expr: &TypeExpr) -> Rc<Type> {
        match type_expr {
            TypeExpr::Named(s) => match self.global_scope().get_type(s) {
                Some(t) => t,
                None => panic!("unknown type {}", s),
            },
            TypeExpr::Pointer(elem) => {
                let elem_type = self.resolve_type_expr(elem);
                Rc::new(Type::Pointer(elem_type))
            }
            TypeExpr::Array(dim, elem) => {
                let elem_type = self.resolve_type_expr(elem);
                Rc::new(Type::Array(*dim, elem_type))
            }
        }
    }

    fn resolve_stmt(&mut self, stmt: &mut Stmt) {
        match stmt {
            Stmt::BLOCK(block) => self.resolve_block_stmt(block),
            Stmt::VAR(var_decl) => {
                if let Some(value) = var_decl.value.as_mut() {
                    self.resolve_expr(value);
                }
                let var_type = self.resolve_type_expr(&var_decl.type_expr);
                let var = Rc::new(Variable {
                    id: self.next_id(),
                    name: var_decl.name.clone(),
                    global: false,
                    var_type,
                });
                self.scope().define_variable(Rc::clone(&var));
                var_decl.var = Some(var);
            }
            Stmt::FOR(for_stmt) => {
                self.new_scope();
                if let Some(pre) = for_stmt.pre.as_mut() {
                    self.resolve_stmt(pre);
                }
                self.resolve_expr(&mut for_stmt.cond);
                if let Some(post) = for_stmt.post.as_mut() {
                    self.resolve_expr(post);
                }
                if let Stmt::BLOCK(block) = for_stmt.block.as_mut() {
                    self.resolve_block_stmt_no_scope(block);
                } else {
                    panic!("No body for loop!");
                }
                self.end_scope();
            }
            Stmt::IF(if_stmt) => {
                self.resolve_expr(&mut if_stmt.cond);
                self.resolve_stmt(&mut if_stmt.consequent);
                if let Some(alternate) = if_stmt.alternate.as_mut() {
                    self.resolve_stmt(alternate);
                }
            }
            Stmt::RETURN(expr) => self.resolve_expr(expr),
            Stmt::EXPR(expr) => self.resolve_expr(expr),
            _ => (),
        }
    }

    fn resolve_block_stmt(&mut self, block: &mut Block) {
        self.new_scope();
        block
            .stmts
            .iter_mut()
            .for_each(|stmt| self.resolve_stmt(stmt));
        self.end_scope();
    }

    fn resolve_block_stmt_no_scope(&mut self, block: &mut Block) {
        block
            .stmts
            .iter_mut()
            .for_each(|stmt| self.resolve_stmt(stmt));
    }

    fn resolve_expr(&mut self, expr: &mut Expr) {
        match expr {
            Expr::IDENT(ident) => {
                // Try to resolve the variable. If it exists, assign the id
                // to the variable that will be used to look it up during SSA
                // construction
                let result = self.search_scopes(&ident.lexeme);
                match result {
                    Some(var) => ident.sym = Some(Symbol::VARIABLE(var.clone())),
                    None => panic!("undefined variable!!"),
                };
            }
            Expr::PREFIX(prefix) => self.resolve_expr(&mut prefix.operand),
            Expr::INFIX(infix) => {
                // TODO: if a variable is assigned to something and it is not defined yet,
                // define it here!
                self.resolve_expr(&mut infix.left);
                self.resolve_expr(&mut infix.right);
            }
            Expr::CALL(call) => {
                let f = self.scopes.first().unwrap().get_function(&call.func);
                if let None = f {
                    panic!("undefined function!!!");
                }
            }
            Expr::BOOL(_) | Expr::CONSTANT(_) => (),
            _ => (),
        }
    }
}
