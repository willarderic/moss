use std::fmt::{Display, Formatter, Result};
use core::cell::{Cell, RefCell};
use std::rc::Rc;
use std::collections::HashMap;

pub type FunctionId = u64;
pub type BlockId = u64; 
pub type ValueId = u64;
pub type SymbolId = u64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Variable {
    // id populated by name resolution pass and is none after parsing
    pub id: Cell<Option<u64>>,
    pub name: String,
    pub global: bool,
    pub var_type: Rc<RefCell<Type>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Function {
    pub id: Cell<Option<u64>>,
    pub name: String,
    pub params: Vec<Type>,
    pub results: Vec<Type>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArrayType {
    pub elem_id: u64,
    pub dims: Vec<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PointerType {
    pub elem_id: u64
}

#[derive(Clone, Debug, Eq, PartialEq, strum_macros::Display)]
pub enum Kind {
    PLAIN,
    POINTER(PointerType), 
    ARRAY(ArrayType),
}


#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Type {
    pub id: Option<u64>,
    // The base of the type name (so just the identifier part. The T if the type is **T).
    pub base_name: String, 
    // The full name of the type including []'s and *'s
    pub name: String,
    pub size: Option<u64>,
    pub kind: Option<Kind>,
}

impl Display for Type {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let s = match self.kind.as_ref() {
            Some(kind) => &kind.to_string(),
            None => "None",
        };

        write!(
            f,
            "Type<id: {}, name: {}, base_name: {}, size: {}, kind: {}",
            self.id.unwrap_or_else(|| 0), self.name, self.base_name, self.size.unwrap_or_else(|| 0), s
        )?;
       write!(f, ", size: {}", self.size.unwrap_or_else(|| 0))?;
       write!(f, ">")
    }
}


#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Symbol {
    VARIABLE(Rc<Variable>),
    TYPE(Rc<Type>),
    FUNCTION(Rc<Function>),
}

pub struct SymbolTable {
   table: HashMap<String, Symbol> 
}

impl SymbolTable {
    pub fn new() -> Self {
        SymbolTable {
            table: HashMap::new(),
        }
    }

    pub fn define_variable(&mut self, var: Rc<Variable>) {
        match self.table.get(&var.name) {
            Some(_) => panic!("Redefinition of symbol {}", var.name),
            None => self.table.insert(String::from(&var.name), Symbol::VARIABLE(var)),
        };
    }

    pub fn get_variable(&self, ident: &str) -> Option<Rc<Variable>> {
        match self.table.get(ident) {
            Some(symbol) => match symbol {
                Symbol::VARIABLE(var) => Some(Rc::clone(var)),
                _ => None
            }
            _ => None
        }
    }
    
    pub fn define_type(&mut self, t: Rc<Type>) {
        match self.table.get(&t.name) {
            Some(_) => panic!("Redefinition of symbol {}", t.name),
            None => self.table.insert(String::from(&t.name), Symbol::TYPE(t)),
        };
    }

    pub fn get_type(&self, ident: &str) -> Option<Rc<Type>> {
        match self.table.get(ident) {
            Some(symbol) => match symbol {
                Symbol::TYPE(t) => Some(Rc::clone(t)),
                _ => None
            }
            _ => None
        }
    }

    pub fn define_function(&mut self, f: Rc<Function>) {
        match self.table.get(&f.name) {
            Some(_) => panic!("Redefinition of symbol {}", f.name),
            None => self.table.insert(String::from(&f.name), Symbol::FUNCTION(f)),
        };
    }

    pub fn get_function(&self, ident: &str) -> Option<Rc<Function>> {
        match self.table.get(ident) {
            Some(symbol) => match symbol{
                Symbol::FUNCTION(f) => Some(Rc::clone(f)),
                _ => None
            }
            _ => None
        }
    }
}

impl Display for SymbolTable {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "SymbolTable:\n").unwrap();
        for key in self.table.keys() {
            match &self.table[key] {
                Symbol::VARIABLE(var_info) => {
                    let t = var_info.var_type.borrow();
                    write!(f, "name: [{} | id: {} | {}]\n", key, var_info.id.get().unwrap_or_else(|| 0), t).unwrap()
                },
                Symbol::TYPE(type_info) => write!(f, "[type: {} | id: {} | size: {}]\n", key, type_info.id.unwrap_or_else(|| 0), type_info.size.unwrap_or_else(|| 0)).unwrap(),
                Symbol::FUNCTION(fn_sym) => write!(f, "[id: {} | name: {}]\n", fn_sym.id.get().unwrap_or_else(|| 0), fn_sym.name).unwrap(),
            };
        };
        Ok(())
    }
}
