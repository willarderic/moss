mod ast;
mod lexer;
mod parser;
mod symbol_table;
mod resolver;
mod compiler;

use std::fs;

use clap::Parser as _;
use env_logger::Builder;
use log::{LevelFilter, debug, info, error};

use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::resolver::Resolver;
use crate::compiler::Compiler;

#[derive(clap::Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    file_path: String,

    #[arg(short, long)]
    verbose: bool,
}

fn main() {
    let args = Args::parse();

    let contents = fs::read_to_string(&args.file_path).expect("failed to read file");
    let lines: Vec<&str> = contents.lines().collect();


    // Builder::new().filter_level
   
    println!("--------------- Source ---------------");
    println!("{contents}");
    let mut lexer = Lexer::new(&args.file_path);
    let tokens = lexer.lex(&contents);
    println!("------------ Lexer Output ------------");
    tokens.iter().for_each(|tok| println!("\t{}", tok));

    let mut parser = Parser::new(tokens);
    let mut ast = parser.parse();
    println!("------------ Parser Output ------------");
    println!("{}", ast);
    println!("------------ Parser Errors ------------");
    parser.print_errors(&lines);
    
    let mut resolver = Resolver::new();
    resolver.resolve(&mut ast);
    println!("------------ Resolv Output ------------");
    println!("{}", ast);
    println!("------------ Compiler Output ------------");
    let mut compiler = Compiler::new();
    compiler.gen_ssa(&ast);
    println!("{}", compiler);
}
