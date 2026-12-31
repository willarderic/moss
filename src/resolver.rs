use core::cell::{Cell, Ref, RefMut};
use std::rc::Rc;

use crate::ast::*;
use crate::symbol_table::{ArrayType, Kind, PointerType, Symbol, SymbolTable, Type, Variable};

use std::str::FromStr;
use strum::IntoEnumIterator;

#[derive(
    Clone,
    Debug,
    Eq,
    PartialEq,
    strum_macros::Display,
    strum_macros::EnumIter,
    strum_macros::EnumString,
)]
enum BuiltInTypes {
    // integer types
    #[strum(to_string = "u8")]
    U8,
    #[strum(to_string = "u16")]
    U16,
    #[strum(to_string = "u32")]
    U32,
    #[strum(to_string = "u64")]
    U64,
    #[strum(to_string = "i8")]
    I8,
    #[strum(to_string = "i16")]
    I16,
    #[strum(to_string = "i32")]
    I32,
    #[strum(to_string = "i64")]
    I64,
    #[strum(to_string = "char")]
    Char,
    // Boolean
    #[strum(to_string = "bool")]
    Bool,
}

fn builtin_type_size(builtin_type: BuiltInTypes) -> u64 {
    match builtin_type {
        BuiltInTypes::U8 | BuiltInTypes::I8 | BuiltInTypes::Char | BuiltInTypes::Bool => 1,
        BuiltInTypes::U16 | BuiltInTypes::I16 => 2,
        BuiltInTypes::U32 | BuiltInTypes::I32 => 4,
        BuiltInTypes::U64 | BuiltInTypes::I64 => 8,
    }
}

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

    fn global_scope(&mut self) -> &mut SymbolTable {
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
            let t = Rc::new(Type {
                id: Some(self.next_id()),
                name: format!("{}", builtin_type),
                base_name: format!("{}", builtin_type),
                size: Some(builtin_type_size(builtin_type)),
                kind: Some(Kind::PLAIN),
            });
            self.global_scope().define_type(t);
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
            decls.iter().for_each(|decl| match decl {
                Declaration::FUNCTION(fn_decl) => {
                    let f = fn_decl.f.clone();
                    f.id.set(Some(self.next_id()));
                    self.scope().define_function(f);
                }
                Declaration::VAR(var_decl) => {
                    let var_type = var_decl.var.var_type.clone();
                    self.resolve_type(&var_type.borrow().name, &var_type.borrow().base_name);
                    let sym = self.global_scope().get_type(&var_type.borrow().name);
                    match sym {
                        Some(t) => {
                            let mut var_type = var_decl.var.var_type.borrow_mut();
                            var_type.id = t.id;
                            var_type.size = t.size;
                            var_type.kind = t.kind.clone();
                            var_decl.var.id.set(Some(self.next_id()));
                            self.scope().define_variable(var_decl.var.clone());
                        }
                        None => panic!("type {} is not defined!", &var_type.borrow().name),
                    }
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

    fn resolve_type(&mut self, type_name: &str, base_name: &str) {
        // Check that the base type is defined
        if let None = self.global_scope().get_type(base_name) {
            panic!("Unknown base type <{}> for <{}>", &base_name, &type_name);
        }
        // If base_name and type_name are equal, no more types to define
        // recursive initial condition
        if base_name == type_name {
            return;
        }
        // iterate over all the characters in the type_name
        // Look for array dimensions first ([x][y]...)
        // Then look for *'s
        let mut chars = type_name.chars().peekable();
        let mut dims: Vec<u64> = Vec::new();
        while chars.peek() == Some(&'[') {
            chars.next(); // consume '['
            let mut num = String::new();
            while let Some(&c) = chars.peek() {
                if !c.is_ascii_digit() {
                    break;
                }
                num.push(c);
                chars.next();
            }
            chars.next(); // consume ']'
            dims.push(num.parse().expect("expected array dimension"));
        }
        // If this is an array type, resolve the element type
        if !dims.is_empty() {
            // Each element of the array has a type that may be a pointer to the base type
            // so we need to use the elem name to search for the type in the symbol table
            // since those are the elements of the array.
            let elem_type_name = chars.collect::<String>();
            // Recursively define the types to ensure each level of a multilevel pointer is resolved
            self.resolve_type(&elem_type_name, base_name);
            // symbol should now have been defined by recursive call
            let sym = self.global_scope().get_type(&elem_type_name);
            match sym {
                Some(t) => {
                    // Total size of type is size of the element x each dimension
                    // Can also be all the dimensions summed times size of element
                    let size = dims.iter().map(|dim| dim * t.size.unwrap()).sum();
                    // define the array type here
                    let array_type = Rc::new(Type {
                        id: Some(self.next_id()),
                        base_name: String::from(base_name),
                        name: String::from(type_name),
                        size: Some(size),
                        kind: Some(Kind::ARRAY(ArrayType {
                            elem_id: t.id.unwrap(),
                            dims,
                        })),
                    });
                    self.global_scope().define_type(array_type);
                }
                None => panic!("type {} is not defined!", elem_type_name),
            };
            // If this was an array type, nothing more to be done since we defined the type
            // of the element of the array and the array itself
            println!("{}", self.scope());
            println!("{}", self.global_scope());
            return;
        }

        if chars.peek() == Some(&'*') {
            chars.next();
            let elem_type_name = chars.collect::<String>();
            // Recursively define the types to ensure each level of a multilevel pointer is resolved
            self.resolve_type(&elem_type_name, base_name);
            let sym = self.global_scope().get_type(&elem_type_name);
            match sym {
                Some(t) => {
                    let pointer_type = Rc::new(Type {
                        id: Some(self.next_id()),
                        base_name: String::from(base_name),
                        name: String::from(type_name),
                        size: Some(8), // all pointers have size 8
                        kind: Some(Kind::POINTER(PointerType {
                            elem_id: t.id.unwrap(),
                        })),
                    });

                    self.global_scope().define_type(pointer_type);
                }
                None => panic!("type {} is not defined!", elem_type_name),
            };
        }
        println!("{}", self.scope());
        println!("{}", self.global_scope());
    }

    fn resolve_stmt(&mut self, stmt: &mut Stmt) {
        match stmt {
            Stmt::BLOCK(block) => self.resolve_block_stmt(block),
            Stmt::VAR(var_decl) => {
                let var_type = var_decl.var.var_type.clone();
                self.resolve_type(&var_type.borrow().name, &var_type.borrow().base_name);
                let sym = self.global_scope().get_type(&var_type.borrow().name);
                match sym {
                    Some(t) => {
                        let mut var_type = var_decl.var.var_type.borrow_mut();
                        var_type.id = t.id;
                        var_type.size = t.size;
                        var_type.kind = t.kind.clone();
                        var_decl.var.id.set(Some(self.next_id()));
                        self.scope().define_variable(var_decl.var.clone());
                    }
                    None => panic!("type {} is not defined!", &var_type.borrow().name),
                }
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
