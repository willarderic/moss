use core::cell::RefCell;
use std::collections::HashMap;
use std::fmt::{Display, Formatter, Result};
use std::rc::Rc;
use std::vec;

use crate::ast::*;
use crate::lexer::Token;
use crate::symbol_table::{BlockId, FunctionId, Symbol, SymbolTable, ValueId, Variable};
use strum::IntoEnumIterator;

/*
 * SSA generation is going to be implemented based on https://dl.acm.org/doi/pdf/10.1145/197320.197331
 */

#[derive(Hash, Clone, Debug, Eq, PartialEq, strum_macros::Display)]
enum Op {
    CONST,
    COPY,
    // arithmetic ops
    NEG,
    ADD,
    MULT,
    SUB,
    DIV,
    // logic ops
    AND,
    OR,
    XOR,
    // relops
    LT,
    GT,
    LEQ,
    GEQ,
    EQ,
    NEQ,
    GOTO,
    IF,
    IF_FALSE,
    RET_VAL,
    PHI,
    DEAD,
    RET,
}

// fn valid_binop_and_type(op: &Op, type_name: &str) -> bool {
//     match op {
//         // arith ops most restrictive operations. Can only be performed on numbers
//         Op::ADD | Op::MULT | Op::SUB | Op::DIV | Op::LT | Op::GT | Op::LEQ | Op::GEQ => {
//             is_numeric_type(type_name)
//         }
//         // logic ops less restictive, but can only be done on numbers and bools
//         Op::NOT | Op::AND | Op::OR | Op::XOR => {
//             is_numeric_type(type_name) || is_bool_type(type_name)
//         }
//         // Other things such as EQ and NEQ can be performed on any types.
//         _ => true,
//     }
// }

// Representation of SSA. Essential a triple/quad data structure
// Arguments will references to Values stored in the basic block
#[derive(Hash, Clone, Debug, Eq, PartialEq)]
pub struct Value {
    id: ValueId,
    op: Op,
    args: Vec<ValueId>,
    block_id: BlockId,
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let mut s = format!("v{} = {}", self.id, self.op);
        for v in &self.args {
            if self.op == Op::CONST {
                s = format!("{} {}", s, v)
            } else {
                s = format!("{} v{}", s, v);
            }
        }
        write!(f, "{}", s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockType {
    ENTRY,
    PLAIN,
    DEAD,
    EXIT,
}

impl Display for BlockType {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::ENTRY => write!(f, "ENTRY"),
            Self::PLAIN => write!(f, "PLAIN"),
            Self::DEAD => write!(f, "DEAD"),
            Self::EXIT => write!(f, "EXIT"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BasicBlock {
    pub id: BlockId,
    pub preds: Vec<BlockId>,
    pub succs: Vec<BlockId>,
    pub code: Vec<Rc<RefCell<Value>>>,
    pub block_type: BlockType,
    pub sealed: bool,
    pub filled: bool,
    pub fid: FunctionId,
}

impl BasicBlock {
    fn new(id: BlockId, fid: FunctionId) -> Self {
        BasicBlock {
            id,
            preds: Vec::new(),
            succs: Vec::new(),
            code: Vec::new(),
            block_type: BlockType::PLAIN,
            sealed: false,
            filled: false,
            fid,
        }
    }
}

impl Display for BasicBlock {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "b{} [{}]:\n", self.id, self.block_type).unwrap();
        write!(f, "preds: ")?;
        self.preds
            .iter()
            .for_each(|bb| write!(f, "b{} ", bb).unwrap());
        write!(f, "\nsuccs: ")?;
            self.succs
            .iter()
            .for_each(|bb| write!(f, "b{} ", bb).unwrap());
        write!(f, "\n")?;
        self.code
            .iter()
            .for_each(|val| write!(f, "\t{}\n", val.borrow()).unwrap());
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct SSAFunction {
    id: FunctionId,
    name: String,
    blocks: HashMap<BlockId, BasicBlock>,
    values: HashMap<ValueId, Rc<RefCell<Value>>>,
}

impl SSAFunction {
    fn new(id: FunctionId, name: String) -> Self {
        SSAFunction {
            id,
            name,
            blocks: HashMap::new(),
            values: HashMap::new(),
        }
    }
}

impl Display for SSAFunction {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}:\n", self.name).unwrap();
        for (_, bb) in self.blocks.iter() {
            write!(f, "{}", bb)?;
        }
        Ok(())
    }
}

pub struct Compiler {
    fns: HashMap<FunctionId, SSAFunction>,
    // fid, bbid, and vid start out at 0 as initial values. Will not have any ids associated with 0.
    fid: FunctionId,
    bbid: BlockId,
    vid: ValueId,
    current_def: HashMap<(u64, BlockId), ValueId>,
    incomplete_phis: HashMap<(u64, BlockId), ValueId>,
}

impl Display for Compiler {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        self.fns
            .iter()
            .for_each(|(_, func)| write!(f, "{}", func).expect("fn not found"));
        Ok(())
    }
}

impl Compiler {
    pub fn new() -> Self {
        Self {
            fns: HashMap::new(),
            fid: 0,
            bbid: 0,
            vid: 0,
            current_def: HashMap::new(),
            incomplete_phis: HashMap::new(),
        }
    }

    fn next_vid(&mut self) -> ValueId {
        let next = self.vid;
        self.vid += 1;
        next
    }

    fn next_bbid(&mut self) -> BlockId {
        let next = self.bbid;
        self.bbid += 1;
        next
    }

    fn next_fid(&mut self) -> FunctionId {
        let next = self.fid;
        self.fid += 1;
        next
    }

    fn new_value(&mut self, bbid: BlockId, op: Op, args: Vec<ValueId>) -> Rc<RefCell<Value>> {
        let value = Rc::new(RefCell::new(Value {
            id: self.next_vid(),
            op,
            args,
            block_id: bbid,
        }));
        let fid = self.current_function().id;
        let bb = self
            .fns
            .get_mut(&fid)
            .unwrap()
            .blocks
            .get_mut(&bbid)
            .unwrap();
        bb.code.push(Rc::clone(&value));
        value
    }

    fn write_variable(&mut self, var_id: u64, bbid: BlockId, val: ValueId) {
        self.current_def.insert((var_id, bbid), val);
    }

    fn replace_value(&mut self, old: ValueId, new: ValueId) -> Vec<ValueId> {
        self.current_function()
            .values
            .iter_mut()
            .map(|(_, val)| val)
            .filter(|val| {
                let mut replaced = false;
                for arg in val.borrow_mut().args.iter_mut() {
                    if *arg == old {
                        replaced = true;
                        *arg = new;
                    }
                }
                replaced
            })
            .map(|val| val.borrow().id)
            .collect()
    }

    fn current_function(&mut self) -> &mut SSAFunction {
        self.fns.get_mut(&(self.fid - 1)).unwrap()
    }

    fn remove_trivial_phi(&mut self, phi_id: u64) -> ValueId {
        let mut same: Option<u64> = None;
        let phi = self.current_function().values.get_mut(&phi_id).unwrap();
        for op in phi.borrow().args.iter() {
            if let Some(x) = same {
                // if self-referencing or the same repeated value
                if *op == x || *op == phi_id {
                    continue;
                }
                return phi_id;
            }
            same = Some(*op);
        }
        match same {
            Some(new_id) => {
                // Replace all instances of the phi with the arg since it is a trivial phi
                let replaced = self.replace_value(phi_id, new_id);
                for id in replaced.iter() {
                    let val = self.current_function().values.get(&id).unwrap();
                    if val.borrow().op == Op::PHI {
                        self.remove_trivial_phi(*id);
                    }
                }
                new_id
            }
            None => {
                // this op is unreachable or in the start block
                // mark it as dead code to be eliminated
                phi.borrow_mut().op = Op::DEAD;
                phi.borrow().id
            }
        }
    }

    fn add_phi_operands(&mut self, var_id: u64, val_id: ValueId) -> ValueId {
        let phi = self.current_function().values.get(&val_id).unwrap();
        let block_id = phi.borrow().block_id;
        let phi_id = phi.borrow().id;
        let block = self.current_function().blocks.get(&block_id).unwrap();
        let mut operands = Vec::new();
        for pred in block.preds.clone().iter() {
            operands.push(self.read_variable(var_id, *pred));
        }
        self.remove_trivial_phi(phi_id)
    }

    fn read_variable_recursive(&mut self, var_id: u64, bbid: BlockId) -> ValueId {
        let mut value_id: ValueId;
        let block = self
            .current_function()
            .blocks
            .get(&bbid)
            .unwrap_or_else(|| panic!("block {} doesn't exist!", bbid));

        if !block.sealed {
            value_id = self.new_value(bbid, Op::PHI, Vec::new()).borrow().id;
            self.incomplete_phis.insert((bbid, var_id), value_id);
        } else if block.preds.len() == 1 {
            let pred = block.preds[0];
            value_id = self.read_variable(var_id, pred);
        } else {
            value_id = self.new_value(bbid, Op::PHI, Vec::new()).borrow().id;
            self.write_variable(var_id, bbid, value_id);
            value_id = self.add_phi_operands(var_id, value_id);
        }
        self.write_variable(var_id, bbid, value_id);
        value_id
    }

    fn read_variable(&mut self, var: u64, bbid: BlockId) -> ValueId {
        match self.current_def.get(&(var, bbid)) {
            Some(val) => *val,
            None => self.read_variable_recursive(var, bbid),
        }
    }

    fn seal_block(&mut self, f: &mut SSAFunction, block_id: BlockId) {
        let phis: Vec<(u64, ValueId)> = self
            .incomplete_phis
            .iter()
            .filter(|(key, _)| key.0 == block_id)
            .map(|(key, val)| (key.1, *val))
            .collect();
        for (var_id, val) in phis {
            self.add_phi_operands(var_id, val);
        }
        let block = f
            .blocks
            .get_mut(&block_id)
            .unwrap_or_else(|| panic!("block {} does not exist!", block_id));
        block.sealed = true;
    }

    pub fn gen_ssa(&mut self, ast: &Node) {
        if let Node::Program(decls) = ast {
            for decl in decls.iter() {
                match decl {
                    Declaration::FUNCTION(fn_decl) => {
                        let mut f = SSAFunction::new(self.next_fid(), fn_decl.f.name.clone());
                        let bb = BasicBlock::new(self.next_bbid(), f.id);
                        let bbid = bb.id;
                        f.blocks.insert(bb.id, bb);
                        self.fns.insert(f.id, f);
                        self.gen_stmt(&fn_decl.block_stmt, bbid);
                    }
                    _ => (),
                }
            }
        }
    }

    pub fn gen_stmt(&mut self, stmt: &Stmt, bbid: BlockId) {
        match stmt {
            Stmt::FOR(for_stmt) => (),
            Stmt::IF(if_stmt) => (),
            Stmt::RETURN(expr) => {
                let expr_id = self.gen_expr(&expr, bbid);
                self.new_value(bbid, Op::RET_VAL, vec![expr_id]);
                self.new_value(bbid, Op::RET, Vec::new());
            }
            Stmt::EXPR(expr) => {
                self.gen_expr(&expr, bbid);
            }
            Stmt::VAR(var_decl) => {
                let expr_id = match &var_decl.value {
                    Some(expr) => self.gen_expr(expr, bbid),
                    None => self.new_value(bbid, Op::CONST, vec![0]).borrow().id,
                };
                self.write_variable(var_decl.var.id.get().unwrap(), bbid, expr_id);
            }
            Stmt::BLOCK(block) => {
                for stmt in block.stmts.iter() {
                    self.gen_stmt(&stmt, bbid);
                }
            }
        }
    }

    pub fn gen_expr(&mut self, expr: &Expr, bbid: BlockId) -> ValueId {
        match expr {
            Expr::IDENT(ident) => match &ident.sym {
                Some(x) => match x {
                    Symbol::VARIABLE(var) => self.read_variable(var.id.get().unwrap(), bbid),
                    _ => panic!("symbol is not variable!"),
                },
                None => panic!("No symbol found!"),
            },
            Expr::PREFIX(prefix) => {
                let expr_id = self.gen_expr(&prefix.operand, bbid);
                match prefix.op {
                    Token::DASH => {
                        self.new_value(bbid, Op::NEG, vec![expr_id])
                            .borrow()
                            .id
                    }
                    Token::ASTERISK => panic!("Dereferencing not implemented yet!"),
                    Token::AMPERSAND => panic!("Referencing not implemented yet!"),
                    _ => panic!("Not a valid prefix operator!"),
                }
            }
            Expr::INFIX(infix) => {
                let left_id = self.gen_expr(&infix.left, bbid);
                let right_id = self.gen_expr(&infix.right, bbid);
                match infix.op {
                    Token::PLUS => {
                        self.new_value(bbid, Op::ADD, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    Token::DASH => {
                        self.new_value(bbid, Op::SUB, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    Token::SLASH => {
                        self.new_value(bbid, Op::DIV, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    Token::ASTERISK => {
                        self.new_value(bbid, Op::MULT, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    Token::ASSIGN => {
                        if let Expr::IDENT(ident) = infix.left.as_ref() {
                            if let Some(Symbol::VARIABLE(var)) = &ident.sym {
                                self.write_variable(var.id.get().unwrap(), bbid, right_id);
                            } else {
                                panic!("Assignment target is not a variable!");
                            }
                        } else {
                            panic!("Expected a identifier for assignment!");
                        }
                        right_id
                    }
                    _ => panic!("Not a valid infix operator!"),
                }
            }
            Expr::CALL(_call) => panic!("Call not impemented yet!"),
            Expr::BOOL(b) => {
                self.new_value(bbid, Op::CONST, vec![if *b { 1u64 } else { 0u64 }])
                    .borrow()
                    .id
            }
            Expr::CONSTANT(c) => self.new_value(bbid, Op::CONST, vec![*c]).borrow().id,
        }
    }
}
