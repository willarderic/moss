mod ast;
mod compiler;
mod lexer;
mod parser;
mod resolver;
mod symbol_table;
mod error;

use std::fs;
use std::io::Write;

use clap::Parser as _;
use env_logger::Builder;
use log::{LevelFilter, debug};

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

    debug!("--------------- Source ---------------");
    debug!("{contents}");
    let mut lexer = Lexer::new(&args.file_path);
    let tokens = lexer.lex(&contents);
    debug!("------------ Lexer Output ------------");
    tokens.iter().for_each(|tok| debug!("\t{}", tok));

    let mut parser = Parser::new(tokens);
    let mut ast = parser.parse();
    debug!("------------ Parser Output ------------");
    debug!("{}", ast);
    debug!("------------ Parser Errors ------------");
    if parser.has_errors() {
        parser.report_errors(&lines);
        std::process::exit(1);
    }

    let mut resolver = Resolver::new();
    resolver.resolve(&mut ast);
    debug!("------------ Resolv Output ------------");
    debug!("{}", ast);
    debug!("------------ Resolv Errors ------------");
    if resolver.has_errors() {
        resolver.report_errors(&args.file_path, &lines);
        std::process::exit(2);
    }

    debug!("------------ Compiler Output ------------");
    let mut compiler = Compiler::new();
    compiler.gen_ssa(&ast);
    debug!("{}", compiler);
}
