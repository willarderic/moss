use log::error;
use std::rc::Rc;
use std::str::FromStr;

use strum::IntoEnumIterator;

use crate::ast::*;
use crate::error::{ResolverError, ResolverErrorKind, render_error};
use crate::lexer::{Span, TokenType};
use crate::symbol_table::{BuiltInTypes, Symbol, SymbolTable, Type, Variable};

pub struct Resolver {
    next_sym_id: u64,
    scopes: Vec<SymbolTable>,
    errors: Vec<ResolverError>,
}

impl Resolver {
    pub fn new() -> Self {
        Self {
            next_sym_id: 0,
            scopes: Vec::new(),
            errors: Vec::new(),
        }
    }

    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    pub fn report_errors(&self, file_path: &str, lines: &[&str]) {
        for err in self.errors.iter() {
            error!("{}", render_error(err, &err.span, file_path, lines));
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
            for decl in decls.iter_mut() {
                match decl {
                    Declaration::FUNCTION(fn_decl) => {
                        let f = fn_decl.f.clone();
                        f.id.set(Some(self.next_id()));
                        self.scope().define_function(f);
                    }
                    Declaration::VAR(var_decl) => {
                        if let Some(value) = var_decl.value.as_mut() {
                            self.resolve_expr(value);
                        }
                        let var_type = match self.resolve_type_expr(&var_decl.type_expr) {
                            Ok(t) => t,
                            Err(kind) => {
                                // if there is an error resolving the type, then record it
                                // here, skip defining the variable, and continue resolving
                                // everything else.
                                self.errors.push(ResolverError {
                                    kind,
                                    span: var_decl.type_span,
                                });
                                continue;
                            }
                        };

                        let var = Rc::new(Variable {
                            id: self.next_id(),
                            name: var_decl.name.clone(),
                            global: true,
                            var_type,
                        });
                        match self.scope().define_variable(Rc::clone(&var)) {
                            Ok(_) => (),
                            Err(kind) => self.errors.push(ResolverError {
                                kind,
                                span: var_decl.name_span,
                            }),
                        };
                        var_decl.var = Some(var);
                    }
                    _ => (),
                }
            }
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

    fn resolve_type_expr(&mut self, type_expr: &TypeExpr) -> Result<Rc<Type>, ResolverErrorKind> {
        match type_expr {
            TypeExpr::Named(s) => match self.global_scope().get_type(s) {
                Some(t) => Ok(t),
                None => Err(ResolverErrorKind::UndefinedType),
            },
            TypeExpr::Pointer(elem) => {
                let elem_type = self.resolve_type_expr(elem)?;
                Ok(Rc::new(Type::Pointer(elem_type)))
            }
            TypeExpr::Array(dim, elem) => {
                let elem_type = self.resolve_type_expr(elem)?;
                Ok(Rc::new(Type::Array(*dim, elem_type)))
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
                let var_type = match self.resolve_type_expr(&var_decl.type_expr) {
                    Ok(t) => t,
                    Err(kind) => {
                        // if there is an error resolving the type, then record it
                        // here, skip defining the variable, and continue resolving
                        // everything else.
                        self.errors.push(ResolverError {
                            kind,
                            span: var_decl.type_span,
                        });
                        return;
                    }
                };
                let var = Rc::new(Variable {
                    id: self.next_id(),
                    name: var_decl.name.clone(),
                    global: false,
                    var_type,
                });
                match self.scope().define_variable(Rc::clone(&var)) {
                    Ok(_) => (),
                    Err(kind) => self.errors.push(ResolverError {
                        kind,
                        span: var_decl.name_span,
                    }),
                };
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
        match &mut expr.kind {
            ExprKind::IDENT(ident) => {
                // Try to resolve the variable. If it exists, assign the id
                // to the variable that will be used to look it up during SSA
                // construction
                let result = self.search_scopes(&ident.lexeme);
                match result {
                    Some(var) => ident.sym = Some(Symbol::VARIABLE(var.clone())),
                    None => self.errors.push(ResolverError {
                        kind: ResolverErrorKind::UndefinedVariable,
                        span: expr.span,
                    }),
                };
            }
            ExprKind::PREFIX(prefix) => self.resolve_expr(&mut prefix.operand),
            ExprKind::INFIX(infix) => {
                // TODO: if a variable is assigned to something and it is not defined yet,
                // define it here!
                if infix.op.token_type == TokenType::ASSIGN {
                    let is_ident = if !matches!(infix.left.kind, ExprKind::IDENT(_)) {
                        false
                    } else {
                        true
                    };

                    let is_pointer_deref = if let ExprKind::PREFIX(prefix) = &infix.left.kind {
                        if prefix.op.token_type != TokenType::ASTERISK
                            && !matches!(prefix.operand.kind, ExprKind::IDENT(_))
                        {
                            false
                        } else {
                            true
                        }
                    } else {
                        false
                    };

                    if !is_ident && !is_pointer_deref {
                        self.errors.push(ResolverError {
                            kind: ResolverErrorKind::BadAssignment,
                            span: infix.left.span,
                        });
                    }
                }
                self.resolve_expr(&mut infix.left);
                self.resolve_expr(&mut infix.right);
            }
            ExprKind::CALL(call) => {
                let f = self.scopes.first().unwrap().get_function(&call.func);
                if let None = f {
                    self.errors.push(ResolverError {
                        kind: ResolverErrorKind::UndefinedFunction,
                        span: expr.span,
                    });
                }
            }
            ExprKind::BOOL(_) | ExprKind::CONSTANT(_) => (),
            _ => (),
        }
    }
}
