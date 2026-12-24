#![allow(dead_code)]

use rivet::ast::{
    DeclarationGroup, Declarator, DeclaratorKind, Expr, ExternalDecl, FunctionDef, InitDeclarator,
    Initializer, ParamDecl, Program, Statement,
};
use rivet::source::{DUMMY_FILE_ID, Span};

use rivet::ast::ParsedType;
use rivet::typed_ast::{TypedExternalDecl, TypedFunction, TypedProgram};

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
        ty,
        ty_span: span(),
        name: Some(name.to_string()),
        name_span: Some(name_span),
    }
}

pub fn decl(ty: ParsedType, name: &str, init: Option<Initializer>) -> Statement {
    Statement::Decl(DeclarationGroup {
        base_ty: ty,
        spec_span: span(),
        declarators: vec![InitDeclarator {
            declarator: Declarator {
                kind: DeclaratorKind::Name {
                    name: name.to_owned(),
                    name_span: span(),
                },
            },
            initializer: init,
        }],
    })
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
            ExternalDecl::Typedef(_)
            | ExternalDecl::FunctionDecl(_)
            | ExternalDecl::Global(_)
            | ExternalDecl::TypeDecl { .. } => None,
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
