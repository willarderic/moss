mod ast;
mod compiler;
mod lexer;
mod parser;
mod resolver;
mod symbol_table;

use std::fs;

use clap::Parser as _;
use env_logger::Builder;
use log::{LevelFilter, debug, error, info};

use crate::compiler::Compiler;
use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::resolver::Resolver;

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

    let level = if args.verbose {
        LevelFilter::Debug
    } else {
        LevelFilter::Warn
    };
    Builder::new()
        .filter_level(level)
        .format(|buf, record| writeln!(buf, "{}", record.args()))
        .init();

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
