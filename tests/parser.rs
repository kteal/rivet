mod common;

use common::{first_function, functions};
use rivet::ast::{
    BinaryOp, DeclarationGroup, Expr, ExternalDecl, Initializer, IntLiteralBase, IntLiteralSuffix,
    MemberAccessKind, Statement, UnaryOp,
};
use rivet::ast::{Declarator, DeclaratorKind, ParamDecl, ParsedType};
use rivet::diagnostics::{Diagnostic, ErrorCode, ErrorKind};
use rivet::parser::parse;
use rivet::source::DUMMY_FILE_ID;

fn typedef_name(name: &str, start: usize) -> ParsedType {
    ParsedType::TypedefName {
        name: name.to_owned(),
        span: common::span_from(start, start + name.len()),
    }
}

fn array_bound(value: u64, start: usize) -> Expr {
    Expr::IntLiteral {
        value,
        base: IntLiteralBase::Decimal,
        suffix: IntLiteralSuffix::None,
        span: common::span_from(start, start + value.to_string().len()),
    }
}

fn parse_source(source: &str) -> rivet::ast::Program {
    let tokens = common::preprocess_source(source).expect("preprocessing should succeed");
    parse(tokens).expect("parsing should succeed")
}

fn parse_source_err(source: &str) -> Diagnostic {
    let tokens = common::preprocess_source(source).expect("preprocessing should succeed");
    parse(tokens).expect_err("parsing should fail")
}

fn main_body(source: &str) -> Vec<Statement> {
    let program = parse_source(source);
    first_function(&program).body.clone()
}

fn only_statement(source: &str) -> Statement {
    let body = main_body(source);
    assert_eq!(body.len(), 1);
    body.into_iter().next().expect("expected statement")
}

fn only_return_expr(source: &str) -> Expr {
    let statement = only_statement(source);
    let Statement::Return {
        expr: Some(expr), ..
    } = statement
    else {
        panic!("expected return statement");
    };
    expr
}

fn return_expr(statement: &Statement) -> &Expr {
    let Statement::Return {
        expr: Some(expr), ..
    } = statement
    else {
        panic!("expected return statement with expression");
    };
    expr
}

fn single_decl(statement: &Statement) -> &DeclarationGroup {
    let Statement::Decl(group) = statement else {
        panic!("expected declaration statement");
    };
    assert_eq!(group.declarators.len(), 1);
    group
}

fn array_inner<'a>(decl: &'a Declarator, bound: Option<&Expr>) -> &'a Declarator {
    let DeclaratorKind::Array { inner, len } = &decl.kind else {
        panic!("expected array declarator");
    };
    assert_eq!(len.as_deref(), bound);
    inner
}

fn pointer_inner(decl: &Declarator) -> &Declarator {
    let DeclaratorKind::Pointer(inner) = &decl.kind else {
        panic!("expected pointer");
    };
    inner
}

fn grouped_inner(decl: &Declarator) -> &Declarator {
    let DeclaratorKind::Grouped(inner) = &decl.kind else {
        panic!("expected grouped declarator");
    };
    inner
}

#[test]
fn parse_errors_use_unexpected_token_span() {
    let source = "int main() { return ); }";
    let err = parse_source_err(source);
    let right_paren = source
        .rfind(')')
        .expect("source should contain right paren");

    assert_eq!(
        err.kind,
        ErrorKind::ExpectedExpression {
            found: "RParen".into()
        }
    );
    assert_eq!(err.span.file_id, DUMMY_FILE_ID);
    assert_eq!(err.span.start, right_paren);
    assert_eq!(err.span.end, right_paren + 1);
}

#[test]
fn missing_semicolon_errors_point_at_following_token() {
    let source = "int main() { x return 0; }";
    let err = parse_source_err(source);
    let return_start = source.find("return").expect("source should contain return");

    assert_eq!(
        err.kind,
        ErrorKind::ExpectedToken {
            expected: "Semicolon".into(),
            found: "KwReturn".into()
        }
    );
    assert_eq!(err.span.file_id, DUMMY_FILE_ID);
    assert_eq!(err.span.start, return_start);
    assert_eq!(err.span.end, return_start + "return".len());
}

#[test]
fn trailing_comma_errors_point_at_right_paren() {
    let source = "int main() { return add(1,); }";
    let err = parse_source_err(source);
    let right_paren = source.find(");").expect("source should contain );");

    assert_eq!(err.code(), ErrorCode::TrailingComma);
    assert_eq!(err.span.file_id, DUMMY_FILE_ID);
    assert_eq!(err.span.start, right_paren);
    assert_eq!(err.span.end, right_paren + 1);
}

#[test]
fn binary_expression_preserves_operator_span() {
    let source = "int main() { return x + y; }";
    let expr = only_return_expr(source);
    let plus = source.find('+').expect("source should contain plus");

    let Expr::Binary { op, op_span, .. } = expr else {
        panic!("expected binary expression");
    };

    assert_eq!(op, BinaryOp::Add);
    assert_eq!(op_span.file_id, DUMMY_FILE_ID);
    assert_eq!(op_span.start, plus);
    assert_eq!(op_span.end, plus + 1);
}

fn function_parts(declarator: &Declarator) -> (&Declarator, &[ParamDecl]) {
    let DeclaratorKind::Function { inner, params } = &declarator.kind else {
        panic!("expected function declarator");
    };
    (inner, params)
}

fn prototype(program: &rivet::ast::Program) -> &[ParamDecl] {
    assert_eq!(program.declarations.len(), 2);
    let ExternalDecl::Declaration(group) = &program.declarations[0] else {
        panic!("expected function prototype");
    };
    assert_eq!(group.base_ty, ParsedType::Int);
    assert_eq!(group.declarators.len(), 1);
    let (inner, params) = function_parts(&group.declarators[0].declarator);
    assert_name(inner, "helper");
    params
}

#[test]
fn parameter_name_spans_are_preserved() {
    let source = "int add(int x, char y) { return x; }";
    let program = parse_source(source);
    let (_, params) = function_parts(&first_function(&program).declarator);
    let x_start = source.find('x').expect("source should contain x");
    let y_start = source.find('y').expect("source should contain y");

    for (param, expected, start) in [(&params[0], "x", x_start), (&params[1], "y", y_start)] {
        assert_name(&param.declarator, expected);
        let DeclaratorKind::Name { name_span, .. } = param.declarator.kind else {
            unreachable!()
        };
        assert_eq!(name_span, common::span_from(start, start + 1));
    }
}

#[test]
fn parses_basic_main_function() {
    let program = parse_source("int main() { return 42; }");

    assert_eq!(functions(&program).len(), 1);
    assert_eq!(first_function(&program).base_ty, ParsedType::Int);
    assert_name(
        function_parts(&first_function(&program).declarator).0,
        "main",
    );
    assert!(matches!(
        first_function(&program).body[0],
        Statement::Return {
            expr: Some(Expr::IntLiteral { value: 42, .. }),
            ..
        }
    ));
}

// C23: 6.7.7.4/prototypes
#[test]
fn parses_function_prototype_with_unnamed_parameter() {
    let program = parse_source("int helper(int); int main() { return helper(3); }");
    let params = prototype(&program);
    assert_eq!(params.len(), 1);
    assert_eq!(params[0].base_ty, ParsedType::Int);
    assert_eq!(params[0].declarator.kind, DeclaratorKind::Abstract);
}

// C23: 6.7.7.4/prototypes
#[test]
fn parses_function_prototype_with_unnamed_pointer_parameter() {
    let program = parse_source("int helper(int *, char **); int main() { return 0; }");
    let params = prototype(&program);
    assert_eq!(params.len(), 2);
    assert_eq!(params[0].base_ty, ParsedType::Int);
    assert_eq!(
        pointer_inner(&params[0].declarator).kind,
        DeclaratorKind::Abstract
    );
    assert_eq!(params[1].base_ty, ParsedType::Char);
    assert_eq!(
        pointer_inner(pointer_inner(&params[1].declarator)).kind,
        DeclaratorKind::Abstract
    );
}

#[test]
fn parses_void_parameter_list_as_no_parameters() {
    let program = parse_source("int helper(void); int main(void) { return helper(); }");
    assert!(prototype(&program).is_empty());
    let (inner, params) = function_parts(&first_function(&program).declarator);
    assert_name(inner, "main");
    assert!(params.is_empty());
}

#[test]
fn parses_void_pointer_parameter_as_object_parameter() {
    let program = parse_source("int has_pointer(void *p) { return p != 0; }");
    let function = first_function(&program);
    let (_, params) = function_parts(&function.declarator);

    assert_eq!(params.len(), 1);
    assert_eq!(params[0].base_ty, ParsedType::Void);
    assert_pointer_name(&params[0].declarator, "p");
}

#[test]
fn parses_global_declaration_without_initializer() {
    let program = parse_source("int g; int main() { return 0; }");

    assert_eq!(program.declarations.len(), 2);
    let ExternalDecl::Declaration(global) = &program.declarations[0] else {
        panic!("expected global declaration");
    };

    assert_eq!(global.base_ty, ParsedType::Int);
    assert_name(&global.declarators[0].declarator, "g");
    assert_eq!(global.declarators[0].initializer, None);
}

#[test]
fn parses_global_declaration_with_scalar_initializer() {
    let program = parse_source("int g = 3; int main() { return 0; }");

    assert_eq!(program.declarations.len(), 2);
    let ExternalDecl::Declaration(global) = &program.declarations[0] else {
        panic!("expected global declaration");
    };

    assert_eq!(global.base_ty, ParsedType::Int);
    assert_name(&global.declarators[0].declarator, "g");
    assert!(matches!(
        global.declarators[0].initializer,
        Some(Initializer::Expr(Expr::IntLiteral { value: 3, .. }))
    ));
}

#[test]
fn parses_pointer_global_declaration() {
    let program = parse_source("int *p; int main() { return 0; }");

    assert_eq!(program.declarations.len(), 2);
    let ExternalDecl::Declaration(global) = &program.declarations[0] else {
        panic!("expected global declaration");
    };

    assert_eq!(global.base_ty, ParsedType::Int);
    assert_pointer_name(&global.declarators[0].declarator, "p");
    assert_eq!(global.declarators[0].initializer, None);
}

#[test]
fn parses_array_global_declaration_with_initializer_list() {
    let program = parse_source("int arr[3] = {1, 2, 3}; int main() { return 0; }");

    assert_eq!(program.declarations.len(), 2);
    let ExternalDecl::Declaration(global) = &program.declarations[0] else {
        panic!("expected global declaration");
    };

    assert_eq!(global.base_ty, ParsedType::Int);
    assert_name(
        array_inner(&global.declarators[0].declarator, Some(&array_bound(3, 8))),
        "arr",
    );
    let Some(Initializer::List(elements)) = &global.declarators[0].initializer else {
        panic!("expected initializer list");
    };
    assert_eq!(elements.len(), 3);
}

// C23: 6.4.4.2/decimal
#[test]
fn parses_integer_literal_suffixes() {
    let body = main_body("int main() { 1U; 2u; 3L; 4l; 5UL; 6ul; 7LU; 8lu; return 0; }");

    let expected = [
        (1, IntLiteralSuffix::Unsigned),
        (2, IntLiteralSuffix::Unsigned),
        (3, IntLiteralSuffix::Long),
        (4, IntLiteralSuffix::Long),
        (5, IntLiteralSuffix::UnsignedLong),
        (6, IntLiteralSuffix::UnsignedLong),
        (7, IntLiteralSuffix::UnsignedLong),
        (8, IntLiteralSuffix::UnsignedLong),
    ];

    for (statement, (expected_value, expected_suffix)) in body.iter().zip(expected) {
        let Statement::ExprStatement(Expr::IntLiteral { value, suffix, .. }) = statement else {
            panic!("expected integer literal expression statement");
        };

        assert_eq!(*value, expected_value);
        assert_eq!(*suffix, expected_suffix);
    }
}

#[test]
fn parses_large_integer_literal_magnitudes() {
    let statement = only_statement("int main() { return 4294967295U; }");

    let Statement::Return {
        expr: Some(Expr::IntLiteral { value, suffix, .. }),
        ..
    } = statement
    else {
        panic!("expected integer literal return");
    };

    assert_eq!(value, 4_294_967_295);
    assert_eq!(suffix, IntLiteralSuffix::Unsigned);
}

#[test]
fn parses_hex_integer_literals() {
    let body = main_body("int main() { 0xff; 0XFFU; 0xffffUL; 0XffffLU; return 0; }");

    let expected = [
        (255, IntLiteralSuffix::None),
        (255, IntLiteralSuffix::Unsigned),
        (65_535, IntLiteralSuffix::UnsignedLong),
        (65_535, IntLiteralSuffix::UnsignedLong),
    ];

    for (statement, (expected_value, expected_suffix)) in body.iter().zip(expected) {
        let Statement::ExprStatement(Expr::IntLiteral {
            value,
            suffix,
            base,
            ..
        }) = statement
        else {
            panic!("expected integer literal expression statement");
        };

        assert_eq!(*value, expected_value);
        assert_eq!(*suffix, expected_suffix);
        assert_eq!(*base, IntLiteralBase::Hex);
    }
}

#[test]
fn parses_function_returning_binary_op() {
    let statement = only_statement("int main() { return 1 + 2; }");

    assert!(matches!(
        statement,
        Statement::Return {
            expr: Some(Expr::Binary {
                op: BinaryOp::Add,
                ..
            }),
            ..
        }
    ));
}

#[test]
fn parses_pointer_return_type() {
    let program = parse_source("int *id(int *p) { return p; }");
    let function = first_function(&program);
    assert_eq!(function.base_ty, ParsedType::Int);
    let (inner, params) = function_parts(pointer_inner(&function.declarator));
    assert_name(inner, "id");
    assert_eq!(params[0].base_ty, ParsedType::Int);
    assert_pointer_name(&params[0].declarator, "p");
}

#[test]
fn parses_function_calls() {
    let statement = only_statement("int main() { return helper() + 2; }");

    let Statement::Return {
        expr:
            Some(Expr::Binary {
                op: BinaryOp::Add,
                left,
                right,
                ..
            }),
        ..
    } = statement
    else {
        panic!("expected binary return");
    };

    assert!(matches!(
        left.as_ref(),
        Expr::Call { callee, args, .. }
            if matches!(callee.as_ref(), Expr::Variable { name, .. } if name == "helper")
                && args.is_empty()
    ));
    assert!(matches!(right.as_ref(), Expr::IntLiteral { value: 2, .. }));
}

// C23: 6.5.3.3/indirect
#[test]
fn parses_function_pointer_calls_as_postfix_calls() {
    let expr = only_return_expr("int main() { return fp(3); }");

    let Expr::Call { callee, args, .. } = expr else {
        panic!("expected call expression");
    };

    assert!(matches!(
        callee.as_ref(),
        Expr::Variable { name, .. } if name == "fp"
    ));
    assert_eq!(args.len(), 1);
    assert!(matches!(args[0], Expr::IntLiteral { value: 3, .. }));
}

// C23: 6.5.3.3/indirect
#[test]
fn parses_explicitly_dereferenced_function_pointer_calls() {
    let expr = only_return_expr("int main() { return (*fp)(3); }");

    let Expr::Call { callee, args, .. } = expr else {
        panic!("expected call expression");
    };

    assert!(matches!(
        callee.as_ref(),
        Expr::Unary {
            op: UnaryOp::Dereference,
            expr,
            ..
        } if matches!(expr.as_ref(), Expr::Variable { name, .. } if name == "fp")
    ));
    assert_eq!(args.len(), 1);
    assert!(matches!(args[0], Expr::IntLiteral { value: 3, .. }));
}

#[test]
fn parses_expression_and_empty_statements() {
    let body = main_body("int main() { ; helper(); 1 + 2; }");

    assert!(matches!(body[0], Statement::Empty));
    assert!(matches!(
        &body[1],
        Statement::ExprStatement(Expr::Call { callee, args, .. })
            if matches!(callee.as_ref(), Expr::Variable { name, .. } if name == "helper")
                && args.is_empty()
    ));
    assert!(matches!(
        body[2],
        Statement::ExprStatement(Expr::Binary {
            op: BinaryOp::Add,
            ..
        })
    ));
}

// C23: 6.4.4.5/characters
#[test]
fn parses_char_literals_as_int_literals() {
    let body = main_body("int main() { char c = '\\n'; return 'A'; }");
    let decl = single_decl(&body[0]);

    assert_eq!(decl.base_ty, ParsedType::Char);
    assert_name(&decl.declarators[0].declarator, "c");
    assert!(matches!(
        decl.declarators[0].initializer,
        Some(Initializer::Expr(Expr::IntLiteral { value: 10, .. }))
    ));
    assert!(matches!(
        body[1],
        Statement::Return {
            expr: Some(Expr::IntLiteral { value: 65, .. }),
            ..
        }
    ));
}

#[test]
fn parses_function_parameters_and_argument_lists() {
    let program = parse_source("int add(int x, char y) { return add(x, y); }");
    let function = &first_function(&program);
    let (_, params) = function_parts(&function.declarator);

    assert_eq!(params[0].base_ty, ParsedType::Int);
    assert_name(&params[0].declarator, "x");
    assert_eq!(params[1].base_ty, ParsedType::Char);
    assert_name(&params[1].declarator, "y");

    let Statement::Return {
        expr: Some(Expr::Call { callee, args, .. }),
        ..
    } = &function.body[0]
    else {
        panic!("expected call return");
    };

    assert!(matches!(
        callee.as_ref(),
        Expr::Variable { name, .. } if name == "add"
    ));
    assert_eq!(args.len(), 2);
}

#[test]
fn rejects_trailing_comma_in_parameter_list() {
    assert_eq!(
        parse_source_err("int add(int x,) { return x; }")
            .kind
            .to_string(),
        "trailing comma"
    );
}

#[test]
fn parses_variable_declarations() {
    let body = main_body("int main() { int x = 1; char y; return x; }");
    let first_decl = single_decl(&body[0]);
    let second_decl = single_decl(&body[1]);

    assert_eq!(first_decl.base_ty, ParsedType::Int);
    assert_name(&first_decl.declarators[0].declarator, "x");
    assert!(matches!(
        first_decl.declarators[0].initializer,
        Some(Initializer::Expr(Expr::IntLiteral { value: 1, .. }))
    ));
    assert_eq!(second_decl.base_ty, ParsedType::Char);
    assert_name(&second_decl.declarators[0].declarator, "y");
    assert_eq!(second_decl.declarators[0].initializer, None);
}

// C23: 6.7.1/groups
#[test]
fn parses_multiple_local_declarators() {
    let body = main_body("int main() { int a, *p, arr[4]; return 0; }");

    let Statement::Decl(group) = &body[0] else {
        panic!("expected declaration statement");
    };
    assert_eq!(group.base_ty, ParsedType::Int);
    let decls = &group.declarators;
    assert_eq!(decls.len(), 3);
    assert_name(&decls[0].declarator, "a");
    assert_pointer_name(&decls[1].declarator, "p");
    assert_name(
        array_inner(&decls[2].declarator, Some(&array_bound(4, 28))),
        "arr",
    );
    assert!(decls.iter().all(|d| d.initializer.is_none()));
}

#[test]
fn parses_prefix_postfix_and_unary_expressions() {
    assert!(matches!(
        only_return_expr("int main() { return ++x; }"),
        Expr::PrefixInc { .. }
    ));
    assert!(matches!(
        only_return_expr("int main() { return x--; }"),
        Expr::PostfixDec { .. }
    ));
    assert!(matches!(
        only_return_expr("int main() { return !~ -x; }"),
        Expr::Unary {
            op: UnaryOp::LogicalNot,
            ..
        }
    ));
    assert!(matches!(
        only_return_expr("int main() { return &x; }"),
        Expr::Unary {
            op: UnaryOp::AddressOf,
            ..
        }
    ));
}

// C23: 6.5.18/sequencing
#[test]
fn comma_is_left_associative_and_binds_more_loosely_than_assignment() {
    let expr = only_return_expr("int main() { return x = 1, y = 2, x + y; }");
    let Expr::Binary {
        op: BinaryOp::Comma,
        left,
        ..
    } = expr
    else {
        panic!("expected comma at expression root");
    };
    let Expr::Binary {
        op: BinaryOp::Comma,
        left,
        right,
        ..
    } = *left
    else {
        panic!("expected the first two assignments to group together");
    };
    assert!(matches!(*left, Expr::Assign { .. }));
    assert!(matches!(*right, Expr::Assign { .. }));
}

// C23: 6.5.1/precedence
#[test]
fn parses_expression_precedence() {
    let expr = only_return_expr("int main() { return 1 + 2 * 3; }");
    let Expr::Binary {
        op: BinaryOp::Add,
        right,
        ..
    } = expr
    else {
        panic!("expected addition at expression root");
    };
    assert!(matches!(
        right.as_ref(),
        Expr::Binary {
            op: BinaryOp::Multiply,
            ..
        }
    ));

    let expr = only_return_expr("int main() { return (1 + 2) * 3; }");
    let Expr::Binary {
        op: BinaryOp::Multiply,
        left,
        ..
    } = expr
    else {
        panic!("expected multiplication at expression root");
    };
    assert!(matches!(
        left.as_ref(),
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));

    let expr = only_return_expr("int main() { return 1 | 2 && 3 || 4; }");
    assert!(matches!(
        expr,
        Expr::Binary {
            op: BinaryOp::LogicalOr,
            ..
        }
    ));
}

#[test]
fn parses_conditional_expression_and_preserves_question_span() {
    let source = "int main() { return flag ? 1 : 2; }";
    let expr = only_return_expr(source);
    let question = source
        .find('?')
        .expect("source should contain question mark");

    let Expr::Conditional {
        condition,
        true_expr,
        false_expr,
        span,
    } = expr
    else {
        panic!("expected conditional expression");
    };

    assert!(matches!(
        condition.as_ref(),
        Expr::Variable { name, .. } if name == "flag"
    ));
    assert!(matches!(
        true_expr.as_ref(),
        Expr::IntLiteral { value: 1, .. }
    ));
    assert!(matches!(
        false_expr.as_ref(),
        Expr::IntLiteral { value: 2, .. }
    ));
    assert_eq!(span.start, question);
    assert_eq!(span.end, question + 1);
}

// C23: 6.5.16p1/nesting
#[test]
fn conditional_is_right_associative_and_binds_tighter_than_assignment() {
    let expr = only_return_expr("int main() { return result = a ? 1 : b ? 2 : 3; }");
    let Expr::Assign { value, .. } = expr else {
        panic!("expected assignment at expression root");
    };
    let Expr::Conditional { false_expr, .. } = value.as_ref() else {
        panic!("expected conditional as assignment value");
    };
    assert!(matches!(false_expr.as_ref(), Expr::Conditional { .. }));
}

#[test]
fn assignment_after_false_operand_is_outside_conditional() {
    let expr = only_return_expr("int main() { return a ? b : c = d; }");
    let Expr::Assign { target, .. } = expr else {
        panic!("expected assignment at expression root");
    };
    assert!(matches!(target.as_ref(), Expr::Conditional { .. }));
}

// C23: 6.5.16p1/colon
#[test]
fn conditional_requires_colon() {
    let source = "int main() { return flag ? 1; }";
    let err = parse_source_err(source);
    let semicolon = source.find(';').expect("source should contain semicolon");

    assert_eq!(
        err.kind,
        ErrorKind::ExpectedToken {
            expected: "Colon".into(),
            found: "Semicolon".into()
        }
    );
    assert_eq!(err.span.start, semicolon);
    assert_eq!(err.span.end, semicolon + 1);
}

// C23: 6.5.1/precedence, 6.5.7/integer
#[test]
fn parses_left_associative_arithmetic() {
    let expr = only_return_expr("int main() { return 5 - 2 - 1; }");
    let Expr::Binary {
        op: BinaryOp::Subtract,
        left,
        ..
    } = expr
    else {
        panic!("expected subtraction at expression root");
    };
    assert!(matches!(
        left.as_ref(),
        Expr::Binary {
            op: BinaryOp::Subtract,
            ..
        }
    ));

    let expr = only_return_expr("int main() { return 1 + 2 + 3; }");
    let Expr::Binary {
        op: BinaryOp::Add,
        left,
        ..
    } = expr
    else {
        panic!("expected addition at expression root");
    };
    assert!(matches!(
        left.as_ref(),
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
}

#[test]
fn parses_assignment_expressions() {
    let body = main_body("int main() { x = 1; x += 2; return x; }");

    assert!(matches!(
        body[0],
        Statement::ExprStatement(Expr::Assign { .. })
    ));
    assert!(matches!(
        body[1],
        Statement::ExprStatement(Expr::CompoundAssign {
            op: BinaryOp::Add,
            ..
        })
    ));
}

#[test]
fn parses_assignment_to_non_variable_expression() {
    let expr = only_return_expr("int main() { return (1 + 2) = 3; }");

    let Expr::Assign { target, value, .. } = expr else {
        panic!("expected assignment expression");
    };

    assert!(matches!(
        target.as_ref(),
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
    assert!(matches!(value.as_ref(), Expr::IntLiteral { value: 3, .. }));
}

#[test]
fn parses_compound_assignment_to_non_variable_expression() {
    let expr = only_return_expr("int main() { return (1 + 2) += 3; }");

    let Expr::CompoundAssign {
        target, op, value, ..
    } = expr
    else {
        panic!("expected compound assignment expression");
    };

    assert_eq!(op, BinaryOp::Add);
    assert!(matches!(
        target.as_ref(),
        Expr::Binary {
            op: BinaryOp::Add,
            ..
        }
    ));
    assert!(matches!(value.as_ref(), Expr::IntLiteral { value: 3, .. }));
}

// C23: 6.8.7.1/jumps
#[test]
fn parses_loop_and_jump_statements() {
    let body = main_body(
        "int main() { while (x) break; do continue; while (x); for (i = 0; i < 3; i++) { x += i; } return 0; }",
    );

    assert!(matches!(body[0], Statement::While { .. }));
    assert!(matches!(body[1], Statement::DoWhile { .. }));
    assert!(matches!(body[2], Statement::For { .. }));
    assert!(matches!(body[3], Statement::Return { .. }));
}

#[test]
fn parses_bare_return_statement() {
    let statement = only_statement("void f() { return; }");

    assert!(matches!(statement, Statement::Return { expr: None, .. }));
}

// C23: 6.8.2/labels
#[test]
fn parses_switch_with_case_and_default_labels() {
    parse_source("int main() { int x = 1; switch (x) { case 0: return 10; default: return 20; } }");
}

// C23: 6.8.2/labels
#[test]
fn parses_stacked_case_labels_as_nested_statements() {
    let statement = only_statement("int main() { switch (x) { case 1: case 2: return 10; } }");
    let Statement::Switch { body, .. } = statement else {
        panic!("expected switch statement");
    };
    let Statement::Block(statements) = body.as_ref() else {
        panic!("expected switch block");
    };
    let Statement::Case { body, .. } = &statements[0] else {
        panic!("expected first case label");
    };
    let Statement::Case { body, .. } = body.as_ref() else {
        panic!("expected stacked case label");
    };

    assert!(matches!(body.as_ref(), Statement::Return { .. }));
}

#[test]
fn parses_switch_body_as_a_general_statement() {
    let statement = only_statement("int main() { switch (x) case 1: return 10; }");
    let Statement::Switch { body, .. } = statement else {
        panic!("expected switch statement");
    };

    assert!(matches!(body.as_ref(), Statement::Case { .. }));
}

// C23: 6.8.6.4/for
#[test]
fn parses_for_loop_clause_shapes() {
    let body = main_body(
        "int main() { for (;;) ; for (i = 0; i < 10; i = i + 1) ; for (int i = 0; i < 10; i = i + 1) ; for (; i < 10;) ; return 0; }",
    );

    let Statement::For {
        init,
        cond,
        post,
        body: for_body,
    } = &body[0]
    else {
        panic!("expected for statement");
    };
    assert!(init.is_none());
    assert!(cond.is_none());
    assert!(post.is_none());
    assert!(matches!(for_body.as_ref(), Statement::Empty));

    let Statement::For {
        init, cond, post, ..
    } = &body[1]
    else {
        panic!("expected for statement");
    };
    assert!(matches!(
        init.as_deref(),
        Some(Statement::ExprStatement(Expr::Assign { .. }))
    ));
    assert!(matches!(
        cond,
        Some(Expr::Binary {
            op: BinaryOp::Less,
            ..
        })
    ));
    assert!(matches!(post, Some(Expr::Assign { .. })));

    let Statement::For {
        init, cond, post, ..
    } = &body[2]
    else {
        panic!("expected for statement");
    };
    assert!(matches!(init.as_deref(), Some(Statement::Decl(_))));
    assert!(matches!(
        cond,
        Some(Expr::Binary {
            op: BinaryOp::Less,
            ..
        })
    ));
    assert!(matches!(post, Some(Expr::Assign { .. })));

    let Statement::For {
        init, cond, post, ..
    } = &body[3]
    else {
        panic!("expected for statement");
    };
    assert!(init.is_none());
    assert!(matches!(
        cond,
        Some(Expr::Binary {
            op: BinaryOp::Less,
            ..
        })
    ));
    assert!(post.is_none());
}

#[test]
fn rejects_malformed_control_flow_statements() {
    for (source, expected) in [
        ("int main() { if x return 1; }", "LParen"),
        ("int main() { while x return 1; }", "LParen"),
        ("int main() { do { } while (0) }", "Semicolon"),
        ("int main() { break }", "Semicolon"),
        ("int main() { continue }", "Semicolon"),
    ] {
        let err = parse_source_err(source);
        assert!(
            matches!(&err.kind, ErrorKind::ExpectedToken { expected: token, .. } if token == expected),
            "{source}: {err:?}"
        );
    }
}

// C23: 6.8.1/blocks
#[test]
fn parses_block_statements() {
    let body = main_body("int main() { { int x = 1; { x += 2; } } return x; }");

    assert!(matches!(body[0], Statement::Block(_)));
    assert!(matches!(body[1], Statement::Return { .. }));
}

// C23: 6.8.3/mixed
#[test]
fn parses_declarations_mixed_with_statements() {
    let body = main_body("int main() { int x = 1; x = x + 1; int y = x + 2; return y; }");

    assert_eq!(body.len(), 4);
    assert!(matches!(body[0], Statement::Decl(_)));
    assert!(matches!(body[1], Statement::ExprStatement(_)));
    assert!(matches!(body[2], Statement::Decl(_)));
    assert!(matches!(body[3], Statement::Return { .. }));

    let y_decl = single_decl(&body[2]);
    assert_name(&y_decl.declarators[0].declarator, "y");
    assert!(matches!(
        y_decl.declarators[0].initializer,
        Some(Initializer::Expr(Expr::Binary {
            op: BinaryOp::Add,
            ..
        }))
    ));
}

#[test]
fn parses_pointer_parameter_and_dereference_expression() {
    let program = parse_source("int first(char *buf) { return *buf; }");

    let function = &first_function(&program);
    let (_, params) = function_parts(&function.declarator);
    assert_eq!(params[0].base_ty, ParsedType::Char);
    assert_pointer_name(&params[0].declarator, "buf");

    let expr = return_expr(&function.body[0]);

    let Expr::Unary {
        op, expr: operand, ..
    } = expr
    else {
        panic!("expected unary expression");
    };

    assert_eq!(*op, UnaryOp::Dereference);
    assert!(matches!(
        operand.as_ref(),
        Expr::Variable { name, .. } if name == "buf"
    ));
}

#[test]
fn parses_dereference_assignment_expression_statement() {
    let program = parse_source("int write_first(char *p) { *p = 42; return *p; }");
    let body = &first_function(&program).body;

    let Statement::ExprStatement(Expr::Assign { target, value, .. }) = &body[0] else {
        panic!("expected dereference assignment expression statement");
    };

    assert!(matches!(
        target.as_ref(),
        Expr::Unary {
            op: UnaryOp::Dereference,
            ..
        }
    ));
    assert!(matches!(value.as_ref(), Expr::IntLiteral { value: 42, .. }));
}

// C23: 6.7.7.2/pointers
#[test]
fn parses_pointer_local_declarations() {
    let program =
        parse_source("int main() { char *buf; int **cursor; unsigned int *sums; return 0; }");

    let body = &first_function(&program).body;

    let buf = single_decl(&body[0]);
    assert_eq!(buf.base_ty, ParsedType::Char);
    assert_pointer_name(&buf.declarators[0].declarator, "buf");
    let cursor = single_decl(&body[1]);
    assert_eq!(cursor.base_ty, ParsedType::Int);
    assert_pointer_name(pointer_inner(&cursor.declarators[0].declarator), "cursor");
    let sums = single_decl(&body[2]);
    assert_eq!(sums.base_ty, ParsedType::UnsignedInt);
    assert_pointer_name(&sums.declarators[0].declarator, "sums");
}

#[test]
fn parses_signed_type_specifiers() {
    let program = parse_source(
        "int main() { signed a; signed int b; signed long c; signed long int d; return 0; }",
    );

    let body = &first_function(&program).body;

    assert_eq!(single_decl(&body[0]).base_ty, ParsedType::Int);

    assert_eq!(single_decl(&body[1]).base_ty, ParsedType::Int);

    assert_eq!(single_decl(&body[2]).base_ty, ParsedType::Long);

    assert_eq!(single_decl(&body[3]).base_ty, ParsedType::Long);
}

// C23: 6.7.7.3/arrays
#[test]
fn parses_array_local_declarations() {
    let program =
        parse_source("int main() { char buf[3]; int nums[10]; char text[] = \"abc\"; return 0; }");

    let body = &first_function(&program).body;

    for (statement, ty, name, bound) in [
        (&body[0], ParsedType::Char, "buf", Some(array_bound(3, 22))),
        (&body[1], ParsedType::Int, "nums", Some(array_bound(10, 35))),
        (&body[2], ParsedType::Char, "text", None),
    ] {
        let group = single_decl(statement);
        assert_eq!(group.base_ty, ty);
        assert_name(
            array_inner(&group.declarators[0].declarator, bound.as_ref()),
            name,
        );
    }
}

// C23: 6.7.7.1/grouping
#[test]
fn preserves_parenthesized_declarator_groups() {
    let program = parse_source("int main() { int (x); int ((*p)); return 0; }");

    let body = &first_function(&program).body;

    let x = single_decl(&body[0]);
    assert_eq!(x.base_ty, ParsedType::Int);
    assert_name(grouped_inner(&x.declarators[0].declarator), "x");
    let p = single_decl(&body[1]);
    assert_eq!(p.base_ty, ParsedType::Int);
    assert_pointer_name(
        grouped_inner(grouped_inner(&p.declarators[0].declarator)),
        "p",
    );
}

// C23: 6.7.7.1/grouping
#[test]
fn parenthesized_pointer_to_array_differs_from_array_of_pointers() {
    let program = parse_source("int main() { int (*p)[3]; int *q[3]; return 0; }");
    let body = &first_function(&program).body;

    let pointer = single_decl(&body[0]);
    assert_eq!(pointer.base_ty, ParsedType::Int);
    let inner = array_inner(
        &pointer.declarators[0].declarator,
        Some(&array_bound(3, 22)),
    );
    assert_pointer_name(grouped_inner(inner), "p");
    let array = single_decl(&body[1]);
    assert_eq!(array.base_ty, ParsedType::Int);
    let inner = pointer_inner(&array.declarators[0].declarator);
    assert_name(array_inner(inner, Some(&array_bound(3, 33))), "q");
}

// C23: 6.7.7.2/pointers
#[test]
fn parses_parenthesized_function_pointer_declaration() {
    let program = parse_source("int main() { int (*fp)(int, char *); return 0; }");
    let decl = single_decl(&first_function(&program).body[0]);

    assert_eq!(decl.base_ty, ParsedType::Int);
    let DeclaratorKind::Function { inner, params } = &decl.declarators[0].declarator.kind else {
        panic!("expected function declarator");
    };
    assert_pointer_name(grouped_inner(inner), "fp");
    assert_eq!(
        params.as_slice(),
        &[
            ParamDecl {
                base_ty: ParsedType::Int,
                spec_span: common::span_from(23, 26),
                declarator: Declarator {
                    kind: DeclaratorKind::Abstract
                }
            },
            ParamDecl {
                base_ty: ParsedType::Char,
                spec_span: common::span_from(28, 32),
                declarator: Declarator {
                    kind: DeclaratorKind::Pointer(Box::new(Declarator {
                        kind: DeclaratorKind::Abstract
                    }))
                }
            },
        ]
    );
}

#[test]
fn parses_array_initializer_list() {
    let program = parse_source("int main() { char buf[3] = {1, 2, 3}; return 0; }");

    let init = &single_decl(&first_function(&program).body[0]).declarators[0].initializer;

    let Some(Initializer::List(values)) = init else {
        panic!("expected initializer list");
    };

    assert_eq!(values.len(), 3);
    assert!(matches!(values[0], Expr::IntLiteral { value: 1, .. }));
    assert!(matches!(values[1], Expr::IntLiteral { value: 2, .. }));
    assert!(matches!(values[2], Expr::IntLiteral { value: 3, .. }));
}

// C23: 6.7.11p1/lists
#[test]
fn parses_array_initializer_list_with_trailing_comma() {
    let program = parse_source("int main() { char buf[3] = {1, 2, 3,}; return 0; }");

    let init = &single_decl(&first_function(&program).body[0]).declarators[0].initializer;

    let Some(Initializer::List(values)) = init else {
        panic!("expected initializer list");
    };

    assert_eq!(values.len(), 3);
    assert!(matches!(values[0], Expr::IntLiteral { value: 1, .. }));
    assert!(matches!(values[1], Expr::IntLiteral { value: 2, .. }));
    assert!(matches!(values[2], Expr::IntLiteral { value: 3, .. }));
}

// C23: 6.7.11p1/lists
#[test]
fn parses_empty_array_initializer_list() {
    let program = parse_source("int main() { int nums[2] = {}; return 0; }");

    let init = &single_decl(&first_function(&program).body[0]).declarators[0].initializer;

    let Some(Initializer::List(values)) = init else {
        panic!("expected initializer list");
    };

    assert!(values.is_empty());
}

#[test]
fn parses_array_of_pointers_declaration() {
    let program = parse_source("int main() { char *bufs[4]; return 0; }");

    let decl = single_decl(&first_function(&program).body[0]);

    assert_eq!(decl.base_ty, ParsedType::Char);
    let inner = pointer_inner(&decl.declarators[0].declarator);
    assert_name(array_inner(inner, Some(&array_bound(4, 24))), "bufs");
}

// C23: 6.7.4.1/const
#[test]
fn parses_const_arg() {
    let program = parse_source("unsigned long f(const unsigned char *buf) { return buf[0];}");

    let function = &first_function(&program);
    let (_, params) = function_parts(&function.declarator);
    assert_eq!(function.base_ty, ParsedType::UnsignedLong);
    assert_name(function_parts(&function.declarator).0, "f");
    assert_eq!(params.len(), 1);
    assert_eq!(params[0].base_ty, ParsedType::UnsignedChar);
    assert_pointer_name(&params[0].declarator, "buf");
}

// C23: 6.7.4.1/const
#[test]
fn parses_const_decl() {
    let program =
        parse_source("unsigned long f(unsigned char *buf) { const int x = 4; return x; }");

    let function = &first_function(&program);
    let (_, params) = function_parts(&function.declarator);
    assert_eq!(function.base_ty, ParsedType::UnsignedLong);
    assert_name(function_parts(&function.declarator).0, "f");
    assert_eq!(params.len(), 1);
    assert_eq!(params[0].base_ty, ParsedType::UnsignedChar);
    assert_pointer_name(&params[0].declarator, "buf");
}

// C23: 6.5.5/scalar, 6.7.8/abstract
#[test]
fn parses_scalar_cast_expressions() {
    let expr = only_return_expr("int main() { return (unsigned)1; }");

    let Expr::Cast { ty, expr, .. } = expr else {
        panic!("expected cast expression");
    };

    assert_eq!(ty, ParsedType::UnsignedInt);
    assert!(matches!(expr.as_ref(), Expr::IntLiteral { value: 1, .. }));
}

#[test]
fn parses_const_qualified_cast_expressions() {
    let expr = only_return_expr("int main() { return (const unsigned long)1; }");

    let Expr::Cast { ty, expr, .. } = expr else {
        panic!("expected cast expression");
    };

    assert_eq!(ty, ParsedType::UnsignedLong);
    assert!(matches!(expr.as_ref(), Expr::IntLiteral { value: 1, .. }));
}

#[test]
fn cast_has_unary_precedence() {
    let expr = only_return_expr("int main() { return (unsigned)-1 + 2; }");

    let Expr::Binary {
        op: BinaryOp::Add,
        left,
        right,
        ..
    } = expr
    else {
        panic!("expected addition expression");
    };

    assert!(matches!(
        left.as_ref(),
        Expr::Cast {
            ty: ParsedType::UnsignedInt,
            expr,
            ..
        } if matches!(expr.as_ref(), Expr::Unary { op: UnaryOp::Negate, .. })
    ));
    assert!(matches!(right.as_ref(), Expr::IntLiteral { value: 2, .. }));
}

#[test]
fn sizeof_can_start_an_expression_statement() {
    assert!(matches!(
        only_statement("int main(void) { sizeof(int); }"),
        Statement::ExprStatement(Expr::SizeOfType { .. })
    ));
}

#[test]
fn string_literal_can_start_an_expression_statement() {
    assert!(matches!(
        only_statement(r#"int main(void) { "abc"; }"#),
        Statement::ExprStatement(Expr::StringLiteral { bytes, .. }) if bytes == b"abc"
    ));
}

#[test]
fn address_of_can_start_a_for_initializer() {
    let Statement::For { init, .. } = only_statement("int f(int x) { for (&x; 0;) ; }") else {
        panic!("expected for statement");
    };
    assert!(matches!(
        init.as_deref(),
        Some(Statement::ExprStatement(Expr::Unary {
            op: UnaryOp::AddressOf,
            ..
        }))
    ));
}

// C23: 6.5.4.4/size, 6.7.8/abstract
#[test]
fn parses_sizeof_type_and_expression_forms() {
    let type_expr = only_return_expr("int main() { return sizeof(int); }");
    let Expr::SizeOfType { ty, .. } = type_expr else {
        panic!("expected sizeof type expression");
    };
    assert_eq!(ty, ParsedType::Int);

    let pointer_type_expr = only_return_expr("int main() { return sizeof(char *); }");
    let Expr::SizeOfType { ty, .. } = pointer_type_expr else {
        panic!("expected sizeof pointer type expression");
    };
    assert_eq!(ty, ParsedType::Pointer(Box::new(ParsedType::Char)));

    let body = main_body("int main() { int x; return sizeof x; }");
    let value_expr = return_expr(&body[1]);
    let Expr::SizeOfExpr { expr, .. } = value_expr else {
        panic!("expected sizeof expression");
    };
    assert!(matches!(expr.as_ref(), Expr::Variable { name, .. } if name == "x"));
}

#[test]
fn parses_string_literal_expressions() {
    let expr = only_return_expr("int main() { return \"abc\"; }");
    let Expr::StringLiteral { bytes, .. } = expr else {
        panic!("expected string literal expression");
    };

    assert_eq!(bytes, b"abc".to_vec());
}

// C23: 5.1.1.2/concatenate
#[test]
fn parses_adjacent_string_literals_as_one_expression() {
    let expr = only_return_expr("int main() { return \"foo\" \"bar\"; }");
    let Expr::StringLiteral { bytes, .. } = expr else {
        panic!("expected string literal expression");
    };

    assert_eq!(bytes, b"foobar".to_vec());
}

// C23: 6.5.3.1/chaining
#[test]
fn parses_string_literal_postfix_indexing() {
    let expr = only_return_expr("int main() { return \"abc\"[1]; }");
    let Expr::Index { base, index, .. } = expr else {
        panic!("expected index expression");
    };

    assert!(matches!(
        base.as_ref(),
        Expr::StringLiteral { bytes, .. } if bytes == b"abc"
    ));
    assert!(matches!(index.as_ref(), Expr::IntLiteral { value: 1, .. }));
}

#[test]
fn parses_sizeof_string_literal_as_expression() {
    let expr = only_return_expr("int main() { return sizeof(\"abc\"); }");
    let Expr::SizeOfExpr { expr, .. } = expr else {
        panic!("expected sizeof expression");
    };

    assert!(matches!(
        expr.as_ref(),
        Expr::StringLiteral { bytes, .. } if bytes == b"abc"
    ));
}

#[test]
fn sizeof_parenthesized_identifier_uses_typedef_lookup() {
    let type_expr = only_return_expr("typedef int T; int main() { return sizeof(T); }");
    let Expr::SizeOfType { ty, .. } = type_expr else {
        panic!("expected sizeof(type)")
    };
    assert_eq!(ty, typedef_name("T", 42));

    let body = main_body("typedef int T; int main() { int T; return sizeof(T); }");
    let value_expr = return_expr(&body[1]);
    let Expr::SizeOfExpr { expr, .. } = value_expr else {
        panic!("expected sizeof expression after object shadows typedef");
    };
    assert!(matches!(expr.as_ref(), Expr::Variable { name, .. } if name == "T"));
}

#[test]
fn sizeof_has_unary_precedence() {
    let body = main_body("int main() { int x; return sizeof x + 1; }");
    let expr = return_expr(&body[1]);

    let Expr::Binary {
        op: BinaryOp::Add,
        left,
        right,
        ..
    } = expr
    else {
        panic!("expected addition expression");
    };

    assert!(matches!(left.as_ref(), Expr::SizeOfExpr { .. }));
    assert!(matches!(right.as_ref(), Expr::IntLiteral { value: 1, .. }));
}

fn assert_name(declarator: &Declarator, expected: &str) {
    let DeclaratorKind::Name { name, .. } = &declarator.kind else {
        panic!("expected a name");
    };
    assert_eq!(name, expected);
}

fn assert_pointer_name(declarator: &Declarator, expected: &str) {
    assert_name(pointer_inner(declarator), expected);
}

#[test]
fn rejects_initializer_on_later_typedef_declarator() {
    for source in [
        "typedef int A, B = 1;",
        "int main() { typedef int A, B = 1; }",
    ] {
        let err = parse_source_err(source);
        assert_eq!(err.code(), ErrorCode::TypedefInitializer);
        let equal = source.find('=').unwrap();
        assert_eq!(err.span, common::span_from(equal, equal + 1));
    }
}

#[test]
fn parses_typedef_declarations() {
    let program = parse_source(
        "typedef unsigned long uLong;\ntypedef unsigned char *BytefPtr;\nint main() { return 0; }",
    );

    assert_eq!(program.declarations.len(), 3);

    let ExternalDecl::Declaration(first) = &program.declarations[0] else {
        panic!("expected first declaration to be typedef");
    };
    assert_eq!(first.storage_class, Some(rivet::ast::StorageClass::Typedef));
    assert_eq!(first.base_ty, ParsedType::UnsignedLong);
    assert_name(&first.declarators[0].declarator, "uLong");

    let ExternalDecl::Declaration(second) = &program.declarations[1] else {
        panic!("expected second declaration to be typedef");
    };
    assert_eq!(
        second.storage_class,
        Some(rivet::ast::StorageClass::Typedef)
    );
    assert_eq!(second.base_ty, ParsedType::UnsignedChar);
    assert_pointer_name(&second.declarators[0].declarator, "BytefPtr");

    let function = first_function(&program);
    assert_name(function_parts(&function.declarator).0, "main");
}

// C23: 6.7.9/aliases
#[test]
fn parses_multiple_typedef_declarators() {
    let program = parse_source("typedef unsigned long uLong, *uLongp;\nint main() { return 0; }");

    assert_eq!(program.declarations.len(), 2);
    let ExternalDecl::Declaration(group) = &program.declarations[0] else {
        panic!("expected a typedef group");
    };
    assert_eq!(group.storage_class, Some(rivet::ast::StorageClass::Typedef));
    assert_eq!(group.base_ty, ParsedType::UnsignedLong);
    assert_eq!(group.declarators.len(), 2);
    assert_name(&group.declarators[0].declarator, "uLong");
    assert_pointer_name(&group.declarators[1].declarator, "uLongp");

    let function = first_function(&program);
    assert_name(function_parts(&function.declarator).0, "main");
}

#[test]
fn parses_function_pointer_typedef() {
    let program = parse_source("typedef int (*handler)(int, char *buf);\nint main() { return 0; }");

    assert_eq!(program.declarations.len(), 2);

    let ExternalDecl::Declaration(typedef) = &program.declarations[0] else {
        panic!("expected typedef declaration");
    };
    assert_eq!(
        typedef.storage_class,
        Some(rivet::ast::StorageClass::Typedef)
    );
    assert_eq!(typedef.base_ty, ParsedType::Int);
    let DeclaratorKind::Function { inner, params } = &typedef.declarators[0].declarator.kind else {
        panic!("expected a function declarator");
    };
    let DeclaratorKind::Grouped(pointer) = &inner.kind else {
        panic!("expected a grouped pointer");
    };
    assert_pointer_name(pointer, "handler");
    assert_eq!(
        params.as_slice(),
        &[
            ParamDecl {
                base_ty: ParsedType::Int,
                spec_span: common::span_from(23, 26),
                declarator: Declarator {
                    kind: DeclaratorKind::Abstract
                }
            },
            ParamDecl {
                base_ty: ParsedType::Char,
                spec_span: common::span_from(28, 32),
                declarator: Declarator {
                    kind: DeclaratorKind::Pointer(Box::new(Declarator {
                        kind: DeclaratorKind::Name {
                            name: "buf".to_owned(),
                            name_span: common::span_from(34, 37)
                        }
                    }))
                }
            },
        ]
    );

    let function = first_function(&program);
    assert_name(function_parts(&function.declarator).0, "main");
}

fn assert_int_x_char_y_fields(fields: &[DeclarationGroup]) {
    assert_eq!(fields.len(), 2);
    for (group, ty, name) in [
        (&fields[0], ParsedType::Int, "x"),
        (&fields[1], ParsedType::Char, "y"),
    ] {
        assert_eq!(group.base_ty, ty);
        assert_eq!(group.declarators.len(), 1);
        assert_name(&group.declarators[0].declarator, name);
    }
}

// C23: 6.7.3.2/fields
#[test]
fn comma_separated_struct_fields_share_one_declaration_group() {
    let program = parse_source("struct Box { struct { int x; } a, *p; };");
    let ExternalDecl::Declaration(DeclarationGroup {
        base_ty: ParsedType::Struct {
            fields: Some(fields),
            ..
        },
        ..
    }) = &program.declarations[0]
    else {
        panic!("expected complete struct declaration");
    };
    assert_eq!(fields.len(), 1);
    assert!(matches!(
        fields[0].base_ty,
        ParsedType::Struct {
            name: None,
            fields: Some(_)
        }
    ));
    let decls = &fields[0].declarators;
    assert_eq!(decls.len(), 2);
    assert_name(&decls[0].declarator, "a");
    assert_pointer_name(&decls[1].declarator, "p");
}

#[test]
fn rejects_initializer_on_later_struct_field() {
    let err = parse_source_err("struct Pair { int x, y = 1; };");
    assert_eq!(err.code(), ErrorCode::FieldInitializer);
}

#[test]
fn tag_declaration_alone_does_not_supply_a_struct_field() {
    let err = parse_source_err("struct Outer { struct Inner; };");
    assert_eq!(err.code(), ErrorCode::EmptyStruct);
}

#[test]
fn parses_anonymous_struct_typedef() {
    let program = parse_source("typedef struct { int x; char y; } Pair;\nint main() { return 0; }");

    let ExternalDecl::Declaration(typedef) = &program.declarations[0] else {
        panic!("expected typedef declaration");
    };
    assert_eq!(
        typedef.storage_class,
        Some(rivet::ast::StorageClass::Typedef)
    );
    assert_name(&typedef.declarators[0].declarator, "Pair");

    let ParsedType::Struct {
        name: None,
        fields: Some(fields),
    } = &typedef.base_ty
    else {
        panic!("expected struct typedef type");
    };
    assert_int_x_char_y_fields(fields);
}

#[test]
fn parses_opaque_tagged_struct_typedef() {
    let program = parse_source("typedef struct FILE FILE;\nint main() { return 0; }");

    let ExternalDecl::Declaration(typedef) = &program.declarations[0] else {
        panic!("expected typedef declaration");
    };
    assert_eq!(
        typedef.storage_class,
        Some(rivet::ast::StorageClass::Typedef)
    );

    assert_name(&typedef.declarators[0].declarator, "FILE");
    assert_eq!(
        typedef.base_ty,
        ParsedType::Struct {
            name: Some("FILE".to_string()),
            fields: None,
        }
    );
}

#[test]
fn parses_standalone_opaque_struct_tag_declaration() {
    let program = parse_source("struct FILE;\nint main() { return 0; }");

    let ExternalDecl::Declaration(DeclarationGroup { base_ty: ty, .. }) = &program.declarations[0]
    else {
        panic!("expected type declaration");
    };

    assert_eq!(
        ty,
        &ParsedType::Struct {
            name: Some("FILE".to_string()),
            fields: None,
        }
    );
}

#[test]
fn parses_local_anonymous_struct_object() {
    let body = main_body("int main() { struct { int x; char y; } value; return sizeof(value); }");
    let decl = single_decl(&body[0]);

    let ParsedType::Struct {
        name: None,
        fields: Some(fields),
    } = &decl.base_ty
    else {
        panic!("expected local struct object type");
    };
    assert_name(&decl.declarators[0].declarator, "value");
    assert_int_x_char_y_fields(fields);
}

#[test]
fn parses_standalone_complete_struct_tag_definition() {
    let program = parse_source("struct Point { int x; char y; };\nint main() { return 0; }");

    let ExternalDecl::Declaration(DeclarationGroup { base_ty: ty, .. }) = &program.declarations[0]
    else {
        panic!("expected type declaration");
    };

    let ParsedType::Struct {
        name: Some(name),
        fields: Some(fields),
    } = ty
    else {
        panic!("expected complete tagged struct type declaration");
    };

    assert_eq!(name, "Point");
    assert_int_x_char_y_fields(fields);
}

#[test]
fn parses_pointer_to_opaque_tagged_struct() {
    let body = main_body("int main() { struct FILE *file; return sizeof(file); }");
    let decl = single_decl(&body[0]);

    assert_pointer_name(&decl.declarators[0].declarator, "file");
    assert_eq!(
        decl.base_ty,
        ParsedType::Struct {
            name: Some("FILE".to_string()),
            fields: None
        }
    );
}

#[test]
fn parses_complete_tagged_struct_object() {
    let program = parse_source("struct Point { int x; char y; } point;\nint main() { return 0; }");

    let ExternalDecl::Declaration(global) = &program.declarations[0] else {
        panic!("expected global declaration");
    };

    assert_name(&global.declarators[0].declarator, "point");
    let ParsedType::Struct {
        name: Some(name),
        fields: Some(fields),
    } = &global.base_ty
    else {
        panic!("expected complete tagged struct type");
    };
    assert_eq!(name, "Point");
    assert_int_x_char_y_fields(fields);
}

#[test]
fn parses_pointer_to_struct_typedef() {
    let body = main_body(
        "typedef struct { char *ptr; unsigned long num_left; } Ctx;\nint main() { Ctx *p; return sizeof(p); }",
    );
    let decl = single_decl(&body[0]);

    assert_pointer_name(&decl.declarators[0].declarator, "p");
    assert_eq!(decl.base_ty, typedef_name("Ctx", 72));
}

#[test]
fn parses_direct_struct_member_access() {
    let expr = only_return_expr("int main() { return value.x; }");

    let Expr::Member {
        base,
        access,
        field,
        ..
    } = expr
    else {
        panic!("expected member access expression");
    };

    assert!(matches!(
        base.as_ref(),
        Expr::Variable { name, .. } if name == "value"
    ));
    assert_eq!(access, MemberAccessKind::Direct);
    assert_eq!(field, "x");
}

#[test]
fn parses_pointer_struct_member_access() {
    let expr = only_return_expr("int main() { return ctx->ptr; }");

    let Expr::Member {
        base,
        access,
        field,
        ..
    } = expr
    else {
        panic!("expected member access expression");
    };

    assert!(matches!(
        base.as_ref(),
        Expr::Variable { name, .. } if name == "ctx"
    ));
    assert_eq!(access, MemberAccessKind::Pointer);
    assert_eq!(field, "ptr");
}

// C23: 6.5.3.1/chaining
#[test]
fn parses_member_access_as_postfix_expression() {
    let expr = only_return_expr("int main() { return ctx->ptr[0]; }");

    let Expr::Index { base, index, .. } = expr else {
        panic!("expected indexed expression");
    };
    let Expr::Member {
        base,
        access,
        field,
        ..
    } = base.as_ref()
    else {
        panic!("expected member access expression");
    };

    assert!(matches!(
        base.as_ref(),
        Expr::Variable { name, .. } if name == "ctx"
    ));
    assert_eq!(*access, MemberAccessKind::Pointer);
    assert_eq!(field, "ptr");
    assert!(matches!(index.as_ref(), Expr::IntLiteral { value: 0, .. }));
}

#[test]
fn parses_typedef_names_as_types() {
    let program = parse_source(
        "typedef unsigned long uLong;\ntypedef unsigned char Bytef;\nuLong f(const Bytef *buf) { return buf[0]; }",
    );

    let function = first_function(&program);
    let (_, params) = function_parts(&function.declarator);
    assert_eq!(function.base_ty, typedef_name("uLong", 58));
    assert_name(function_parts(&function.declarator).0, "f");
    assert_eq!(params[0].base_ty, typedef_name("Bytef", 72));
    assert_pointer_name(&params[0].declarator, "buf");
}

#[test]
fn parses_local_typedef_declarations() {
    let body = main_body("int main() { typedef char T, *Ptr; T x; return 0; }");

    let Statement::Typedef(names) = &body[0] else {
        panic!("expected local typedefs");
    };
    assert_eq!(names.base_ty, ParsedType::Char);
    assert_eq!(names.declarators.len(), 2);
    assert_name(&names.declarators[0].declarator, "T");
    assert_pointer_name(&names.declarators[1].declarator, "Ptr");
    let decl = single_decl(&body[1]);
    assert_name(&decl.declarators[0].declarator, "x");
    assert_eq!(decl.base_ty, typedef_name("T", 35));
}

#[test]
fn local_typedef_shadows_outer_typedef() {
    let body = main_body("typedef int T; int main() { typedef char T; T x; return 0; }");

    assert!(matches!(body[0], Statement::Typedef(_)));
    let decl = single_decl(&body[1]);
    assert_name(&decl.declarators[0].declarator, "x");
    assert_eq!(decl.base_ty, typedef_name("T", 44));
}

#[test]
fn typedef_scope_is_restored_after_block() {
    let body = main_body("typedef int T; int main() { { typedef char T; T x; } T y; return 0; }");

    let Statement::Block(block) = &body[0] else {
        panic!("expected block statement");
    };
    assert!(matches!(block[0], Statement::Typedef(_)));
    let inner_decl = single_decl(&block[1]);
    assert_name(&inner_decl.declarators[0].declarator, "x");
    assert_eq!(inner_decl.base_ty, typedef_name("T", 46));

    let outer_decl = single_decl(&body[1]);
    assert_name(&outer_decl.declarators[0].declarator, "y");
    assert_eq!(outer_decl.base_ty, typedef_name("T", 53));
}

#[test]
fn object_declaration_shadows_typedef_name() {
    let body = main_body("typedef int T; int main() { int T = 3; return T; }");

    let decl = single_decl(&body[0]);
    assert_name(&decl.declarators[0].declarator, "T");
    assert_eq!(decl.base_ty, ParsedType::Int);
    assert!(matches!(return_expr(&body[1]), Expr::Variable { name, .. } if name == "T"));
}

// C23: 6.2.1/typedef
#[test]
fn parameter_name_shadows_typedef_name_in_function_body() {
    let program = parse_source("typedef int T; int main(int T) { return T; }");
    let function = first_function(&program);
    let (_, params) = function_parts(&function.declarator);

    assert_name(&params[0].declarator, "T");
    assert!(matches!(
        return_expr(&function.body[0]),
        Expr::Variable { name, .. } if name == "T"
    ));
}

// C23: 6.2.1/typedef, 6.8.6.1/scope
#[test]
fn for_init_object_name_scope_is_restored_after_loop() {
    let body = main_body(
        "typedef int T; int main() { for (int T = 0; T < 1; T = T + 1) { } T y; return 0; }",
    );

    assert!(matches!(body[0], Statement::For { .. }));
    let decl = single_decl(&body[1]);
    assert_name(&decl.declarators[0].declarator, "y");
    assert_eq!(decl.base_ty, typedef_name("T", 66));
}

#[test]
fn rejects_duplicate_typedef_names() {
    let err = parse_source_err("typedef unsigned long uLong;\ntypedef unsigned int *uLong;");

    assert_eq!(
        err.kind,
        ErrorKind::DuplicateTypedefName {
            name: "uLong".into()
        }
    );
}

// C23: 6.7.3.3/enums
#[test]
fn parses_anonymous_enum_object() {
    let program = parse_source("enum { A, B = 4, C, } value;\nint main() { return 0; }");

    let ExternalDecl::Declaration(global) = &program.declarations[0] else {
        panic!("expected global declaration");
    };
    assert_name(&global.declarators[0].declarator, "value");

    let ParsedType::Enum {
        name: None,
        enumerators: Some(enumerators),
    } = &global.base_ty
    else {
        panic!("expected anonymous enum type");
    };

    assert_eq!(enumerators.len(), 3);
    assert_eq!(enumerators[0].name, "A");
    assert!(enumerators[0].value.is_none());
    assert_eq!(enumerators[1].name, "B");
    assert!(matches!(
        enumerators[1].value,
        Some(Expr::IntLiteral { value: 4, .. })
    ));
    assert_eq!(enumerators[2].name, "C");
    assert!(enumerators[2].value.is_none());
}

// C23: 6.7.3.3/enums
#[test]
fn parses_named_enum_definition_and_reference() {
    let program = parse_source(
        "enum Mode { Auto, Always = 3 } first;\nenum Mode second;\nint main() { return 0; }",
    );

    let ExternalDecl::Declaration(first) = &program.declarations[0] else {
        panic!("expected first global declaration");
    };
    let ParsedType::Enum {
        name: Some(name),
        enumerators: Some(enumerators),
    } = &first.base_ty
    else {
        panic!("expected complete named enum type");
    };
    assert_eq!(name, "Mode");
    assert_eq!(enumerators.len(), 2);
    assert_eq!(enumerators[0].name, "Auto");
    assert_eq!(enumerators[1].name, "Always");

    let ExternalDecl::Declaration(second) = &program.declarations[1] else {
        panic!("expected second global declaration");
    };
    assert_eq!(
        second.base_ty,
        ParsedType::Enum {
            name: Some("Mode".to_string()),
            enumerators: None,
        }
    );
}

// C23: 6.7.3.3/enums
#[test]
fn parses_standalone_enum_definition() {
    let program =
        parse_source("enum Mode { Auto, Always = 3 };\nenum Mode value;\nint main() { return 0; }");

    let ExternalDecl::Declaration(DeclarationGroup { base_ty: ty, .. }) = &program.declarations[0]
    else {
        panic!("expected standalone enum type declaration");
    };
    let ParsedType::Enum {
        name: Some(name),
        enumerators: Some(enumerators),
    } = ty
    else {
        panic!("expected complete named enum type");
    };
    assert_eq!(name, "Mode");
    assert_eq!(enumerators.len(), 2);
    assert_eq!(enumerators[0].name, "Auto");
    assert_eq!(enumerators[1].name, "Always");

    let ExternalDecl::Declaration(global) = &program.declarations[1] else {
        panic!("expected global declaration using enum tag");
    };
    assert_eq!(
        global.base_ty,
        ParsedType::Enum {
            name: Some("Mode".to_string()),
            enumerators: None,
        }
    );
}

#[test]
fn rejects_empty_enum_definition() {
    let err = parse_source_err("enum {} value;\nint main() { return 0; }");

    assert_eq!(err.code(), ErrorCode::EmptyEnum);
}

// C23: 6.7.3.1/short
#[test]
fn parses_short_with_implicit_signedness() {
    for spec in ["short", "short int", "int short"] {
        let decl = only_statement(&format!("int main(void) {{ {spec} x; }}"));
        assert_eq!(single_decl(&decl).base_ty, ParsedType::Short, "{spec}");
    }
}

// C23: 6.7.3.1/short
#[test]
fn parses_short_with_explicit_signedness_in_either_order() {
    for (sign, expected) in [
        ("signed", ParsedType::Short),
        ("unsigned", ParsedType::UnsignedShort),
    ] {
        for spec in [
            format!("{sign} short"),
            format!("short {sign}"),
            format!("{sign} short int"),
            format!("short {sign} int"),
            format!("int short {sign}"),
        ] {
            let decl = only_statement(&format!("int main(void) {{ {spec} x; }}"));
            assert_eq!(single_decl(&decl).base_ty, expected, "{spec}");
        }
    }
}

// C23: 6.7.3.1/combinations
#[test]
fn rejects_conflicting_short_specifiers() {
    for spec in [
        "short short",
        "short char",
        "short void",
        "signed unsigned short",
    ] {
        parse_source_err(&format!("int main(void) {{ {spec} x; }}"));
    }
}

fn assert_duplicate_specifier_span(decl: &str, keyword: &str) {
    let source = format!("int main(void) {{ {decl} return 0; }}");
    let err = parse_source_err(&source);
    let start = source.rfind(keyword).unwrap();
    assert_eq!(err.span.start, start, "{decl}");
    assert_eq!(err.span.end, start + keyword.len(), "{decl}");
}

#[test]
fn boolean_literals_can_start_statements_and_preserve_their_spans() {
    for (literal, expected) in [("true", true), ("false", false)] {
        let source = format!("int main(void) {{ {literal}; }}");
        let Statement::ExprStatement(expr) = only_statement(&source) else {
            panic!("expected an expression statement");
        };
        let span = expr.diagnostic_span();
        assert_eq!(&source[span.start..span.end], literal);
        assert!(matches!(expr, Expr::BoolLiteral { value, .. } if value == expected));
    }
}

// C23: 6.7.3.1/bool
#[test]
fn both_bool_spellings_declare_the_same_type() {
    for spec in ["bool", "_Bool"] {
        let decl = only_statement(&format!("int main(void) {{ {spec} x; }}"));
        assert_eq!(single_decl(&decl).base_ty, ParsedType::Bool, "{spec}");
    }
}

// C23: 6.7.3.1/bool
#[test]
fn rejects_signedness_and_width_modifiers_on_bool() {
    for spec in ["unsigned bool", "bool signed", "short bool", "_Bool long"] {
        parse_source_err(&format!("int main(void) {{ {spec} x; }}"));
    }
}

#[test]
fn mixing_bool_spellings_reports_the_duplicate_specifier() {
    assert_duplicate_specifier_span("bool _Bool x;", "_Bool");
}

// C23: 6.7.3.1/combinations
#[test]
fn rejects_repeated_builtin_specifiers_unsigned() {
    assert_duplicate_specifier_span("unsigned unsigned int x;", "unsigned");
}

#[test]
fn rejects_repeated_builtin_specifiers_signed() {
    assert_duplicate_specifier_span("signed short signed x;", "signed");
}

#[test]
fn rejects_repeated_builtin_specifiers_void() {
    assert_duplicate_specifier_span("void void *x;", "void");
}

// C23: 6.7.4.1/const
#[test]
fn repeated_const_qualifiers_are_allowed() {
    let decl = only_statement("int main(void) { const unsigned const short x; }");
    assert_eq!(single_decl(&decl).base_ty, ParsedType::UnsignedShort);
}

// C23: 6.7.3.1/char
#[test]
fn char_specifiers_preserve_the_character_base_type() {
    for (spec, expected) in [
        ("char", ParsedType::Char),
        ("signed char", ParsedType::SignedChar),
        ("unsigned char", ParsedType::UnsignedChar),
    ] {
        let decl = only_statement(&format!("int main(void) {{ {spec} x; }}"));
        assert_eq!(single_decl(&decl).base_ty, expected, "{spec}");
    }
}

// C23: 6.7.3.1/combinations
#[test]
fn conflicting_widths_report_a_width_error() {
    let err = parse_source_err("int main(void) { short long x; }");
    assert_eq!(
        err.kind,
        ErrorKind::RepeatedSpecifier {
            category: "type width".into()
        }
    );
}

// C23: 6.7.3.1/int
#[test]
fn bare_signedness_specifiers_select_the_corresponding_int_type() {
    for (spec, expected) in [
        ("signed", ParsedType::Int),
        ("unsigned", ParsedType::UnsignedInt),
    ] {
        let decl = only_statement(&format!("int main(void) {{ {spec} x; }}"));
        assert_eq!(single_decl(&decl).base_ty, expected, "{spec}");
    }
}

#[test]
fn parses_function_definition_with_parenthesized_name() {
    let program = parse_source("int (main)(void) { return 0; }");
    assert_name(
        grouped_inner(function_parts(&first_function(&program).declarator).0),
        "main",
    );
}

#[test]
fn rejects_abstract_declarators_in_local_declarations() {
    for source in [
        "int main(void) { int [3]; }",
        "int main(void) { int *, x; }",
        "int main(void) { int (*)(int); }",
    ] {
        let err = parse_source_err(source);
        assert_eq!(err.code(), ErrorCode::ExpectedDeclarator, "{source}");
    }
}

#[test]
fn global_typedef_conflicts_with_a_later_function_declaration() {
    let source = "typedef int Count; int Count(void); int main(void) { return 0; }";
    let err = parse_source_err(source);
    let start = source.rfind("Count").unwrap();
    assert_eq!(
        err.kind,
        ErrorKind::DuplicateOrdinaryIdentifier {
            name: "Count".into()
        }
    );
    assert_eq!(err.span, common::span_from(start, start + "Count".len()));
}
