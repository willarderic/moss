use std::fmt::Write;

use crate::lexer::{Span, Token, TokenType};

trait MossError {
    fn describe(&self) -> String;
}

#[derive(Debug)]
pub enum ParserErrorType {
    Expected(TokenType),
    ExpectedExpr,
    ExpectedIdent,
    ExpectedDecl,
    ExpectedVarDecl,
    ExpectedType,
    ExpectedFor,
    ExpectedArrayDim,
    ExpectedTypeExpr,
}

#[derive(Debug)]
pub struct ParserError {
    pub error_type: ParserErrorType,
    pub tok: Token,
}

impl MossError for ParserError {
    fn describe(&self) -> String {
        let got = self.tok.token_type.literal();
        match &self.error_type {
            ParserErrorType::Expected(t) => format!("expected {}, got {got}", t.literal()),
            ParserErrorType::ExpectedExpr => format!("expected expression, got {got}"),
            ParserErrorType::ExpectedIdent => format!("expected identifier, got {got}"),
            ParserErrorType::ExpectedDecl => format!("expected 'fn' or 'var', got {got}"),
            ParserErrorType::ExpectedVarDecl => format!("expected ';' or '=', got {got}"),
            ParserErrorType::ExpectedType => format!("expected a type name, got {got}"),
            ParserErrorType::ExpectedFor => format!("expected ';' or '{{', got {got}"),
            ParserErrorType::ExpectedArrayDim => format!("expected array dimension, got {got}"),
            ParserErrorType::ExpectedTypeExpr => format!("expected type expression, got {got}"),
        }
    }
}

pub enum ResolverErrorKind {
    UndefinedVariable,
    UndefinedType,
    UndefinedFunction,
    VariableRedefinition,
    BadAssignment,
}

pub struct ResolverError {
    pub kind: ResolverErrorKind,
    pub span: Span,
}

impl MossError for ResolverError {
    fn describe(&self) -> String {
        match &self.kind {
            ResolverErrorKind::UndefinedVariable => String::from("undefined variable"),
            ResolverErrorKind::UndefinedType => String::from("undefined type"),
            ResolverErrorKind::UndefinedFunction => String::from("undefined function"),
            ResolverErrorKind::VariableRedefinition => String::from("redefintion of variable"),
            ResolverErrorKind::BadAssignment => String::from("cannot assign to lhs"),
        }
    }
}

pub fn render_error<T: MossError>(error: &T, span: &Span, file_path: &str, lines: &[&str]) -> String {
    let line = lines
        .get(span.start_line as usize - 1)
        .copied()
        .unwrap_or("");
    let mut out = String::new();
    let pad: String = line
        .chars()
        .take(span.start_col as usize - 1)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let carets = "^".repeat((span.end_col - span.start_col).max(1) as usize);

    let line_num = span.start_line.to_string();
    let gutter = " ".repeat(line_num.len());
    writeln!(out, "error: {}", error.describe()).unwrap();
    writeln!(
        out,
        "{gutter}--> {}:{}:{}",
        file_path, span.start_line, span.start_col
    )
    .unwrap();
    writeln!(out, "{gutter} |").unwrap();
    writeln!(out, "{line_num} | {line}").unwrap();
    writeln!(out, "{gutter} | {pad}{carets}").unwrap();
    out
}
