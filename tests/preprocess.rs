mod common;

use common::preprocess_source;
use rivet::ast::{IntLiteralBase, IntLiteralSuffix};
use rivet::diagnostics::{ErrorCode, ErrorKind};
use rivet::lexer::{TokenKind, lex};
use rivet::preprocess::{preprocess, preprocess_file, splice_escaped_newlines};
use rivet::source::SourceMap;
use std::fs;

fn preprocess_kinds(source: &str) -> Vec<TokenKind> {
    preprocess_source(source)
        .expect("preprocessing should succeed")
        .into_iter()
        .map(|token| token.kind)
        .collect()
}

fn preprocess_file_kinds(source: &str) -> Vec<TokenKind> {
    let tempdir = tempfile::tempdir().expect("failed to create temporary directory");
    let path = tempdir.path().join("source.c");
    fs::write(&path, source).expect("failed to write temporary source file");

    preprocess_file(&path, &mut SourceMap::new())
        .expect("preprocessing file should succeed")
        .into_iter()
        .map(|token| token.kind)
        .collect()
}

// C23: 6.10.5/object
#[test]
fn expands_object_like_macro_tokens() {
    assert_eq!(
        preprocess_kinds("#define BASE 65521U\nint main() { return BASE; }\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 65_521,
                suffix: IntLiteralSuffix::Unsigned,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.5/object
#[test]
fn expands_empty_object_like_macro_to_no_tokens() {
    assert_eq!(
        preprocess_kinds("#define ZEXPORT\nint ZEXPORT main() { return 7; }\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 7,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.5.4/rescan
#[test]
fn expands_nested_object_like_macro_tokens() {
    assert_eq!(
        preprocess_kinds("#define A B\n#define B 3\nint main() { return A; }\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.5/function, 6.10.5.1/substitution
#[test]
fn expands_function_like_macro_tokens() {
    assert_eq!(
        preprocess_kinds("#define ADD(x, y) x + y\nint main() { return ADD(2, 3); }\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Plus,
            TokenKind::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.5/whitespace
#[test]
fn define_with_space_before_paren_is_object_like() {
    assert_eq!(
        preprocess_kinds("#define VALUE (1)\nint main() { return VALUE; }\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::LParen,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::RParen,
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn define_negative_parenthesized_object_like_macro() {
    assert_eq!(
        preprocess_kinds("#define EOF (-1)\nint main() { return EOF; }\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::LParen,
            TokenKind::Minus,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::RParen,
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

// C23: 5.1.1.2/splice
#[test]
fn splices_escaped_newlines_before_macro_expansion() {
    assert_eq!(
        preprocess_kinds("#define VALUE \\\n7\nint main() { return VALUE; }\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 7,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

// C23: 5.1.1.2/splice
#[test]
fn splices_crlf_escaped_newlines() {
    assert_eq!(
        splice_escaped_newlines("#define VALUE \\\r\n7\r\n"),
        "#define VALUE 7\r\n"
    );
}

// C23: 6.10.5/function
#[test]
fn expands_zero_arg_function_like_macro_tokens() {
    assert_eq!(
        preprocess_kinds("#define VALUE() 7\nint main() { return VALUE(); }\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 7,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.5.1/substitution, 6.10.5.4/rescan
#[test]
fn expands_nested_function_like_macro_tokens() {
    assert_eq!(
        preprocess_kinds(
            "#define DO1(buf, i) buf[i]\n#define DO2(buf, i) DO1(buf, i) + DO1(buf, i + 1)\nint main() { return DO2(a, 0); }\n"
        ),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::Ident("a".to_string()),
            TokenKind::LBracket,
            TokenKind::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::RBracket,
            TokenKind::Plus,
            TokenKind::Ident("a".to_string()),
            TokenKind::LBracket,
            TokenKind::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Plus,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::RBracket,
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.5/function
#[test]
fn leaves_function_like_macro_name_without_call_unchanged() {
    assert_eq!(
        preprocess_kinds("#define VALUE() 7\nint main() { return VALUE; }\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::Ident("VALUE".to_string()),
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn eof_terminates_define_directive() {
    assert_eq!(preprocess_kinds("#define FOO 123"), vec![TokenKind::Eof]);
}

#[test]
fn rejects_define_without_macro_name() {
    let err = preprocess_source("#define 123 abc\n").expect_err("preprocessing should fail");

    assert_eq!(
        err.kind,
        ErrorKind::ExpectedIdentifier {
            found: "IntLiteral { value: 123, suffix: None, base: Decimal }".into()
        }
    );
}

// C23: 6.10.5/arguments
#[test]
fn rejects_wrong_function_like_macro_arg_count() {
    let err = preprocess_source("#define ADD(x, y) x + y\nint main() { return ADD(1); }\n")
        .expect_err("preprocessing should fail");

    assert_eq!(
        err.kind,
        ErrorKind::MacroArgumentCount {
            parameters: 2,
            arguments: 1
        }
    );
}

#[test]
fn rejects_unsupported_preprocessor_directive() {
    let err = preprocess_source("#unsupported <foo>\n").expect_err("preprocessing should fail");

    assert_eq!(
        err.kind,
        ErrorKind::UnsupportedDirective {
            name: "unsupported".into()
        }
    );
}

// C23: 6.10.2/guards
#[test]
fn ifdef_keeps_defined_branch() {
    assert_eq!(
        preprocess_kinds("#define A\n#ifdef A\nint x;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/guards
#[test]
fn ifdef_skips_undefined_branch() {
    assert_eq!(
        preprocess_kinds("#ifdef A\nint x;\n#endif\nint y;\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/guards
#[test]
fn ifndef_keeps_undefined_branch() {
    assert_eq!(
        preprocess_kinds("#ifndef A\nint x;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/guards
#[test]
fn ifndef_skips_defined_branch() {
    assert_eq!(
        preprocess_kinds("#define A\n#ifndef A\nint x;\n#endif\nint y;\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn if_keeps_nonzero_integer_literal_branch() {
    assert_eq!(
        preprocess_kinds("#if 1\nint x;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn if_skips_zero_integer_literal_branch() {
    assert_eq!(
        preprocess_kinds("#if 0\nint x;\n#endif\nint y;\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/conditions
#[test]
fn if_treats_undefined_identifier_as_zero() {
    assert_eq!(
        preprocess_kinds("#if MISSING\nint x;\n#endif\nint y;\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/conditions
#[test]
fn if_keeps_nonzero_object_like_macro_branch() {
    assert_eq!(
        preprocess_kinds("#define A 1\n#if A\nint x;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn if_skips_zero_object_like_macro_branch() {
    assert_eq!(
        preprocess_kinds("#define A 0\n#if A\nint x;\n#endif\nint y;\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn if_treats_empty_object_like_macro_as_zero() {
    assert_eq!(
        preprocess_kinds("#define A\n#if A\nint x;\n#endif\nint y;\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn if_supports_logical_not() {
    assert_eq!(
        preprocess_kinds("#define A 0\n#if !A\nint x;\n#endif\n#if !1\nint y;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/conditions
#[test]
fn if_supports_logical_and_or() {
    assert_eq!(
        preprocess_kinds(
            "#define A 1\n#define B 0\n#if A && !B\nint x;\n#endif\n#if B || MISSING\nint y;\n#endif\n"
        ),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/conditions
#[test]
fn if_supports_relational_and_equality_operators() {
    assert_eq!(
        preprocess_kinds(
            "#define VERSION 4\n#if VERSION >= 4 && VERSION != 0\nint x;\n#endif\n#if VERSION < 4 || VERSION == 0\nint y;\n#endif\n"
        ),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn if_supports_parenthesized_expressions() {
    assert_eq!(
        preprocess_kinds("#define A 1\n#define B 0\n#if (A || B) && !MISSING\nint x;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/defined
#[test]
fn if_supports_defined_operator_forms() {
    assert_eq!(
        preprocess_kinds(
            "#define A 1\n#if defined(A) && !defined(MISSING)\nint x;\n#endif\n#if defined A || defined MISSING\nint y;\n#endif\n"
        ),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/chains
#[test]
fn elif_keeps_first_matching_branch() {
    assert_eq!(
        preprocess_kinds("#if 0\nint x;\n#elif 1\nint y;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/chains
#[test]
fn elif_skips_after_taken_if_branch() {
    assert_eq!(
        preprocess_kinds("#if 1\nint x;\n#elif 1\nint y;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/chains
#[test]
fn else_runs_after_untaken_elif_branch() {
    assert_eq!(
        preprocess_kinds("#if 0\nint x;\n#elif 0\nint y;\n#else\nint z;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("z".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/chains
#[test]
fn else_switches_to_untaken_branch() {
    assert_eq!(
        preprocess_kinds("#ifdef A\nint x;\n#else\nint y;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn else_skips_when_first_branch_was_taken() {
    assert_eq!(
        preprocess_kinds("#define A\n#ifdef A\nint x;\n#else\nint y;\n#endif\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/skipped
#[test]
fn nested_conditionals_stay_inactive_under_inactive_parent() {
    assert_eq!(
        preprocess_kinds(
            "#ifdef OUTER\n#ifdef INNER\nint x;\n#else\nint y;\n#endif\n#else\nint z;\n#endif\n"
        ),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("z".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/skipped
#[test]
fn inactive_define_does_not_define_macro() {
    assert_eq!(
        preprocess_kinds("#ifdef MISSING\n#define VALUE 7\n#endif\nint x = VALUE;\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Equal,
            TokenKind::Ident("VALUE".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.10.2/skipped
#[test]
fn inactive_unsupported_directive_is_skipped() {
    assert_eq!(
        preprocess_kinds("#ifdef MISSING\n#include <foo>\n#endif\nint x;\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.7/headers, 6.10.3/angle, 7.1/headers
#[test]
fn angle_include_uses_reduced_include_directory() {
    assert_eq!(
        preprocess_file_kinds("#include <angle_test.h>\nint y;\n"),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("included".to_string()),
            TokenKind::Semicolon,
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn token_preprocessing_keeps_header_and_root_spans_distinct() {
    let source = "#include <angle_test.h>\nint y;\n";
    let mut sources = SourceMap::new();
    let root = sources.add_file("root.c".as_ref(), source.to_owned());
    let tokens = preprocess(lex(source, root).unwrap(), &mut sources).unwrap();
    let header = tokens[0].span;
    assert_eq!(tokens[3].span.file_id, root);
    assert_ne!(header.file_id, root);
    assert!(sources.location(header).path.ends_with("angle_test.h"));
}

// C23: 6.10.1/structure
#[test]
fn rejects_else_without_open_conditional() {
    let err = preprocess_source("#else\nint x;\n").expect_err("preprocessing should fail");

    assert_eq!(err.code(), ErrorCode::ElseWithoutIf);
}

// C23: 6.10.1/structure
#[test]
fn rejects_endif_without_open_conditional() {
    let err = preprocess_source("#endif\nint x;\n").expect_err("preprocessing should fail");

    assert_eq!(err.code(), ErrorCode::EndifWithoutIf);
}

// C23: 6.10.1/structure
#[test]
fn rejects_elif_without_open_conditional() {
    let err = preprocess_source("#elif 1\nint x;\n").expect_err("preprocessing should fail");

    assert_eq!(err.code(), ErrorCode::ElifWithoutIf);
}

#[test]
fn rejects_elif_after_else() {
    let err = preprocess_source("#if 0\nint x;\n#else\nint y;\n#elif 1\nint z;\n#endif\n")
        .expect_err("preprocessing should fail");

    assert_eq!(err.code(), ErrorCode::ElifAfterElse);
}

#[test]
fn rejects_duplicate_else() {
    let err = preprocess_source("#ifdef A\n#else\n#else\n#endif\n")
        .expect_err("preprocessing should fail");

    assert_eq!(err.code(), ErrorCode::DuplicateElse);
}

// C23: 6.10.1/structure
#[test]
fn rejects_unterminated_conditional() {
    let err = preprocess_source("#ifdef A\nint x;\n").expect_err("preprocessing should fail");

    assert_eq!(err.code(), ErrorCode::UnterminatedConditional);
}

// C23: 6.10.9p1/null
#[test]
#[ignore = "a null directive currently requires a directive name"]
fn ignores_null_directive() {
    assert_eq!(
        preprocess_kinds("#\nint x;\n"),
        preprocess_kinds("int x;\n")
    );
}

// C23: 6.10.2/arithmetic
#[test]
#[ignore = "addition in a preprocessing condition is rejected"]
fn evaluates_addition_in_if_condition() {
    assert_eq!(
        preprocess_kinds("#if 1 + 2 == 3\nint x;\n#endif\n"),
        preprocess_kinds("int x;\n")
    );
}

// C23: 6.10.8p1/unknown
#[test]
#[ignore = "unknown pragmas currently stop translation"]
fn ignores_unknown_pragma() {
    assert_eq!(
        preprocess_kinds("#pragma rivet_unknown\nint x;\n"),
        preprocess_kinds("int x;\n")
    );
}

// C23: 6.10.10.1p3/cpp
#[test]
fn cplusplus_is_not_predefined() {
    assert_eq!(
        preprocess_kinds("#ifdef __cplusplus\nint cpp;\n#else\nint c;\n#endif\n"),
        preprocess_kinds("int c;\n")
    );
}

#[test]
fn token_preprocessing_preserves_quoted_header_location_on_failure() {
    let dir = tempfile::tempdir().unwrap();
    let header = dir.path().join("broken.h");
    fs::write(&header, "\n@").unwrap();
    let mut sources = SourceMap::new();
    let source = "#include \"broken.h\"\n";
    let root = sources.add_file(&dir.path().join("root.c"), source.to_owned());
    let tokens = lex(source, root).unwrap();
    let err = preprocess(tokens, &mut sources).unwrap_err();
    assert_eq!(err.kind, ErrorKind::UnexpectedCharacter { ch: '@' });
    let location = sources.location(err.span);
    assert_eq!(location.path, header);
    assert_eq!((location.line, location.column), (2, 1));
}

// C23: 6.4.8/numbers
#[test]
#[ignore = "the lexer validates integer literals before unused arguments are discarded"]
fn discarded_macro_argument_can_contain_a_preprocessing_number() {
    assert_eq!(
        preprocess_kinds("#define DROP(x) 42\nDROP(0x)\n"),
        preprocess_kinds("42\n")
    );
}

// C23: 6.10.10.3/environment
#[test]
fn leaves_optional_wide_character_environment_macros_undefined() {
    for name in ["__STDC_ISO_10646__", "__STDC_MB_MIGHT_NEQ_WC__"] {
        assert_eq!(
            preprocess_kinds(&format!("#ifdef {name}\nint claimed;\n#endif\n")),
            vec![TokenKind::Eof],
            "{name}"
        );
    }
}
