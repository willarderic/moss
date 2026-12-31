use core::cell::RefCell;
use std::collections::HashMap;
use std::fmt::{Display, Formatter, Result};
use std::rc::Rc;
use std::vec;

use crate::ast::*;
use crate::lexer::TokenType;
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
    args: Vec<u64>,
    block_id: BlockId,
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let mut s = format!("v{} = {}", self.id, self.op);
        for (i, v) in self.args.iter().enumerate() {
            if self.op == Op::CONST {
                s = format!("{} {}", s, v);
            } else if self.op == Op::IF {
                if i == 0 {
                    s = format!("{} v{}", s, v);
                } else {
                    s = format!("{} b{}", s, v);
                }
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
    // Order of succs determines which block the
    // last SSA instruction goes to. succ[0] = true condition
    // succ[1] = false condition.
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
        let mut s = format!("\n  b{} [{}]:\n     <-", self.id, self.block_type);
        for pred in self.preds.iter() {
            s = format!("{} {}", s, pred);
        }
        s = format!("{}\n", s);
        for v in self.code.iter() {
            s = format!("{}    {}\n", s, v.borrow());
        }
        s = format!("{}     ->", s);
        for succ in self.succs.iter() {
            s = format!("{} {}", s, succ);
        }
        write!(f, "{}\n", s)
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
        let mut sorted = self
            .blocks
            .values()
            .map(|v| v.id)
            .clone()
            .collect::<Vec<_>>();
        sorted.sort();
        for bbid in sorted.iter() {
            write!(f, "{}", self.blocks.get(&bbid).unwrap())?;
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
        self.current_function()
            .values
            .insert(value.borrow().id, Rc::clone(&value));
        value
    }

    fn connect(&mut self, from: BlockId, to: BlockId) {
        let bb = self.current_function().blocks.get_mut(&from).unwrap();
        bb.succs.push(to);

        let bb = self.current_function().blocks.get_mut(&to).unwrap();
        bb.preds.push(from);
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
        // Mark the phi as dead since it is trivial
        phi.borrow_mut().op = Op::DEAD;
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
        let block = self.current_function().blocks.get(&block_id).unwrap();
        let mut operands = Vec::new();
        for pred in block.preds.clone().iter() {
            operands.push(self.read_variable(var_id, *pred));
        }
        let phi = self.current_function().values.get(&val_id).unwrap();
        phi.borrow_mut().args.append(&mut operands);
        self.remove_trivial_phi(val_id)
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

    fn seal_block(&mut self, bbid: BlockId) {
        let phis: Vec<(u64, ValueId)> = self
            .incomplete_phis
            .iter()
            .filter(|(key, _)| key.0 == bbid)
            .map(|(key, val)| (key.1, *val))
            .collect();
        for (var_id, val) in phis {
            self.add_phi_operands(var_id, val);
        }
        let block = self.current_function().blocks.get_mut(&bbid).unwrap();
        block.sealed = true;
    }

    pub fn gen_ssa(&mut self, ast: &Node) {
        if let Node::Program(decls) = ast {
            for decl in decls.iter() {
                match decl {
                    Declaration::FUNCTION(fn_decl) => {
                        let mut f = SSAFunction::new(self.next_fid(), fn_decl.f.name.clone());
                        let mut bb = BasicBlock::new(self.next_bbid(), f.id);
                        // entry block has no predecessors
                        bb.sealed = true;
                        let bbid = bb.id;
                        f.blocks.insert(bb.id, bb);
                        self.fns.insert(f.id, f);
                        self.gen_stmt(&fn_decl.block_stmt, bbid);
                        let bb = self.current_function().blocks.get_mut(&bbid).unwrap();
                        bb.filled = true;
                    }
                    _ => (),
                }
            }
        }
    }

    pub fn gen_stmt(&mut self, stmt: &Stmt, bbid: BlockId) -> BlockId {
        match stmt {
            Stmt::FOR(for_stmt) => {
                // The loop need at least 5 separate blocks
                //  - current -> current block for precondition
                //  - entry -> the block containing the condition. Target for continues w/o post
                //  condition
                //  - body -> block containing loop body and whatever other blocks come from the
                //  body
                //  - latch -> block containing the post condition, target for continues.
                //  - exit -> the block that continues after the loop is done, target for breaks
                if let Some(stmt) = &for_stmt.pre {
                    // No new blocks are created since the precondition
                    // can only be an assignment
                    // precondition is run once, so just add it to current block
                    let _ = self.gen_stmt(&stmt, bbid);
                }
                // ENTRY BLOCK, don't SEAL until later loop is done
                let entry = BasicBlock::new(self.next_bbid(), self.current_function().id);
                let entry_id = entry.id;
                self.current_function().blocks.insert(entry_id, entry);
                // current -> entry
                self.connect(bbid, entry_id);
                let expr_id = self.gen_expr(&for_stmt.cond, entry_id);

                // EXIT BLOCK, don't seal until breaks are resolved
                let exit = BasicBlock::new(self.next_bbid(), self.current_function().id);
                let exit_id = exit.id;
                self.current_function().blocks.insert(exit_id, exit);
                // Do nothing with the value
                let _ = self.new_value(entry_id, Op::IF, vec![expr_id]);

                let body = BasicBlock::new(self.next_bbid(), self.current_function().id);
                let body_id = body.id;
                self.current_function().blocks.insert(body_id, body);

                // Need this id for the loop context passed into gen_stmt. Grab latch's id here if
                // a latch block will exist.
                let target_id = if for_stmt.post.is_some() { self.next_bbid() } else { entry_id };
                
                let final_body_id = self.gen_stmt(&for_stmt.block, body_id);

                // Connect entry to body
                self.connect(entry_id, body_id);
                self.seal_block(final_body_id);

                if let Some(post) = &for_stmt.post {
                    let latch = BasicBlock::new(target_id, self.current_function().id);
                    let latch_id = latch.id;
                    self.current_function().blocks.insert(latch_id, latch);
                    // Value here is not important to remember since we just jump to
                    // entry unconditionally.
                    let _ = self.gen_expr(&post, latch_id);
                    self.new_value(latch_id, Op::GOTO, Vec::new()); 
                    // body -> latch
                    self.connect(final_body_id, latch_id);
                    // latch -> body
                    self.connect(latch_id, entry_id);
                    self.seal_block(latch_id);
                } else {
                    // If no post condition, just return to the 
                    // entry block
                    self.connect(final_body_id, entry_id); 
                }

                // Do the connection after the loop body connection
                self.connect(entry_id, exit_id);
                self.seal_block(entry_id);

                exit_id 
            }
            Stmt::IF(if_stmt) => {
                // Generate the expression for the condition
                let expr_id = self.gen_expr(&if_stmt.cond, bbid);
                // Create a new basic block for the true path
                let consequent = BasicBlock::new(self.next_bbid(), self.current_function().id);

                // insert the consequent block
                let con_id = consequent.id;
                self.current_function().blocks.insert(con_id, consequent);

                // current block -> consequent
                self.connect(bbid, con_id);

                // Create the end block
                let end = BasicBlock::new(self.next_bbid(), self.current_function().id);
                let end_id = end.id;
                self.current_function().blocks.insert(end.id, end);

                // The Op that does the jump
                let if_val = self.new_value(bbid, Op::IF, vec![expr_id, con_id]);

                // Generate the code for the consequent block, the final block in the
                // block statement may not be the one we started with, capture it from the return
                let con_final_id = self.gen_stmt(&if_stmt.consequent, con_id);
                // No more predecessors for the consequent
                self.seal_block(con_id);
                // create connection for consequent -> end
                self.connect(con_final_id, end_id);

                // Check if the alternate exists
                if let Some(alt) = &if_stmt.alternate {
                    // New alternate block
                    let alternate = BasicBlock::new(self.next_bbid(), self.current_function().id);
                    let alt_id = alternate.id;
                    self.current_function().blocks.insert(alt_id, alternate);
                    // current block -> alternate
                    self.connect(bbid, alt_id);
                    // Generate the code for the alternate
                    // The id we currently have for the alternate may not be correct if
                    // it has blocks of its own.
                    let alt_final_id = self.gen_stmt(&alt, alt_id);
                    // alternate -> end
                    self.connect(alt_final_id, end_id);

                    // Insert the alternate and seal
                    self.seal_block(alt_id);
                    // Add the alternate block as target for jump
                    if_val.borrow_mut().args.push(alt_id);
                } else {
                    // current block -> end
                    self.connect(bbid, end_id);
                    // Add End block as target for jump
                    if_val.borrow_mut().args.push(end_id);
                }
                // Seal end because the predecessors have been created
                self.seal_block(end_id);
                // New block going forward is the end block
                end_id
            }
            Stmt::RETURN(expr) => {
                let expr_id = self.gen_expr(&expr, bbid);
                self.new_value(bbid, Op::RET_VAL, vec![expr_id]);
                self.new_value(bbid, Op::RET, Vec::new());
                bbid
            }
            Stmt::EXPR(expr) => {
                self.gen_expr(&expr, bbid);
                bbid
            }
            Stmt::VAR(var_decl) => {
                let expr_id = match &var_decl.value {
                    Some(expr) => self.gen_expr(expr, bbid),
                    None => self.new_value(bbid, Op::CONST, vec![0]).borrow().id,
                };
                self.write_variable(var_decl.var.id.get().unwrap(), bbid, expr_id);
                bbid
            }
            Stmt::BLOCK(block) => {
                let mut new_bbid = bbid;
                for stmt in block.stmts.iter() {
                    new_bbid = self.gen_stmt(&stmt, new_bbid);
                }
                new_bbid
            }
            _ => panic!("Error during parsing, cannot compile this statement!"),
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
                match prefix.op.token_type {
                    TokenType::DASH => self.new_value(bbid, Op::NEG, vec![expr_id]).borrow().id,
                    TokenType::ASTERISK => panic!("Dereferencing not implemented yet!"),
                    TokenType::AMPERSAND => panic!("Referencing not implemented yet!"),
                    _ => panic!("Not a valid prefix operator!"),
                }
            }
            Expr::INFIX(infix) => {
                let right_id = self.gen_expr(&infix.right, bbid);
                match infix.op.token_type {
                    TokenType::PLUS => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::ADD, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    TokenType::DASH => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::SUB, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    TokenType::SLASH => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::DIV, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    TokenType::ASTERISK => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::MULT, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    TokenType::ASSIGN => {
                        // Don't need to read the left expression because we
                        // currently only allow it to be an identifier. We also
                        // don't want to read the value, just write to it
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
                    TokenType::EQ => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::EQ, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    TokenType::NEQ => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::NEQ, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    TokenType::LT => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::LT, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    TokenType::GT => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::GT, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    TokenType::GEQ => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::GEQ, vec![left_id, right_id])
                            .borrow()
                            .id
                    }
                    TokenType::LEQ => {
                        let left_id = self.gen_expr(&infix.left, bbid);
                        self.new_value(bbid, Op::LEQ, vec![left_id, right_id])
                            .borrow()
                            .id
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
            _ => panic!("Error during parsing, cannot compile this expression!"),
        }
    }
}
