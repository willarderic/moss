use std::fmt::{Display, Formatter, Result};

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
        write!(
            f,
            "VariableType [ident: {}, pointer_depth: {}, dimensions: ",
            self.type_name, self.depth
        );
        self.dims.iter().for_each(|dim| {
            write!(f, "[{}]", dim);
        });
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Variable {
    pub id: u64,
    pub name: String,
    pub var_type: VariableType,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Function {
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
    VARIABLE(Variable),
    TYPE(Type),
    FUNCTION(Function),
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

    pub fn define_variable(&mut self, var_sym: Variable) {
        match self.table.get(&var_sym.name) {
            Some(_) => panic!("Redefinition of symbol {}", var_sym.name),
            None => self.table.insert(String::from(&var_sym.name), Symbol::VARIABLE(var_sym)),
        };
    }

    pub fn get_variable(&self, ident: &str) -> Option<&Variable> {
        match self.table.get(ident) {
            Some(symbol) => match symbol {
                Symbol::VARIABLE(var_info) => Some(&var_info),
                _ => None
            }
            _ => None
        }
    }
    
    pub fn define_type(&mut self, ident: &str, type_info: Type) {
        match self.table.get(ident) {
            Some(_) => panic!("Redefinition of symbol {}", ident),
            None => self.table.insert(String::from(ident), Symbol::TYPE(type_info)),
        };
    }


    pub fn get_type(&self, ident: &str) -> Option<&Type> {
        match self.table.get(ident) {
            Some(symbol) => match symbol {
                Symbol::TYPE(type_info) => Some(&type_info),
                _ => None
            }
            _ => None
        }
    }

    pub fn define_function(&mut self, fn_info: Function) {
        match self.table.get(&fn_info.name) {
            Some(_) => panic!("Redefinition of symbol {}", fn_info.name),
            None => self.table.insert(String::from(&fn_info.name), Symbol::FUNCTION(fn_info)),
        };
    }

    pub fn get_function(&self, ident: &str) -> Option<&Function> {
        match self.table.get(ident) {
            Some(symbol) => match symbol{
                Symbol::FUNCTION(fn_sym) => Some(&fn_sym),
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
                Symbol::VARIABLE(var_info) => write!(f, "name: [{} | id: {} | {}]\n", key, var_info.id, var_info.var_type).unwrap(),
                Symbol::TYPE(type_info) => write!(f, "[type: {} | size: {}]\n", key, type_info.size).unwrap(),
                Symbol::FUNCTION(fn_sym) => write!(f, "[name: {}]", fn_sym.name).unwrap(),
            };
        };
        Ok(())
    }
}
