#![allow(dead_code)]

use rivet::ast::ParsedType;
use rivet::ast::{
    DeclarationGroup, Declarator, DeclaratorKind, Expr, ExternalDecl, FunctionDef, InitDeclarator,
    Initializer, ParamDecl, Program, Statement,
};
use rivet::diagnostics::Diagnostic;
use rivet::lexer::{Token, lex};
use rivet::preprocess::{preprocess, splice_escaped_newlines};
use rivet::source::{DUMMY_FILE_ID, SourceMap, Span};
use rivet::typed_ast::{TypedExternalDecl, TypedFunction, TypedProgram};

pub fn preprocess_source(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let mut sources = SourceMap::new();
    let id = sources.add_file("test.c".as_ref(), splice_escaped_newlines(source));
    let tokens = lex(&sources.file(id).text, id).expect("lexing should succeed");
    preprocess(tokens, &mut sources)
}

pub const fn span() -> Span {
    Span {
        file_id: DUMMY_FILE_ID,
        start: 0,
        end: 0,
    }
}

#[allow(dead_code)]
pub const fn span_from(start: usize, end: usize) -> Span {
    Span {
        file_id: DUMMY_FILE_ID,
        start,
        end,
    }
}

pub fn param(name: &str) -> ParamDecl {
    param_with_span(ParsedType::Int, name, span())
}

pub fn param_with_span(ty: ParsedType, name: &str, name_span: Span) -> ParamDecl {
    ParamDecl {
        base_ty: ty,
        spec_span: span(),
        declarator: named(name, name_span),
    }
}

fn named(name: &str, name_span: Span) -> Declarator {
    Declarator {
        kind: DeclaratorKind::Name {
            name: name.to_owned(),
            name_span,
        },
    }
}

fn function_declarator(name: &str, name_span: Span, params: Vec<ParamDecl>) -> Declarator {
    Declarator {
        kind: DeclaratorKind::Function {
            inner: Box::new(named(name, name_span)),
            params,
        },
    }
}

pub fn function_def(
    base_ty: ParsedType,
    name: &str,
    name_span: Span,
    params: Vec<ParamDecl>,
    body: Vec<Statement>,
) -> FunctionDef {
    FunctionDef {
        base_ty,
        spec_span: span(),
        storage_class: None,
        declarator: function_declarator(name, name_span, params),
        body,
    }
}

fn single_declaration(
    base_ty: ParsedType,
    declarator: Declarator,
    initializer: Option<Initializer>,
) -> DeclarationGroup {
    DeclarationGroup {
        base_ty,
        spec_span: span(),
        storage_class: None,
        declarators: vec![InitDeclarator {
            declarator,
            initializer,
        }],
    }
}

pub fn prototype(
    base_ty: ParsedType,
    name: &str,
    name_span: Span,
    params: Vec<ParamDecl>,
) -> DeclarationGroup {
    single_declaration(base_ty, function_declarator(name, name_span, params), None)
}

pub fn global_decl(name: &str, ty: ParsedType, init: Option<Initializer>) -> DeclarationGroup {
    single_declaration(ty, named(name, span()), init)
}

pub fn decl(ty: ParsedType, name: &str, init: Option<Initializer>) -> Statement {
    Statement::Decl(global_decl(name, ty, init))
}

pub const fn return_stmt(expr: Expr) -> Statement {
    Statement::Return {
        expr: Some(expr),
        span: span(),
    }
}

pub fn variable_expr(name: &str) -> Expr {
    Expr::Variable {
        name: name.to_string(),
        span: span(),
    }
}

pub fn call_expr(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call {
        callee: Box::new(variable_expr(name)),
        args,
        span: span(),
    }
}

pub fn program_with_functions(functions: Vec<FunctionDef>) -> Program {
    Program {
        declarations: functions
            .into_iter()
            .map(ExternalDecl::FunctionDef)
            .collect(),
        eof_span: span(),
    }
}

pub fn functions(program: &Program) -> Vec<&FunctionDef> {
    program
        .declarations
        .iter()
        .filter_map(|decl| match decl {
            ExternalDecl::FunctionDef(function) => Some(function),
            ExternalDecl::Declaration(_) => None,
        })
        .collect()
}

pub fn first_function(program: &Program) -> &FunctionDef {
    function_at(program, 0)
}

pub fn function_at(program: &Program, index: usize) -> &FunctionDef {
    functions(program)
        .into_iter()
        .nth(index)
        .expect("expected function declaration")
}

pub fn typed_functions(program: &TypedProgram) -> Vec<&TypedFunction> {
    program
        .declarations
        .iter()
        .filter_map(|decl| match decl {
            TypedExternalDecl::Function(function) => Some(function),
            TypedExternalDecl::Typedef | TypedExternalDecl::Global(_) => None,
        })
        .collect()
}

pub fn first_typed_function(program: &TypedProgram) -> &TypedFunction {
    typed_function_at(program, 0)
}

pub fn typed_function_at(program: &TypedProgram, index: usize) -> &TypedFunction {
    typed_functions(program)
        .into_iter()
        .nth(index)
        .expect("expected typed function declaration")
}
