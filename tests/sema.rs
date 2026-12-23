mod common;

use common::{
    call_expr, first_typed_function, local_decl, param, param_with_span, program_with_functions,
    return_stmt, span, span_from, typed_function_at,
};
use rivet::ast::{
    BinaryOp, Expr, ExternalDecl, FunctionDecl, FunctionDef, GlobalDecl, Initializer,
    IntLiteralBase, IntLiteralSuffix, MemberAccessKind, ParsedType, Program, Statement, UnaryOp,
};
use rivet::const_eval::ConstEvalErrorKind;
use rivet::lexer::lex;
use rivet::parser::parse;
use rivet::preprocess::preprocess;
use rivet::sema::check;
use rivet::source::DUMMY_FILE_ID;
use rivet::typed_ast::{
    GlobalId, GlobalInitializer, LocalId, ObjectId, TypedExprKind, TypedExternalDecl,
    TypedInitializer, TypedStatement,
};
use rivet::types::{FunctionType, Type};

fn main_program(body: Vec<Statement>) -> Program {
    program_with_functions(vec![FunctionDef {
        linkage: rivet::ast::Linkage::External,
        return_type: ParsedType::Int,
        name_span: span(),
        name: "main".to_string(),
        params: vec![],
        body,
    }])
}

fn check_source(source: &str) -> rivet::typed_ast::TypedProgram {
    let tokens = lex(source, DUMMY_FILE_ID).expect("lexing should succeed");
    let tokens = preprocess(tokens).expect("preprocessing should succeed");
    let program = parse(tokens).expect("parsing should succeed");
    check(&program).expect("semantic check should succeed")
}

fn check_source_err(source: &str) -> rivet::sema::SemanticError {
    let tokens = lex(source, DUMMY_FILE_ID).expect("lexing should succeed");
    let tokens = preprocess(tokens).expect("preprocessing should succeed");
    let program = parse(tokens).expect("parsing should succeed");
    check(&program).expect_err("semantic check should fail")
}

// Use an expression statement to inspect a value before any return conversion.
fn statement_expr(statement: &TypedStatement) -> &rivet::typed_ast::TypedExpr {
    let TypedStatement::ExprStatement(expr) = statement else {
        panic!("expected an expression statement");
    };
    expr
}

fn typed_return_expr(statement: &TypedStatement) -> &rivet::typed_ast::TypedExpr {
    let TypedStatement::Return(Some(expr)) = statement else {
        panic!("expected return statement with expression");
    };
    expr
}

fn function(name: &str, body: Vec<Statement>) -> FunctionDef {
    FunctionDef {
        linkage: rivet::ast::Linkage::External,
        return_type: ParsedType::Int,
        name_span: span(),
        name: name.to_string(),
        params: vec![],
        body,
    }
}

fn function_with_params(name: &str, params: &[&str], body: Vec<Statement>) -> FunctionDef {
    FunctionDef {
        linkage: rivet::ast::Linkage::External,
        return_type: ParsedType::Int,
        name_span: span(),
        name: name.to_string(),
        params: params.iter().map(|name| param(name)).collect(),
        body,
    }
}

fn function_decl(name: &str, params: &[&str]) -> FunctionDecl {
    FunctionDecl {
        linkage: rivet::ast::Linkage::External,
        return_type: ParsedType::Int,
        name_span: span(),
        name: name.to_string(),
        params: params.iter().map(|name| param(name)).collect(),
    }
}

fn global_decl(name: &str, ty: ParsedType, init: Option<Initializer>) -> GlobalDecl {
    GlobalDecl {
        linkage: rivet::ast::Linkage::External,
        ty,
        name: name.to_string(),
        name_span: span(),
        init,
    }
}

const fn int_literal(value: u64) -> Expr {
    Expr::IntLiteral {
        value,
        suffix: IntLiteralSuffix::None,
        base: IntLiteralBase::Decimal,
        span: span(),
    }
}

#[test]
fn accepts_multiple_functions() {
    let program = program_with_functions(vec![
        function(
            "helper",
            vec![return_stmt(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
        function(
            "main",
            vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_same_local_name_in_different_functions() {
    let program = program_with_functions(vec![
        function(
            "first",
            vec![
                Statement::Decl(vec![rivet::ast::LocalDecl {
                    ty: ParsedType::Int,
                    name_span: span(),
                    name: "x".to_string(),
                    init: Some(Initializer::Expr(Expr::IntLiteral {
                        value: 1,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    })),
                }]),
                return_stmt(Expr::Variable {
                    name: "x".to_string(),
                    span: span(),
                }),
            ],
        ),
        function(
            "second",
            vec![
                Statement::Decl(vec![rivet::ast::LocalDecl {
                    ty: ParsedType::Int,
                    name_span: span(),
                    name: "x".to_string(),
                    init: Some(Initializer::Expr(Expr::IntLiteral {
                        value: 2,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    })),
                }]),
                return_stmt(Expr::Variable {
                    name: "x".to_string(),
                    span: span(),
                }),
            ],
        ),
        function(
            "main",
            vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn rejects_duplicate_function_names() {
    let program = program_with_functions(vec![
        function(
            "main",
            vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
        function(
            "main",
            vec![return_stmt(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "duplicate function definition 'main'");
}

#[test]
fn rejects_program_without_main_function() {
    let program = program_with_functions(vec![function(
        "helper",
        vec![return_stmt(Expr::IntLiteral {
            value: 1,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        })],
    )]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "no 'main' function found");
}

#[test]
fn accepts_global_declaration_without_initializer() {
    let program = Program {
        declarations: vec![
            ExternalDecl::Global(global_decl("g", ParsedType::Int, None)),
            ExternalDecl::FunctionDef(function("main", vec![return_stmt(int_literal(0))])),
        ],
        eof_span: span(),
    };

    let typed_program = check(&program).expect("semantic check should succeed");

    let TypedExternalDecl::Global(global) = &typed_program.declarations[0] else {
        panic!("expected typed global declaration");
    };
    assert_eq!(global.id, GlobalId(0));
    assert_eq!(global.ty, Type::Int);
    assert_eq!(global.name, "g");
    assert_eq!(global.init, None);
}

#[test]
fn accepts_global_declaration_with_scalar_initializer() {
    let program = Program {
        declarations: vec![
            ExternalDecl::Global(global_decl(
                "g",
                ParsedType::Int,
                Some(Initializer::Expr(int_literal(3))),
            )),
            ExternalDecl::FunctionDef(function("main", vec![return_stmt(int_literal(0))])),
        ],
        eof_span: span(),
    };

    let typed_program = check(&program).expect("semantic check should succeed");

    let TypedExternalDecl::Global(global) = &typed_program.declarations[0] else {
        panic!("expected typed global declaration");
    };
    assert_eq!(global.id, GlobalId(0));
    assert_eq!(global.ty, Type::Int);
    assert_eq!(global.name, "g");
    assert_eq!(global.init, Some(GlobalInitializer::Scalar(3)));
}

#[test]
fn accepts_global_array_initializer_list() {
    let program = Program {
        declarations: vec![
            ExternalDecl::Global(global_decl(
                "values",
                ParsedType::Array {
                    element: Box::new(ParsedType::Int),
                    len: Some(Box::new(int_literal(2))),
                },
                Some(Initializer::List(vec![int_literal(1), int_literal(2)])),
            )),
            ExternalDecl::FunctionDef(function("main", vec![return_stmt(int_literal(0))])),
        ],
        eof_span: span(),
    };

    let typed_program = check(&program).expect("semantic check should succeed");

    let TypedExternalDecl::Global(global) = &typed_program.declarations[0] else {
        panic!("expected typed global declaration");
    };
    assert_eq!(
        global.ty,
        Type::Array {
            element: Box::new(Type::Int),
            len: 2,
        }
    );
    assert_eq!(global.init, Some(GlobalInitializer::List(vec![1, 2])));
}

#[test]
fn global_pointer_array_accepts_null_pointer_constants() {
    let program = check_source("int *items[2] = {0, 1 - 1}; int main(void) { return 0; }");
    let TypedExternalDecl::Global(global) = &program.declarations[0] else {
        panic!("expected typed global declaration");
    };
    assert_eq!(global.init, Some(GlobalInitializer::List(vec![0, 0])));
}

#[test]
fn string_literal_infers_global_char_array_size() {
    let typed_program = check_source("char buf[] = \"abc\"; int main() { return sizeof(buf); }");

    let TypedExternalDecl::Global(global) = &typed_program.declarations[0] else {
        panic!("expected typed global declaration");
    };

    assert_eq!(
        global.ty,
        Type::Array {
            element: Box::new(Type::Char),
            len: 4,
        }
    );

    assert_eq!(
        global.init,
        Some(GlobalInitializer::List(vec![97, 98, 99, 0]))
    );
}

#[test]
fn global_initializers_store_evaluated_expressions() {
    let program = check_source(
        "int x = 2 + 3;
         int a[2] = {-1, 1 ? 42 : 1 / 0};
         int main(void) { return x; }",
    );
    let [
        TypedExternalDecl::Global(x),
        TypedExternalDecl::Global(a),
        ..,
    ] = program.declarations.as_slice()
    else {
        panic!("expected two global declarations");
    };
    assert_eq!(x.init, Some(GlobalInitializer::Scalar(5)));
    assert_eq!(a.init, Some(GlobalInitializer::List(vec![-1, 42])));
}

#[test]
fn resolves_global_variable_expression() {
    let program = Program {
        declarations: vec![
            ExternalDecl::Global(global_decl("g", ParsedType::Int, None)),
            ExternalDecl::FunctionDef(function(
                "main",
                vec![return_stmt(Expr::Variable {
                    name: "g".to_string(),
                    span: span(),
                })],
            )),
        ],
        eof_span: span(),
    };

    let typed_program = check(&program).expect("semantic check should succeed");
    let main = first_typed_function(&typed_program);

    let expr = typed_return_expr(&main.body[0]);
    let TypedExprKind::LvalueToRvalue { expr: inner, .. } = &expr.kind else {
        panic!("expected lvalue-to-rvalue conversion");
    };
    let TypedExprKind::Variable { id, name, .. } = &inner.kind else {
        panic!("expected variable inside lvalue-to-rvalue conversion");
    };
    assert_eq!(*id, ObjectId::Global(GlobalId(0)));
    assert_eq!(name, "g");
    assert_eq!(expr.ty, Type::Int);
    assert_eq!(inner.ty, Type::Int);
}

#[test]
fn local_variable_shadows_global_variable_expression() {
    let program = Program {
        declarations: vec![
            ExternalDecl::Global(global_decl("x", ParsedType::Int, None)),
            ExternalDecl::FunctionDef(function(
                "main",
                vec![
                    Statement::Decl(vec![local_decl(ParsedType::Int, "x", None)]),
                    return_stmt(Expr::Variable {
                        name: "x".to_string(),
                        span: span(),
                    }),
                ],
            )),
        ],
        eof_span: span(),
    };

    let typed_program = check(&program).expect("semantic check should succeed");
    let main = first_typed_function(&typed_program);

    let expr = typed_return_expr(&main.body[1]);
    let TypedExprKind::LvalueToRvalue { expr: inner, .. } = &expr.kind else {
        panic!("expected lvalue-to-rvalue conversion");
    };
    let TypedExprKind::Variable { id, name, .. } = &inner.kind else {
        panic!("expected variable inside lvalue-to-rvalue conversion");
    };
    assert_eq!(*id, ObjectId::Local(LocalId(0)));
    assert_eq!(name, "x");
    assert_eq!(expr.ty, Type::Int);
    assert_eq!(inner.ty, Type::Int);
}

#[test]
fn rejects_duplicate_global_declarations() {
    let program = Program {
        declarations: vec![
            ExternalDecl::Global(global_decl("g", ParsedType::Int, None)),
            ExternalDecl::Global(global_decl("g", ParsedType::Char, None)),
            ExternalDecl::FunctionDef(function("main", vec![return_stmt(int_literal(0))])),
        ],
        eof_span: span(),
    };

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "duplicate global definition 'g'");
}

#[test]
fn rejects_function_conflicting_with_global_declaration() {
    let program = Program {
        declarations: vec![
            ExternalDecl::Global(global_decl("helper", ParsedType::Int, None)),
            ExternalDecl::FunctionDecl(function_decl("helper", &[])),
            ExternalDecl::FunctionDef(function("main", vec![return_stmt(int_literal(0))])),
        ],
        eof_span: span(),
    };

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "function 'helper' conflicts with existing global variable declaration"
    );
}

#[test]
fn rejects_global_conflicting_with_function_declaration() {
    let program = Program {
        declarations: vec![
            ExternalDecl::FunctionDecl(function_decl("helper", &[])),
            ExternalDecl::Global(global_decl("helper", ParsedType::Int, None)),
            ExternalDecl::FunctionDef(function("main", vec![return_stmt(int_literal(0))])),
        ],
        eof_span: span(),
    };

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "global variable 'helper' conflicts with existing function declaration"
    );
}

#[test]
fn accepts_call_to_declared_function() {
    let program = program_with_functions(vec![
        function(
            "helper",
            vec![return_stmt(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
        function("main", vec![return_stmt(call_expr("helper", vec![]))]),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_forward_call_to_later_function() {
    let program = program_with_functions(vec![
        function("main", vec![return_stmt(call_expr("helper", vec![]))]),
        function(
            "helper",
            vec![return_stmt(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_function_prototype_before_definition() {
    let program = Program {
        declarations: vec![
            ExternalDecl::FunctionDecl(function_decl("helper", &["x"])),
            ExternalDecl::FunctionDef(function_with_params(
                "helper",
                &["value"],
                vec![return_stmt(Expr::Variable {
                    name: "value".to_string(),
                    span: span(),
                })],
            )),
            ExternalDecl::FunctionDef(function(
                "main",
                vec![return_stmt(call_expr(
                    "helper",
                    vec![Expr::IntLiteral {
                        value: 3,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    }],
                ))],
            )),
        ],
        eof_span: span(),
    };

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_function_prototype_with_unnamed_pointer_parameter_before_definition() {
    let int_pointer = ParsedType::Pointer(Box::new(ParsedType::Int));
    let program = Program {
        declarations: vec![
            ExternalDecl::FunctionDecl(FunctionDecl {
                linkage: rivet::ast::Linkage::External,
                return_type: ParsedType::Int,
                name_span: span(),
                name: "helper".to_string(),
                params: vec![rivet::ast::ParamDecl {
                    ty_span: span(),
                    ty: int_pointer.clone(),
                    name: None,
                    name_span: None,
                }],
            }),
            ExternalDecl::FunctionDef(FunctionDef {
                linkage: rivet::ast::Linkage::External,
                return_type: ParsedType::Int,
                name_span: span(),
                name: "helper".to_string(),
                params: vec![param_with_span(int_pointer, "p", span())],
                body: vec![return_stmt(Expr::IntLiteral {
                    value: 0,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })],
            }),
            ExternalDecl::FunctionDef(function(
                "main",
                vec![return_stmt(Expr::IntLiteral {
                    value: 0,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })],
            )),
        ],
        eof_span: span(),
    };

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_matching_static_function_declaration_before_definition() {
    check_source(
        "static int helper(void); static int helper(void) { return 3; } int main(void) { return helper(); }",
    );
}

#[test]
fn accepts_call_to_prototyped_function_without_definition() {
    let program = Program {
        declarations: vec![
            ExternalDecl::FunctionDecl(function_decl("helper", &["x"])),
            ExternalDecl::FunctionDef(function(
                "main",
                vec![return_stmt(call_expr(
                    "helper",
                    vec![Expr::IntLiteral {
                        value: 3,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    }],
                ))],
            )),
        ],
        eof_span: span(),
    };

    check(&program).expect("semantic check should succeed");
}

#[test]
fn rejects_function_definition_with_conflicting_prototype_return_type() {
    let program = Program {
        declarations: vec![
            ExternalDecl::FunctionDecl(function_decl("helper", &["x"])),
            ExternalDecl::FunctionDef(FunctionDef {
                linkage: rivet::ast::Linkage::External,
                return_type: ParsedType::Char,
                name_span: span(),
                name: "helper".to_string(),
                params: vec![param("x")],
                body: vec![return_stmt(Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })],
            }),
            ExternalDecl::FunctionDef(function(
                "main",
                vec![return_stmt(Expr::IntLiteral {
                    value: 0,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })],
            )),
        ],
        eof_span: span(),
    };

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "function declaration and definition must have same return type, got 'int' and 'char'"
    );
}

#[test]
fn rejects_static_function_declaration_followed_by_external_definition() {
    let err = check_source_err(
        "static int helper(void); int helper(void) { return 3; } int main(void) { return helper(); }",
    );

    assert_eq!(
        err.message,
        "function 'helper' declared with conflicting linkage"
    );
}

#[test]
fn rejects_external_function_declaration_followed_by_static_definition() {
    let err = check_source_err(
        "int helper(void); static int helper(void) { return 3; } int main(void) { return helper(); }",
    );

    assert_eq!(
        err.message,
        "function 'helper' declared with conflicting linkage"
    );
}

#[test]
fn rejects_function_definition_with_conflicting_prototype_parameter_type() {
    let program = Program {
        declarations: vec![
            ExternalDecl::FunctionDecl(function_decl("helper", &["x"])),
            ExternalDecl::FunctionDef(FunctionDef {
                linkage: rivet::ast::Linkage::External,
                return_type: ParsedType::Int,
                name_span: span(),
                name: "helper".to_string(),
                params: vec![param_with_span(ParsedType::Char, "x", span())],
                body: vec![return_stmt(Expr::Variable {
                    name: "x".to_string(),
                    span: span(),
                })],
            }),
            ExternalDecl::FunctionDef(function(
                "main",
                vec![return_stmt(Expr::IntLiteral {
                    value: 0,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })],
            )),
        ],
        eof_span: span(),
    };

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "function declaration and definition must have same parameter types, got 'int' and 'char'"
    );
}

#[test]
fn rejects_function_definition_with_conflicting_pointer_prototype_parameter_type() {
    let program = Program {
        declarations: vec![
            ExternalDecl::FunctionDecl(FunctionDecl {
                linkage: rivet::ast::Linkage::External,
                return_type: ParsedType::Int,
                name_span: span(),
                name: "helper".to_string(),
                params: vec![rivet::ast::ParamDecl {
                    ty_span: span(),
                    ty: ParsedType::Pointer(Box::new(ParsedType::Int)),
                    name: None,
                    name_span: None,
                }],
            }),
            ExternalDecl::FunctionDef(FunctionDef {
                linkage: rivet::ast::Linkage::External,
                return_type: ParsedType::Int,
                name_span: span(),
                name: "helper".to_string(),
                params: vec![param_with_span(
                    ParsedType::Pointer(Box::new(ParsedType::Char)),
                    "p",
                    span(),
                )],
                body: vec![return_stmt(Expr::IntLiteral {
                    value: 0,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })],
            }),
            ExternalDecl::FunctionDef(function(
                "main",
                vec![return_stmt(Expr::IntLiteral {
                    value: 0,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })],
            )),
        ],
        eof_span: span(),
    };

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "function declaration and definition must have same parameter types, got 'int *' and 'char *'"
    );
}

#[test]
fn rejects_call_to_undeclared_function() {
    let program = main_program(vec![return_stmt(call_expr("helper", vec![]))]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'helper'");
}

#[test]
fn accepts_empty_statement() {
    let program = main_program(vec![
        Statement::Empty,
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_expression_statement() {
    let program = program_with_functions(vec![
        function(
            "helper",
            vec![return_stmt(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
        function(
            "main",
            vec![
                Statement::ExprStatement(call_expr("helper", vec![])),
                return_stmt(Expr::IntLiteral {
                    value: 0,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
            ],
        ),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn rejects_expression_statement_with_undeclared_variable() {
    let program = main_program(vec![
        Statement::ExprStatement(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'x'");
}

#[test]
fn accepts_parameter_usage_as_local() {
    let program = program_with_functions(vec![function_with_params(
        "main",
        &["x", "y"],
        vec![return_stmt(Expr::Binary {
            op: BinaryOp::Add,
            op_span: span(),
            left: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            right: Box::new(Expr::Variable {
                name: "y".to_string(),
                span: span(),
            }),
        })],
    )]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn duplicate_parameter_errors_point_at_duplicate_parameter() {
    let duplicate_span = span_from(20, 21);
    let program = program_with_functions(vec![FunctionDef {
        linkage: rivet::ast::Linkage::External,
        return_type: ParsedType::Int,
        name_span: span_from(4, 8),
        name: "main".to_string(),
        params: vec![
            param_with_span(ParsedType::Int, "x", span_from(13, 14)),
            param_with_span(ParsedType::Int, "x", duplicate_span),
        ],
        body: vec![return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        })],
    }]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "duplicate local variable 'x'");
    assert_eq!(err.span, duplicate_span);
}

#[test]
fn rejects_local_redeclaring_parameter_in_function_scope() {
    let program = program_with_functions(vec![function_with_params(
        "main",
        &["x"],
        vec![
            Statement::Decl(vec![rivet::ast::LocalDecl {
                ty: ParsedType::Int,
                name_span: span(),
                name: "x".to_string(),
                init: Some(Initializer::Expr(Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })),
            }]),
            return_stmt(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
        ],
    )]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "duplicate local variable 'x'");
}

#[test]
fn accepts_inner_block_shadowing_parameter() {
    let program = program_with_functions(vec![function_with_params(
        "main",
        &["x"],
        vec![Statement::Block(vec![
            Statement::Decl(vec![rivet::ast::LocalDecl {
                ty: ParsedType::Int,
                name_span: span(),
                name: "x".to_string(),
                init: Some(Initializer::Expr(Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })),
            }]),
            return_stmt(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
        ])],
    )]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_call_with_matching_argument_count() {
    let program = program_with_functions(vec![
        function_with_params(
            "add",
            &["x", "y"],
            vec![return_stmt(Expr::Binary {
                op: BinaryOp::Add,
                op_span: span(),
                left: Box::new(Expr::Variable {
                    name: "x".to_string(),
                    span: span(),
                }),
                right: Box::new(Expr::Variable {
                    name: "y".to_string(),
                    span: span(),
                }),
            })],
        ),
        function(
            "main",
            vec![return_stmt(call_expr(
                "add",
                vec![
                    Expr::IntLiteral {
                        value: 1,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 2,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                ],
            ))],
        ),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn rejects_call_with_too_few_arguments() {
    let program = program_with_functions(vec![
        function_with_params(
            "add",
            &["x", "y"],
            vec![return_stmt(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            })],
        ),
        function(
            "main",
            vec![return_stmt(call_expr(
                "add",
                vec![Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }],
            ))],
        ),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "call to function 'add' has 1 arguments, declaration has 2"
    );
}

#[test]
fn rejects_call_with_too_many_arguments_for_signature() {
    let program = program_with_functions(vec![
        function_with_params(
            "id",
            &["x"],
            vec![return_stmt(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            })],
        ),
        function(
            "main",
            vec![return_stmt(call_expr(
                "id",
                vec![
                    Expr::IntLiteral {
                        value: 1,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 2,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                ],
            ))],
        ),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "call to function 'id' has 2 arguments, declaration has 1"
    );
}

#[test]
fn too_many_parameter_errors_point_at_function_name() {
    let name_span = span_from(4, 8);
    let program = program_with_functions(vec![FunctionDef {
        linkage: rivet::ast::Linkage::External,
        return_type: ParsedType::Int,
        name_span,
        name: "main".to_string(),
        params: vec![
            param_with_span(ParsedType::Int, "a", span_from(13, 14)),
            param_with_span(ParsedType::Int, "b", span_from(18, 19)),
            param_with_span(ParsedType::Int, "c", span_from(23, 24)),
            param_with_span(ParsedType::Int, "d", span_from(28, 29)),
            param_with_span(ParsedType::Int, "e", span_from(33, 34)),
            param_with_span(ParsedType::Int, "f", span_from(38, 39)),
            param_with_span(ParsedType::Int, "g", span_from(43, 44)),
            param_with_span(ParsedType::Int, "h", span_from(48, 49)),
            param_with_span(ParsedType::Int, "i", span_from(50, 51)),
        ],
        body: vec![return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        })],
    }]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "too many parameters in function main, got 9, max 8"
    );
    assert_eq!(err.span, name_span);
}

#[test]
fn rejects_call_with_more_than_eight_arguments() {
    let program = program_with_functions(vec![
        function(
            "helper",
            vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
        function(
            "main",
            vec![return_stmt(call_expr(
                "helper",
                vec![
                    Expr::IntLiteral {
                        value: 1,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 2,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 3,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 4,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 5,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 6,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 7,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 8,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                    Expr::IntLiteral {
                        value: 9,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    },
                ],
            ))],
        ),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "too many arguments in call to function 'helper', got 9, max 8"
    );
}

#[test]
fn accepts_declared_local_usage() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::ExprStatement(Expr::Assign {
            op_span: span(),
            target: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            value: Box::new(Expr::Binary {
                op: BinaryOp::Add,
                op_span: span(),
                left: Box::new(Expr::Variable {
                    name: "x".to_string(),
                    span: span(),
                }),
                right: Box::new(Expr::IntLiteral {
                    value: 2,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
            }),
        }),
        return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_declaration_without_initializer_assigned_before_use() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: None,
        }]),
        Statement::ExprStatement(Expr::Assign {
            op_span: span(),
            target: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            value: Box::new(Expr::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
        return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_assignment_expression_in_return() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: None,
        }]),
        return_stmt(Expr::Assign {
            op_span: span(),
            target: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            value: Box::new(Expr::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_compound_assignment_to_int() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::ExprStatement(Expr::CompoundAssign {
            target: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            op: BinaryOp::Add,
            op_span: span(),
            value: Box::new(Expr::IntLiteral {
                value: 4,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
        return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_compound_assignment_to_char_from_int_expression() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Char,
            name_span: span(),
            name: "c".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::ExprStatement(Expr::CompoundAssign {
            target: Box::new(Expr::Variable {
                name: "c".to_string(),
                span: span(),
            }),
            op: BinaryOp::Add,
            op_span: span(),
            value: Box::new(Expr::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
        return_stmt(Expr::Variable {
            name: "c".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_compound_assignment_expression_in_return() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::CompoundAssign {
            target: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            op: BinaryOp::Add,
            op_span: span(),
            value: Box::new(Expr::IntLiteral {
                value: 4,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn typed_binary_expression_has_result_type() {
    let program = main_program(vec![return_stmt(Expr::Binary {
        op: BinaryOp::Add,
        op_span: span(),
        left: Box::new(Expr::IntLiteral {
            value: 1,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
        right: Box::new(Expr::IntLiteral {
            value: 2,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    })]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);

    assert_eq!(expr.ty, Type::Int);
    assert!(matches!(expr.kind, TypedExprKind::Binary { .. }));
}

#[test]
fn typed_shift_uses_promoted_left_operand_type() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::UnsignedInt,
            name_span: span(),
            name: "shift".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::Binary {
            op: BinaryOp::ShiftRight,
            op_span: span(),
            left: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            right: Box::new(Expr::Variable {
                name: "shift".to_string(),
                span: span(),
            }),
        }),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = typed_return_expr(&first_typed_function(&typed_program).body[2]);

    let TypedExprKind::Binary { operand_ty, .. } = &expr.kind else {
        panic!("expected binary expression");
    };

    assert_eq!(expr.ty, Type::Int);
    assert_eq!(operand_ty, &Type::Int);
}

#[test]
fn typed_unary_negate_preserves_unsigned_operand_type() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::UnsignedInt,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::ExprStatement(Expr::Unary {
            op: UnaryOp::Negate,
            op_span: span(),
            expr: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
        }),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = statement_expr(&first_typed_function(&typed_program).body[1]);

    assert_eq!(expr.ty, Type::UnsignedInt);
    assert!(matches!(expr.kind, TypedExprKind::Unary { .. }));
}

#[test]
fn typed_unary_bitwise_not_preserves_unsigned_operand_type() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::UnsignedInt,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::ExprStatement(Expr::Unary {
            op: UnaryOp::BitwiseNot,
            op_span: span(),
            expr: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
        }),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = statement_expr(&first_typed_function(&typed_program).body[1]);

    assert_eq!(expr.ty, Type::UnsignedInt);
    assert!(matches!(expr.kind, TypedExprKind::Unary { .. }));
}

#[test]
fn typed_unary_logical_not_returns_int_for_unsigned_operand() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::UnsignedInt,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::Unary {
            op: UnaryOp::LogicalNot,
            op_span: span(),
            expr: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
        }),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = typed_return_expr(&first_typed_function(&typed_program).body[1]);

    assert_eq!(expr.ty, Type::Int);
    assert!(matches!(expr.kind, TypedExprKind::Unary { .. }));
}

#[test]
fn typed_pointer_dereference_has_pointee_type() {
    let program = program_with_functions(vec![
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "first".to_string(),
            params: vec![param_with_span(
                ParsedType::Pointer(Box::new(ParsedType::Char)),
                "buf",
                span(),
            )],
            body: vec![Statement::ExprStatement(Expr::Unary {
                op: UnaryOp::Dereference,
                op_span: span(),
                expr: Box::new(Expr::Variable {
                    name: "buf".to_string(),
                    span: span(),
                }),
            })],
        },
        function(
            "main",
            vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = statement_expr(&first_typed_function(&typed_program).body[0]);

    assert_eq!(expr.ty, Type::Char);
    let TypedExprKind::LvalueToRvalue { expr: inner, .. } = &expr.kind else {
        panic!("expected lvalue-to-rvalue conversion");
    };
    assert!(matches!(
        inner.kind,
        TypedExprKind::Unary {
            op: UnaryOp::Dereference,
            ..
        }
    ));
    assert_eq!(inner.ty, Type::Char);
}

#[test]
fn typed_address_of_local_has_pointer_type() {
    let pointer_ty = Type::Pointer(Box::new(Type::Int));
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Pointer(Box::new(ParsedType::Int)),
            name_span: span(),
            name: "p".to_string(),
            init: Some(Initializer::Expr(Expr::Unary {
                op: UnaryOp::AddressOf,
                op_span: span(),
                expr: Box::new(Expr::Variable {
                    name: "x".to_string(),
                    span: span(),
                }),
            })),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let TypedStatement::Decl(decls) = &first_typed_function(&typed_program).body[1] else {
        panic!("expected declaration statement");
    };
    let Some(TypedInitializer::Expr(expr)) = &decls[0].init else {
        panic!("expected pointer initializer");
    };

    assert_eq!(expr.ty, pointer_ty);
    assert!(matches!(
        expr.kind,
        TypedExprKind::Unary {
            op: UnaryOp::AddressOf,
            ..
        }
    ));
}

#[test]
fn typed_address_of_global_has_pointer_type() {
    let pointer_ty = Type::Pointer(Box::new(Type::Int));
    let program = Program {
        declarations: vec![
            ExternalDecl::Global(global_decl("g", ParsedType::Int, None)),
            ExternalDecl::FunctionDef(function(
                "main",
                vec![
                    Statement::Decl(vec![rivet::ast::LocalDecl {
                        ty: ParsedType::Pointer(Box::new(ParsedType::Int)),
                        name_span: span(),
                        name: "p".to_string(),
                        init: Some(Initializer::Expr(Expr::Unary {
                            op: UnaryOp::AddressOf,
                            op_span: span(),
                            expr: Box::new(Expr::Variable {
                                name: "g".to_string(),
                                span: span(),
                            }),
                        })),
                    }]),
                    return_stmt(Expr::IntLiteral {
                        value: 0,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    }),
                ],
            )),
        ],
        eof_span: span(),
    };

    let typed_program = check(&program).expect("semantic check should succeed");

    let TypedStatement::Decl(decls) = &first_typed_function(&typed_program).body[0] else {
        panic!("expected declaration statement");
    };
    let Some(TypedInitializer::Expr(expr)) = &decls[0].init else {
        panic!("expected pointer initializer");
    };

    assert_eq!(expr.ty, pointer_ty);
    assert!(matches!(
        expr.kind,
        TypedExprKind::Unary {
            op: UnaryOp::AddressOf,
            ..
        }
    ));
}

#[test]
fn typed_address_of_index_expression_has_element_pointer_type() {
    let pointer_ty = Type::Pointer(Box::new(Type::Int));
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Array {
                element: Box::new(ParsedType::Int),
                len: Some(Box::new(int_literal(3))),
            },
            name_span: span(),
            name: "arr".to_string(),
            init: None,
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Pointer(Box::new(ParsedType::Int)),
            name_span: span(),
            name: "p".to_string(),
            init: Some(Initializer::Expr(Expr::Unary {
                op: UnaryOp::AddressOf,
                op_span: span(),
                expr: Box::new(Expr::Index {
                    base: Box::new(Expr::Variable {
                        name: "arr".to_string(),
                        span: span(),
                    }),
                    index: Box::new(Expr::IntLiteral {
                        value: 1,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    }),
                    span: span(),
                }),
            })),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let TypedStatement::Decl(decls) = &first_typed_function(&typed_program).body[1] else {
        panic!("expected declaration statement");
    };
    let Some(TypedInitializer::Expr(expr)) = &decls[0].init else {
        panic!("expected pointer initializer");
    };

    assert_eq!(expr.ty, pointer_ty);
    assert!(matches!(
        expr.kind,
        TypedExprKind::Unary {
            op: UnaryOp::AddressOf,
            ..
        }
    ));
}

#[test]
fn typed_address_of_array_has_pointer_to_array_type() {
    let parsed_array = ParsedType::Array {
        element: Box::new(ParsedType::Int),
        len: Some(Box::new(int_literal(3))),
    };
    let array_ty = Type::Array {
        element: Box::new(Type::Int),
        len: 3,
    };
    let pointer_to_array_ty = Type::Pointer(Box::new(array_ty.clone()));
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: parsed_array.clone(),
            name_span: span(),
            name: "arr".to_string(),
            init: None,
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Pointer(Box::new(parsed_array)),
            name_span: span(),
            name: "p".to_string(),
            init: Some(Initializer::Expr(Expr::Unary {
                op: UnaryOp::AddressOf,
                op_span: span(),
                expr: Box::new(Expr::Variable {
                    name: "arr".to_string(),
                    span: span(),
                }),
            })),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let TypedStatement::Decl(decls) = &first_typed_function(&typed_program).body[1] else {
        panic!("expected declaration statement");
    };
    let Some(TypedInitializer::Expr(expr)) = &decls[0].init else {
        panic!("expected pointer initializer");
    };

    assert_eq!(expr.ty, pointer_to_array_ty);
    let TypedExprKind::Unary {
        op: UnaryOp::AddressOf,
        expr: operand,
        ..
    } = &expr.kind
    else {
        panic!("expected address-of expression");
    };
    assert_eq!(operand.ty, array_ty);
}

#[test]
fn local_typedef_checks_each_name_against_the_current_scope() {
    let conflict = span_from(41, 44);
    let program = main_program(vec![
        Statement::Decl(vec![local_decl(ParsedType::Int, "Ptr", None)]),
        Statement::Typedef(vec![
            rivet::ast::Typedef {
                name: "Item".into(),
                name_span: span(),
                ty: ParsedType::Int,
            },
            rivet::ast::Typedef {
                name: "Ptr".into(),
                name_span: conflict,
                ty: ParsedType::Pointer(Box::new(ParsedType::Int)),
            },
        ]),
    ]);
    let err = check(&program).expect_err("second typedef conflicts with a local object");
    assert_eq!(err.message, "duplicate typedef 'Ptr'");
    assert_eq!(err.span, conflict);
}

#[test]
fn global_typedef_conflicts_with_a_later_function_declaration() {
    let source = "typedef int Count; int Count(void); int main(void) { return 0; }";
    let err = check_source_err(source);
    let start = source.rfind("Count").unwrap();
    assert_eq!(
        err.message,
        "function 'Count' conflicts with existing typedef"
    );
    assert_eq!(err.span, span_from(start, start + "Count".len()));
}

#[test]
fn array_typedef_keeps_its_element_type_when_the_name_is_shadowed() {
    let program = check_source(
        "typedef short Element;
         typedef Element Row[3];
         int main(void) {
             typedef int Element;
             Row matrix[2];
             return sizeof(matrix);
         }",
    );
    let body = &first_typed_function(&program).body;
    let size = typed_return_expr(body.last().unwrap());
    assert_eq!(size.eval_integer_constant_expr(), Ok(12));
}

#[test]
fn accepts_parenthesized_pointer_to_array_initialized_from_address_of_array() {
    check_source("int main() { int arr[3]; int (*p)[3] = &arr; return 0; }");
}

#[test]
fn accepts_function_pointer_local_declaration() {
    check_source("int main() { int (*fp)(int, char *); return 0; }");
}

#[test]
fn accepts_function_pointer_typedef_local_declaration() {
    check_source("typedef int (*handler)(int, char *); int main() { handler h; return 0; }");
}

#[test]
fn accepts_function_pointer_initialized_from_function_designator() {
    let typed_program =
        check_source("int id(int x) { return x; } int main() { int (*fp)(int) = id; return 0; }");

    let main = typed_function_at(&typed_program, 1);
    let TypedStatement::Decl(decls) = &main.body[0] else {
        panic!("expected declaration statement");
    };
    let Some(TypedInitializer::Expr(init)) = &decls[0].init else {
        panic!("expected function pointer initializer");
    };

    assert_eq!(
        init.ty,
        Type::Pointer(Box::new(Type::Function(Box::new(FunctionType {
            return_type: Box::new(Type::Int),
            params: vec![Type::Int],
        }))))
    );
    let TypedExprKind::FunctionToPointer { expr, .. } = &init.kind else {
        panic!("expected function-to-pointer conversion");
    };
    assert!(matches!(
        expr.kind,
        TypedExprKind::FunctionDesignator { ref name, .. } if name == "id"
    ));
}

#[test]
fn accepts_function_designator_decay_in_call_argument() {
    let typed_program = check_source(
        "int id(int x) { return x; } int apply(int (*f)(int), int x) { return f(x); } int main() { return apply(id, 3); }",
    );

    let main = typed_function_at(&typed_program, 2);
    let expr = typed_return_expr(&main.body[0]);
    let TypedExprKind::Call { args, .. } = &expr.kind else {
        panic!("expected call expression");
    };

    assert_eq!(
        args[0].ty,
        Type::Pointer(Box::new(Type::Function(Box::new(FunctionType {
            return_type: Box::new(Type::Int),
            params: vec![Type::Int],
        }))))
    );
    let TypedExprKind::FunctionToPointer { expr, .. } = &args[0].kind else {
        panic!("expected function-to-pointer conversion");
    };
    assert!(matches!(
        expr.kind,
        TypedExprKind::FunctionDesignator { ref name, .. } if name == "id"
    ));
}

#[test]
fn accepts_function_designator_decay_in_binary_operand() {
    let typed_program = check_source(
        "int id(int x) { return x; } int main() { int (*fp)(int) = id; return fp == id; }",
    );

    let main = typed_function_at(&typed_program, 1);
    let expr = typed_return_expr(&main.body[1]);
    let TypedExprKind::Binary { right, .. } = &expr.kind else {
        panic!("expected binary expression");
    };

    assert_eq!(
        right.ty,
        Type::Pointer(Box::new(Type::Function(Box::new(FunctionType {
            return_type: Box::new(Type::Int),
            params: vec![Type::Int],
        }))))
    );
    let TypedExprKind::FunctionToPointer { expr, .. } = &right.kind else {
        panic!("expected function-to-pointer conversion");
    };
    assert!(matches!(
        expr.kind,
        TypedExprKind::FunctionDesignator { ref name, .. } if name == "id"
    ));
}

#[test]
fn accepts_call_through_explicitly_dereferenced_function_designator() {
    let typed_program =
        check_source("int id(int x) { return x + 1; } int main() { return (*id)(3); }");

    let main = typed_function_at(&typed_program, 1);
    let expr = typed_return_expr(&main.body[0]);

    assert_eq!(expr.ty, Type::Int);

    let TypedExprKind::Call { callee, args, .. } = &expr.kind else {
        panic!("expected call expression");
    };
    let TypedExprKind::Unary {
        op: UnaryOp::Dereference,
        expr: deref_operand,
        ..
    } = &callee.kind
    else {
        panic!("expected dereferenced callee");
    };
    let TypedExprKind::FunctionToPointer { expr, .. } = &deref_operand.kind else {
        panic!("expected function-to-pointer conversion before dereference");
    };
    assert!(matches!(
        expr.kind,
        TypedExprKind::FunctionDesignator { ref name, .. } if name == "id"
    ));
    assert_eq!(args.len(), 1);
}

#[test]
fn accepts_call_through_function_pointer() {
    let typed_program = check_source(
        "int id(int x) { return x; } int main() { int (*fp)(int) = id; return fp(3); }",
    );

    let main = typed_function_at(&typed_program, 1);
    let expr = typed_return_expr(&main.body[1]);

    assert_eq!(expr.ty, Type::Int);

    let TypedExprKind::Call { callee, args, .. } = &expr.kind else {
        panic!("expected call expression");
    };

    assert_eq!(
        callee.ty,
        Type::Pointer(Box::new(Type::Function(Box::new(FunctionType {
            return_type: Box::new(Type::Int),
            params: vec![Type::Int],
        }))))
    );
    let TypedExprKind::LvalueToRvalue { expr: inner, .. } = &callee.kind else {
        panic!("expected lvalue-to-rvalue conversion for function pointer callee");
    };
    assert!(matches!(
        inner.kind,
        TypedExprKind::Variable { ref name, .. } if name == "fp"
    ));
    assert_eq!(args.len(), 1);
    assert_eq!(args[0].ty, Type::Int);
}

#[test]
fn accepts_call_through_explicitly_dereferenced_function_pointer() {
    let typed_program = check_source(
        "int id(int x) { return x; } int main() { int (*fp)(int) = id; return (*fp)(3); }",
    );

    let main = typed_function_at(&typed_program, 1);
    let expr = typed_return_expr(&main.body[1]);

    assert_eq!(expr.ty, Type::Int);

    let TypedExprKind::Call { callee, args, .. } = &expr.kind else {
        panic!("expected call expression");
    };

    assert_eq!(
        callee.ty,
        Type::Function(Box::new(FunctionType {
            return_type: Box::new(Type::Int),
            params: vec![Type::Int],
        }))
    );
    assert!(matches!(
        callee.kind,
        TypedExprKind::Unary {
            op: UnaryOp::Dereference,
            ..
        }
    ));
    assert_eq!(args.len(), 1);
    assert_eq!(args[0].ty, Type::Int);
}

#[test]
fn rejects_function_pointer_initialized_from_incompatible_function_designator() {
    let tokens = lex(
        "int id(char x) { return x; } int main() { int (*fp)(int) = id; return 0; }",
        DUMMY_FILE_ID,
    )
    .expect("lexing should succeed");
    let tokens = preprocess(tokens).expect("preprocessing should succeed");
    let program = parse(tokens).expect("parsing should succeed");

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "cannot assign value of type 'int(char) *' to variable of type 'int(int) *'"
    );
}

#[test]
fn rejects_call_through_non_callable_expression() {
    let tokens = lex("int main() { int x = 1; return x(3); }", DUMMY_FILE_ID)
        .expect("lexing should succeed");
    let tokens = preprocess(tokens).expect("preprocessing should succeed");
    let program = parse(tokens).expect("parsing should succeed");

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "type 'int' is not callable");
}

#[test]
fn rejects_raw_function_type_local_declaration() {
    let function_ty = ParsedType::Function {
        return_type: Box::new(ParsedType::Int),
        params: vec![param("x")],
    };
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: function_ty,
            name_span: span(),
            name: "f".to_string(),
            init: None,
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "'int(int)' type is not an object type");
}

#[test]
fn rejects_address_of_non_lvalue() {
    let program = main_program(vec![return_stmt(Expr::Unary {
        op: UnaryOp::AddressOf,
        op_span: span(),
        expr: Box::new(Expr::IntLiteral {
            value: 1,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    })]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "cannot assign to non-lvalue expression");
}

#[test]
fn accepts_assignment_through_pointer_dereference() {
    let program = program_with_functions(vec![
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "store".to_string(),
            params: vec![param_with_span(
                ParsedType::Pointer(Box::new(ParsedType::Int)),
                "p",
                span(),
            )],
            body: vec![return_stmt(Expr::Assign {
                target: Box::new(Expr::Unary {
                    op: UnaryOp::Dereference,
                    op_span: span(),
                    expr: Box::new(Expr::Variable {
                        name: "p".to_string(),
                        span: span(),
                    }),
                }),
                op_span: span(),
                value: Box::new(Expr::IntLiteral {
                    value: 3,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
            })],
        },
        function(
            "main",
            vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);
    let TypedExprKind::Assign { target, .. } = &expr.kind else {
        panic!("expected assignment expression");
    };

    assert_eq!(expr.ty, Type::Int);
    assert_eq!(target.ty, Type::Int);
    assert!(matches!(
        target.kind,
        TypedExprKind::Unary {
            op: UnaryOp::Dereference,
            ..
        }
    ));
}

#[test]
fn accepts_compound_assignment_through_pointer_dereference() {
    let program = program_with_functions(vec![
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "add_to_pointed_value".to_string(),
            params: vec![param_with_span(
                ParsedType::Pointer(Box::new(ParsedType::Int)),
                "p",
                span(),
            )],
            body: vec![return_stmt(Expr::CompoundAssign {
                target: Box::new(Expr::Unary {
                    op: UnaryOp::Dereference,
                    op_span: span(),
                    expr: Box::new(Expr::Variable {
                        name: "p".to_string(),
                        span: span(),
                    }),
                }),
                op: BinaryOp::Add,
                op_span: span(),
                value: Box::new(Expr::IntLiteral {
                    value: 3,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
            })],
        },
        function(
            "main",
            vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);
    let TypedExprKind::CompoundAssign {
        target, operand_ty, ..
    } = &expr.kind
    else {
        panic!("expected compound assignment expression");
    };

    assert_eq!(expr.ty, Type::Int);
    assert_eq!(target.ty, Type::Int);
    assert_eq!(operand_ty, &Type::Int);
}

#[test]
fn accepts_increment_through_pointer_dereference() {
    let program = program_with_functions(vec![
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "increment_pointed_value".to_string(),
            params: vec![param_with_span(
                ParsedType::Pointer(Box::new(ParsedType::Int)),
                "p",
                span(),
            )],
            body: vec![return_stmt(Expr::PostfixInc {
                expr: Box::new(Expr::Unary {
                    op: UnaryOp::Dereference,
                    op_span: span(),
                    expr: Box::new(Expr::Variable {
                        name: "p".to_string(),
                        span: span(),
                    }),
                }),
                op_span: span(),
            })],
        },
        function(
            "main",
            vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);
    let TypedExprKind::PostfixInc { expr: target, .. } = &expr.kind else {
        panic!("expected postfix increment expression");
    };

    assert_eq!(expr.ty, Type::Int);
    assert_eq!(target.ty, Type::Int);
}

#[test]
fn typed_pointer_arithmetic_has_pointer_operand_and_result_type() {
    let pointer_to_int = Type::Pointer(Box::new(Type::Int));
    let program = program_with_functions(vec![
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Pointer(Box::new(ParsedType::Int)),
            name_span: span(),
            name: "advance".to_string(),
            params: vec![param_with_span(
                ParsedType::Pointer(Box::new(ParsedType::Int)),
                "p",
                span(),
            )],
            body: vec![return_stmt(Expr::Binary {
                op: BinaryOp::Add,
                op_span: span(),
                left: Box::new(Expr::Variable {
                    name: "p".to_string(),
                    span: span(),
                }),
                right: Box::new(Expr::IntLiteral {
                    value: 2,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
            })],
        },
        function(
            "main",
            vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        ),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);

    let TypedExprKind::Binary { operand_ty, .. } = &expr.kind else {
        panic!("expected binary expression");
    };

    assert_eq!(expr.ty, pointer_to_int);
    assert_eq!(operand_ty, &pointer_to_int);
}

#[test]
fn accepts_pointer_compound_assignment_by_integer() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Pointer(Box::new(ParsedType::Char)),
            name_span: span(),
            name: "buf".to_string(),
            init: None,
        }]),
        Statement::ExprStatement(Expr::CompoundAssign {
            target: Box::new(Expr::Variable {
                name: "buf".to_string(),
                span: span(),
            }),
            op: BinaryOp::Add,
            op_span: span(),
            value: Box::new(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_void_pointer_assignment_from_object_pointer() {
    check_source("int main() { char *s = \"abc\"; void *p = s; return p != 0; }");
}

#[test]
fn accepts_object_pointer_assignment_from_void_pointer() {
    check_source("int main() { char *s = \"abc\"; void *p = s; char *q = p; return q[1]; }");
}

#[test]
fn accepts_void_pointer_function_argument_from_object_pointer() {
    check_source(
        "int takes_void_pointer(void *p) { return p != 0; } int main() { char *s = \"abc\"; return takes_void_pointer(s); }",
    );
}

#[test]
fn accepts_object_pointer_function_argument_from_void_pointer() {
    check_source(
        "int takes_char_pointer(char *p) { return p[1]; } int main() { char *s = \"abc\"; void *p = s; return takes_char_pointer(p); }",
    );
}

#[test]
fn accepts_void_pointer_comparison_with_object_pointer() {
    check_source("int main() { char *s = \"abc\"; void *p = s; return p == s; }");
}

#[test]
fn return_converts_the_expression_to_the_declared_result_type() {
    let source = "bool flag(void) { return 256; } int main(void) { return flag(); }";
    let program = check_source(source);
    let result = typed_return_expr(&first_typed_function(&program).body[0]);
    assert_eq!(result.ty, Type::Bool);
    let TypedExprKind::Cast { expr, .. } = &result.kind else {
        panic!("expected conversion to the function return type");
    };
    assert_eq!(expr.ty, Type::Int);
    assert_eq!(result.diagnostic_span(), expr.diagnostic_span());
    assert_eq!(result.eval_integer_constant_expr(), Ok(1));
}

#[test]
fn accepts_bare_return_from_void_function() {
    check_source(
        "void set(int *p) { *p = 7; return; } int main() { int x = 0; set(&x); return x; }",
    );
}

#[test]
fn accepts_void_parameter_lists_as_no_parameters() {
    check_source(
        "int helper(void); int helper(void) { return 3; } int main(void) { return helper(); }",
    );
}

#[test]
fn rejects_return_value_from_void_function() {
    let err = check_source_err("void f() { return 1; } int main() { return 0; }");

    assert_eq!(
        err.message,
        "function returning 'void' cannot have a return value"
    );
}

#[test]
fn rejects_bare_return_from_non_void_function() {
    let err = check_source_err("int main() { return; }");

    assert_eq!(
        err.message,
        "function returning 'int' requires a return value"
    );
}

#[test]
fn rejects_plain_void_local_object() {
    let source = "int main() { void x; return 0; }";
    let tokens = lex(source, DUMMY_FILE_ID).expect("lexing should succeed");
    let tokens = preprocess(tokens).expect("preprocessing should succeed");
    let program = parse(tokens).expect("parsing should succeed");
    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "'void' type is not an object type");
}

#[test]
fn rejects_dereference_of_non_pointer_expression() {
    let program = main_program(vec![return_stmt(Expr::Unary {
        op: UnaryOp::Dereference,
        op_span: span(),
        expr: Box::new(Expr::IntLiteral {
            value: 1,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    })]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "cannot dereference non-pointer type 'int'");
}

#[test]
fn rejects_assignment_through_non_pointer_dereference() {
    let op_span = span_from(10, 11);
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::Assign {
            target: Box::new(Expr::Unary {
                op: UnaryOp::Dereference,
                op_span,
                expr: Box::new(Expr::Variable {
                    name: "x".to_string(),
                    span: span(),
                }),
            }),
            op_span: span(),
            value: Box::new(Expr::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.span, op_span);
    assert_eq!(err.message, "cannot dereference non-pointer type 'int'");
}

#[test]
fn rejects_pointer_plus_pointer() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Pointer(Box::new(ParsedType::Char)),
            name_span: span(),
            name: "left".to_string(),
            init: None,
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Pointer(Box::new(ParsedType::Char)),
            name_span: span(),
            name: "right".to_string(),
            init: None,
        }]),
        return_stmt(Expr::Binary {
            op: BinaryOp::Add,
            op_span: span(),
            left: Box::new(Expr::Variable {
                name: "left".to_string(),
                span: span(),
            }),
            right: Box::new(Expr::Variable {
                name: "right".to_string(),
                span: span(),
            }),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "invalid operands to binary operator '+'\n\
                     left operand has type 'char *'\n\
                     right operand has type 'char *'"
    );
}

#[test]
fn pointer_times_integer_error_uses_binary_operator_display() {
    let err = check_source_err("int main() { char *p = \"abc\"; return p * 2; }");

    assert_eq!(
        err.message,
        "cannot perform binary operation '*' on types 'char *' and 'int'"
    );
}

#[test]
fn pointer_unary_minus_error_uses_unary_operator_display() {
    let err = check_source_err("int main() { char *p = \"abc\"; return -p; }");

    assert_eq!(
        err.message,
        "cannot perform unary operation '-' on non-integer type 'char *'"
    );
}

#[test]
fn pointer_bitwise_not_error_uses_unary_operator_display() {
    let err = check_source_err("int main() { char *p = \"abc\"; return ~p; }");

    assert_eq!(
        err.message,
        "cannot perform unary operation '~' on non-integer type 'char *'"
    );
}

#[test]
fn rejects_assignment_between_different_pointer_types() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Pointer(Box::new(ParsedType::Char)),
            name_span: span(),
            name: "chars".to_string(),
            init: None,
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Pointer(Box::new(ParsedType::Int)),
            name_span: span(),
            name: "ints".to_string(),
            init: None,
        }]),
        Statement::ExprStatement(Expr::Assign {
            target: Box::new(Expr::Variable {
                name: "chars".to_string(),
                span: span(),
            }),
            op_span: span(),
            value: Box::new(Expr::Variable {
                name: "ints".to_string(),
                span: span(),
            }),
        }),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "cannot assign value of type 'int *' to variable of type 'char *'"
    );
}

#[test]
fn assignment_converts_the_value_and_preserves_the_target_lvalue() {
    let program = check_source("int main(void) { bool flag; flag = 256; return flag; }");
    let TypedStatement::ExprStatement(expr) = &first_typed_function(&program).body[1] else {
        panic!("expected expression statement");
    };
    let TypedExprKind::Assign { target, value, .. } = &expr.kind else {
        panic!("expected assignment");
    };
    assert!(matches!(target.kind, TypedExprKind::Variable { .. }));
    assert_eq!(value.ty, Type::Bool);
    let TypedExprKind::Cast { expr: inner, .. } = &value.kind else {
        panic!("expected conversion of the assigned value");
    };
    assert_eq!(inner.ty, Type::Int);
    assert!(matches!(
        inner.kind,
        TypedExprKind::IntLiteral { value: 256, .. }
    ));
}

#[test]
fn typed_char_compound_assignment_has_target_type() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Char,
            name_span: span(),
            name: "c".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::ExprStatement(Expr::CompoundAssign {
            target: Box::new(Expr::Variable {
                name: "c".to_string(),
                span: span(),
            }),
            op: BinaryOp::Add,
            op_span: span(),
            value: Box::new(Expr::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = statement_expr(&first_typed_function(&typed_program).body[1]);

    assert_eq!(expr.ty, Type::Char);
    assert!(matches!(expr.kind, TypedExprKind::CompoundAssign { .. }));
}

#[test]
fn typed_postfix_increment_preserves_postfix_kind() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::PostfixInc {
            expr: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            op_span: span(),
        }),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");

    let expr = typed_return_expr(&first_typed_function(&typed_program).body[1]);

    assert_eq!(expr.ty, Type::Int);
    assert!(matches!(expr.kind, TypedExprKind::PostfixInc { .. }));
}

#[test]
fn typed_call_converts_arguments_to_parameter_types_and_preserves_spans() {
    let source = "int f(char c, int n, bool flag);
                  int main(void) { return f(65, 7, 256); }";
    let program = check_source(source);
    let expr = typed_return_expr(&first_typed_function(&program).body[0]);
    let TypedExprKind::Call { args, .. } = &expr.kind else {
        panic!("expected call expression");
    };

    assert_eq!(expr.ty, Type::Int);
    assert_eq!(args.len(), 3);
    for (arg, ty, text) in [
        (&args[0], Type::Char, "65"),
        (&args[1], Type::Int, "7"),
        (&args[2], Type::Bool, "256"),
    ] {
        let span = arg.diagnostic_span();
        assert_eq!(&source[span.start..span.end], text);
        assert_eq!(arg.ty, ty, "argument {text}");
    }
    for (arg, original) in [(&args[0], 65), (&args[2], 256)] {
        let TypedExprKind::Cast { expr, .. } = &arg.kind else {
            panic!("expected an implicit conversion of {original}");
        };
        assert_eq!(expr.ty, Type::Int);
        assert!(matches!(expr.kind, TypedExprKind::IntLiteral { value, .. } if value == original));
    }
    assert!(matches!(
        args[1].kind,
        TypedExprKind::IntLiteral { value: 7, .. }
    ));
}

#[test]
fn rejects_assignment_expression_to_undeclared_local() {
    let program = main_program(vec![return_stmt(Expr::Assign {
        op_span: span(),
        target: Box::new(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
        value: Box::new(Expr::IntLiteral {
            value: 3,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    })]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared variable 'x'");
}

#[test]
fn rejects_assignment_to_non_lvalue_expression() {
    let op_span = span_from(10, 11);
    let program = main_program(vec![return_stmt(Expr::Assign {
        target: Box::new(Expr::Binary {
            op: BinaryOp::Add,
            op_span: span(),
            left: Box::new(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
            right: Box::new(Expr::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
        op_span,
        value: Box::new(Expr::IntLiteral {
            value: 3,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    })]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.span, op_span);
    assert_eq!(err.message, "cannot assign to non-lvalue expression");
}

#[test]
fn rejects_compound_assignment_to_non_lvalue_expression() {
    let op_span = span_from(10, 12);
    let program = main_program(vec![return_stmt(Expr::CompoundAssign {
        target: Box::new(Expr::Binary {
            op: BinaryOp::Add,
            op_span: span(),
            left: Box::new(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
            right: Box::new(Expr::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
        op: BinaryOp::Add,
        op_span,
        value: Box::new(Expr::IntLiteral {
            value: 3,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    })]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.span, op_span);
    assert_eq!(err.message, "cannot assign to non-lvalue expression");
}

#[test]
fn accepts_prefix_and_postfix_increment_decrement() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::ExprStatement(Expr::PrefixInc {
            expr: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            op_span: span(),
        }),
        Statement::ExprStatement(Expr::PostfixInc {
            expr: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            op_span: span(),
        }),
        Statement::ExprStatement(Expr::PrefixDec {
            expr: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            op_span: span(),
        }),
        return_stmt(Expr::PostfixDec {
            expr: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            op_span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn rejects_increment_of_non_lvalue_expression() {
    let op_span = span_from(10, 12);
    let program = main_program(vec![return_stmt(Expr::PostfixInc {
        expr: Box::new(Expr::Binary {
            op: BinaryOp::Add,
            op_span: span(),
            left: Box::new(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
            right: Box::new(Expr::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
        op_span,
    })]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.span, op_span);
    assert_eq!(err.message, "cannot assign to non-lvalue expression");
}

#[test]
fn accepts_initializer_using_earlier_local() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "y".to_string(),
            init: Some(Initializer::Expr(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            })),
        }]),
        return_stmt(Expr::Variable {
            name: "y".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_multiple_local_declarators_left_to_right() {
    let program = main_program(vec![
        Statement::Decl(vec![
            rivet::ast::LocalDecl {
                ty: ParsedType::Int,
                name_span: span(),
                name: "a".to_string(),
                init: Some(Initializer::Expr(Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })),
            },
            rivet::ast::LocalDecl {
                ty: ParsedType::Int,
                name_span: span(),
                name: "b".to_string(),
                init: Some(Initializer::Expr(Expr::Binary {
                    op: BinaryOp::Add,
                    op_span: span(),
                    left: Box::new(Expr::Variable {
                        name: "a".to_string(),
                        span: span(),
                    }),
                    right: Box::new(Expr::IntLiteral {
                        value: 1,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    }),
                })),
            },
        ]),
        return_stmt(Expr::Variable {
            name: "b".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_initializer_using_declared_name_itself() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            })),
        }]),
        return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_local_array_declaration_without_value_use() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Array {
                element: Box::new(ParsedType::Char),
                len: Some(Box::new(int_literal(3))),
            },
            name_span: span(),
            name: "buf".to_string(),
            init: None,
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn typed_array_variable_expression_decays_to_pointer_argument() {
    let program = program_with_functions(vec![
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "takes_char_pointer".to_string(),
            params: vec![param_with_span(
                ParsedType::Pointer(Box::new(ParsedType::Char)),
                "p",
                span(),
            )],
            body: vec![return_stmt(Expr::Unary {
                op: UnaryOp::Dereference,
                op_span: span(),
                expr: Box::new(Expr::Variable {
                    name: "p".to_string(),
                    span: span(),
                }),
            })],
        },
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "main".to_string(),
            params: vec![],
            body: vec![
                Statement::Decl(vec![rivet::ast::LocalDecl {
                    ty: ParsedType::Array {
                        element: Box::new(ParsedType::Char),
                        len: Some(Box::new(int_literal(3))),
                    },
                    name_span: span(),
                    name: "buf".to_string(),
                    init: None,
                }]),
                return_stmt(call_expr(
                    "takes_char_pointer",
                    vec![Expr::Variable {
                        name: "buf".to_string(),
                        span: span(),
                    }],
                )),
            ],
        },
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");
    let expr = typed_return_expr(&typed_function_at(&typed_program, 1).body[1]);
    let TypedExprKind::Call { args, .. } = &expr.kind else {
        panic!("expected call expression");
    };

    assert_eq!(args[0].ty, Type::Pointer(Box::new(Type::Char)));
    let TypedExprKind::ArrayToPointer { expr, .. } = &args[0].kind else {
        panic!("expected array-to-pointer conversion");
    };
    assert_eq!(
        expr.ty,
        Type::Array {
            element: Box::new(Type::Char),
            len: 3,
        }
    );
    assert!(matches!(
        expr.kind,
        TypedExprKind::Variable { ref name, .. } if name == "buf"
    ));
}

#[test]
fn typed_array_variable_expression_decays_to_pointer_initializer() {
    let typed_program = check_source("int main() { char buf[3]; char *p = buf; return *p; }");
    let main = typed_function_at(&typed_program, 0);

    let TypedStatement::Decl(decls) = &main.body[1] else {
        panic!("expected declaration statement");
    };
    let Some(TypedInitializer::Expr(init)) = &decls[0].init else {
        panic!("expected pointer initializer");
    };

    assert_eq!(init.ty, Type::Pointer(Box::new(Type::Char)));
    let TypedExprKind::ArrayToPointer { expr, .. } = &init.kind else {
        panic!("expected array-to-pointer conversion");
    };
    assert_eq!(
        expr.ty,
        Type::Array {
            element: Box::new(Type::Char),
            len: 3,
        }
    );
    assert!(matches!(
        expr.kind,
        TypedExprKind::Variable { ref name, .. } if name == "buf"
    ));
}

#[test]
fn typed_string_literal_has_raw_char_array_type() {
    let program = main_program(vec![
        Statement::ExprStatement(Expr::StringLiteral {
            bytes: b"abc".to_vec(),
            span: span(),
        }),
        return_stmt(int_literal(0)),
    ]);

    let typed_program = check(&program).expect("semantic check should succeed");
    let TypedStatement::ExprStatement(expr) = &first_typed_function(&typed_program).body[0] else {
        panic!("expected typed expression statement");
    };

    assert_eq!(expr.ty, Type::Pointer(Box::new(Type::Char)));
    let TypedExprKind::ArrayToPointer { expr, .. } = &expr.kind else {
        panic!("expected array-to-pointer conversion");
    };
    assert_eq!(
        expr.ty,
        Type::Array {
            element: Box::new(Type::Char),
            len: 4,
        }
    );
    assert!(matches!(
        expr.kind,
        TypedExprKind::StringLiteral { ref bytes, .. } if bytes == b"abc"
    ));
}

#[test]
fn sizeof_string_literal_uses_raw_array_type_without_decay() {
    let typed_program = check_source("int main() { (sizeof(\"abc\")); }");
    let expr = statement_expr(&first_typed_function(&typed_program).body[0]);

    assert_eq!(expr.ty, Type::UnsignedLong);
    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 4, .. }
    ));
}

#[test]
fn sizeof_adjacent_string_literals_uses_concatenated_array_size() {
    let typed_program = check_source("int main() { (sizeof(\"foo\" \"bar\")); }");
    let expr = statement_expr(&first_typed_function(&typed_program).body[0]);

    assert_eq!(expr.ty, Type::UnsignedLong);
    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 7, .. }
    ));
}

#[test]
fn typed_string_literal_decays_to_pointer_initializer() {
    let typed_program = check_source("int main() { char *p = \"abc\"; return *p; }");
    let main = typed_function_at(&typed_program, 0);

    let TypedStatement::Decl(decls) = &main.body[0] else {
        panic!("expected declaration statement");
    };
    let Some(TypedInitializer::Expr(init)) = &decls[0].init else {
        panic!("expected pointer initializer");
    };

    assert_eq!(init.ty, Type::Pointer(Box::new(Type::Char)));
    let TypedExprKind::ArrayToPointer { expr, .. } = &init.kind else {
        panic!("expected array-to-pointer conversion");
    };
    assert_eq!(
        expr.ty,
        Type::Array {
            element: Box::new(Type::Char),
            len: 4,
        }
    );
    assert!(matches!(
        expr.kind,
        TypedExprKind::StringLiteral { ref bytes, .. } if bytes == b"abc"
    ));
}

#[test]
fn string_literal_initializes_char_array_as_byte_list() {
    let typed_program = check_source("int main() { char buf[4] = \"abc\"; return buf[2]; }");
    let main = typed_function_at(&typed_program, 0);

    let TypedStatement::Decl(decls) = &main.body[0] else {
        panic!("expected declaration statement");
    };
    let Some(TypedInitializer::List(values)) = &decls[0].init else {
        panic!("expected array initializer list");
    };

    let actual: Vec<u64> = values
        .iter()
        .map(|value| {
            let TypedExprKind::IntLiteral { value, .. } = value.kind else {
                panic!("expected integer literal initializer");
            };
            value
        })
        .collect();

    assert_eq!(actual, vec![97, 98, 99, 0]);
}

#[test]
fn empty_string_literal_initializes_char_array_with_nul() {
    let typed_program = check_source("int main() { char buf[4] = \"\"; return buf[0]; }");
    let main = typed_function_at(&typed_program, 0);

    let TypedStatement::Decl(decls) = &main.body[0] else {
        panic!("expected declaration statement");
    };
    let Some(TypedInitializer::List(values)) = &decls[0].init else {
        panic!("expected array initializer list");
    };

    assert_eq!(values.len(), 1);
    assert!(matches!(
        values[0].kind,
        TypedExprKind::IntLiteral { value: 0, .. }
    ));
}

#[test]
fn string_literal_infers_char_array_size() {
    let typed_program = check_source("int main() { char buf[] = \"abc\"; return sizeof(buf); }");
    let main = typed_function_at(&typed_program, 0);

    let TypedStatement::Decl(decls) = &main.body[0] else {
        panic!("expected declaration statement");
    };

    assert_eq!(
        decls[0].ty,
        Type::Array {
            element: Box::new(Type::Char),
            len: 4,
        }
    );

    let Some(TypedInitializer::List(values)) = &decls[0].init else {
        panic!("expected array initializer list");
    };
    assert_eq!(values.len(), 4);
}

#[test]
fn empty_string_literal_infers_one_byte_char_array() {
    let typed_program = check_source("int main() { char buf[] = \"\"; return sizeof(buf); }");
    let main = typed_function_at(&typed_program, 0);

    let TypedStatement::Decl(decls) = &main.body[0] else {
        panic!("expected declaration statement");
    };

    assert_eq!(
        decls[0].ty,
        Type::Array {
            element: Box::new(Type::Char),
            len: 1,
        }
    );
}

#[test]
fn rejects_incomplete_array_without_string_literal_initializer() {
    let source = "int main() { char buf[]; return 0; }";
    let tokens = lex(source, DUMMY_FILE_ID).expect("lexing should succeed");
    let tokens = preprocess(tokens).expect("preprocessing should succeed");
    let program = parse(tokens).expect("parsing should succeed");
    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "array size must be specified or inferred from string literal initializer"
    );
}

#[test]
fn rejects_incomplete_array_with_initializer_list() {
    let source = "int main() { int nums[] = {1, 2}; return 0; }";
    let tokens = lex(source, DUMMY_FILE_ID).expect("lexing should succeed");
    let tokens = preprocess(tokens).expect("preprocessing should succeed");
    let program = parse(tokens).expect("parsing should succeed");
    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "array size must be specified or inferred from string literal initializer"
    );
}

#[test]
fn rejects_string_literal_initializer_that_does_not_fit_char_array() {
    let source = "int main() { char buf[3] = \"abc\"; return 0; }";
    let tokens = lex(source, DUMMY_FILE_ID).expect("lexing should succeed");
    let tokens = preprocess(tokens).expect("preprocessing should succeed");
    let program = parse(tokens).expect("parsing should succeed");
    let err = check(&program).expect_err("semantic check should fail");

    assert!(
        err.message
            .contains("string literal initializer has 4 bytes including NUL, but array")
    );
    assert!(err.message.contains("has length 3"));
}

#[test]
fn rejects_string_literal_initializer_for_incompatible_pointer_type() {
    let source = "int main() { int *p = \"abc\"; return 0; }";
    let tokens = lex(source, DUMMY_FILE_ID).expect("lexing should succeed");
    let tokens = preprocess(tokens).expect("preprocessing should succeed");
    let program = parse(tokens).expect("parsing should succeed");
    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "cannot assign value of type 'char *' to variable of type 'int *'"
    );
}

#[test]
fn typed_array_variable_expression_decays_to_pointer_binary_operand() {
    let typed_program = check_source("int main() { char buf[3]; char *p = buf; return p == buf; }");
    let main = typed_function_at(&typed_program, 0);

    let expr = typed_return_expr(&main.body[2]);
    let TypedExprKind::Binary { right, .. } = &expr.kind else {
        panic!("expected binary expression");
    };

    assert_eq!(right.ty, Type::Pointer(Box::new(Type::Char)));
    let TypedExprKind::ArrayToPointer { expr, .. } = &right.kind else {
        panic!("expected array-to-pointer conversion");
    };
    assert_eq!(
        expr.ty,
        Type::Array {
            element: Box::new(Type::Char),
            len: 3,
        }
    );
    assert!(matches!(
        expr.kind,
        TypedExprKind::Variable { ref name, .. } if name == "buf"
    ));
}

#[test]
fn accepts_local_array_initializer_list() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Array {
                element: Box::new(ParsedType::Char),
                len: Some(Box::new(int_literal(3))),
            },
            name_span: span(),
            name: "buf".to_string(),
            init: Some(Initializer::List(vec![
                Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
                Expr::IntLiteral {
                    value: 2,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
                Expr::IntLiteral {
                    value: 3,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
            ])),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_local_array_initializer_list_with_shorter_length() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Array {
                element: Box::new(ParsedType::Char),
                len: Some(Box::new(int_literal(3))),
            },
            name_span: span(),
            name: "buf".to_string(),
            init: Some(Initializer::List(vec![
                Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
                Expr::IntLiteral {
                    value: 2,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
            ])),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_empty_local_array_initializer_list() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Array {
                element: Box::new(ParsedType::Int),
                len: Some(Box::new(int_literal(2))),
            },
            name_span: span(),
            name: "nums".to_string(),
            init: Some(Initializer::List(vec![])),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn rejects_array_initializer_list_with_larger_length() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Array {
                element: Box::new(ParsedType::Char),
                len: Some(Box::new(int_literal(3))),
            },
            name_span: span(),
            name: "buf".to_string(),
            init: Some(Initializer::List(vec![
                Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
                Expr::IntLiteral {
                    value: 2,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
                Expr::IntLiteral {
                    value: 3,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
                Expr::IntLiteral {
                    value: 4,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
            ])),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "array initializer list must have <= '3' elements, has '4' elements"
    );
}

#[test]
fn rejects_array_initializer_expression() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Array {
                element: Box::new(ParsedType::Char),
                len: Some(Box::new(int_literal(3))),
            },
            name_span: span(),
            name: "buf".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "array must be initialized with list");
}

#[test]
fn rejects_scalar_initializer_list() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::List(vec![Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }])),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "cannot initialize scalar type 'int' with list");
}

#[test]
fn rejects_duplicate_local_declaration() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "duplicate local variable 'x'");
}

#[test]
fn rejects_assignment_to_undeclared_local() {
    let program = main_program(vec![
        Statement::ExprStatement(Expr::Assign {
            op_span: span(),
            target: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            value: Box::new(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared variable 'x'");
}

#[test]
fn rejects_returning_undeclared_local() {
    let program = main_program(vec![return_stmt(Expr::Variable {
        name: "x".to_string(),
        span: span(),
    })]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'x'");
}

#[test]
fn rejects_initializer_using_later_local() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "y".to_string(),
            init: Some(Initializer::Expr(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            })),
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::Variable {
            name: "y".to_string(),
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'x'");
}

#[test]
fn rejects_mixed_declaration_initializer_using_later_local() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::ExprStatement(Expr::Assign {
            op_span: span(),
            target: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            value: Box::new(Expr::Binary {
                op: BinaryOp::Add,
                op_span: span(),
                left: Box::new(Expr::Variable {
                    name: "x".to_string(),
                    span: span(),
                }),
                right: Box::new(Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
            }),
        }),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "y".to_string(),
            init: Some(Initializer::Expr(Expr::Variable {
                name: "z".to_string(),
                span: span(),
            })),
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "z".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::Variable {
            name: "y".to_string(),
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'z'");
}

#[test]
fn rejects_multiple_local_declarator_initializer_using_later_name() {
    let program = main_program(vec![
        Statement::Decl(vec![
            rivet::ast::LocalDecl {
                ty: ParsedType::Int,
                name_span: span(),
                name: "a".to_string(),
                init: Some(Initializer::Expr(Expr::Variable {
                    name: "b".to_string(),
                    span: span(),
                })),
            },
            rivet::ast::LocalDecl {
                ty: ParsedType::Int,
                name_span: span(),
                name: "b".to_string(),
                init: Some(Initializer::Expr(Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })),
            },
        ]),
        return_stmt(Expr::Variable {
            name: "a".to_string(),
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'b'");
}

#[test]
fn rejects_undeclared_local_inside_nested_expression() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::Binary {
            op: BinaryOp::Multiply,
            op_span: span(),
            left: Box::new(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
            right: Box::new(Expr::Variable {
                name: "y".to_string(),
                span: span(),
            }),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'y'");
}

#[test]
fn accepts_char_function_return_used_as_char_initializer() {
    let program = program_with_functions(vec![
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Char,
            name_span: span(),
            name: "id".to_string(),
            params: vec![param_with_span(ParsedType::Char, "x", span())],
            body: vec![return_stmt(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            })],
        },
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "main".to_string(),
            params: vec![param_with_span(ParsedType::Char, "c", span())],
            body: vec![
                Statement::Decl(vec![rivet::ast::LocalDecl {
                    ty: ParsedType::Char,
                    name_span: span(),
                    name: "result".to_string(),
                    init: Some(Initializer::Expr(call_expr(
                        "id",
                        vec![Expr::Variable {
                            name: "c".to_string(),
                            span: span(),
                        }],
                    ))),
                }]),
                return_stmt(Expr::IntLiteral {
                    value: 0,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
            ],
        },
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_char_initializer_from_int_literal() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Char,
            name_span: span(),
            name: "c".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_char_initializer_from_int_expression() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Char,
            name_span: span(),
            name: "c".to_string(),
            init: Some(Initializer::Expr(Expr::Binary {
                op: BinaryOp::Add,
                op_span: span(),
                left: Box::new(Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
                right: Box::new(Expr::IntLiteral {
                    value: 2,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
            })),
        }]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_char_assignment_from_int_expression() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Char,
            name_span: span(),
            name: "c".to_string(),
            init: None,
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "i".to_string(),
            init: None,
        }]),
        Statement::ExprStatement(Expr::Assign {
            op_span: span(),
            target: Box::new(Expr::Variable {
                name: "c".to_string(),
                span: span(),
            }),
            value: Box::new(Expr::Variable {
                name: "i".to_string(),
                span: span(),
            }),
        }),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_int_initializer_from_char_expression() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Char,
            name_span: span(),
            name: "c".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 65,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "i".to_string(),
            init: Some(Initializer::Expr(Expr::Variable {
                name: "c".to_string(),
                span: span(),
            })),
        }]),
        return_stmt(Expr::Variable {
            name: "i".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_char_argument_from_int_expression() {
    let program = program_with_functions(vec![
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "takes_char".to_string(),
            params: vec![param_with_span(ParsedType::Char, "x", span())],
            body: vec![return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })],
        },
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "main".to_string(),
            params: vec![],
            body: vec![
                Statement::Decl(vec![rivet::ast::LocalDecl {
                    ty: ParsedType::Int,
                    name_span: span(),
                    name: "i".to_string(),
                    init: None,
                }]),
                return_stmt(call_expr(
                    "takes_char",
                    vec![Expr::Variable {
                        name: "i".to_string(),
                        span: span(),
                    }],
                )),
            ],
        },
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_int_argument_from_char_expression() {
    let program = program_with_functions(vec![
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "takes_int".to_string(),
            params: vec![param_with_span(ParsedType::Int, "x", span())],
            body: vec![return_stmt(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            })],
        },
        FunctionDef {
            linkage: rivet::ast::Linkage::External,
            return_type: ParsedType::Int,
            name_span: span(),
            name: "main".to_string(),
            params: vec![],
            body: vec![
                Statement::Decl(vec![rivet::ast::LocalDecl {
                    ty: ParsedType::Char,
                    name_span: span(),
                    name: "c".to_string(),
                    init: Some(Initializer::Expr(Expr::IntLiteral {
                        value: 65,
                        suffix: IntLiteralSuffix::None,
                        base: IntLiteralBase::Decimal,
                        span: span(),
                    })),
                }]),
                return_stmt(call_expr(
                    "takes_int",
                    vec![Expr::Variable {
                        name: "c".to_string(),
                        span: span(),
                    }],
                )),
            ],
        },
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_char_return_from_int_expression() {
    let program = program_with_functions(vec![FunctionDef {
        linkage: rivet::ast::Linkage::External,
        return_type: ParsedType::Char,
        name_span: span(),
        name: "main".to_string(),
        params: vec![],
        body: vec![return_stmt(Expr::Binary {
            op: BinaryOp::Add,
            op_span: span(),
            left: Box::new(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
            right: Box::new(Expr::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        })],
    }]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_int_return_from_char_expression() {
    let program = program_with_functions(vec![FunctionDef {
        linkage: rivet::ast::Linkage::External,
        return_type: ParsedType::Int,
        name_span: span(),
        name: "main".to_string(),
        params: vec![param_with_span(ParsedType::Char, "c", span())],
        body: vec![return_stmt(Expr::Variable {
            name: "c".to_string(),
            span: span(),
        })],
    }]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_binary_expression_between_char_and_int() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Char,
            name_span: span(),
            name: "c".to_string(),
            init: None,
        }]),
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "i".to_string(),
            init: None,
        }]),
        return_stmt(Expr::Binary {
            op: BinaryOp::Add,
            op_span: span(),
            left: Box::new(Expr::Variable {
                name: "c".to_string(),
                span: span(),
            }),
            right: Box::new(Expr::Variable {
                name: "i".to_string(),
                span: span(),
            }),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_block_using_outer_local() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::Block(vec![return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        })]),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn rejects_use_of_local_after_block_scope_ends() {
    let program = main_program(vec![
        Statement::Block(vec![Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }])]),
        return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'x'");
}

#[test]
fn accepts_shadowing_in_inner_block() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::Block(vec![
            Statement::Decl(vec![rivet::ast::LocalDecl {
                ty: ParsedType::Int,
                name_span: span(),
                name: "x".to_string(),
                init: Some(Initializer::Expr(Expr::IntLiteral {
                    value: 2,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })),
            }]),
            return_stmt(Expr::Variable {
                name: "x".to_string(),
                span: span(),
            }),
        ]),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn rejects_duplicate_local_in_same_block() {
    let program = main_program(vec![
        Statement::Block(vec![
            Statement::Decl(vec![rivet::ast::LocalDecl {
                ty: ParsedType::Int,
                name_span: span(),
                name: "x".to_string(),
                init: Some(Initializer::Expr(Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })),
            }]),
            Statement::Decl(vec![rivet::ast::LocalDecl {
                ty: ParsedType::Int,
                name_span: span(),
                name: "x".to_string(),
                init: Some(Initializer::Expr(Expr::IntLiteral {
                    value: 2,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                })),
            }]),
        ]),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "duplicate local variable 'x'");
}

#[test]
fn accepts_if_else_with_locals_in_branches() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::If {
            cond: Expr::Binary {
                op: BinaryOp::Less,
                op_span: span(),
                left: Box::new(Expr::Variable {
                    name: "x".to_string(),
                    span: span(),
                }),
                right: Box::new(Expr::IntLiteral {
                    value: 2,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                }),
            },
            then_branch: Box::new(Statement::Block(vec![
                Statement::Decl(vec![rivet::ast::LocalDecl {
                    ty: ParsedType::Int,
                    name_span: span(),
                    name: "y".to_string(),
                    init: Some(Initializer::Expr(Expr::Variable {
                        name: "x".to_string(),
                        span: span(),
                    })),
                }]),
                return_stmt(Expr::Variable {
                    name: "y".to_string(),
                    span: span(),
                }),
            ])),
            else_branch: Some(Box::new(Statement::Block(vec![
                Statement::Decl(vec![rivet::ast::LocalDecl {
                    ty: ParsedType::Int,
                    name_span: span(),
                    name: "z".to_string(),
                    init: Some(Initializer::Expr(Expr::Variable {
                        name: "x".to_string(),
                        span: span(),
                    })),
                }]),
                return_stmt(Expr::Variable {
                    name: "z".to_string(),
                    span: span(),
                }),
            ]))),
        },
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_while_with_local_condition_and_body() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            ty: ParsedType::Int,
            name_span: span(),
            name: "x".to_string(),
            init: Some(Initializer::Expr(Expr::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        }]),
        Statement::While {
            cond: Expr::Variable {
                name: "x".to_string(),
                span: span(),
            },
            body: Box::new(Statement::Block(vec![Statement::ExprStatement(
                Expr::Assign {
                    op_span: span(),
                    target: Box::new(Expr::Variable {
                        name: "x".to_string(),
                        span: span(),
                    }),
                    value: Box::new(Expr::Binary {
                        op: BinaryOp::Subtract,
                        op_span: span(),
                        left: Box::new(Expr::Variable {
                            name: "x".to_string(),
                            span: span(),
                        }),
                        right: Box::new(Expr::IntLiteral {
                            value: 1,
                            suffix: IntLiteralSuffix::None,
                            base: IntLiteralBase::Decimal,
                            span: span(),
                        }),
                    }),
                },
            )])),
        },
        return_stmt(Expr::Variable {
            name: "x".to_string(),
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_break_and_continue_inside_loop() {
    let program = main_program(vec![
        Statement::While {
            cond: Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            },
            body: Box::new(Statement::Block(vec![
                Statement::Continue { span: span() },
                Statement::Break { span: span() },
            ])),
        },
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn resolves_switch_condition_and_folds_case_value() {
    let typed_program =
        check_source("int main() { switch (2) { case 1 + 2 * 3: return 7; default: return 0; } }");
    let function = first_typed_function(&typed_program);
    let TypedStatement::Switch { cond, body, .. } = &function.body[0] else {
        panic!("expected typed switch statement");
    };

    assert_eq!(cond.ty, Type::Int);

    let TypedStatement::Block(statements) = body.as_ref() else {
        panic!("expected typed switch block");
    };
    let TypedStatement::Case { value, body, .. } = &statements[0] else {
        panic!("expected typed case label");
    };

    assert_eq!(*value, 7);
    assert!(matches!(body.as_ref(), TypedStatement::Return(_)));
    assert!(matches!(statements[1], TypedStatement::Default { .. }));
}

#[test]
fn rejects_duplicate_case_values_after_constant_evaluation() {
    let err =
        check_source_err("int main() { switch (0) { case 3: return 1; case 1 + 2: return 2; } }");

    assert_eq!(err.message, "duplicate case value '3'");
}

#[test]
fn rejects_duplicate_default_labels() {
    let err =
        check_source_err("int main() { switch (0) { default: return 1; default: return 2; } }");

    assert_eq!(err.message, "duplicate default label");
}

#[test]
fn accepts_break_inside_switch() {
    check_source("int main() { switch (0) { default: break; } return 0; }");
}

#[test]
fn rejects_switch_with_non_integer_condition() {
    let source = "int main() { int value = 0; switch (&value) { default: return 0; } }";
    let err = check_source_err(source);
    let condition_start = source
        .find("&value")
        .expect("source should contain switch condition");

    assert_eq!(
        err.message,
        "switch condition must be integer type, found 'int *'"
    );
    assert_eq!(err.span.file_id, DUMMY_FILE_ID);
    assert_eq!(err.span.start, condition_start);
    assert_eq!(err.span.end, condition_start + 1);
}

#[test]
fn rejects_case_label_outside_switch() {
    let err = check_source_err("int main() { case 1: return 0; }");

    assert_eq!(
        err.message,
        "cannot declare 'case' outside of 'switch' context"
    );
}

#[test]
fn rejects_default_label_outside_switch() {
    let err = check_source_err("int main() { default: return 0; }");

    assert_eq!(
        err.message,
        "cannot declare 'default' outside of 'switch' context"
    );
}

#[test]
fn rejects_non_constant_case_value() {
    let source = "int main() { int value = 1; switch (value) { case value: return 0; } }";
    let err = check_source_err(source);
    let start = source.find("value:").unwrap();

    assert_eq!(
        err.message,
        "expression is not an integer constant expression"
    );
    assert_eq!(err.span, span_from(start, start + "value".len()));
}

#[test]
fn nested_switches_have_independent_labels() {
    check_source(
        "int main() { switch (0) { case 1: switch (0) { case 1: return 1; default: return 2; } default: return 0; } }",
    );
}

#[test]
fn accepts_case_label_inside_nested_statement_of_switch() {
    check_source("int main() { switch (0) { { case 1: return 1; } default: return 0; } }");
}

#[test]
fn accepts_enum_and_negative_case_values() {
    check_source(
        "enum Sign { Negative = -1 }; int main() { enum Sign sign = Negative; switch (sign) { case Negative: return 1; case -2: return 2; default: return 0; } }",
    );
}

#[test]
fn rejects_continue_inside_switch_without_loop() {
    let err = check_source_err("int main() { switch (0) { default: continue; } }");

    assert_eq!(err.message, "cannot use 'continue' outside of a loop");
}

#[test]
fn accepts_continue_inside_switch_nested_in_loop() {
    check_source("int main() { while (1) { switch (0) { default: continue; } } return 0; }");
}

#[test]
fn rejects_case_values_equal_after_controlling_type_conversion() {
    let err = check_source_err(
        "int main() { unsigned int value = 0; switch (value) { case -1: return 1; case 4294967295U: return 2; } }",
    );

    assert!(
        err.message.contains("duplicate case value"),
        "unexpected error: {}",
        err.message
    );
}

#[test]
fn accepts_break_and_continue_inside_do_while_loop() {
    let program = main_program(vec![
        Statement::DoWhile {
            body: Box::new(Statement::Block(vec![
                Statement::Continue { span: span() },
                Statement::Break { span: span() },
            ])),
            cond: Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            },
        },
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_break_inside_nested_if_in_loop() {
    let program = main_program(vec![
        Statement::While {
            cond: Expr::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            },
            body: Box::new(Statement::If {
                cond: Expr::IntLiteral {
                    value: 1,
                    suffix: IntLiteralSuffix::None,
                    base: IntLiteralBase::Decimal,
                    span: span(),
                },
                then_branch: Box::new(Statement::Break { span: span() }),
                else_branch: None,
            }),
        },
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn rejects_break_outside_loop() {
    let program = main_program(vec![Statement::Break { span: span() }]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "cannot use 'break' outside of a loop or switch"
    );
}

#[test]
fn rejects_continue_outside_loop() {
    let program = main_program(vec![Statement::Continue { span: span() }]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "cannot use 'continue' outside of a loop");
}

#[test]
fn rejects_while_condition_using_undeclared_local() {
    let program = main_program(vec![
        Statement::While {
            cond: Expr::Variable {
                name: "x".to_string(),
                span: span(),
            },
            body: Box::new(return_stmt(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            })),
        },
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'x'");
}

#[test]
fn rejects_do_while_condition_using_undeclared_local() {
    let program = main_program(vec![
        Statement::DoWhile {
            body: Box::new(Statement::Empty),
            cond: Expr::Variable {
                name: "x".to_string(),
                span: span(),
            },
        },
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "undeclared identifier 'x'");
}

#[test]
fn rejects_indexing_non_array_non_pointer() {
    let program = main_program(vec![return_stmt(Expr::Index {
        base: Box::new(Expr::IntLiteral {
            value: 42,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
        index: Box::new(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
        span: span(),
    })]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "cannot index expression of type 'int'");
}

#[test]
fn rejects_non_integer_array_index() {
    let program = program_with_functions(vec![FunctionDef {
        linkage: rivet::ast::Linkage::External,
        name: "main".to_string(),
        name_span: span(),
        return_type: ParsedType::Int,
        params: vec![],
        body: vec![
            Statement::Decl(vec![rivet::ast::LocalDecl {
                name: "buf".to_string(),
                name_span: span(),
                ty: ParsedType::Array {
                    element: Box::new(ParsedType::Char),
                    len: Some(Box::new(int_literal(3))),
                },
                init: None,
            }]),
            Statement::Decl(vec![rivet::ast::LocalDecl {
                name: "p".to_string(),
                name_span: span(),
                ty: ParsedType::Pointer(Box::new(ParsedType::Int)),
                init: None,
            }]),
            return_stmt(Expr::Index {
                base: Box::new(Expr::Variable {
                    name: "buf".to_string(),
                    span: span(),
                }),
                index: Box::new(Expr::Variable {
                    name: "p".to_string(),
                    span: span(),
                }),
                span: span(),
            }),
        ],
    }]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "array index must be integer type, found 'int *'"
    );
}

#[test]
fn rejects_assigning_to_array_variable() {
    let program = main_program(vec![
        Statement::Decl(vec![rivet::ast::LocalDecl {
            name: "buf".to_string(),
            ty: ParsedType::Array {
                element: Box::new(ParsedType::Char),
                len: Some(Box::new(int_literal(3))),
            },
            init: None,
            name_span: span(),
        }]),
        Statement::ExprStatement(Expr::Assign {
            target: Box::new(Expr::Variable {
                name: "buf".to_string(),
                span: span(),
            }),
            op_span: span(),
            value: Box::new(Expr::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
        return_stmt(Expr::IntLiteral {
            value: 0,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    ]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(err.message, "cannot assign to array expression");
}

#[test]
fn typed_integer_literal_suffixes_choose_literal_type() {
    let cases = [
        (IntLiteralSuffix::None, Type::Int),
        (IntLiteralSuffix::Unsigned, Type::UnsignedInt),
        (IntLiteralSuffix::Long, Type::Long),
        (IntLiteralSuffix::UnsignedLong, Type::UnsignedLong),
    ];

    for (suffix, expected_ty) in cases {
        let program = main_program(vec![Statement::ExprStatement(Expr::IntLiteral {
            value: 1,
            suffix,
            base: IntLiteralBase::Decimal,
            span: span(),
        })]);

        let typed_program = check(&program).expect("semantic check should succeed");
        let expr = statement_expr(&first_typed_function(&typed_program).body[0]);

        assert_eq!(expr.ty, expected_ty);
    }
}

#[test]
fn accepts_integer_literal_suffix_boundary_values() {
    let cases = [
        (i32::MAX as u64, IntLiteralSuffix::None),
        (u64::from(u32::MAX), IntLiteralSuffix::Unsigned),
        (i32::MAX as u64, IntLiteralSuffix::Long),
        (u64::from(u32::MAX), IntLiteralSuffix::UnsignedLong),
    ];

    for (value, suffix) in cases {
        let program = main_program(vec![return_stmt(Expr::IntLiteral {
            value,
            suffix,
            base: IntLiteralBase::Decimal,
            span: span(),
        })]);

        check(&program).expect("semantic check should succeed");
    }
}

#[test]
fn rejects_integer_literals_that_do_not_fit_suffix_type() {
    let cases = [
        (
            (i32::MAX as u64) + 1,
            IntLiteralSuffix::None,
            "integer literal '2147483648' is too large for type 'int'",
        ),
        (
            u64::from(u32::MAX) + 1,
            IntLiteralSuffix::Unsigned,
            "integer literal '4294967296' is too large for type 'unsigned int'",
        ),
        (
            (i32::MAX as u64) + 1,
            IntLiteralSuffix::Long,
            "integer literal '2147483648' is too large for type 'long'",
        ),
        (
            u64::from(u32::MAX) + 1,
            IntLiteralSuffix::UnsignedLong,
            "integer literal '4294967296' is too large for type 'unsigned long'",
        ),
    ];

    for (value, suffix, expected_message) in cases {
        let program = main_program(vec![return_stmt(Expr::IntLiteral {
            value,
            suffix,
            base: IntLiteralBase::Decimal,
            span: span(),
        })]);

        let err = check(&program).expect_err("semantic check should fail");

        assert_eq!(err.message, expected_message);
    }
}

#[test]
fn typed_unsuffixed_hex_literals_use_hex_candidate_types() {
    let cases = [
        (0x7fff_ffff, Type::Int),
        (0x8000_0000, Type::UnsignedInt),
        (0xffff_ffff, Type::UnsignedInt),
    ];

    for (value, expected_ty) in cases {
        let program = main_program(vec![Statement::ExprStatement(Expr::IntLiteral {
            value,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Hex,
            span: span(),
        })]);

        let typed_program = check(&program).expect("semantic check should succeed");
        let expr = statement_expr(&first_typed_function(&typed_program).body[0]);

        assert_eq!(expr.ty, expected_ty);
    }
}

#[test]
fn rejects_unsuffixed_hex_literals_that_do_not_fit_current_integer_types() {
    let program = main_program(vec![return_stmt(Expr::IntLiteral {
        value: u64::from(u32::MAX) + 1,
        suffix: IntLiteralSuffix::None,
        base: IntLiteralBase::Hex,
        span: span(),
    })]);

    let err = check(&program).expect_err("semantic check should fail");

    assert_eq!(
        err.message,
        "integer literal '4294967296' is too large for type 'int'"
    );
}

#[test]
fn typed_scalar_cast_has_target_type() {
    let program = main_program(vec![Statement::ExprStatement(Expr::Cast {
        ty: ParsedType::UnsignedLong,
        span: span(),
        expr: Box::new(Expr::IntLiteral {
            value: 1,
            suffix: IntLiteralSuffix::None,
            base: IntLiteralBase::Decimal,
            span: span(),
        }),
    })]);

    let typed_program = check(&program).expect("semantic check should succeed");
    let expr = statement_expr(&first_typed_function(&typed_program).body[0]);

    assert_eq!(expr.ty, Type::UnsignedLong);

    let TypedExprKind::Cast { expr: inner, .. } = &expr.kind else {
        panic!("expected typed cast expression");
    };

    assert_eq!(inner.ty, Type::Int);
}

#[test]
fn sizeof_type_folds_to_unsigned_long_literal() {
    let program = main_program(vec![Statement::ExprStatement(Expr::SizeOfType {
        ty: ParsedType::Int,
        span: span(),
    })]);

    let typed_program = check(&program).expect("semantic check should succeed");
    let expr = statement_expr(&first_typed_function(&typed_program).body[0]);

    assert_eq!(expr.ty, Type::UnsignedLong);
    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 4, .. }
    ));
}

#[test]
fn sizeof_pointer_type_folds_to_unsigned_long_literal() {
    let program = main_program(vec![Statement::ExprStatement(Expr::SizeOfType {
        ty: ParsedType::Pointer(Box::new(ParsedType::Char)),
        span: span(),
    })]);

    let typed_program = check(&program).expect("semantic check should succeed");
    let expr = statement_expr(&first_typed_function(&typed_program).body[0]);

    assert_eq!(expr.ty, Type::UnsignedLong);
    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 4, .. }
    ));
}

#[test]
fn sizeof_expression_uses_raw_array_type_without_decay() {
    let typed_program = check_source("int main() { int nums[3]; (sizeof(nums)); }");
    let expr = statement_expr(&first_typed_function(&typed_program).body[1]);

    assert_eq!(expr.ty, Type::UnsignedLong);
    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 12, .. }
    ));
}

#[test]
fn sizeof_pointer_dereference_uses_pointee_type() {
    let typed_program = check_source("int main() { char *p; (sizeof(*p)); }");
    let expr = statement_expr(&first_typed_function(&typed_program).body[1]);

    assert_eq!(expr.ty, Type::UnsignedLong);
    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 1, .. }
    ));
}

#[test]
fn accepts_casts_between_integer_types() {
    let program = main_program(vec![return_stmt(Expr::Cast {
        ty: ParsedType::UnsignedChar,
        span: span(),
        expr: Box::new(Expr::Cast {
            ty: ParsedType::SignedChar,
            span: span(),
            expr: Box::new(Expr::IntLiteral {
                value: 255,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
                span: span(),
            }),
        }),
    })]);

    check(&program).expect("semantic check should succeed");
}

#[test]
fn accepts_explicit_pointer_to_integer_cast() {
    check_source("int main() { char *p = \"abc\"; return (unsigned long)p != 0; }");
}

#[test]
fn accepts_explicit_integer_to_pointer_cast() {
    check_source("int main() { unsigned long x = 0; char *p = (char *)x; return p == 0; }");
}

#[test]
fn accepts_explicit_pointer_to_pointer_cast_between_different_object_pointers() {
    check_source("int main() { int x = 0; int *ip = &x; char *cp = (char *)ip; return cp != 0; }");
}

#[test]
fn still_rejects_implicit_pointer_to_integer_assignment() {
    let err = check_source_err("int main() { char *p = \"abc\"; unsigned long x = p; return 0; }");

    assert_eq!(
        err.message,
        "cannot assign value of type 'char *' to variable of type 'unsigned long'"
    );
}

#[test]
fn still_rejects_implicit_nonzero_integer_to_pointer_assignment() {
    let err = check_source_err("int main() { char *p = 123; return 0; }");

    assert_eq!(
        err.message,
        "cannot assign value of type 'int' to variable of type 'char *'"
    );
}

#[test]
fn accepts_relational_comparison_between_compatible_pointers() {
    let typed_program = check_source("int main() { char buf[2]; return &buf[1] > &buf[0]; }");
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[1]);

    let TypedExprKind::Binary { operand_ty, .. } = &expr.kind else {
        panic!("expected binary expression");
    };

    assert_eq!(expr.ty, Type::Int);
    assert_eq!(*operand_ty, Type::Pointer(Box::new(Type::Char)));
}

#[test]
fn accepts_relational_comparison_between_void_and_object_pointers() {
    check_source("int main() { char c; char *p = &c; void *v = p; return v >= p; }");
    check_source("int main() { char c; char *p = &c; void *v = p; return p <= v; }");
}

#[test]
fn rejects_relational_comparison_between_incompatible_pointer_types() {
    let err = check_source_err("int main() { char c; int i; return &c < &i; }");

    assert_eq!(
        err.message,
        "invalid operands to binary operator '<'\n\
         left operand has type 'char *'\n\
         right operand has type 'int *'"
    );
}

#[test]
fn accepts_logical_operators_with_pointer_operands() {
    let typed_program = check_source("int main() { char *p = \"abc\"; return 1 && p; }");
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[1]);

    assert_eq!(expr.ty, Type::Int);
    assert!(matches!(expr.kind, TypedExprKind::Binary { .. }));

    check_source("int main() { char *p = \"abc\"; return p || 0; }");
    check_source("int main() { char *p = 0; return p && p; }");
}

#[test]
fn direct_struct_member_access_resolves_field_type_and_offset() {
    let typed_program =
        check_source("int main() { struct { char tag; int value; } item; return item.value; }");
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[1]);

    let TypedExprKind::LvalueToRvalue { expr: member, .. } = &expr.kind else {
        panic!("expected member access to decay through lvalue-to-rvalue");
    };
    let TypedExprKind::Member {
        access,
        field,
        offset,
        ..
    } = &member.kind
    else {
        panic!("expected typed member expression");
    };

    assert_eq!(expr.ty, Type::Int);
    assert_eq!(member.ty, Type::Int);
    assert_eq!(*access, MemberAccessKind::Direct);
    assert_eq!(field, "value");
    assert_eq!(*offset, 4);
}

#[test]
fn pointer_struct_member_access_resolves_field_type_and_offset() {
    let typed_program = check_source(
        "typedef struct { char *ptr; unsigned long num_left; } Ctx; int main() { Ctx ctx; Ctx *p = &ctx; p->num_left; }",
    );
    let expr = statement_expr(&first_typed_function(&typed_program).body[2]);

    let TypedExprKind::LvalueToRvalue { expr: member, .. } = &expr.kind else {
        panic!("expected member access to decay through lvalue-to-rvalue");
    };
    let TypedExprKind::Member {
        access,
        field,
        offset,
        ..
    } = &member.kind
    else {
        panic!("expected typed member expression");
    };

    assert_eq!(expr.ty, Type::UnsignedLong);
    assert_eq!(member.ty, Type::UnsignedLong);
    assert_eq!(*access, MemberAccessKind::Pointer);
    assert_eq!(field, "num_left");
    assert_eq!(*offset, 4);
}

#[test]
fn struct_member_access_is_assignable_lvalue() {
    let typed_program =
        check_source("int main() { struct { int x; char y; } item; item.x = 7; return item.x; }");
    let expr_statement = &first_typed_function(&typed_program).body[1];
    let TypedStatement::ExprStatement(expr) = expr_statement else {
        panic!("expected expression statement");
    };
    let TypedExprKind::Assign { target, .. } = &expr.kind else {
        panic!("expected assignment");
    };

    assert!(matches!(
        target.kind,
        TypedExprKind::Member {
            access: MemberAccessKind::Direct,
            ..
        }
    ));
}

#[test]
fn pointer_struct_member_access_is_assignable_lvalue() {
    let typed_program = check_source(
        "typedef struct { int x; char y; } Item; int main() { Item item; Item *p = &item; p->y = 9; return p->y; }",
    );
    let expr_statement = &first_typed_function(&typed_program).body[2];
    let TypedStatement::ExprStatement(expr) = expr_statement else {
        panic!("expected expression statement");
    };
    let TypedExprKind::Assign { target, .. } = &expr.kind else {
        panic!("expected assignment");
    };

    assert!(matches!(
        target.kind,
        TypedExprKind::Member {
            access: MemberAccessKind::Pointer,
            ..
        }
    ));
}

#[test]
fn accepts_pointer_to_opaque_tagged_struct_typedef() {
    check_source("typedef struct FILE FILE; FILE *file; int main() { return file != 0; }");
}

#[test]
fn accepts_opaque_tagged_struct_pointer_as_void_pointer_argument() {
    check_source(
        "typedef struct FILE FILE; int takes_void(void *p) { return p != 0; } FILE *file; int main() { return takes_void(file); }",
    );
}

#[test]
fn rejects_direct_object_of_incomplete_tagged_struct_typedef() {
    let err = check_source_err("typedef struct FILE FILE; FILE file; int main() { return 0; }");

    assert_eq!(err.message, "'struct FILE' type is not an object type");
}

#[test]
fn complete_and_incomplete_structs_have_no_integer_properties() {
    let program =
        check_source("struct Point *p; struct { int x; } value; int main() { return 0; }");
    let [
        TypedExternalDecl::Global(pointer),
        TypedExternalDecl::Global(value),
        ..,
    ] = program.declarations.as_slice()
    else {
        panic!("expected two globals");
    };
    for ty in [pointer.ty.pointee().unwrap(), &value.ty] {
        assert!(matches!(ty, Type::Struct(_)));
        assert_eq!(ty.integer_properties(), None);
        assert!(!ty.is_integer());
        assert!(!ty.is_unsigned_integer());
        assert_eq!(ty.promoted(), None);
    }
}

#[test]
fn struct_layout_accounts_for_array_size_and_field_alignment() {
    let program = check_source(
        "struct Record { char bytes[5]; int value; } record;
         int main() { return sizeof(struct Record); }",
    );
    let TypedExternalDecl::Global(record) = &program.declarations[0] else {
        panic!("expected global record");
    };
    assert_eq!(program.types.align(&record.ty), 4);
    assert_eq!(
        program.types.field_info(&record.ty, "value"),
        Some((Type::Int, 8))
    );
    let size = typed_return_expr(&first_typed_function(&program).body[0]);
    assert_eq!(size.eval_integer_constant_expr(), Ok(12));
}

#[test]
fn resolves_later_reference_to_completed_struct_tag() {
    let typed_program = check_source(
        "struct Point { char tag; int value; } first; struct Point second; int main() { return second.value; }",
    );
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);

    let TypedExprKind::LvalueToRvalue { expr: member, .. } = &expr.kind else {
        panic!("expected member access to decay through lvalue-to-rvalue");
    };
    let TypedExprKind::Member {
        access,
        field,
        offset,
        ..
    } = &member.kind
    else {
        panic!("expected typed member expression");
    };

    assert_eq!(expr.ty, Type::Int);
    assert_eq!(member.ty, Type::Int);
    assert_eq!(*access, MemberAccessKind::Direct);
    assert_eq!(field, "value");
    assert_eq!(*offset, 4);
}

#[test]
fn resolves_standalone_completed_struct_tag_for_pointer_member_access() {
    let typed_program = check_source(
        "struct Item { int x; char y; }; int main() { struct Item item; struct Item *p = &item; p->x = 30; return p->x; }",
    );
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[3]);

    let TypedExprKind::LvalueToRvalue { expr: member, .. } = &expr.kind else {
        panic!("expected member access to decay through lvalue-to-rvalue");
    };
    let TypedExprKind::Member {
        access,
        field,
        offset,
        ..
    } = &member.kind
    else {
        panic!("expected typed member expression");
    };

    assert_eq!(expr.ty, Type::Int);
    assert_eq!(member.ty, Type::Int);
    assert_eq!(*access, MemberAccessKind::Pointer);
    assert_eq!(field, "x");
    assert_eq!(*offset, 0);
}

#[test]
fn rejects_duplicate_struct_tag_definition() {
    let err = check_source_err(
        "struct Point { int x; } first; struct Point { int y; } second; int main() { return 0; }",
    );

    assert_eq!(err.message, "redefinition of struct 'Point'");
}

#[test]
fn rejects_direct_member_access_on_non_struct_type() {
    let err = check_source_err("int main() { int x; return x.value; }");

    assert_eq!(err.message, "type 'int' has no field named 'value'");
}

#[test]
fn rejects_pointer_member_access_on_non_pointer_type() {
    let err = check_source_err("int main() { int x; return x->value; }");

    assert_eq!(
        err.message,
        "cannot access field 'value' through non-pointer type 'int'"
    );
}

#[test]
fn rejects_pointer_member_access_through_pointer_to_non_struct_type() {
    let err = check_source_err("int main() { int x; int *p = &x; return p->value; }");

    assert_eq!(
        err.message,
        "cannot access field 'value' through pointer to non-struct type 'int'"
    );
}

#[test]
fn rejects_unknown_struct_member_name() {
    let err = check_source_err("int main() { struct { int x; } item; return item.y; }");

    assert!(err.message.starts_with("type 'struct"));
    assert!(err.message.ends_with("has no field named 'y'"));
}

#[test]
fn resolves_file_scope_enum_constants() {
    let typed_program =
        check_source("enum { A, B = 4, C } value; int main() { return A + B + C; }");
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);

    assert_eq!(expr.ty, Type::Int);
}

#[test]
fn enum_constant_expression_can_reference_prior_enumerator() {
    let typed_program = check_source("enum { A = 1, B = A + 2 } value; int main() { return B; }");
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);

    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 3, .. }
    ));
}

#[test]
fn enum_constant_expression_supports_bitwise_ops() {
    let typed_program = check_source(
        "enum { Read = 1, Write = 2, Both = Read | Write, Mask = Both ^ Read, Shifted = Mask << 1 } value; int main() { return Shifted; }",
    );
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);

    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 4, .. }
    ));
}

#[test]
fn enum_constant_can_be_negative() {
    let typed_program =
        check_source("enum { Negative = -1 } value; int main() { return Negative; }");
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[0]);

    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral {
            value: u64::MAX,
            ..
        }
    ));
}

#[test]
fn rejects_enum_constant_outside_int_range() {
    let err = check_source_err("enum { Big = 2147483648U } value; int main() { return 0; }");

    assert_eq!(err.message, "enum constant 'Big' is outside range of int");
}

#[test]
fn resolves_named_enum_object_type_and_initializer() {
    let typed_program = check_source(
        "enum Mode { Auto, Always = 3 } global; int main() { enum Mode mode = Always; return mode; }",
    );
    let function = first_typed_function(&typed_program);

    let TypedStatement::Decl(decls) = &function.body[0] else {
        panic!("expected declaration statement");
    };
    let TypedExternalDecl::Global(global) = &typed_program.declarations[0] else {
        panic!("expected global declaration");
    };
    assert!(matches!(global.ty, Type::Enum(_)));
    assert_eq!(decls[0].ty, global.ty);
    assert_eq!(
        typed_program.types.display(&global.ty).to_string(),
        "enum Mode"
    );
    assert!(matches!(decls[0].init, Some(TypedInitializer::Expr(_))));
}

#[test]
fn resolves_standalone_enum_definition_before_use() {
    let typed_program = check_source(
        "enum Mode { Auto, Always = 3 }; int main() { enum Mode mode = Always; return mode; }",
    );
    let function = first_typed_function(&typed_program);

    let TypedStatement::Decl(decls) = &function.body[0] else {
        panic!("expected declaration statement");
    };
    let ty = &decls[0].ty;
    assert!(matches!(ty, Type::Enum(_)));
    assert_eq!(typed_program.types.display(ty).to_string(), "enum Mode");
    assert!(matches!(decls[0].init, Some(TypedInitializer::Expr(_))));
}

#[test]
fn anonymous_enum_definitions_have_distinct_ids() {
    let program = check_source("enum { A } a; enum { B } b; int main() { return 0; }");
    let [
        TypedExternalDecl::Global(a),
        TypedExternalDecl::Global(b),
        ..,
    ] = program.declarations.as_slice()
    else {
        panic!("expected two global declarations");
    };
    let (Type::Enum(first), Type::Enum(second)) = (&a.ty, &b.ty) else {
        panic!("expected enum types");
    };
    assert_ne!(first, second);
    assert_eq!(program.types.display(&a.ty).to_string(), "enum <anonymous>");
}

#[test]
fn rv32_enum_has_signed_int_properties_and_promotes_to_int() {
    let program = check_source("enum Color { RED } color; int main() { return 0; }");
    let TypedExternalDecl::Global(global) = &program.declarations[0] else {
        panic!("expected global declaration");
    };
    let ty = &global.ty;
    assert!(matches!(ty, Type::Enum(_)));
    assert_eq!(ty.integer_properties(), Type::Int.integer_properties());
    assert!(ty.is_integer());
    assert!(!ty.is_unsigned_integer());
    assert_eq!(program.types.size(ty), 4);
    assert_eq!(ty.promoted(), Some(Type::Int));
}

#[test]
fn local_enum_constant_shadows_global_object() {
    let program = check_source("int A; int main() { enum { A = 2 } local; return A; }");
    let expr = typed_return_expr(&first_typed_function(&program).body[1]);
    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 2, .. }
    ));
}

#[test]
fn local_enum_constant_shadows_file_scope_enum_constant() {
    let typed_program =
        check_source("enum { A = 1 } global; int main() { enum { A = 2 } local; return A; }");
    let expr = typed_return_expr(&first_typed_function(&typed_program).body[1]);

    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 2, .. }
    ));
}

#[test]
fn rejects_unknown_enum_tag_reference() {
    let err = check_source_err("enum Mode value; int main() { return 0; }");

    assert_eq!(err.message, "unknown enum tag 'Mode'");
}

#[test]
fn rejects_duplicate_enum_constant_in_same_scope() {
    let err = check_source_err("enum { A, A } value; int main() { return 0; }");

    assert_eq!(err.message, "duplicate ordinary identifier 'A'");
}

#[test]
fn conditional_applies_integer_promotions_and_usual_conversions() {
    for (operands, expected) in [
        ("a : b", Type::Int),
        ("a : 1L", Type::Long),
        ("1U : b", Type::UnsignedInt),
    ] {
        let source =
            format!("int f(char a, char b) {{ a ? {operands}; }} int main() {{ return 0; }}");
        let program = check_source(&source);
        let expr = statement_expr(&first_typed_function(&program).body[0]);
        assert_eq!(expr.ty, expected, "{source}");
    }
}

#[test]
fn conditional_resolves_pointer_types_in_either_order() {
    for (operands, pointee) in [
        ("p : 0", Type::Int),
        ("0 : p", Type::Int),
        ("p : p", Type::Int),
        ("p : v", Type::Void),
        ("v : p", Type::Void),
    ] {
        let source =
            format!("void *f(int *p, void *v) {{ p ? {operands}; }} int main() {{ return 0; }}");
        let program = check_source(&source);
        let expr = statement_expr(&first_typed_function(&program).body[0]);
        assert_eq!(expr.ty, Type::Pointer(Box::new(pointee)), "{source}");
    }
}

#[test]
fn conditional_rejects_non_scalar_condition_at_its_span() {
    let source = "int main() { struct S { int x; } s; return s ? 1 : 2; }";
    let err = check_source_err(source);
    let start = source.find("s ?").unwrap();
    assert_eq!(err.span, span_from(start, start + 1));
    assert!(err.message.contains("scalar"), "{}", err.message);
}

#[test]
fn conditional_rejects_incompatible_operands_at_question_mark() {
    for operands in ["p : 42", "42 : p", "p : c"] {
        let source = format!(
            "int *f(int *p, char *c) {{ return 1 ? {operands}; }} int main() {{ return 0; }}"
        );
        let err = check_source_err(&source);
        let start = source.find('?').unwrap();
        assert_eq!(err.span, span_from(start, start + 1));
        assert!(
            err.message.contains("incompatible operand types"),
            "{}",
            err.message
        );
    }
}

#[test]
fn comma_in_constant_expression_is_rejected_before_evaluating_operands() {
    let source = "enum E { A = (1 / 0, 2) };";
    let err = check_source_err(source);
    let comma = source.find(',').unwrap();
    assert_eq!(
        err.message,
        "expression is not an integer constant expression"
    );
    assert_eq!(err.span, span_from(comma, comma + 1));
}

#[test]
fn comma_is_allowed_in_an_unevaluated_conditional_branch() {
    check_source("enum E { A = 1 ? 42 : (1, 2) }; int main() { return A; }");
}

#[test]
fn comma_preserves_the_right_operands_narrow_type() {
    let program = check_source("int main() { (1, (unsigned short)42); }");
    let expr = statement_expr(&first_typed_function(&program).body[0]);
    assert_eq!(expr.ty, Type::UnsignedShort);
}

#[test]
fn conditional_constant_in_enum_evaluates_only_selected_branches() {
    let program = check_source(
        "enum E { A = 2 ? 40 : 1 / 0, B = 0 ? 1 / 0 : A + 2 };
         int main() { return B; }",
    );
    let expr = typed_return_expr(&first_typed_function(&program).body[0]);
    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 42, .. }
    ));
}

#[test]
fn conditional_constant_in_case_label_is_folded_before_duplicate_check() {
    let err = check_source_err(
        "int main() {
            switch (0) {
                case 0 ? 1 : 2 ? 3 : 4: return 1;
                case 3: return 2;
            }
            return 0;
        }",
    );
    assert_eq!(err.message, "duplicate case value '3'");
}

#[test]
fn conditional_constant_reports_division_by_zero_in_selected_branch() {
    let source = "enum E { A = 1 ? 1 / 0 : 42 }; int main() { return A; }";
    let err = check_source_err(source);
    let slash = source.find('/').unwrap();
    assert!(err.message.contains("division by zero"), "{}", err.message);
    assert_eq!(err.span, span_from(slash, slash + 1));
}

#[test]
fn conditional_constant_zero_is_a_null_pointer_constant() {
    for value in ["1 ? 0 : 1", "0 ? 1 : 0", "2 ? 0 : 1 / 0", "0 ? 1 / 0 : 0"] {
        check_source(&format!("int main() {{ int *p = {value}; return 0; }}"));
    }
}

#[test]
fn conditional_constant_nonzero_is_not_a_null_pointer_constant() {
    for value in ["1 ? 1 : 0", "0 ? 0 : 1"] {
        let err = check_source_err(&format!("int main() {{ int *p = {value}; return 0; }}"));
        assert!(err.message.contains("cannot assign"), "{}", err.message);
    }
}

#[test]
fn conditional_constant_requires_a_constant_condition_for_null_pointer() {
    let err = check_source_err("int main() { int flag = 1; int *p = flag ? 1 : 0; return 0; }");
    assert!(err.message.contains("cannot assign"), "{}", err.message);
}

#[test]
fn conditional_constant_preserves_zero_after_negative_intermediate() {
    check_source("int main() { int *p = 1 ? (0 - 1) + 1 : 1; return 0; }");
}

#[test]
fn conditional_constant_compares_negative_intermediate_as_signed() {
    check_source("int main() { int *p = (0 - 1) < 0 ? 0 : 1; return 0; }");
}

#[test]
fn conditional_constant_rejects_negative_nonzero_pointer_initializer() {
    let err = check_source_err("int main() { int *p = 0 ? 0 : (0 - 1); return 0; }");
    assert!(err.message.contains("cannot assign"), "{}", err.message);
}

#[test]
fn conditional_constant_checks_unselected_false_branch_in_enum() {
    let source = "enum E { A = 1 ? 2 : missing }; int main() { return A; }";
    let err = check_source_err(source);
    let start = source.find("missing").unwrap();
    assert!(err.message.contains("missing"), "{}", err.message);
    assert_eq!(err.span, span_from(start, start + "missing".len()));
}

#[test]
fn conditional_constant_checks_unselected_true_branch_in_case_label() {
    let source = "int main() {
        switch (2) {
            case 0 ? missing : 2: return 42;
        }
        return 0;
    }";
    let err = check_source_err(source);
    let start = source.find("missing").unwrap();
    assert!(err.message.contains("missing"), "{}", err.message);
    assert_eq!(err.span, span_from(start, start + "missing".len()));
}

#[test]
fn conditional_constant_rejects_incompatible_enum_branches_in_either_order() {
    for value in [r#"1 ? 42 : "abc""#, r#"0 ? "abc" : 42"#] {
        let source = format!("enum E {{ A = {value} }}; int main() {{ return A; }}");
        let err = check_source_err(&source);
        let question = source.find('?').unwrap();
        assert!(
            err.message.contains("incompatible operand types"),
            "{}",
            err.message
        );
        assert_eq!(err.span, span_from(question, question + 1));
    }
}

#[test]
fn negative_enumerator_plus_one_is_a_null_pointer_constant() {
    check_source("enum E { A = -1 }; int main() { int *p = A + 1; return 0; }");
}

#[test]
fn conditional_constant_wraps_unsigned_product_before_null_pointer_check() {
    check_source("int main() { int *p = 1 ? (4294967295U * 4294967295U - 1U) : 1; return 0; }");
}

#[test]
fn conditional_constant_wraps_unsigned_product_in_enum() {
    let program =
        check_source("enum E { A = 1 ? 4294967295U * 4294967295U : 0 }; int main() { return A; }");
    let expr = typed_return_expr(&first_typed_function(&program).body[0]);
    assert!(matches!(
        expr.kind,
        TypedExprKind::IntLiteral { value: 1, .. }
    ));
}

#[test]
fn signed_product_overflow_does_not_fold_to_zero() {
    let program = check_source("int main() { return 65536 * 65536; }");
    let expr = typed_return_expr(&first_typed_function(&program).body[0]);
    assert_eq!(
        expr.eval_integer_constant_expr().unwrap_err().kind,
        ConstEvalErrorKind::Overflow
    );
}

#[test]
fn unsigned_product_converts_negative_intermediate_before_multiplication() {
    check_source("int main() { int *p = (0 - 1) * 2U - 4294967294U; return 0; }");
}

#[test]
fn unsigned_product_converts_unary_negative_operand_before_multiplication() {
    check_source("int main() { int *p = (-1) * 2U - 4294967294U; return 0; }");
}

#[test]
fn unary_negation_folds_in_null_pointer_constant() {
    check_source("int main() { int *p = -1 + 1; return 0; }");
}

#[test]
fn unsigned_constant_addition_wraps_at_32_bits() {
    check_source("int main() { int *p = 4294967295U + 1U; return 0; }");
}

#[test]
fn unsigned_constant_subtraction_wraps_at_32_bits() {
    check_source("int main() { int *p = (0U - 1U) - 4294967295U; return 0; }");
}

#[test]
fn unsigned_negation_wraps_at_32_bits() {
    let program = check_source("int main() { -1U; }");
    let expr = statement_expr(&first_typed_function(&program).body[0]);
    assert_eq!(expr.eval_integer_constant_expr(), Ok(i64::from(u32::MAX)));
}

#[test]
fn signed_negation_rejects_minimum_int_overflow() {
    let program = check_source("int main() { return -(0 - 2147483647 - 1); }");
    let expr = typed_return_expr(&first_typed_function(&program).body[0]);
    assert_eq!(
        expr.eval_integer_constant_expr().unwrap_err().kind,
        ConstEvalErrorKind::Overflow
    );
}

fn assert_folded_integer(source: &str, expected: Result<i64, ConstEvalErrorKind>) {
    let program = check_source(&format!("int main() {{ {source}; }}"));
    let expr = statement_expr(&first_typed_function(&program).body[0]);
    assert_eq!(
        expr.eval_integer_constant_expr().map_err(|err| err.kind),
        expected,
        "{source}"
    );
}

#[test]
fn folds_signed_division_toward_zero() {
    assert_folded_integer("-7 / 2", Ok(-3));
}

#[test]
fn folds_signed_remainder_with_dividend_sign() {
    assert_folded_integer("-7 % 2", Ok(-1));
}

#[test]
fn folds_unsigned_division_after_converting_negative_operand() {
    assert_folded_integer("-1 / 2U", Ok(2_147_483_647));
}

#[test]
fn folds_unsigned_remainder_after_converting_negative_operand() {
    assert_folded_integer("-1 % 2U", Ok(1));
}

#[test]
fn rejects_invalid_constant_division_and_remainder() {
    for op in ["/", "%"] {
        for (left, right) in [("1", "0"), ("1U", "0U"), ("(0 - 2147483647 - 1)", "-1")] {
            let kind = match (op, right) {
                (_, "-1") => ConstEvalErrorKind::Overflow,
                ("/", _) => ConstEvalErrorKind::DivisionByZero,
                _ => ConstEvalErrorKind::RemainderByZero,
            };
            assert_folded_integer(&format!("{left} {op} {right}"), Err(kind));
        }
    }
}

#[test]
fn folds_equality_after_unsigned_conversion() {
    assert_folded_integer("-1 == 4294967295U", Ok(1));
}

#[test]
fn folds_ordering_after_unsigned_conversion() {
    assert_folded_integer("-1 > 0U", Ok(1));
}

#[test]
fn folds_bitwise_result_at_unsigned_width() {
    assert_folded_integer("-1 | 0U", Ok(i64::from(u32::MAX)));
}

#[test]
fn folds_unsigned_left_shift_at_32_bits() {
    assert_folded_integer("2147483648U << 1", Ok(0));
}

#[test]
fn logical_constants_skip_unselected_division_by_zero() {
    assert_folded_integer("0 && (1 / 0)", Ok(0));
    assert_folded_integer("1 || (1 / 0)", Ok(1));
    assert_folded_integer("2 || (1 / 0)", Ok(1));
}

#[test]
fn folds_signed_bitwise_results_with_sign_extension() {
    assert_folded_integer("-1 | 0", Ok(-1));
    assert_folded_integer("-1 & -2", Ok(-2));
    assert_folded_integer("-1 ^ 1", Ok(-2));
}

#[test]
fn right_shift_uses_promoted_left_operand_signedness() {
    assert_folded_integer("-4 >> 1U", Ok(-2));
    assert_folded_integer("4294967292U >> 1", Ok(2_147_483_646));
    assert_folded_integer("2147483648U >> 31", Ok(1));
}

#[test]
fn shifts_reject_counts_outside_32_bit_width() {
    for op in ["<<", ">>"] {
        for value in ["1", "1U"] {
            for count in ["-1", "32"] {
                assert_folded_integer(
                    &format!("{value} {op} {count}"),
                    Err(ConstEvalErrorKind::InvalidShift),
                );
            }
        }
    }
}

#[test]
fn signed_left_shift_rejects_unrepresentable_results() {
    assert_folded_integer("1 << 30", Ok(1_073_741_824));
    assert_folded_integer("1 << 31", Err(ConstEvalErrorKind::Overflow));
}

#[test]
fn signed_left_shift_rejects_negative_left_operand() {
    assert_folded_integer("-1 << 1", Err(ConstEvalErrorKind::InvalidShift));
}

#[test]
fn conditional_constant_converts_selected_operand_to_common_type() {
    for source in ["1 ? -1 : 0U", "0 ? 0U : -1"] {
        assert_folded_integer(source, Ok(i64::from(u32::MAX)));
    }
}

#[test]
fn conditional_constant_checks_enum_range_after_conversion() {
    let err = check_source_err("enum E { A = 1 ? -1 : 0U }; int main(void) { return 0; }");
    assert_eq!(err.message, "enum constant 'A' is outside range of int");
}

#[test]
fn global_conditional_reports_division_by_zero_in_selected_branch() {
    let source = "int x = 0 ? 42 : 1 / 0; int main(void) { return x; }";
    let err = check_source_err(source);
    let slash = source.find('/').unwrap();
    assert!(err.message.contains("division by zero"), "{}", err.message);
    assert_eq!(err.span, span_from(slash, slash + 1));
}

#[test]
fn global_array_reports_division_by_zero_in_later_element() {
    let source = "int a[2] = {7, 0 ? 42 : 1 / 0}; int main(void) { return a[1]; }";
    let err = check_source_err(source);
    let slash = source.find('/').unwrap();
    assert!(err.message.contains("division by zero"), "{}", err.message);
    assert_eq!(err.span, span_from(slash, slash + 1));
}

#[test]
fn local_initializers_allow_runtime_calls() {
    check_source(
        "int f(void) { return 7; } int main(void) { int x = f(); int a[1] = {f()}; return x + a[0]; }",
    );
}

#[test]
fn rejects_assignment_to_member_of_conditional_struct() {
    check_source_err(
        "struct S { int x; };
         int main(void) {
             struct S a; struct S b;
             a.x = 1; b.x = 2;
             (1 ? a : b).x = 3;
             return 0;
         }",
    );
}

#[test]
fn rejects_address_of_member_of_conditional_struct() {
    check_source_err(
        "struct S { int x; };
         int main(void) {
             struct S a; struct S b;
             a.x = 1; b.x = 2;
             int *p = &(1 ? a : b).x;
             return *p;
         }",
    );
}

#[test]
fn rejects_conditional_struct_result_at_question_mark() {
    let source = "struct S { int x; };
        int main(void) {
            struct S a; struct S b;
            a.x = 7; b.x = 42;
            return (0 ? a : b).x;
        }";
    let err = check_source_err(source);
    let question = source.find('?').unwrap();
    assert_eq!(
        err.message,
        "struct-valued conditional expressions are not yet supported"
    );
    assert_eq!(err.span, span_from(question, question + 1));
}

#[test]
fn rejects_conditional_struct_result_even_without_member_access() {
    let source = "typedef struct { int x; } S;
        int main(void) {
            S a; S b;
            a.x = 7; b.x = 42;
            0 ? a : b;
            return 0;
        }";
    let err = check_source_err(source);
    assert_eq!(
        err.message,
        "struct-valued conditional expressions are not yet supported"
    );
}

#[test]
fn constant_implicit_cast_normalizes_bool_argument() {
    let program = check_source("int f(bool flag); int main(void) { return f(256); }");
    let call = typed_return_expr(&first_typed_function(&program).body[0]);
    let TypedExprKind::Call { args, .. } = &call.kind else {
        panic!("expected call expression");
    };
    assert_eq!(args[0].eval_integer_constant_expr(), Ok(1));
}

#[test]
fn constant_cast_uses_rv32_destination_width_and_signedness() {
    for (source, expected) in [
        ("(bool)256", 1),
        ("(unsigned char)257", 1),
        ("(unsigned char)-1", 255),
        ("(char)255", 255),
        ("(signed char)255", -1),
        ("(unsigned int)-1", i64::from(u32::MAX)),
        ("(int)4294967295U", -1),
        ("(unsigned long)-1", i64::from(u32::MAX)),
        ("(long)4294967295U", -1),
        ("(unsigned int)(signed char)255", i64::from(u32::MAX)),
    ] {
        assert_folded_integer(source, Ok(expected));
    }
}

#[test]
fn constant_cast_in_enum_uses_converted_value() {
    let program = check_source("enum { A = (unsigned char)257 }; int main(void) { return A; }");
    let expr = typed_return_expr(&first_typed_function(&program).body[0]);
    assert_eq!(expr.eval_integer_constant_expr(), Ok(1));
}

#[test]
fn constant_cast_preserves_operand_error_span() {
    let source = "enum { A = (int)(1 / 0) }; int main(void) { return A; }";
    let err = check_source_err(source);
    let slash = source.find('/').unwrap();
    assert!(err.message.contains("division by zero"), "{}", err.message);
    assert_eq!(err.span, span_from(slash, slash + 1));
}

#[test]
fn constant_cast_does_not_fold_through_pointers() {
    assert_folded_integer("(int)(int *)0", Err(ConstEvalErrorKind::NotConstant));
}

#[test]
fn constant_unary_logical_not() {
    assert_folded_integer("!0", Ok(1));
    assert_folded_integer("!42", Ok(0));
    assert_folded_integer("!-1", Ok(0));
    assert_folded_integer("!!42U", Ok(1));
    assert_folded_integer("!(1 / 0)", Err(ConstEvalErrorKind::DivisionByZero));
}

#[test]
fn constant_unary_bitwise_not() {
    assert_folded_integer("~0", Ok(-1));
    assert_folded_integer("~0U", Ok(i64::from(u32::MAX)));
    assert_folded_integer("~(unsigned char)255", Ok(-256));
    assert_folded_integer("~(unsigned short)0", Ok(-1));
    assert_folded_integer("~4294967295U", Ok(0));
}

#[test]
fn rejects_zero_length_array_declaration() {
    let err = check_source_err("int main() { char buf[0]; return 0; }");
    assert_eq!(err.message, "array length must be greater than 0, got '0'");
}

#[test]
fn resolves_array_bounds_from_enum_constants_and_arithmetic() {
    let program = check_source("enum { LIMIT = 7 }; int data[LIMIT + 1]; int main() { return 0; }");
    let TypedExternalDecl::Global(global) = &program.declarations[0] else {
        panic!("expected global declaration");
    };
    assert_eq!(
        global.ty,
        Type::Array {
            element: Box::new(Type::Int),
            len: 8
        }
    );
}

#[test]
fn sizeof_uses_the_nearest_typedef_and_restores_the_outer_type() {
    let program = check_source(
        "typedef int T;
         int main() {
             { typedef char T; sizeof(T); }
             return sizeof(T);
         }",
    );
    let body = &first_typed_function(&program).body;
    let TypedStatement::Block(block) = &body[0] else {
        panic!("expected nested block");
    };
    assert_eq!(
        statement_expr(block.last().unwrap()).eval_integer_constant_expr(),
        Ok(1)
    );
    assert_eq!(
        typed_return_expr(&body[1]).eval_integer_constant_expr(),
        Ok(4)
    );
}

#[test]
fn incomplete_array_typedef_infers_each_objects_length_independently() {
    let program = check_source(
        r#"typedef char String[];
           String greeting = "hello";
           int main() {
               String reply = "hi";
               return sizeof(greeting) * 10 + sizeof(reply);
           }"#,
    );
    let body = &first_typed_function(&program).body;
    assert_eq!(
        typed_return_expr(body.last().unwrap()).eval_integer_constant_expr(),
        Ok(63)
    );
}

#[test]
fn completed_struct_is_visible_through_earlier_typedef() {
    check_source("typedef struct S S; struct S { int x; }; S s; int main() { return s.x; }");
}

#[test]
fn completed_struct_is_visible_through_earlier_pointer_typedef() {
    check_source(
        "typedef struct S *Ptr; struct S { int x; };
         int read(Ptr p) { return p->x; }
         int main() { return 0; }",
    );
}

#[test]
fn local_typedef_tags_are_independent_across_functions() {
    check_source(
        "int f() { typedef struct S { int x; } T; return sizeof(T); }
         int main() { typedef struct S { char y; } U; return sizeof(U); }",
    );
}

#[test]
fn local_enum_typedef_can_shadow_an_outer_tag() {
    check_source(
        "int main() {
             typedef enum E { X } First;
             { typedef enum E { Y } Second; }
             return 0;
         }",
    );
}

#[test]
#[ignore = "each typedef declarator replays the same enum definition"]
fn comma_separated_typedefs_define_enumerators_once() {
    check_source("int main() { typedef enum { X } A, *P; return sizeof(A); }");
}

#[test]
#[ignore = "each typedef declarator replays the same struct definition"]
fn comma_separated_typedefs_define_struct_once() {
    check_source("int main() { typedef struct S { int x; } A, *P; return sizeof(A); }");
}

#[test]
fn earlier_typedef_is_visible_in_later_array_bound() {
    let program = check_source("int main() { typedef int A, B[sizeof(A)]; return sizeof(B); }");
    let body = &first_typed_function(&program).body;
    assert_eq!(
        typed_return_expr(body.last().unwrap()).eval_integer_constant_expr(),
        Ok(16)
    );
}

#[test]
fn object_shadows_typedef_in_its_own_initializer() {
    let program = check_source("typedef int T; int main() { char T = sizeof(T); return T; }");
    let TypedStatement::Decl(decls) = &first_typed_function(&program).body[0] else {
        panic!("expected local declaration");
    };
    let Some(TypedInitializer::Expr(init)) = &decls[0].init else {
        panic!("expected initializer expression");
    };
    assert_eq!(init.eval_integer_constant_expr(), Ok(1));
}

#[test]
fn struct_field_name_does_not_hide_a_typedef() {
    check_source("typedef int T; struct S { char T; T value; }; int main() { return 0; }");
}

#[test]
fn rejects_named_void_alias_in_prototype() {
    let source = "typedef void V; int f(V x); int main() { return 0; }";
    let err = check_source_err(source);
    assert_eq!(err.message, "cannot have 'void' parameter type");
    assert_eq!(&source[err.span.start..err.span.end], "V");
}

#[test]
#[ignore = "sizeof calls Type::size on an incomplete type"]
fn rejects_incomplete_sizeof_in_array_bound() {
    check_source_err("int main() { int a[sizeof(struct Unknown)]; return 0; }");
}

#[test]
#[ignore = "array byte count exceeds RV32 address space and reaches codegen"]
fn rejects_array_whose_computed_size_exceeds_rv32() {
    check_source_err("int main() { int a[1u - 2]; return 0; }");
}

#[test]
#[ignore = "array declarators reverse the dimensions"]
fn sizeof_row_uses_inner_array_bound() {
    let program = check_source("int main() { int m[1 + 1][3]; return sizeof(m[0]); }");
    let body = &first_typed_function(&program).body;
    assert_eq!(
        typed_return_expr(body.last().unwrap()).eval_integer_constant_expr(),
        Ok(12)
    );
}

#[test]
#[ignore = "function lookup skips a nearer typedef"]
fn local_typedef_hides_a_global_function_in_call_expressions() {
    check_source_err("int f() { return 3; } int main() { typedef int f; return f(); }");
}

#[test]
fn sole_unnamed_void_alias_gives_function_pointer_zero_parameters() {
    check_source("typedef void V; int call(int (*f)(V)) { return f(); } int main() { return 0; }");
}

#[test]
fn rejects_named_and_mixed_void_aliases_in_function_pointers() {
    for params in ["V x", "V, int", "int, V"] {
        let source = format!("typedef void V; int (*f)({params}); int main() {{ return 0; }}");
        let err = check_source_err(&source);
        assert_eq!(&source[err.span.start..err.span.end], "V");
    }
}

#[test]
fn sole_unnamed_void_alias_gives_prototype_zero_parameters() {
    check_source("typedef void V; int f(V); int main() { return f(); }");
}

#[test]
fn rejects_plain_void_parameter_forms() {
    for params in ["void x", "void, int x", "int x, void"] {
        let source = format!("int f({params}) {{ return 0; }} int main() {{ return 0; }}");
        let err = check_source_err(&source);
        assert_eq!(err.message, "cannot have 'void' parameter type");
        assert_eq!(&source[err.span.start..err.span.end], "void");
    }
}

#[test]
fn rejects_function_definition_with_unnamed_parameter() {
    let source = "int helper(int) { return 1; } int main() { return 0; }";
    let err = check_source_err(source);
    assert_eq!(
        err.message,
        "expected parameter name in function definition"
    );
    assert_eq!(err.span, span_from(11, 14));
}

#[test]
fn sole_unnamed_void_alias_gives_definition_zero_parameters() {
    let program = check_source("typedef void V; int f(V) { return 1; } int main() { return f(); }");
    assert!(first_typed_function(&program).params.is_empty());
}

#[test]
fn tag_namespace_rejects_different_kinds_in_the_same_scope() {
    for declarations in [
        "struct Item { int x; }; enum Item { RED };",
        "enum Item { RED }; struct Item { int x; };",
    ] {
        check_source_err(&format!("{declarations} int main() {{ return 0; }}"));
    }
}

#[test]
fn tag_namespace_allows_an_ordinary_name_with_the_same_spelling() {
    check_source("struct Item { int x; }; int Item; int main() { return Item; }");
}

#[test]
fn tag_namespace_restores_outer_struct_after_inner_enum() {
    check_source(
        "struct Item { int x; };
         int main() {
             { typedef enum Item { RED } Color; Color c = RED; }
             struct Item item;
             return sizeof(item);
         }",
    );
}

#[test]
fn incomplete_struct_tag_prevents_same_scope_enum_definition() {
    check_source_err("struct Item *p; enum Item { RED }; int main() { return 0; }");
}
