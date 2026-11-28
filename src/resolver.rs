use crate::ast::*;
use crate::symbol_table::{SymbolTable, Symbol};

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

    fn scope(&mut self) -> &mut SymbolTable {
        self.scopes.last_mut().unwrap()
    }

    fn check_scopes(&mut self, var_name: &str) -> bool {
        self.scopes
            .iter()
            .rev()
            .any(|scope| scope.get_variable(var_name).is_some())
    }

    fn forward_declare(&mut self, ast: &mut Node) {
        if let Node::Program(decls) = ast {
            decls.iter().for_each(|decl| match decl {
                Declaration::FUNCTION(fn_decl) => {
                    let f = fn_decl.f.clone();
                    f.id.set(Some(self.next_id()));
                    self.scope().define_function(f);
                }
                Declaration::VAR(var_decl) => {
                    let var = var_decl.var.clone();
                    var.id.set(Some(self.next_id()));
                    self.scope().define_variable(var);
                }
            })
        }
    }

    pub fn resolve(&mut self, ast: &mut Node) {
        // Push a global scope
        self.scopes.push(SymbolTable::new());
        self.forward_declare(ast);
        self.resolve_node(ast);
    }

    fn resolve_node(&mut self, ast: &mut Node) {
        if let Node::Program(decls) = ast {
            decls.iter_mut().for_each(|decl| match decl {
                Declaration::FUNCTION(fn_decl) => {
                    self.resolve_stmt(&mut fn_decl.block);
                }
                _ => (),
            });
        }
    }

    fn resolve_stmt(&mut self, stmt: &mut Stmt) {
        match stmt {
            Stmt::BLOCK(block) => self.resolve_block_stmt(block),
            Stmt::VAR(var_decl) => {
                let var = var_decl.var.clone();
                var.id.set(Some(self.next_id()));
                self.scope().define_variable(var);
            }
            Stmt::FOR(for_stmt) => {
                if let Some(pre) = for_stmt.pre.as_mut() {
                    self.resolve_stmt(pre);
                }
                self.resolve_expr(&mut for_stmt.cond);
                if let Some(post) = for_stmt.post.as_mut() {
                    self.resolve_expr(post);
                }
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
            _ => panic!("expecting a statement!"),
        }
    }

    fn resolve_block_stmt(&mut self, block: &mut Block) {
        self.scopes.push(SymbolTable::new());
        block
            .stmts
            .iter_mut()
            .for_each(|stmt| self.resolve_stmt(stmt));
        self.scopes.pop();
    }

    fn resolve_expr(&mut self, expr: &mut Expr) {
        match expr {
            Expr::IDENT(ident) => {
                // Try to resolve the variable. If it exists, assign the id
                // to the variable that will be used to look it up during SSA
                // construction
                let result = self.scope().get_variable(&ident.lexeme);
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
        }
    }
}
