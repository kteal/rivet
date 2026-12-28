use rivet::ast::{IntLiteralBase, IntLiteralSuffix};
use rivet::diagnostics::{Diagnostic, ErrorCode, ErrorKind};
use rivet::lexer::{Token, TokenKind, lex};
use rivet::source::{DUMMY_FILE_ID, Span};

fn lex_with_struct(source: &str) -> Result<Vec<Token>, Diagnostic> {
    lex(source, DUMMY_FILE_ID)
}

fn token_kinds(tokens: &[Token]) -> Vec<TokenKind> {
    tokens.iter().map(|token| token.kind.clone()).collect()
}

fn token_spans(tokens: &[Token]) -> Vec<Span> {
    tokens.iter().map(|token| token.span).collect()
}

#[test]
fn lexes_token_spans() {
    let tokens = lex_with_struct("int x;").expect("lexing should succeed");

    assert_eq!(
        token_spans(&tokens),
        vec![
            Span {
                file_id: DUMMY_FILE_ID,
                start: 0,
                end: 3
            },
            Span {
                file_id: DUMMY_FILE_ID,
                start: 4,
                end: 5
            },
            Span {
                file_id: DUMMY_FILE_ID,
                start: 5,
                end: 6
            },
            Span {
                file_id: DUMMY_FILE_ID,
                start: 6,
                end: 6
            },
        ]
    );
}

#[test]
fn lexes_basic_program() {
    let source = "int main() {\n    return 42;\n}";

    let tokens = lex_with_struct(source).expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("main".to_string()),
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::Newline,
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 42,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Newline,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_plus() {
    let tokens = lex_with_struct("return 1 + 2;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Plus,
            TokenKind::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_arithmetic() {
    let tokens = lex_with_struct("return 1 - 2 * 3 / 4 % 5;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Minus,
            TokenKind::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Star,
            TokenKind::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Slash,
            TokenKind::IntLiteral {
                value: 4,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Percent,
            TokenKind::IntLiteral {
                value: 5,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_variable_declaration() {
    let tokens = lex_with_struct("int x = 5;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Equal,
            TokenKind::IntLiteral {
                value: 5,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_typedef_keyword() {
    let tokens = lex_with_struct("typedef unsigned long uLong;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwTypedef,
            TokenKind::KwUnsigned,
            TokenKind::KwLong,
            TokenKind::Ident("uLong".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_commas_in_parameter_and_argument_lists() {
    let tokens = lex_with_struct("int add(int x, int y) { return add(x, y); }")
        .expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwInt,
            TokenKind::Ident("add".to_string()),
            TokenKind::LParen,
            TokenKind::KwInt,
            TokenKind::Ident("x".to_string()),
            TokenKind::Comma,
            TokenKind::KwInt,
            TokenKind::Ident("y".to_string()),
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::KwReturn,
            TokenKind::Ident("add".to_string()),
            TokenKind::LParen,
            TokenKind::Ident("x".to_string()),
            TokenKind::Comma,
            TokenKind::Ident("y".to_string()),
            TokenKind::RParen,
            TokenKind::Semicolon,
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.6/operators
#[test]
fn lexes_comparison_operators() {
    let tokens =
        lex_with_struct("return 1 == 2 != 3 < 4 <= 5 > 6 >= 7;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::EqualEqual,
            TokenKind::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::BangEqual,
            TokenKind::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Less,
            TokenKind::IntLiteral {
                value: 4,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::LessEqual,
            TokenKind::IntLiteral {
                value: 5,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Greater,
            TokenKind::IntLiteral {
                value: 6,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::GreaterEqual,
            TokenKind::IntLiteral {
                value: 7,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_unary_operators() {
    let tokens = lex_with_struct("return -x + !0 + ~1;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::Minus,
            TokenKind::Ident("x".to_string()),
            TokenKind::Plus,
            TokenKind::Bang,
            TokenKind::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Plus,
            TokenKind::Tilde,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.6/operators
#[test]
fn lexes_bitwise_operators() {
    let tokens = lex_with_struct("return a & b | c ^ d << 2 >> 1;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::Ident("a".to_string()),
            TokenKind::Ampersand,
            TokenKind::Ident("b".to_string()),
            TokenKind::Pipe,
            TokenKind::Ident("c".to_string()),
            TokenKind::Caret,
            TokenKind::Ident("d".to_string()),
            TokenKind::LessLess,
            TokenKind::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::GreaterGreater,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.6/operators
#[test]
fn lexes_compound_assignment_operators() {
    let tokens = lex_with_struct(
        "x += 1; x -= 1; x *= 1; x /= 1; x %= 1; x &= 1; x |= 1; x ^= 1; x <<= 1; x >>= 1;",
    )
    .expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::Ident("x".to_string()),
            TokenKind::PlusEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::MinusEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::StarEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::SlashEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::PercentEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::AmpersandEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::PipeEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::CaretEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::LessLessEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::GreaterGreaterEqual,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.6/operators
#[test]
fn lexes_increment_and_decrement_operators() {
    let tokens = lex_with_struct("x++; ++x; x--; --x;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::Ident("x".to_string()),
            TokenKind::PlusPlus,
            TokenKind::Semicolon,
            TokenKind::PlusPlus,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Ident("x".to_string()),
            TokenKind::MinusMinus,
            TokenKind::Semicolon,
            TokenKind::MinusMinus,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4/longest
#[test]
fn lexes_shift_operators_separately_from_comparisons() {
    let tokens =
        lex_with_struct("return a < b <= c << d > e >= f >> g;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::Ident("a".to_string()),
            TokenKind::Less,
            TokenKind::Ident("b".to_string()),
            TokenKind::LessEqual,
            TokenKind::Ident("c".to_string()),
            TokenKind::LessLess,
            TokenKind::Ident("d".to_string()),
            TokenKind::Greater,
            TokenKind::Ident("e".to_string()),
            TokenKind::GreaterEqual,
            TokenKind::Ident("f".to_string()),
            TokenKind::GreaterGreater,
            TokenKind::Ident("g".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_while_keyword() {
    let tokens = lex_with_struct("while (x) return x;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwWhile,
            TokenKind::LParen,
            TokenKind::Ident("x".to_string()),
            TokenKind::RParen,
            TokenKind::KwReturn,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_do_keyword() {
    let tokens = lex_with_struct("do x = x - 1; while (x);").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwDo,
            TokenKind::Ident("x".to_string()),
            TokenKind::Equal,
            TokenKind::Ident("x".to_string()),
            TokenKind::Minus,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::KwWhile,
            TokenKind::LParen,
            TokenKind::Ident("x".to_string()),
            TokenKind::RParen,
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.1/keywords, 6.4.4.6/boolean
#[test]
fn lexes_both_bool_spellings_and_boolean_literals() {
    let tokens = lex_with_struct("bool _Bool true false").unwrap();
    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwBool,
            TokenKind::KwBool,
            TokenKind::BoolLiteral(true),
            TokenKind::BoolLiteral(false),
            TokenKind::Eof,
        ]
    );
}

// C23: 5.2.1/characters, 6.4.2.1/identifiers
#[test]
fn boolean_keyword_prefixes_remain_part_of_identifiers() {
    for name in ["boolean", "_BoolFlag", "true_value", "falsehood"] {
        let tokens = lex_with_struct(name).unwrap();
        assert_eq!(tokens[0].kind, TokenKind::Ident(name.to_string()));
    }
}

#[test]
fn lexes_char_keyword() {
    let tokens = lex_with_struct("char x;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwChar,
            TokenKind::Ident("x".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_char_literals() {
    let tokens = lex_with_struct("return 'A';").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::CharLiteral(65),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_char_literal_escapes() {
    let tokens = lex_with_struct("'\\n' '\\0' '\\'' '\\\\' '\\t' '\\r' '\"'")
        .expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::CharLiteral(10),
            TokenKind::CharLiteral(0),
            TokenKind::CharLiteral(39),
            TokenKind::CharLiteral(92),
            TokenKind::CharLiteral(9),
            TokenKind::CharLiteral(13),
            TokenKind::CharLiteral(34),
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.4.5/simple, 5.2.3/display
#[test]
fn simple_escapes_decode_identically_in_character_and_string_literals() {
    for (escape, byte) in [
        (r"\a", 7),
        (r"\b", 8),
        (r"\t", 9),
        (r"\n", 10),
        (r"\v", 11),
        (r"\f", 12),
        (r"\r", 13),
        (r"\?", b'?'),
    ] {
        let source = format!(r#"'{escape}' "{escape}""#);
        let tokens = lex_with_struct(&source).unwrap();
        assert_eq!(
            token_kinds(&tokens),
            vec![
                TokenKind::CharLiteral(i32::from(byte)),
                TokenKind::StringLiteral(vec![byte]),
                TokenKind::Eof,
            ],
            "{source}"
        );
    }
}

// C23: 6.4.4.5/octal
#[test]
fn octal_escapes_decode_one_to_three_digits() {
    let tokens = lex_with_struct(r"'\7' '\12' '\101' '\377'").unwrap();
    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::CharLiteral(7),
            TokenKind::CharLiteral(10),
            TokenKind::CharLiteral(65),
            TokenKind::CharLiteral(255),
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.4.5/octal
#[test]
fn octal_escapes_leave_non_octal_and_fourth_digits_in_the_string() {
    let tokens = lex_with_struct(r#""\128\1017\001""#).unwrap();
    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::StringLiteral(vec![10, b'8', b'A', b'7', 1]),
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.4.5/octal
#[test]
fn rejects_out_of_range_octal_escapes_at_the_escape_span() {
    for source in [r"'\400'", r#""abc\777""#] {
        let err = lex_with_struct(source).expect_err("escape exceeds one byte");
        let start = source.find('\\').unwrap();
        assert_eq!(err.code(), ErrorCode::OctalEscapeOutOfRange);
        assert_eq!(err.span, Span::new(DUMMY_FILE_ID, start, start + 4));
    }
}

// C23: 6.4.4.5/hex
#[test]
fn hex_escapes_consume_each_digit_once_and_stop_before_non_hex_chars() {
    let tokens = lex_with_struct(r#"'\x1' "\x41G\xfF""#).unwrap();
    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::CharLiteral(1),
            TokenKind::StringLiteral(vec![b'A', b'G', 255]),
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.4.5/hex
#[test]
fn hex_escapes_allow_arbitrarily_many_leading_zeros() {
    let source = format!(r"'\x{}41'", "0".repeat(100));
    let tokens = lex_with_struct(&source).unwrap();
    assert_eq!(tokens[0].kind, TokenKind::CharLiteral(65));
}

// C23: 6.4.4.5/hex
#[test]
fn hex_escapes_require_at_least_one_digit() {
    for source in [r"'\x'", r#""abc\xG""#] {
        let err = lex_with_struct(source).expect_err("missing hex digit");
        let start = source.find('\\').unwrap();
        assert_eq!(err.code(), ErrorCode::MissingHexEscapeDigit);
        assert_eq!(err.span, Span::new(DUMMY_FILE_ID, start, start + 2));
    }
}

// C23: 6.4.4.5/hex
#[test]
fn rejects_hex_escapes_larger_than_one_byte() {
    for source in [r"'\x100'", r#""\xFFFFFFFFFFFFFFFFFFFF""#] {
        let err = lex_with_struct(source).expect_err("escape exceeds one byte");
        assert_eq!(err.code(), ErrorCode::HexEscapeOutOfRange);
    }
}

#[test]
fn trailing_backslash_reports_unterminated_escape_sequence() {
    for source in ["'\\", "\"abc\\"] {
        let err = lex_with_struct(source).expect_err("lexing should fail");
        assert_eq!(err.code(), ErrorCode::UnterminatedEscape);
        assert_eq!(err.span.start, source.len() - 1);
        assert_eq!(err.span.end, source.len());
    }
}

#[test]
fn lexes_char_literal_spans() {
    let tokens = lex_with_struct("'A' '\\n'").expect("lexing should succeed");

    assert_eq!(
        token_spans(&tokens),
        vec![
            Span {
                file_id: DUMMY_FILE_ID,
                start: 0,
                end: 3
            },
            Span {
                file_id: DUMMY_FILE_ID,
                start: 4,
                end: 8
            },
            Span {
                file_id: DUMMY_FILE_ID,
                start: 8,
                end: 8
            },
        ]
    );
}

// C23: 5.2.1/characters, 6.4.5/strings
#[test]
fn lexes_string_literals_as_bytes() {
    let tokens = lex_with_struct(r#""abc""#).expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![TokenKind::StringLiteral(b"abc".to_vec()), TokenKind::Eof,]
    );
}

// C23: 6.4.5/strings
#[test]
fn lexes_string_literal_escapes() {
    let tokens = lex_with_struct(r#""a\n\t\r\0\'\"\\b""#).expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::StringLiteral(b"a\n\t\r\0'\"\\b".to_vec()),
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_string_literal_spans() {
    let tokens = lex_with_struct(r#""A" "\n""#).expect("lexing should succeed");

    assert_eq!(
        token_spans(&tokens),
        vec![
            Span {
                file_id: DUMMY_FILE_ID,
                start: 0,
                end: 3
            },
            Span {
                file_id: DUMMY_FILE_ID,
                start: 4,
                end: 8
            },
            Span {
                file_id: DUMMY_FILE_ID,
                start: 8,
                end: 8
            },
        ]
    );
}

#[test]
fn rejects_empty_char_literal() {
    let err = lex_with_struct("''").expect_err("lexing should fail");

    assert_eq!(err.code(), ErrorCode::EmptyCharacter);
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 0,
            end: 2
        }
    );
}

#[test]
fn rejects_unterminated_char_literal() {
    let err = lex_with_struct("'A").expect_err("lexing should fail");

    assert_eq!(err.code(), ErrorCode::UnterminatedCharacter);
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 0,
            end: 2
        }
    );
}

// C23: 6.4.4.5/simple
#[test]
fn rejects_unknown_char_literal_escape() {
    let err = lex_with_struct("'\\q'").expect_err("lexing should fail");

    assert_eq!(err.kind, ErrorKind::UnknownEscape { c: 'q' });
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 1,
            end: 3
        }
    );
}

// C23: 6.4.5/malformed
#[test]
fn rejects_unterminated_string_literal() {
    let err = lex_with_struct("\"abc").expect_err("lexing should fail");

    assert_eq!(err.code(), ErrorCode::UnterminatedString);
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 0,
            end: 4
        }
    );
}

// C23: 6.4.5/malformed
#[test]
fn rejects_newline_in_string_literal() {
    let err = lex_with_struct("\"abc\n\"").expect_err("lexing should fail");

    assert_eq!(err.code(), ErrorCode::UnterminatedString);
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 0,
            end: 4
        }
    );
}

// C23: 6.4.5/malformed
#[test]
fn rejects_unknown_string_literal_escape() {
    let err = lex_with_struct(r#""\q""#).expect_err("lexing should fail");

    assert_eq!(err.kind, ErrorKind::UnknownEscape { c: 'q' });
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 1,
            end: 3
        }
    );
}

#[test]
fn rejects_non_ascii_string_literal() {
    let err = lex_with_struct("\"é\"").expect_err("lexing should fail");

    assert_eq!(err.code(), ErrorCode::UnsupportedNonAsciiString);
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 0,
            end: 3
        }
    );
}

#[test]
fn rejects_multi_character_literal() {
    let err = lex_with_struct("'ab'").expect_err("lexing should fail");

    assert_eq!(err.code(), ErrorCode::UnsupportedMultiCharacter);
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 0,
            end: 4
        }
    );
}

// C23: 6.4.1/keywords
#[test]
fn lexes_break_and_continue_keywords() {
    let tokens = lex_with_struct("break; continue;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwBreak,
            TokenKind::Semicolon,
            TokenKind::KwContinue,
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.1/keywords
#[test]
fn lexes_switch_case_and_default_keywords() {
    let tokens = lex_with_struct("switch case: default:")
        .expect("lexing switch keywords and label punctuation should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwSwitch,
            TokenKind::KwCase,
            TokenKind::Colon,
            TokenKind::KwDefault,
            TokenKind::Colon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_conditional_operator_punctuation() {
    let tokens = lex_with_struct("condition ? yes : no")
        .expect("lexing conditional operator punctuation should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::Ident("condition".to_string()),
            TokenKind::Question,
            TokenKind::Ident("yes".to_string()),
            TokenKind::Colon,
            TokenKind::Ident("no".to_string()),
            TokenKind::Eof,
        ]
    );
}

#[test]
fn lexes_division_after_comment_handling() {
    let tokens = lex_with_struct("return 6 / 2;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 6,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Slash,
            TokenKind::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.9/comments
#[test]
fn skips_line_comments() {
    let tokens = lex_with_struct("return 1; // comment").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.9/comments
#[test]
fn skips_block_comments() {
    let tokens = lex_with_struct("return /* comment */ 1;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.9/comments
#[test]
fn skips_block_comments_with_stars_not_followed_by_slashes() {
    let tokens = lex_with_struct("return /* *a ** b* c */ 1;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.9/comments
#[test]
fn skips_line_comment_after_division_expression() {
    let tokens =
        lex_with_struct("return 8 / 2; // trailing comment").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 8,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Slash,
            TokenKind::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 5.1.1.2/comments
#[test]
fn skips_block_comment_between_tokens_without_whitespace() {
    let tokens = lex_with_struct("return/* comment */1;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn skips_multiple_block_comments() {
    let tokens =
        lex_with_struct("return /* first */ /* second */ 1;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn skips_empty_block_comments() {
    let tokens = lex_with_struct("return /**/ 1;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.9/unterminated
#[test]
fn rejects_unterminated_block_comment() {
    let source = "return /* unterminated";
    let err = lex_with_struct(source).expect_err("lexing should fail");

    assert_eq!(err.code(), ErrorCode::UnterminatedComment);
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 7,
            end: source.len()
        }
    );
}

#[test]
fn rejects_unknown_characters() {
    let err = lex_with_struct("int main @").expect_err("lexing should fail");

    assert_eq!(err.kind, ErrorKind::UnexpectedCharacter { ch: '@' });
    assert_eq!(
        err.span,
        Span {
            file_id: DUMMY_FILE_ID,
            start: 9,
            end: 10
        }
    );
}

// C23: 6.4/longest
#[test]
fn lexes_logical_and_or_operators() {
    let tokens = lex_with_struct("return 1 && 0 || 2;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::AmpersandAmpersand,
            TokenKind::IntLiteral {
                value: 0,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::PipePipe,
            TokenKind::IntLiteral {
                value: 2,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4/longest
#[test]
fn lexes_single_bitwise_operators_after_logical_operator_support() {
    let tokens = lex_with_struct("return 6&3|1;").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwReturn,
            TokenKind::IntLiteral {
                value: 6,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Ampersand,
            TokenKind::IntLiteral {
                value: 3,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Pipe,
            TokenKind::IntLiteral {
                value: 1,
                suffix: IntLiteralSuffix::None,
                base: IntLiteralBase::Decimal,
            },
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.1/keywords
#[test]
fn lexes_enum_keyword() {
    let tokens = lex_with_struct("enum Mode { Auto };").expect("lexing should succeed");

    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwEnum,
            TokenKind::Ident("Mode".to_string()),
            TokenKind::LBrace,
            TokenKind::Ident("Auto".to_string()),
            TokenKind::RBrace,
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 6.4.2.1/identifiers
#[test]
fn lexes_short_only_as_a_complete_keyword() {
    let tokens = lex_with_struct("unsigned short shorter;").expect("lexing should succeed");
    assert_eq!(
        token_kinds(&tokens),
        vec![
            TokenKind::KwUnsigned,
            TokenKind::KwShort,
            TokenKind::Ident("shorter".to_string()),
            TokenKind::Semicolon,
            TokenKind::Eof,
        ]
    );
}

// C23: 5.2.2/multibyte
#[test]
fn utf8_comment_keeps_following_token_at_its_byte_offset() {
    let source = "/* é漢 */int";
    let tokens = lex_with_struct(source).unwrap();
    assert_eq!(tokens[0].kind, TokenKind::KwInt);
    assert_eq!(&source[tokens[0].span.start..tokens[0].span.end], "int");
}
