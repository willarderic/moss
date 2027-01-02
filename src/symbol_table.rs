use core::cell::Cell;
use std::collections::HashMap;
use std::fmt::{Display, Formatter};
use std::rc::Rc;

use strum::IntoEnumIterator;

use crate::error::ResolverErrorKind;

pub type FunctionId = u64;
pub type BlockId = u64;
pub type ValueId = u64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Variable {
    // id populated by name resolution pass and is none after parsing
    pub id: u64,
    pub name: String,
    pub global: bool,
    pub var_type: Rc<Type>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Function {
    pub id: Cell<Option<u64>>,
    pub name: String,
    pub params: Vec<Type>,
    pub results: Vec<Type>,
}

#[derive(
    Clone,
    Debug,
    Eq,
    PartialEq,
    strum_macros::Display,
    strum_macros::EnumIter,
    strum_macros::EnumString,
)]
pub enum BuiltInTypes {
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

impl BuiltInTypes {
    pub fn size(&self) -> u64 {
        match self {
            BuiltInTypes::U8 | BuiltInTypes::I8 | BuiltInTypes::Char | BuiltInTypes::Bool => 1,
            BuiltInTypes::U16 | BuiltInTypes::I16 => 2,
            BuiltInTypes::U32 | BuiltInTypes::I32 => 4,
            BuiltInTypes::U64 | BuiltInTypes::I64 => 8,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Type {
    Builtin(BuiltInTypes),
    Pointer(Rc<Type>),
    Array(u64, Rc<Type>),
}

impl Type {
    pub fn size(&self) -> u64 {
        match self {
            Self::Builtin(builtin) => builtin.size(),
            Self::Pointer(_) => 8,
            Self::Array(dim, elem) => dim * elem.size(),
        }
    }
}

impl Display for Type {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Builtin(builtin) => write!(f, "{builtin}"),
            Self::Pointer(elem) => write!(f, "*{elem}"),
            Self::Array(dim, elem) => write!(f, "[{dim}]{elem}"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Symbol {
    VARIABLE(Rc<Variable>),
    TYPE(Rc<Type>),
    FUNCTION(Rc<Function>),
}

pub struct SymbolTable {
    table: HashMap<String, Symbol>,
}

impl SymbolTable {
    pub fn new() -> Self {
        SymbolTable {
            table: HashMap::new(),
        }
    }

    pub fn define_variable(&mut self, var: Rc<Variable>) -> Result<(), ResolverErrorKind> {
        match self.table.get(&var.name) {
            Some(_) => return Err(ResolverErrorKind::VariableRedefinition),
            None => self
                .table
                .insert(String::from(&var.name), Symbol::VARIABLE(var)),
        };
        Ok(())
    }

    pub fn get_variable(&self, ident: &str) -> Option<Rc<Variable>> {
        match self.table.get(ident) {
            Some(symbol) => match symbol {
                Symbol::VARIABLE(var) => Some(Rc::clone(var)),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn define_type(&mut self, t: Rc<Type>) {
        let type_name = &t.to_string();
        match self.table.get(type_name) {
            Some(_) => panic!("Redefinition of symbol {}", type_name),
            None => self
                .table
                .insert(String::from(type_name), Symbol::TYPE(t)),
        };
    }

    pub fn get_type(&self, ident: &str) -> Option<Rc<Type>> {
        match self.table.get(ident) {
            Some(symbol) => match symbol {
                Symbol::TYPE(t) => Some(Rc::clone(t)),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn define_function(&mut self, f: Rc<Function>) {
        match self.table.get(&f.name) {
            Some(_) => panic!("Redefinition of symbol {}", f.name),
            None => self
                .table
                .insert(String::from(&f.name), Symbol::FUNCTION(f)),
        };
    }

    pub fn get_function(&self, ident: &str) -> Option<Rc<Function>> {
        match self.table.get(ident) {
            Some(symbol) => match symbol {
                Symbol::FUNCTION(f) => Some(Rc::clone(f)),
                _ => None,
            },
            _ => None,
        }
    }
}

impl Display for SymbolTable {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "SymbolTable:\n").unwrap();
        for key in self.table.keys() {
            match &self.table[key] {
                Symbol::VARIABLE(var_info) => {
                    let t = &var_info.var_type;
                    write!(f, "name: [{} | id: {} | {}]\n", key, var_info.id, t).unwrap()
                }
                Symbol::TYPE(t) => write!(f, "[type: {} |  size: {}]\n", key, t.size()).unwrap(),
                Symbol::FUNCTION(fn_sym) => write!(
                    f,
                    "[id: {} | name: {}]\n",
                    fn_sym.id.get().unwrap_or_else(|| 0),
                    fn_sym.name
                )
                .unwrap(),
            };
        }
        Ok(())
    }
}
