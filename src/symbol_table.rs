use std::fmt::{Display, Formatter, Result};
use core::cell::Cell;
use std::rc::Rc;
use std::collections::HashMap;

pub type BlockId = u64; 
pub type ValueId = u64;
pub type SymbolId = u64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VariableType {
    pub type_name: String,
    // depth of a type is how long the pointer chain is to get
    // to the underlying type
    pub depth: u64,
    // dimensions is the array dimensions of the type (can be multiple dimensions)
    pub dims: Vec<u64>,
}

impl Display for VariableType {
fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let _ = write!(
            f,
            "VariableType [ident: {}, pointer_depth: {}, dimensions: ",
            self.type_name, self.depth
        );
        self.dims.iter().for_each(|dim| {
            let _ = write!(f, "[{}]", dim);
        });
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Variable {
    // id populated by name resolution pass and is none after parsing
    pub id: Cell<Option<u64>>,
    pub name: String,
    pub var_type: VariableType,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Function {
    pub id: Cell<Option<u64>>,
    pub name: String,
    pub params: Vec<VariableType>,
    pub results: Vec<VariableType>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Type {
    pub name: String,
    pub size: u64,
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
    
    pub fn define_type(&mut self, ident: &str, t: Rc<Type>) {
        match self.table.get(ident) {
            Some(_) => panic!("Redefinition of symbol {}", ident),
            None => self.table.insert(String::from(ident), Symbol::TYPE(t)),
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
                    let s = match var_info.id.get() {
                        Some(id) => format!("{}", id),
                        None => String::from("None"),
                    };
                    write!(f, "name: [{} | id: {} | {}]\n", key, s, var_info.var_type).unwrap()
                },
                Symbol::TYPE(type_info) => write!(f, "[type: {} | size: {}]\n", key, type_info.size).unwrap(),
                Symbol::FUNCTION(fn_sym) => write!(f, "[name: {}]", fn_sym.name).unwrap(),
            };
        };
        Ok(())
    }
}
