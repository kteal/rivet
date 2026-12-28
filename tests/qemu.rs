use std::fs;
use std::process::Command;

fn qemu_runner(script: &str) -> Command {
    let mut command = Command::new(script);
    command.env("RIVET_BIN", env!("CARGO_BIN_EXE_rivet"));
    command
}

fn run_qemu_case(name: &str, source: &str, expected: i32) {
    let tempdir = tempfile::tempdir().expect("failed to create temporary directory");
    let path = tempdir.path().join(format!("{name}.c"));

    fs::write(&path, source).expect("failed to write temporary source file");

    let status = qemu_runner("scripts/run-rv32.sh")
        .arg("--expect")
        .arg(expected.to_string())
        .arg(&path)
        .status()
        .expect("failed to run scripts/run-rv32.sh");

    assert!(status.success(), "qemu runner failed for {name}");
}

fn run_qemu_file(path: &str, expected: i32) {
    let status = qemu_runner("scripts/run-rv32.sh")
        .arg("--expect")
        .arg(expected.to_string())
        .arg(path)
        .status()
        .expect("failed to run scripts/run-rv32.sh");

    assert!(status.success(), "qemu runner failed for {path}");
}

fn run_qemu_libc_file(path: &str, expected: i32) {
    let status = qemu_runner("scripts/run-rv32-libc.sh")
        .arg("--expect")
        .arg(expected.to_string())
        .arg(path)
        .status()
        .expect("failed to run scripts/run-rv32-libc.sh");

    assert!(status.success(), "hosted qemu runner failed for {path}");
}

fn run_qemu_libc_file_with_args(path: &str, expected: i32, args: &[&str]) -> String {
    let output = qemu_runner("scripts/run-rv32-libc.sh")
        .arg("--expect")
        .arg(expected.to_string())
        .arg(path)
        .arg("--")
        .args(args)
        .output()
        .expect("failed to run scripts/run-rv32-libc.sh");

    assert!(
        output.status.success(),
        "hosted qemu runner failed for {path}: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8(output.stdout).expect("hosted qemu output was not utf-8")
}

#[test]
fn qemu_adler32_reduced_harness_returns_success() {
    run_qemu_file("tests/programs/adler/harness.c", 0);
}

#[test]
fn qemu_adler32_zlib_compat_returns_success() {
    run_qemu_file("tests/programs/adler/zlib_compat.c", 0);
}

#[test]
fn qemu_adler32_do16_macro_ladder_returns_success() {
    run_qemu_file("tests/programs/adler/do16.c", 0);
}

// C23: 5.1.1.1/includes, 6.4.7/headers, 6.10.3/quoted
#[test]
fn qemu_adler32_full_harness_returns_success() {
    run_qemu_file("tests/programs/adler/full_harness.c", 0);
}

// C23: 7.4/isspace, 7.21/definitions, 7.26/strings
#[test]
fn qemu_inih_harness_returns_success() {
    run_qemu_libc_file("tests/programs/inih/harness.c", 0);
}

// C23: 6.10.3/quoted, 7.1/headers, 7.4/isspace, 7.21/definitions, 7.23/file
// ABI: ABI.1/hosted
#[test]
fn qemu_inih_file_harness_returns_success() {
    run_qemu_libc_file("tests/programs/inih/file_harness.c", 0);
}

// C23: 5.1.2.3.4/termination, 6.10.3/angle, 7.23/io
#[test]
fn qemu_wc_default_counts_sample_file() {
    let output = run_qemu_libc_file_with_args("tests/programs/wc/rivet_wc.c", 0, &[]);

    assert!(output.contains("4 6 37 tests/programs/wc/sample.txt\n0\n"));
}

// C23: 5.1.2.3.2/arguments
#[test]
fn qemu_wc_accepts_line_count_option() {
    let output = run_qemu_libc_file_with_args(
        "tests/programs/wc/rivet_wc.c",
        0,
        &["-l", "tests/programs/wc/sample.txt"],
    );

    assert!(output.contains("4 tests/programs/wc/sample.txt\n0\n"));
}

// C23: 5.1.2.3.2/arguments, 7.23/io
// ABI: ABI.1/hosted
#[test]
fn qemu_wc_accepts_multiple_files_and_total() {
    let output = run_qemu_libc_file_with_args(
        "tests/programs/wc/rivet_wc.c",
        0,
        &[
            "-lc",
            "tests/programs/wc/sample.txt",
            "tests/programs/wc/second.txt",
        ],
    );

    assert!(output.contains("4 37 tests/programs/wc/sample.txt\n"));
    assert!(output.contains("2 14 tests/programs/wc/second.txt\n"));
    assert!(output.contains("6 51 total\n0\n"));
}

// C23: 5.1.2.2/startup, 6.5.2/parentheses, 6.5.6/arithmetic, 6.5.7/integer
#[test]
fn qemu_return_and_arithmetic_programs_return_expected_values() {
    run_qemu_case("return-42", "int main() {\n    return 42;\n}\n", 42);
    run_qemu_case("precedence", "int main() {\n    return 1 + 2 * 3;\n}\n", 7);
    run_qemu_case(
        "parentheses",
        "int main() {\n    return (1 + 2) * 3;\n}\n",
        9,
    );
    run_qemu_case("div-rem", "int main() {\n    return 8 / 2 + 8 % 3;\n}\n", 6);
}

// C23: 6.5.1/precedence, 6.5.9/order, 6.5.10/equality
#[test]
fn qemu_comparison_programs_return_expected_values() {
    run_qemu_case("equal-true", "int main() {\n    return 5 == 5;\n}\n", 1);
    run_qemu_case("equal-false", "int main() {\n    return 5 == 3;\n}\n", 0);
    run_qemu_case("not-equal-true", "int main() {\n    return 5 != 3;\n}\n", 1);
    run_qemu_case(
        "not-equal-false",
        "int main() {\n    return 5 != 5;\n}\n",
        0,
    );
    run_qemu_case("less-true", "int main() {\n    return 2 < 5;\n}\n", 1);
    run_qemu_case("less-false", "int main() {\n    return 5 < 2;\n}\n", 0);
    run_qemu_case(
        "less-equal-true",
        "int main() {\n    return 5 <= 5;\n}\n",
        1,
    );
    run_qemu_case(
        "less-equal-false",
        "int main() {\n    return 6 <= 5;\n}\n",
        0,
    );
    run_qemu_case("greater-true", "int main() {\n    return 5 > 2;\n}\n", 1);
    run_qemu_case("greater-false", "int main() {\n    return 2 > 5;\n}\n", 0);
    run_qemu_case(
        "greater-equal-true",
        "int main() {\n    return 5 >= 5;\n}\n",
        1,
    );
    run_qemu_case(
        "greater-equal-false",
        "int main() {\n    return 2 >= 5;\n}\n",
        0,
    );
    run_qemu_case(
        "comparison-precedence",
        "int main() {\n    return 1 + 2 < 4;\n}\n",
        1,
    );
    run_qemu_case(
        "chained-comparison-true",
        "int main() {\n    return 1 < 2 < 3;\n}\n",
        1,
    );
    run_qemu_case(
        "chained-comparison-c-left-assoc",
        "int main() {\n    return 3 < 2 < 1;\n}\n",
        1,
    );
    run_qemu_case(
        "chained-comparison-false",
        "int main() {\n    return 3 < 2 < 0;\n}\n",
        0,
    );
}

#[test]
fn qemu_pointer_comparison_programs_return_expected_values() {
    run_qemu_case(
        "pointer-greater-true",
        "int main() {\n    char buf[4];\n    char *start = &buf[0];\n    char *end = &buf[3];\n    return end > start;\n}\n",
        1,
    );
    run_qemu_case(
        "pointer-less-equal-same-address",
        "int main() {\n    char buf[4];\n    char *start = &buf[0];\n    return start <= start;\n}\n",
        1,
    );
    run_qemu_case(
        "pointer-less-false",
        "int main() {\n    char buf[4];\n    char *start = &buf[0];\n    char *end = &buf[3];\n    return end < start;\n}\n",
        0,
    );
    run_qemu_case(
        "void-pointer-relational-comparison",
        "int main() {\n    char buf[4];\n    char *start = &buf[0];\n    void *end = &buf[3];\n    return end >= start;\n}\n",
        1,
    );
}

// C23: 6.5.4.3/negative
#[test]
fn qemu_unary_programs_return_expected_values() {
    run_qemu_case("unary-negation", "int main() {\n    return -5;\n}\n", 251);
    run_qemu_case("logical-not-zero", "int main() {\n    return !0;\n}\n", 1);
    run_qemu_case(
        "logical-not-nonzero",
        "int main() {\n    return !5;\n}\n",
        0,
    );
    run_qemu_case("bitwise-not", "int main() {\n    return ~0;\n}\n", 255);
    run_qemu_case(
        "unary-combined",
        "int main() {\n    return !0 + !!5 + ~0 + -3;\n}\n",
        254,
    );
}

// C23: 6.3.2.3/casts, 6.5.5/scalar
#[test]
fn qemu_cast_programs_return_expected_values() {
    run_qemu_case(
        "cast-to-unsigned-char-narrows",
        "int main() {\n    return (unsigned char)300;\n}\n",
        44,
    );
    run_qemu_case(
        "cast-to-signed-char-sign-extends",
        "int main() {\n    return (signed char)255;\n}\n",
        255,
    );
    run_qemu_case(
        "cast-controls-comparison-type",
        "int main() {\n    return (unsigned)-1 > 1;\n}\n",
        1,
    );
    run_qemu_case(
        "adler-shaped-unsigned-long-cast",
        "int main() {\n    unsigned long x = 65521UL;\n    return ((unsigned long)x << 1) != 0;\n}\n",
        1,
    );
    run_qemu_case(
        "const-qualified-cast",
        "int main() {\n    return (const unsigned char)511;\n}\n",
        255,
    );
    run_qemu_case(
        "pointer-integer-pointer-cast-round-trip",
        "int main() {\n    char *p = \"abc\";\n    unsigned long x = (unsigned long)p;\n    char *q = (char *)x;\n    return q[1];\n}\n",
        98,
    );
    run_qemu_case(
        "zero-integer-cast-to-null-pointer",
        "int main() {\n    unsigned long x = 0;\n    char *p = (char *)x;\n    return p == 0;\n}\n",
        1,
    );
    run_qemu_case(
        "object-pointer-to-object-pointer-cast",
        "int main() {\n    int value = 0;\n    int *ip = &value;\n    char *cp = (char *)ip;\n    return cp != 0;\n}\n",
        1,
    );
}

// C23: 6.5.4.4/size, 6.7.8/abstract
#[test]
fn qemu_sizeof_programs_return_expected_values() {
    run_qemu_case(
        "sizeof-char",
        "int main() {\n    return sizeof(char);\n}\n",
        1,
    );
    run_qemu_case(
        "sizeof-int",
        "int main() {\n    return sizeof(int);\n}\n",
        4,
    );
    run_qemu_case(
        "sizeof-unsigned-long",
        "int main() {\n    return sizeof(unsigned long);\n}\n",
        4,
    );
    run_qemu_case(
        "sizeof-pointer-type",
        "int main() {\n    return sizeof(char *);\n}\n",
        4,
    );
    run_qemu_case(
        "sizeof-pointer-expression",
        "int main() {\n    char *p;\n    return sizeof(p);\n}\n",
        4,
    );
    run_qemu_case(
        "sizeof-local-variable-expression",
        "int main() {\n    int x;\n    return sizeof x;\n}\n",
        4,
    );
    run_qemu_case(
        "sizeof-parenthesized-variable-expression",
        "int main() {\n    int x;\n    return sizeof(x);\n}\n",
        4,
    );
    run_qemu_case(
        "sizeof-local-int-array-expression",
        "int main() {\n    int nums[3];\n    return sizeof(nums);\n}\n",
        12,
    );
    run_qemu_case(
        "sizeof-local-char-array-expression",
        "int main() {\n    char buf[3];\n    return sizeof(buf);\n}\n",
        3,
    );
    run_qemu_case(
        "sizeof-global-array-expression",
        "int nums[4];\n\nint main() {\n    return sizeof(nums);\n}\n",
        16,
    );
    run_qemu_case(
        "sizeof-pointer-dereference-expression",
        "int main() {\n    char *p;\n    return sizeof(*p);\n}\n",
        1,
    );
    run_qemu_case(
        "sizeof-typedef-name",
        "typedef unsigned char Byte;\n\nint main() {\n    return sizeof(Byte);\n}\n",
        1,
    );
    run_qemu_case(
        "sizeof-object-name-shadows-typedef-name",
        "typedef int T;\n\nint main() {\n    char T;\n    return sizeof(T);\n}\n",
        1,
    );
    run_qemu_case(
        "sizeof-has-unary-precedence",
        "int main() {\n    int x;\n    return sizeof x + 1;\n}\n",
        5,
    );
    run_qemu_case(
        "sizeof-local-anonymous-struct",
        "int main() {\n    struct { int x; char y; } value;\n    return sizeof(value);\n}\n",
        8,
    );
    run_qemu_case(
        "sizeof-pointer-to-struct-typedef",
        "typedef struct { char *ptr; unsigned long num_left; } Ctx;\n\nint main() {\n    Ctx *p;\n    return sizeof(p);\n}\n",
        4,
    );
}

// C23: 6.5.3.4/access, 6.7.3.2/layout
#[test]
fn qemu_struct_member_programs_return_expected_values() {
    run_qemu_case(
        "direct-struct-int-field-read-write",
        "int main() {\n    struct { int x; char y; } item;\n    item.x = 37;\n    return item.x;\n}\n",
        37,
    );
    run_qemu_case(
        "direct-struct-padded-field-offset",
        "int main() {\n    struct { char tag; int value; } item;\n    item.tag = 5;\n    item.value = 37;\n    return item.tag + item.value;\n}\n",
        42,
    );
    run_qemu_case(
        "pointer-struct-member-read-write",
        "typedef struct { int x; char y; } Item;\n\nint main() {\n    Item item;\n    Item *p = &item;\n    p->x = 40;\n    p->y = 2;\n    return p->x + p->y;\n}\n",
        42,
    );
    run_qemu_case(
        "inih-shaped-struct-pointer-fields",
        "typedef struct { char *ptr; unsigned long num_left; } Ctx;\n\nint main() {\n    Ctx ctx;\n    Ctx *p = &ctx;\n    p->ptr = \"abc\";\n    p->num_left = 3;\n    return p->ptr[1] + p->num_left;\n}\n",
        101,
    );
    run_qemu_case(
        "tagged-struct-local-member-read-write",
        "int main() {\n    struct Point { int x; char y; } p;\n    p.x = 7;\n    p.y = 3;\n    return p.x + p.y;\n}\n",
        10,
    );
    run_qemu_case(
        "tagged-struct-reused-global-and-local",
        "struct Point { int x; char y; } global;\n\nint main() {\n    struct Point local;\n    local.x = 5;\n    local.y = 2;\n    global.x = local.x;\n    global.y = local.y;\n    return global.x + global.y;\n}\n",
        7,
    );
    run_qemu_case(
        "tagged-struct-pointer-member-read-write",
        "struct Item { int x; char y; };\n\nint main() {\n    struct Item item;\n    struct Item *p = &item;\n    p->x = 30;\n    p->y = 12;\n    return p->x + p->y;\n}\n",
        42,
    );
}

// C23: 5.1.1.2/concatenate, 6.4.5/strings, 6.7.11p15/strings
#[test]
fn qemu_string_literal_programs_return_expected_values() {
    run_qemu_case(
        "string-literal-pointer-index",
        "int main() {\n    char *s = \"abc\";\n    return s[1];\n}\n",
        98,
    );
    run_qemu_case(
        "string-literal-direct-index",
        "int main() {\n    return \"abc\"[2];\n}\n",
        99,
    );
    run_qemu_case(
        "string-literal-trailing-nul",
        "int main() {\n    return \"abc\"[3];\n}\n",
        0,
    );
    run_qemu_case(
        "string-literal-escape-byte",
        "int main() {\n    char *s = \"a\\n\";\n    return s[1];\n}\n",
        10,
    );
    run_qemu_case(
        "sizeof-string-literal",
        "int main() {\n    return sizeof(\"abc\");\n}\n",
        4,
    );
    run_qemu_case(
        "string-literal-char-array-initializer",
        "int main() {\n    char buf[4] = \"abc\";\n    return buf[2];\n}\n",
        99,
    );
    run_qemu_case(
        "empty-string-literal-char-array-initializer",
        "int main() {\n    char buf[4] = \"\";\n    return buf[0];\n}\n",
        0,
    );
    run_qemu_case(
        "string-literal-array-initializer-is-writable",
        "int main() {\n    char buf[4] = \"abc\";\n    buf[0] = 'z';\n    return buf[0];\n}\n",
        122,
    );
    run_qemu_case(
        "string-literal-infers-char-array-size",
        "int main() {\n    char buf[] = \"abc\";\n    return sizeof(buf);\n}\n",
        4,
    );
    run_qemu_case(
        "string-literal-inferred-array-index",
        "int main() {\n    char buf[] = \"abc\";\n    return buf[2];\n}\n",
        99,
    );
    run_qemu_case(
        "string-literal-infers-global-char-array-size",
        "char buf[] = \"abc\";\nint main() {\n    return sizeof(buf);\n}\n",
        4,
    );
    run_qemu_case(
        "string-literal-global-inferred-array-index",
        "char buf[] = \"abc\";\nint main() {\n    return buf[2];\n}\n",
        99,
    );
    run_qemu_case(
        "empty-string-literal-infers-one-byte-array",
        "int main() {\n    char buf[] = \"\";\n    return sizeof(buf);\n}\n",
        1,
    );
    run_qemu_case(
        "adjacent-string-literal-pointer-index",
        "int main() {\n    char *s = \"foo\" \"bar\";\n    return s[3];\n}\n",
        98,
    );
    run_qemu_case(
        "sizeof-adjacent-string-literals",
        "int main() {\n    return sizeof(\"foo\" \"bar\");\n}\n",
        7,
    );
    run_qemu_case(
        "adjacent-string-literals-infer-char-array-size",
        "int main() {\n    char buf[] = \"foo\" \"bar\";\n    return sizeof(buf);\n}\n",
        7,
    );
}

// C23: 6.4.4.6/boolean
#[test]
fn qemu_bool_literals_have_boolean_size_and_values() {
    run_qemu_case(
        "bool-literals",
        "int main(void) { return sizeof(true) == 1 && true == 1 && false == 0; }",
        1,
    );
}

// C23: 6.3.1.2/scalars
#[test]
fn qemu_explicit_bool_cast_uses_destination_type() {
    run_qemu_case(
        "explicit-bool-cast",
        "int main(void) { int x = 256; return (bool)x == 1; }",
        1,
    );
}

#[test]
fn qemu_bool_parameter_normalizes_before_narrowing() {
    run_qemu_case(
        "bool-parameter-conversion",
        "int read_flag(bool flag) { return flag; }
         int main(void) { return read_flag(256); }",
        1,
    );
}

#[test]
fn qemu_indirect_call_converts_bool_argument_once() {
    run_qemu_case(
        "indirect-bool-argument",
        "int read_flag(bool flag) { return flag; }
         int main(void) {
            int (*read)(bool) = read_flag;
            int x = 256;
            int result = read(x++);
            return result == 1 && x == 257;
        }",
        1,
    );
}

// C23: 6.3.1.2/scalars
#[test]
fn qemu_bool_initialization_distinguishes_null_and_non_null_pointers() {
    run_qemu_case(
        "bool-pointer-conversion",
        "int main(void) {
            int x = 0;
            int *p = 0;
            bool present = &x;
            bool absent = p;
            return present + 2 * absent;
        }",
        1,
    );
}

// C23: 6.3.1.2/scalars
#[test]
fn qemu_local_bool_normalizes_before_narrowing() {
    run_qemu_case(
        "bool-local-conversion",
        "int main(void) { bool x = 256; return x; }",
        1,
    );
}

// C23: 6.5.14/and, 6.5.15/or
#[test]
fn qemu_logical_operator_programs_return_expected_values() {
    run_qemu_case(
        "logical-and-true",
        "int main() {\n    return 2 && 3;\n}\n",
        1,
    );
    run_qemu_case(
        "logical-and-false-left",
        "int main() {\n    return 0 && 3;\n}\n",
        0,
    );
    run_qemu_case(
        "logical-and-false-right",
        "int main() {\n    return 2 && 0;\n}\n",
        0,
    );
    run_qemu_case(
        "logical-or-true-left",
        "int main() {\n    return 2 || 0;\n}\n",
        1,
    );
    run_qemu_case(
        "logical-or-false",
        "int main() {\n    return 0 || 0;\n}\n",
        0,
    );
    run_qemu_case(
        "logical-and-normalizes-right",
        "int main() {\n    return 1 && 42;\n}\n",
        1,
    );
    run_qemu_case(
        "logical-or-normalizes-right",
        "int main() {\n    return 0 || 42;\n}\n",
        1,
    );
    run_qemu_case(
        "logical-and-pointer-true",
        "int main() {\n    char *p = \"abc\";\n    return 1 && p;\n}\n",
        1,
    );
    run_qemu_case(
        "logical-or-null-pointer-false",
        "int main() {\n    char *p = 0;\n    return p || 0;\n}\n",
        0,
    );
    run_qemu_case(
        "logical-or-pointer-short-circuits",
        "int main() {\n    char *p = \"abc\";\n    int touched = 0;\n    int result = p || (touched = 1);\n    return result + 2 * touched;\n}\n",
        1,
    );
    run_qemu_case(
        "logical-and-before-or",
        "int main() {\n    return 0 || 1 && 2;\n}\n",
        1,
    );
    run_qemu_case(
        "bitwise-or-before-logical-and",
        "int main() {\n    return 1 | 0 && 0;\n}\n",
        0,
    );
}

// C23: 6.5.8/shifts, 6.5.11/and, 6.5.12/xor, 6.5.13/or
#[test]
fn qemu_bitwise_and_shift_programs_return_expected_values() {
    run_qemu_case("bitwise-and", "int main() {\n    return 6 & 3;\n}\n", 2);
    run_qemu_case("bitwise-xor", "int main() {\n    return 6 ^ 3;\n}\n", 5);
    run_qemu_case("bitwise-or", "int main() {\n    return 4 | 1;\n}\n", 5);
    run_qemu_case("shift-left", "int main() {\n    return 3 << 2;\n}\n", 12);
    run_qemu_case("shift-right", "int main() {\n    return 16 >> 2;\n}\n", 4);
    run_qemu_case(
        "signed-shift-right",
        "int main() {\n    return -8 >> 1;\n}\n",
        252,
    );
    run_qemu_case(
        "additive-before-shift",
        "int main() {\n    return 1 + 2 << 3;\n}\n",
        24,
    );
    run_qemu_case(
        "additive-before-shift-right",
        "int main() {\n    return 16 >> 2 + 1;\n}\n",
        2,
    );
    run_qemu_case(
        "shift-before-relational",
        "int main() {\n    return 1 << 2 < 8;\n}\n",
        1,
    );
    run_qemu_case(
        "equality-before-bitwise-and",
        "int main() {\n    return 5 & 3 == 1;\n}\n",
        0,
    );
    run_qemu_case(
        "parenthesized-bitwise-before-equality",
        "int main() {\n    return (5 & 3) == 1;\n}\n",
        1,
    );
    run_qemu_case(
        "bitwise-precedence-chain",
        "int main() {\n    return 1 | 2 ^ 3 & 1;\n}\n",
        3,
    );
}

// C23: 6.2.5/wrapping, 6.5.6/arithmetic, 6.5.8/shifts, 6.7.3.1/int
#[test]
fn qemu_unsigned_int_programs_return_expected_values() {
    run_qemu_case(
        "bare-unsigned-local-initializer",
        "int main() {\n    unsigned x = 42;\n    return x;\n}\n",
        42,
    );
    run_qemu_case(
        "bare-unsigned-parameter-and-return",
        "unsigned id(unsigned x) {\n    return x;\n}\n\nint main() {\n    return id(7);\n}\n",
        7,
    );
    run_qemu_case(
        "bare-unsigned-comparison-uses-unsigned-operands",
        "int main() {\n    unsigned x = 0 - 1;\n    return x > 1;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-local-initializer",
        "int main() {\n    unsigned int x = 42;\n    return x;\n}\n",
        42,
    );
    run_qemu_case(
        "unsigned-parameter-and-return",
        "unsigned int id(unsigned int x) {\n    return x;\n}\n\nint main() {\n    return id(7);\n}\n",
        7,
    );
    run_qemu_case(
        "unsigned-comparison-uses-unsigned-operands",
        "int main() {\n    unsigned int x = 0 - 1;\n    return x > 1;\n}\n",
        1,
    );
    run_qemu_case(
        "mixed-unsigned-comparison-converts-int",
        "int main() {\n    unsigned int x = 0 - 1;\n    int y = 1;\n    return x > y;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-less-equal-uses-unsigned-operands",
        "int main() {\n    unsigned int x = 0 - 1;\n    return x <= 1;\n}\n",
        0,
    );
    run_qemu_case(
        "unsigned-greater-equal-uses-unsigned-operands",
        "int main() {\n    unsigned int x = 0 - 1;\n    return x >= 1;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-divide-uses-divu",
        "int main() {\n    unsigned int x = 0 - 2;\n    return x / 2 == 2147483647;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-remainder-uses-remu",
        "int main() {\n    unsigned int x = 0 - 1;\n    return x % 2 == 1;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-shift-right-uses-logical-shift",
        "int main() {\n    unsigned int x = 0 - 8;\n    return (x >> 1) < x;\n}\n",
        1,
    );
    run_qemu_case(
        "signed-left-shift-right-with-unsigned-count-uses-arithmetic-shift",
        "int main() {\n    int x = -8;\n    unsigned int shift = 1;\n    return (x >> shift) < 0;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-compound-divide-uses-divu",
        "int main() {\n    unsigned int x = 0 - 2;\n    x /= 2;\n    return x == 2147483647;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-compound-remainder-uses-remu",
        "int main() {\n    unsigned int x = 0 - 1;\n    x %= 2;\n    return x;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-compound-shift-right-uses-logical-shift",
        "int main() {\n    unsigned int x = 0 - 8;\n    unsigned int original = x;\n    x >>= 1;\n    return x < original;\n}\n",
        1,
    );
    run_qemu_case(
        "signed-left-compound-shift-right-with-unsigned-count-uses-arithmetic-shift",
        "int main() {\n    int x = -8;\n    unsigned int shift = 1;\n    x >>= shift;\n    return x < 0;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-unary-negation-preserves-unsigned-type",
        "int main() {\n    unsigned int x = 1;\n    return -x > 1;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-bitwise-not-preserves-unsigned-type",
        "int main() {\n    unsigned int x = 0;\n    return ~x > 1;\n}\n",
        1,
    );
}

// C23: 6.2.1/typedef
#[test]
fn qemu_typedef_programs_return_expected_values() {
    run_qemu_case(
        "typedef-scalar-and-pointer-aliases",
        "typedef unsigned long uLong;\ntypedef unsigned char Bytef;\n\nuLong first(const Bytef *buf) {\n    return buf[0];\n}\n\nint main() {\n    Bytef buf[1] = {'a'};\n    return first(buf);\n}\n",
        97,
    );

    run_qemu_case(
        "typedef-local-declaration",
        "typedef unsigned int uInt;\n\nint main() {\n    uInt x = 42U;\n    return x;\n}\n",
        42,
    );

    run_qemu_case(
        "local-typedef-shadows-outer-typedef",
        "typedef int T;\n\nint main() {\n    typedef char T;\n    T x = 250;\n    return x;\n}\n",
        250,
    );

    run_qemu_case(
        "typedef-scope-restored-after-block",
        "typedef int T;\n\nint main() {\n    {\n        typedef char T;\n        T x = 250;\n    }\n    T y = 300;\n    return y;\n}\n",
        44,
    );

    run_qemu_case(
        "object-name-shadows-typedef-name",
        "typedef int T;\n\nint main() {\n    int T = 3;\n    return T;\n}\n",
        3,
    );

    run_qemu_case(
        "parameter-name-shadows-typedef-name",
        "typedef int T;\n\nint id(int T) {\n    return T;\n}\n\nint main() {\n    return id(7);\n}\n",
        7,
    );

    run_qemu_case(
        "for-init-object-name-scope-restores-typedef",
        "typedef int T;\n\nint main() {\n    for (int T = 0; T < 1; T = T + 1) {\n    }\n    T y = 9;\n    return y;\n}\n",
        9,
    );
}

// C23: 6.10.5/object
#[test]
fn qemu_object_like_macro_programs_return_expected_values() {
    run_qemu_case(
        "object-like-macro-constant",
        "#define BASE 42\nint main() {\n    return BASE;\n}\n",
        42,
    );

    run_qemu_case(
        "empty-object-like-macro",
        "#define ZEXPORT\nint ZEXPORT main() {\n    return 7;\n}\n",
        7,
    );

    run_qemu_case(
        "object-like-macro-null-pointer",
        "#define Z_NULL 0\nint main() {\n    char *p = Z_NULL;\n    return p == Z_NULL;\n}\n",
        1,
    );

    run_qemu_case(
        "object-like-macro-with-typedefs",
        "#define BASE 65521U\ntypedef unsigned long uLong;\ntypedef unsigned char Bytef;\n\nuLong first(Bytef *buf) {\n    return buf[0] % BASE;\n}\n\nint main() {\n    Bytef buf[1] = {'a'};\n    return first(buf);\n}\n",
        97,
    );
}

// C23: 5.1.1.2/splice, 6.10.5/function
#[test]
fn qemu_function_like_macro_programs_return_expected_values() {
    run_qemu_case(
        "function-like-macro-add",
        "#define ADD(x, y) x + y\nint main() {\n    return ADD(2, 3);\n}\n",
        5,
    );

    run_qemu_case(
        "zero-arg-function-like-macro",
        "#define VALUE() 7\nint main() {\n    return VALUE();\n}\n",
        7,
    );

    run_qemu_case(
        "nested-object-like-macro",
        "#define A B\n#define B 11\nint main() {\n    return A;\n}\n",
        11,
    );

    run_qemu_case(
        "nested-function-like-macro",
        "#define DOUBLE(x) x + x\n#define QUAD(x) DOUBLE(x) + DOUBLE(x)\nint main() {\n    return QUAD(3);\n}\n",
        12,
    );

    run_qemu_case(
        "adler-shaped-do-macros",
        "#define DO1(buf, i) sum += buf[i]\n#define DO2(buf, i) DO1(buf, i); DO1(buf, i + 1)\nint main() {\n    unsigned char buf[2] = {5, 7};\n    unsigned int sum = 0;\n    DO2(buf, 0);\n    return sum;\n}\n",
        12,
    );

    run_qemu_case(
        "continued-function-like-macro",
        "#define ADD_TO_SUM(buf, i) \\\n    sum += buf[i]\nint main() {\n    unsigned char buf[1] = {7};\n    unsigned int sum = 0;\n    ADD_TO_SUM(buf, 0);\n    return sum;\n}\n",
        7,
    );
}

// C23: 6.2.5/integers, 6.3.1.8/integer, 6.7.3.1/long
#[test]
fn qemu_long_programs_return_expected_values() {
    run_qemu_case(
        "long-local-initializer",
        "int main() {\n    long x = 42;\n    return x;\n}\n",
        42,
    );
    run_qemu_case(
        "long-int-local-initializer",
        "int main() {\n    long int x = 42;\n    return x;\n}\n",
        42,
    );
    run_qemu_case(
        "long-parameter-and-return",
        "long id(long x) {\n    return x;\n}\n\nint main() {\n    return id(7);\n}\n",
        7,
    );
    run_qemu_case(
        "long-comparison-uses-signed-operands",
        "int main() {\n    long x = 0 - 1;\n    return x < 1;\n}\n",
        1,
    );
    run_qemu_case(
        "long-shift-right-uses-arithmetic-shift",
        "int main() {\n    long x = 0 - 8;\n    return (x >> 1) < 0;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-long-local-initializer",
        "int main() {\n    unsigned long x = 42;\n    return x;\n}\n",
        42,
    );
    run_qemu_case(
        "unsigned-long-int-local-initializer",
        "int main() {\n    unsigned long int x = 42;\n    return x;\n}\n",
        42,
    );
    run_qemu_case(
        "unsigned-long-parameter-and-return",
        "unsigned long id(unsigned long x) {\n    return x;\n}\n\nint main() {\n    return id(7);\n}\n",
        7,
    );
    run_qemu_case(
        "unsigned-long-comparison-uses-unsigned-operands",
        "int main() {\n    unsigned long x = 0 - 1;\n    return x > 1;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-long-shift-right-uses-logical-shift",
        "int main() {\n    unsigned long x = 0 - 8;\n    return (x >> 1) < x;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-int-plus-long-promotes-to-unsigned-long",
        "int main() {\n    unsigned int x = 0 - 1;\n    long y = 0;\n    return x + y > 1;\n}\n",
        1,
    );
}

// C23: 6.4.4.2/hexadecimal
#[test]
fn qemu_hex_integer_literal_programs_return_expected_values() {
    run_qemu_case(
        "hex-literal-equals-decimal-value",
        "int main() {\n    return 0xff == 255;\n}\n",
        1,
    );
    run_qemu_case(
        "uppercase-hex-literal-with-unsigned-suffix",
        "int main() {\n    return 0XFFU == 255U;\n}\n",
        1,
    );
    run_qemu_case(
        "hex-literal-with-unsigned-long-suffix",
        "int main() {\n    return 0xffffUL == 65535U;\n}\n",
        1,
    );
    run_qemu_case(
        "hex-literal-with-long-unsigned-suffix",
        "int main() {\n    return 0xffffLU == 65535U;\n}\n",
        1,
    );
    run_qemu_case(
        "large-unsuffixed-hex-literal-uses-unsigned-int",
        "int main() {\n    return 0xffffffff > 1;\n}\n",
        1,
    );
}

// C23: 6.7.3.1/int, 6.7.3.1/long
#[test]
fn qemu_signed_type_spelling_programs_return_expected_values() {
    run_qemu_case(
        "signed-is-int",
        "int main() {\n    signed x = 42;\n    return x;\n}\n",
        42,
    );
    run_qemu_case(
        "signed-int-is-int",
        "int main() {\n    signed int x = 42;\n    return x;\n}\n",
        42,
    );
    run_qemu_case(
        "signed-long-is-long",
        "int main() {\n    signed long x = 0 - 1;\n    return x < 0;\n}\n",
        1,
    );
    run_qemu_case(
        "signed-long-int-is-long",
        "int main() {\n    signed long int x = 0 - 1;\n    return x < 0;\n}\n",
        1,
    );
}

// C23: 6.2.5/integers, 6.7.3.1/char
#[test]
fn qemu_char_family_programs_return_expected_values() {
    run_qemu_case(
        "unsigned-char-zero-extends-local-load",
        "int main() {\n    unsigned char c = 255;\n    return c == 255;\n}\n",
        1,
    );
    run_qemu_case(
        "signed-char-sign-extends-local-load",
        "int main() {\n    signed char c = 255;\n    return c < 0;\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-char-parameter-zero-extends",
        "int is_255(unsigned char c) {\n    return c == 255;\n}\n\nint main() {\n    return is_255(255);\n}\n",
        1,
    );
    run_qemu_case(
        "signed-char-parameter-sign-extends",
        "int is_negative(signed char c) {\n    return c < 0;\n}\n\nint main() {\n    return is_negative(255);\n}\n",
        1,
    );
    run_qemu_case(
        "unsigned-char-array-dereference-zero-extends",
        "int main() {\n    unsigned char bytes[1] = {255};\n    unsigned char *p = bytes;\n    return *p == 255;\n}\n",
        1,
    );
    run_qemu_case(
        "signed-char-array-dereference-sign-extends",
        "int main() {\n    signed char bytes[1] = {255};\n    signed char *p = bytes;\n    return *p < 0;\n}\n",
        1,
    );
    run_qemu_case(
        "char-family-arithmetic-promotes-to-int",
        "int main() {\n    unsigned char a = 255;\n    signed char b = 1;\n    return a + b == 256;\n}\n",
        1,
    );
    run_qemu_case(
        "signed-char-shift-promotes-to-int",
        "int main() {\n    signed char c = 255;\n    return (c >> 1) < 0;\n}\n",
        1,
    );
}

// C23: 6.3.2.1/lvalues, 6.8.3/mixed
#[test]
fn qemu_local_variable_programs_return_expected_values() {
    run_qemu_case(
        "local-return",
        "int main() {\n    int x = 5;\n    return x;\n}\n",
        5,
    );
    run_qemu_case(
        "two-locals",
        "int main() {\n    int x = 5;\n    int y = x + 3;\n    return y;\n}\n",
        8,
    );
    run_qemu_case(
        "multiple-local-declarators",
        "int main() {\n    int a = 2, b = a + 3, c = b + a;\n    return c;\n}\n",
        7,
    );
    run_qemu_case(
        "three-locals",
        "int main() {\n    int x = 2;\n    int y = x + 3;\n    int z = y * 4;\n    return z;\n}\n",
        20,
    );
    run_qemu_case(
        "four-locals",
        "int main() {\n    int a = 1;\n    int b = a + 2;\n    int c = b + 3;\n    int d = c + 4;\n    return d;\n}\n",
        10,
    );
    run_qemu_case(
        "assignment",
        "int main() {\n    int x = 1;\n    x = x + 2;\n    return x;\n}\n",
        3,
    );
    run_qemu_case(
        "declaration-without-initializer",
        "int main() {\n    int x;\n    x = 3;\n    return x;\n}\n",
        3,
    );
    run_qemu_case(
        "assignment-expression-result",
        "int main() {\n    int x;\n    return x = 3;\n}\n",
        3,
    );
    run_qemu_case(
        "chained-assignment-expression",
        "int main() {\n    int x;\n    int y;\n    x = y = 4;\n    return x + y;\n}\n",
        8,
    );
    run_qemu_case(
        "lvalue-to-rvalue-local-loads",
        "int main() {\n    int x = 4;\n    int y = 5;\n    return x * 10 + y;\n}\n",
        45,
    );
    run_qemu_case(
        "lvalue-to-rvalue-pointer-dereference-load",
        "int main() {\n    int x = 6;\n    int *p = &x;\n    return *p + x;\n}\n",
        12,
    );
    run_qemu_case(
        "multi-var-assignments",
        "int main() {\n    int x = 2;\n    int y = 3;\n    int z = x + y;\n    x = z * 2;\n    y = x - 1;\n    z = y % 4;\n    return z;\n}\n",
        1,
    );
}

// C23: 6.3.2.1/decay
#[test]
fn qemu_local_array_programs_return_expected_values() {
    run_qemu_case(
        "char-array-local-reserves-stack-space",
        "int main() {\n    char buf[3];\n    int x = 7;\n    return x;\n}\n",
        7,
    );
    run_qemu_case(
        "int-array-local-reserves-stack-space",
        "int main() {\n    int nums[10];\n    int x = 9;\n    return x;\n}\n",
        9,
    );
    run_qemu_case(
        "char-array-decays-to-pointer-argument",
        "int write_first(char *p) {\n    *p = 42;\n    return *p;\n}\n\nint main() {\n    char buf[3];\n    return write_first(buf);\n}\n",
        42,
    );
    run_qemu_case(
        "int-array-decays-to-pointer-argument",
        "int write_first(int *p) {\n    return *p = 123;\n}\n\nint main() {\n    int nums[3];\n    return write_first(nums);\n}\n",
        123,
    );
    run_qemu_case(
        "char-array-decays-to-pointer-initializer",
        "int main() {\n    char buf[2] = {5, 0};\n    char *p = buf;\n    return *p;\n}\n",
        5,
    );
    run_qemu_case(
        "char-array-decays-to-pointer-comparison",
        "int main() {\n    char buf[2];\n    char *p = buf;\n    return p == buf;\n}\n",
        1,
    );
    run_qemu_case(
        "char-array-initializer-list",
        "int sum3(char *p) {\n    return *p + *(p + 1) + *(p + 2);\n}\n\nint main() {\n    char buf[3] = {1, 2, 3};\n    return sum3(buf);\n}\n",
        6,
    );
    run_qemu_case(
        "int-array-initializer-list",
        "int sum3(int *p) {\n    return *p + *(p + 1) + *(p + 2);\n}\n\nint main() {\n    int nums[3] = {10, 20, 30};\n    return sum3(nums);\n}\n",
        60,
    );
    run_qemu_case(
        "empty-char-array-initializer-list-zero-fills",
        "int sum3(char *p) {\n    return *p + *(p + 1) + *(p + 2);\n}\n\nint main() {\n    char buf[3] = {};\n    return sum3(buf);\n}\n",
        0,
    );
    run_qemu_case(
        "empty-int-array-initializer-list-zero-fills",
        "int sum3(int *p) {\n    return *p + *(p + 1) + *(p + 2);\n}\n\nint main() {\n    int nums[3] = {};\n    return sum3(nums);\n}\n",
        0,
    );
}

// C23: 6.5.17.3/compound
#[test]
fn qemu_compound_assignment_programs_return_expected_values() {
    run_qemu_case(
        "compound-add",
        "int main() {\n    int x = 3;\n    x += 4;\n    return x;\n}\n",
        7,
    );
    run_qemu_case(
        "compound-subtract",
        "int main() {\n    int x = 10;\n    x -= 3;\n    return x;\n}\n",
        7,
    );
    run_qemu_case(
        "compound-multiply",
        "int main() {\n    int x = 3;\n    x *= 4;\n    return x;\n}\n",
        12,
    );
    run_qemu_case(
        "compound-divide",
        "int main() {\n    int x = 8;\n    x /= 2;\n    return x;\n}\n",
        4,
    );
    run_qemu_case(
        "compound-remainder",
        "int main() {\n    int x = 8;\n    x %= 3;\n    return x;\n}\n",
        2,
    );
    run_qemu_case(
        "compound-bit-and",
        "int main() {\n    int x = 6;\n    x &= 3;\n    return x;\n}\n",
        2,
    );
    run_qemu_case(
        "compound-bit-or",
        "int main() {\n    int x = 4;\n    x |= 1;\n    return x;\n}\n",
        5,
    );
    run_qemu_case(
        "compound-bit-xor",
        "int main() {\n    int x = 6;\n    x ^= 3;\n    return x;\n}\n",
        5,
    );
    run_qemu_case(
        "compound-shift-left",
        "int main() {\n    int x = 3;\n    x <<= 2;\n    return x;\n}\n",
        12,
    );
    run_qemu_case(
        "compound-shift-right",
        "int main() {\n    int x = 16;\n    x >>= 2;\n    return x;\n}\n",
        4,
    );
    run_qemu_case(
        "compound-expression-result",
        "int main() {\n    int x = 3;\n    return x += 4;\n}\n",
        7,
    );
    run_qemu_case(
        "compound-char-narrows",
        "int main() {\n    char c = 250;\n    c += 10;\n    return c;\n}\n",
        4,
    );
}

// C23: 6.5.3.5/postfix, 6.5.4.1/prefix
#[test]
fn qemu_increment_decrement_programs_return_expected_values() {
    run_qemu_case(
        "prefix-increment-result",
        "int main() {\n    int x = 1;\n    return ++x;\n}\n",
        2,
    );
    run_qemu_case(
        "postfix-increment-result",
        "int main() {\n    int x = 1;\n    return x++;\n}\n",
        1,
    );
    run_qemu_case(
        "postfix-increment-side-effect",
        "int main() {\n    int x = 1;\n    x++;\n    return x;\n}\n",
        2,
    );
    run_qemu_case(
        "prefix-decrement-result",
        "int main() {\n    int x = 1;\n    return --x;\n}\n",
        0,
    );
    run_qemu_case(
        "postfix-decrement-result",
        "int main() {\n    int x = 1;\n    return x--;\n}\n",
        1,
    );
    run_qemu_case(
        "char-prefix-increment-narrows",
        "int main() {\n    char c = 255;\n    ++c;\n    return c;\n}\n",
        0,
    );
    run_qemu_case(
        "char-postfix-increment-result",
        "int main() {\n    char c = 255;\n    return c++;\n}\n",
        255,
    );
}

// C23: 6.3.1.3/narrowing
#[test]
fn qemu_char_narrowing_programs_return_expected_values() {
    run_qemu_case(
        "char-local-initializer-narrows",
        "int main() {\n    char c = 300;\n    return c;\n}\n",
        44,
    );
    run_qemu_case(
        "char-assignment-narrows",
        "int main() {\n    char c;\n    c = 300;\n    return c;\n}\n",
        44,
    );
    run_qemu_case(
        "char-assignment-expression-result-narrows",
        "int main() {\n    char c;\n    int x = c = 300;\n    return x == 44;\n}\n",
        1,
    );
    run_qemu_case(
        "char-return-narrows",
        "char main() {\n    return 300;\n}\n",
        44,
    );
    run_qemu_case(
        "char-parameter-narrows",
        "int id(char x) {\n    return x;\n}\n\nint main() {\n    return id(300);\n}\n",
        44,
    );
}

// C23: 6.4.4.5/characters
#[test]
fn qemu_char_literal_programs_return_expected_values() {
    run_qemu_case(
        "char-literal-return",
        "int main() {\n    return 'A';\n}\n",
        65,
    );
    run_qemu_case(
        "char-literal-in-char-local",
        "int main() {\n    char c = 'A';\n    return c;\n}\n",
        65,
    );
    run_qemu_case(
        "escaped-newline-char-literal",
        "int main() {\n    char c = '\\n';\n    return c;\n}\n",
        10,
    );
    run_qemu_case(
        "escaped-quote-char-literal",
        "int main() {\n    return '\\'';\n}\n",
        39,
    );
}

// C23: 6.2.1/blocks, 6.2.4/automatic
#[test]
fn qemu_block_scope_programs_return_expected_values() {
    run_qemu_case(
        "block-uses-outer-local",
        "int main() {\n    int x = 5;\n    {\n        return x;\n    }\n}\n",
        5,
    );
    run_qemu_case(
        "inner-shadowing",
        "int main() {\n    int x = 1;\n    {\n        int x = 2;\n        return x;\n    }\n}\n",
        2,
    );
    run_qemu_case(
        "outer-local-after-block",
        "int main() {\n    int x = 1;\n    {\n        int y = 2;\n    }\n    return x;\n}\n",
        1,
    );
    run_qemu_case(
        "mixed-declarations-and-statements",
        "int main() {\n    int x = 1;\n    x = x + 1;\n    int y = x + 2;\n    return y;\n}\n",
        4,
    );
    run_qemu_case(
        "nested-blocks",
        "int main() {\n    int x = 1;\n    {\n        int y = 2;\n        {\n            int z = 3;\n            return x + y + z;\n        }\n    }\n}\n",
        6,
    );
}

// C23: 6.8.5.1/nesting, 6.8.5.2/branches
#[test]
fn qemu_if_else_programs_return_expected_values() {
    run_qemu_case(
        "if-true",
        "int main() {\n    if (1) return 2;\n    return 3;\n}\n",
        2,
    );
    run_qemu_case(
        "if-false",
        "int main() {\n    if (0) return 2;\n    return 3;\n}\n",
        3,
    );
    run_qemu_case(
        "if-else-then",
        "int main() {\n    if (1) return 2; else return 3;\n}\n",
        2,
    );
    run_qemu_case(
        "if-else-else",
        "int main() {\n    if (0) return 2; else return 3;\n}\n",
        3,
    );
    run_qemu_case(
        "if-else-with-blocks",
        "int main() {\n    int x = 1;\n    if (x < 2) {\n        return x + 1;\n    } else {\n        return x + 2;\n    }\n}\n",
        2,
    );
}

// C23: 6.8.6.2/while, 6.8.6.3/do
#[test]
fn qemu_while_programs_return_expected_values() {
    run_qemu_case(
        "while-countdown",
        "int main() {\n    int x = 3;\n    while (x) {\n        x = x - 1;\n    }\n    return x;\n}\n",
        0,
    );
    run_qemu_case(
        "while-sum",
        "int main() {\n    int x = 3;\n    int sum = 0;\n    while (x) {\n        sum = sum + x;\n        x = x - 1;\n    }\n    return sum;\n}\n",
        6,
    );
    run_qemu_case(
        "while-body-locals-counted-in-frame",
        "int main() {\n    int x = 1;\n    while (x) {\n        int a = 1;\n        int b = 2;\n        int c = 3;\n        x = x - 1;\n        return a + b + c;\n    }\n    return 0;\n}\n",
        6,
    );
    run_qemu_case(
        "break-from-while",
        "int main() {\n    int x = 0;\n    while (1) {\n        x = x + 1;\n        if (x == 3) break;\n    }\n    return x;\n}\n",
        3,
    );
    run_qemu_case(
        "continue-in-while",
        "int main() {\n    int x = 0;\n    int sum = 0;\n    while (x < 5) {\n        x = x + 1;\n        if (x == 3) continue;\n        sum = sum + x;\n    }\n    return sum;\n}\n",
        12,
    );
    run_qemu_case(
        "do-while-runs-body-before-condition",
        "int main() {\n    int x = 0;\n    do {\n        x = x + 1;\n    } while (0);\n    return x;\n}\n",
        1,
    );
    run_qemu_case(
        "do-while-countdown",
        "int main() {\n    int x = 3;\n    do {\n        x = x - 1;\n    } while (x);\n    return x;\n}\n",
        0,
    );
    run_qemu_case(
        "continue-in-do-while-runs-condition",
        "int main() {\n    int x = 0;\n    int sum = 0;\n    do {\n        x = x + 1;\n        if (x == 3) continue;\n        sum = sum + x;\n    } while (x < 5);\n    return sum;\n}\n",
        12,
    );
}

// C23: 6.8.6.4/for
#[test]
fn qemu_for_programs_return_expected_values() {
    run_qemu_case(
        "for-countdown",
        "int main() {\n    int i = 0;\n    for (i = 0; i < 3; i = i + 1) {\n    }\n    return i;\n}\n",
        3,
    );
    run_qemu_case(
        "for-sum-with-decl-init",
        "int main() {\n    int sum = 0;\n    for (int i = 1; i < 4; i = i + 1) {\n        sum = sum + i;\n    }\n    return sum;\n}\n",
        6,
    );
    run_qemu_case(
        "for-empty-condition-break",
        "int main() {\n    int i = 0;\n    for (;;) {\n        i = i + 1;\n        if (i == 4) break;\n    }\n    return i;\n}\n",
        4,
    );
    run_qemu_case(
        "continue-in-for-runs-post",
        "int main() {\n    int sum = 0;\n    for (int i = 0; i < 5; i = i + 1) {\n        if (i == 3) continue;\n        sum = sum + i;\n    }\n    return sum;\n}\n",
        7,
    );
    run_qemu_case(
        "for-init-shadows-outer-local",
        "int main() {\n    int i = 5;\n    for (int i = 0; i < 1; i = i + 1) {\n    }\n    return i;\n}\n",
        5,
    );
}

// C23: 6.9.1/definitions
#[test]
fn qemu_multiple_function_definitions_return_expected_values() {
    run_qemu_case(
        "unused-helper-before-main",
        "int helper() {\n    return 3;\n}\n\nint main() {\n    return 7;\n}\n",
        7,
    );
    run_qemu_case(
        "unused-helper-after-main",
        "int main() {\n    return 11;\n}\n\nint helper() {\n    return 4;\n}\n",
        11,
    );
    run_qemu_case(
        "independent-function-locals",
        "int first() {\n    int x = 1;\n    return x;\n}\n\nint main() {\n    int x = 9;\n    return x;\n}\n",
        9,
    );
}

// C23: 6.5.3.3/direct, 6.8.7.5/return
#[test]
fn qemu_function_calls_return_expected_values() {
    run_qemu_case(
        "zero-arg-call",
        "int helper() {\n    return 3;\n}\n\nint main() {\n    return helper();\n}\n",
        3,
    );
    run_qemu_case(
        "forward-call",
        "int main() {\n    return helper();\n}\n\nint helper() {\n    return 5;\n}\n",
        5,
    );
    run_qemu_case(
        "prototype-before-forward-call",
        "int helper(int);\n\nint main() {\n    return helper(4);\n}\n\nint helper(int value) {\n    return value + 3;\n}\n",
        7,
    );
    run_qemu_case(
        "call-result-in-expression",
        "int helper() {\n    return 3;\n}\n\nint main() {\n    return helper() + 2;\n}\n",
        5,
    );
    run_qemu_case(
        "single-argument-call",
        "int id(int x) {\n    return x;\n}\n\nint main() {\n    return id(7);\n}\n",
        7,
    );
    run_qemu_case(
        "two-argument-call",
        "int add(int x, int y) {\n    return x + y;\n}\n\nint main() {\n    return add(2, 3);\n}\n",
        5,
    );
    run_qemu_case(
        "expression-argument-call",
        "int add(int x, int y) {\n    return x + y;\n}\n\nint main() {\n    return add(1 + 2, 3 + 4);\n}\n",
        10,
    );
    run_qemu_case(
        "void-function-bare-return",
        "void set(int *p) {\n    *p = 7;\n    return;\n}\n\nint main() {\n    int x = 0;\n    set(&x);\n    return x;\n}\n",
        7,
    );
    run_qemu_case(
        "void-parameter-list",
        "int helper(void);\n\nint helper(void) {\n    return 3;\n}\n\nint main(void) {\n    return helper();\n}\n",
        3,
    );
    run_qemu_case(
        "static-helper-function",
        "static int helper(void) {\n    return 11;\n}\n\nint main(void) {\n    return helper();\n}\n",
        11,
    );
    run_qemu_case(
        "pointer-return-function-call",
        "int *id(int *);\n\nint *id(int *p) {\n    return p;\n}\n\nint main() {\n    int *p = 0;\n    id(p);\n    return 7;\n}\n",
        7,
    );
}

// C23: 6.3.2.1/functions, 6.5.3.3/indirect, 6.7.7.2/pointers, 6.7.9/function-pointer
#[test]
fn qemu_function_pointer_programs_return_expected_values() {
    run_qemu_case(
        "function-pointer-indirect-call",
        "int id(int x) {\n    return x + 1;\n}\n\nint main() {\n    int (*fp)(int) = id;\n    return fp(3);\n}\n",
        4,
    );
    run_qemu_case(
        "explicitly-dereferenced-function-pointer-indirect-call",
        "int id(int x) {\n    return x + 1;\n}\n\nint main() {\n    int (*fp)(int) = id;\n    return (*fp)(3);\n}\n",
        4,
    );
    run_qemu_case(
        "function-pointer-call-with-two-arguments",
        "int add(int x, int y) {\n    return x + y;\n}\n\nint main() {\n    int (*fp)(int, int) = add;\n    return fp(2, 5);\n}\n",
        7,
    );
    run_qemu_case(
        "typedef-function-pointer-indirect-call",
        "typedef int (*handler)(int);\n\nint twice(int x) {\n    return x * 2;\n}\n\nint main() {\n    handler fp = twice;\n    return fp(6);\n}\n",
        12,
    );
    run_qemu_case(
        "function-designator-decays-in-call-argument",
        "int id(int x) {\n    return x;\n}\n\nint apply(int (*f)(int), int x) {\n    return f(x);\n}\n\nint main() {\n    return apply(id, 3);\n}\n",
        3,
    );
    run_qemu_case(
        "function-designator-decays-in-pointer-comparison",
        "int id(int x) {\n    return x;\n}\n\nint main() {\n    int (*fp)(int) = id;\n    return fp == id;\n}\n",
        1,
    );
    run_qemu_case(
        "explicitly-dereferenced-function-designator-call",
        "int id(int x) {\n    return x + 1;\n}\n\nint main() {\n    return (*id)(3);\n}\n",
        4,
    );
}

// C23: 6.3.2.2/discard, 6.8.4/expression
#[test]
fn qemu_expression_and_empty_statements_return_expected_values() {
    run_qemu_case(
        "empty-statement",
        "int main() {\n    ;\n    return 7;\n}\n",
        7,
    );
    run_qemu_case(
        "call-expression-statement",
        "int helper() {\n    return 3;\n}\n\nint main() {\n    helper();\n    return 7;\n}\n",
        7,
    );
    run_qemu_case(
        "literal-expression-statement",
        "int main() {\n    1 + 2;\n    return 5;\n}\n",
        5,
    );
}

// C23: 6.5.3.2/indexing, 6.5.7/scaling, 6.7.11p22/tail
#[test]
fn qemu_array_indexing_programs_return_expected_values() {
    run_qemu_case(
        "char-array-index-constant-rvalue",
        "int main() {\n    char buf[3] = {'a', 'b', 'c'};\n    return buf[0];\n}\n",
        97,
    );

    run_qemu_case(
        "char-array-index-variable-rvalue",
        "int main() {\n    char buf[3] = {'a', 'b', 'c'};\n    int i = 1;\n    return buf[i];\n}\n",
        98,
    );

    run_qemu_case(
        "int-array-index-constant-rvalue",
        "int main() {\n    int nums[3] = {10, 20, 30};\n    return nums[2];\n}\n",
        30,
    );

    run_qemu_case(
        "int-array-index-variable-rvalue",
        "int main() {\n    int nums[3] = {10, 20, 30};\n    int i = 1;\n    return nums[i];\n}\n",
        20,
    );

    run_qemu_case(
        "char-array-index-assignment-lvalue",
        "int main() {\n    char buf[3] = {'a', 'b', 'c'};\n    buf[1] = 'x';\n    return buf[1];\n}\n",
        120,
    );

    run_qemu_case(
        "int-array-index-assignment-lvalue",
        "int main() {\n    int nums[3] = {10, 20, 30};\n    nums[1] = 77;\n    return nums[1];\n}\n",
        77,
    );

    run_qemu_case(
        "char-array-index-compound-assignment",
        "int main() {\n    char buf[3] = {1, 2, 3};\n    buf[1] += 40;\n    return buf[1];\n}\n",
        42,
    );

    run_qemu_case(
        "int-array-index-postfix-increment",
        "int main() {\n    int nums[3] = {10, 20, 30};\n    int old = nums[1]++;\n    return old + nums[1];\n}\n",
        41,
    );

    run_qemu_case(
        "pointer-index-rvalue",
        "int main() {\n    char buf[3] = {'a', 'b', 'c'};\n    char *p = buf;\n    return p[2];\n}\n",
        99,
    );

    run_qemu_case(
        "pointer-index-assignment-lvalue",
        "int main() {\n    int nums[3] = {10, 20, 30};\n    int *p = nums;\n    p[2] = 44;\n    return nums[2];\n}\n",
        44,
    );

    run_qemu_case(
        "array-index-expression",
        "int main() {\n    int nums[4] = {10, 20, 30, 40};\n    int i = 1;\n    return nums[i + 2];\n}\n",
        40,
    );

    run_qemu_case(
        "array-index-in-loop-sum",
        "int main() {\n    char buf[3] = {1, 2, 3};\n    int sum = 0;\n    for (int i = 0; i < 3; i = i + 1) {\n        sum += buf[i];\n    }\n    return sum;\n}\n",
        6,
    );

    run_qemu_case(
        "array-index-zero-filled-tail",
        "int main() {\n    int nums[4] = {7};\n    return nums[0] + nums[1] + nums[2] + nums[3];\n}\n",
        7,
    );

    run_qemu_case(
        "global-int-array-index-zero-filled-tail",
        "int nums[4] = {7, 8};\n\nint main() {\n    return nums[0] + nums[1] + nums[2] + nums[3];\n}\n",
        15,
    );

    run_qemu_case(
        "global-char-array-index-rvalue",
        "char buf[3] = {'a', 'b', 'c'};\n\nint main() {\n    return buf[1];\n}\n",
        98,
    );

    run_qemu_case(
        "static-global-int-rvalue",
        "static int g = 17;\n\nint main(void) {\n    return g;\n}\n",
        17,
    );

    run_qemu_case(
        "array-initializer-allows-trailing-comma",
        "int main() {\n    unsigned char buf[3] = {1, 2, 3,};\n    return buf[0] + buf[1] + buf[2];\n}\n",
        6,
    );

    run_qemu_case(
        "pointer-index-after-pointer-arithmetic",
        "int main() {\n    char buf[4] = {'a', 'b', 'c', 'd'};\n    char *p = buf + 1;\n    return p[1];\n}\n",
        99,
    );

    run_qemu_case(
        "array-index-prefix-increment",
        "int main() {\n    int nums[3] = {10, 20, 30};\n    return ++nums[1];\n}\n",
        21,
    );
}

// C23: 6.5.3.5/postfix
#[test]
fn qemu_postfix_pointer_dereference_programs_return_expected_values() {
    run_qemu_case(
        "address-of-local-through-pointer",
        "int main() {\n    int x = 0;\n    int *p = &x;\n    *p = 7;\n    return x;\n}\n",
        7,
    );

    run_qemu_case(
        "address-of-global-through-pointer",
        "int g;\n\nint main() {\n    int *p = &g;\n    *p = 5;\n    return g;\n}\n",
        5,
    );

    run_qemu_case(
        "parenthesized-pointer-to-array-index",
        "int main() {\n    int arr[3] = {1, 2, 3};\n    int (*p)[3] = &arr;\n    return (*p)[1];\n}\n",
        2,
    );

    run_qemu_case(
        "function-pointer-local-declaration",
        "int main() {\n    int (*fp)(int, char *);\n    return 0;\n}\n",
        0,
    );

    run_qemu_case(
        "function-pointer-initialized-from-function-designator",
        "int id(int x) {\n    return x;\n}\n\nint main() {\n    int (*fp)(int) = id;\n    return 0;\n}\n",
        0,
    );

    run_qemu_case(
        "postfix-pointer-dereference",
        "int main() {\n    char buf[3] = {'a', 'b', 'c'};\n    char *p = buf;\n    return *p++;\n}\n",
        97,
    );

    run_qemu_case(
        "postfix-pointer-dereference-side-effect",
        "int main() {\n    char buf[3] = {'a', 'b', 'c'};\n    char *p = buf;\n    *p++;\n    return *p;\n}\n",
        98,
    );

    run_qemu_case(
        "postfix-pointer-dereference-old-value",
        "int main() {\n    char buf[3] = {'a', 'b', 'c'};\n    char *p = buf;\n    int a = *p++;\n    int b = *p++;\n    return a + b;\n}\n",
        195,
    );
}

// C23: 6.3.2.3/null, 6.5.10/pointers
#[test]
fn qemu_null_pointer_constant_programs_return_expected_values() {
    run_qemu_case(
        "pointer-equals-null-right",
        "int main() {\n    char *p = 0;\n    return p == 0;\n}\n",
        1,
    );

    run_qemu_case(
        "null-equals-pointer-left",
        "int main() {\n    char *p = 0;\n    return 0 == p;\n}\n",
        1,
    );

    run_qemu_case(
        "pointer-not-equals-null-false",
        "int main() {\n    char *p = 0;\n    return p != 0;\n}\n",
        0,
    );

    run_qemu_case(
        "non-null-pointer-not-equals-null",
        "int main() {\n    char buf[1] = {'a'};\n    char *p = buf;\n    return p != 0;\n}\n",
        1,
    );

    run_qemu_case(
        "non-null-pointer-equals-null-false",
        "int main() {\n    char buf[1] = {'a'};\n    char *p = buf;\n    return p == 0;\n}\n",
        0,
    );

    run_qemu_case(
        "assign-null-to-pointer",
        "int main() {\n    char buf[1] = {'a'};\n    char *p = buf;\n    p = 0;\n    return p == 0;\n}\n",
        1,
    );

    run_qemu_case(
        "pass-null-to-pointer-parameter",
        "int is_null(char *p) {\n    return p == 0;\n}\n\nint main() {\n    return is_null(0);\n}\n",
        1,
    );

    run_qemu_case(
        "return-null-from-pointer-function",
        "char *null_ptr() {\n    return 0;\n}\n\nint main() {\n    return null_ptr() == 0;\n}\n",
        1,
    );

    run_qemu_case(
        "array-of-pointers-null-initializers",
        "int main() {\n    char *ptrs[2] = {0, 0};\n    return ptrs[0] == 0 && ptrs[1] == 0;\n}\n",
        1,
    );

    run_qemu_case(
        "array-of-pointers-partial-null-initializer",
        "int main() {\n    char buf[1] = {'a'};\n    char *ptrs[2] = {buf};\n    return ptrs[0] != 0 && ptrs[1] == 0;\n}\n",
        1,
    );

    run_qemu_case(
        "compatible-pointers-compare-equal",
        "int main() {\n    char buf[1] = {'a'};\n    char *p = buf;\n    char *q = buf;\n    return p == q;\n}\n",
        1,
    );

    run_qemu_case(
        "compatible-pointers-compare-not-equal",
        "int main() {\n    char buf[2] = {'a', 'b'};\n    char *p = buf;\n    char *q = buf + 1;\n    return p != q;\n}\n",
        1,
    );

    run_qemu_case(
        "zero-valued-constant-expression-initializes-pointer",
        "int main() {\n    char *p = 0 + 0;\n    return p == 0;\n}\n",
        1,
    );

    run_qemu_case(
        "zero-valued-constant-expression-compares-with-pointer",
        "int main() {\n    char *p = 0;\n    return p == 0 * 1;\n}\n",
        1,
    );
}

// C23: 6.3.2.3/void, 6.5.10/pointers
#[test]
fn qemu_void_pointer_programs_return_expected_values() {
    run_qemu_case(
        "void-pointer-from-char-pointer",
        "int main() {\n    char *s = \"abc\";\n    void *p = s;\n    return p != 0;\n}\n",
        1,
    );

    run_qemu_case(
        "char-pointer-from-void-pointer",
        "int main() {\n    char *s = \"abc\";\n    void *p = s;\n    char *q = p;\n    return q[1];\n}\n",
        98,
    );

    run_qemu_case(
        "void-pointer-parameter-from-char-pointer",
        "int has_pointer(void *p) {\n    return p != 0;\n}\nint main() {\n    char *s = \"abc\";\n    return has_pointer(s);\n}\n",
        1,
    );

    run_qemu_case(
        "char-pointer-parameter-from-void-pointer",
        "int second(char *p) {\n    return p[1];\n}\nint main() {\n    char *s = \"abc\";\n    void *p = s;\n    return second(p);\n}\n",
        98,
    );

    run_qemu_case(
        "void-pointer-compares-equal-to-char-pointer",
        "int main() {\n    char *s = \"abc\";\n    void *p = s;\n    return p == s;\n}\n",
        1,
    );
}

// C23: 6.7.3.3/enums
#[test]
fn qemu_enum_programs_return_expected_values() {
    run_qemu_case(
        "enum-implicit-and-explicit-values",
        "int main() {\n    enum { A, B = 4, C } value;\n    return A + B + C;\n}\n",
        9,
    );

    run_qemu_case(
        "named-enum-object-initialized-from-enumerator",
        "int main() {\n    enum Mode { Auto, Always = 3 } mode = Always;\n    return mode;\n}\n",
        3,
    );

    run_qemu_case(
        "enum-constant-expression-uses-prior-enumerator",
        "int main() {\n    enum { Read = 1, Write = 2, Both = Read | Write } flags;\n    return Both;\n}\n",
        3,
    );

    run_qemu_case(
        "global-enum-object-initialized-from-enumerator",
        "enum { A = 7 } g = A;\nint main() {\n    return g;\n}\n",
        7,
    );

    run_qemu_case(
        "standalone-enum-tag-used-by-local-object",
        "enum Mode { Auto = 2, Always = 5 };\nint main() {\n    enum Mode mode = Always;\n    return mode;\n}\n",
        5,
    );

    run_qemu_case(
        "enum-parameter-and-return-value",
        "enum Mode { Auto = 2, Always = 5 };\nenum Mode choose(int flag) {\n    if (flag) {\n        return Always;\n    }\n    return Auto;\n}\nint bump(enum Mode mode) {\n    return mode + 1;\n}\nint main() {\n    return bump(choose(1));\n}\n",
        6,
    );

    run_qemu_case(
        "enum-array-values",
        "enum Mode { Auto = 2, Always = 5 };\nint main() {\n    enum Mode modes[2] = { Auto, Always };\n    return modes[0] + modes[1];\n}\n",
        7,
    );

    run_qemu_case(
        "enum-comparison-and-branching",
        "enum Mode { Auto = 2, Always = 5 };\nint main() {\n    enum Mode mode = Auto;\n    if (mode < Always) {\n        return 11;\n    }\n    return 3;\n}\n",
        11,
    );
}

// C23: 6.8.5.3/dispatch, 6.8.7.4/break
#[test]
fn qemu_switch_programs_select_expected_path() {
    run_qemu_case(
        "switch-matching-case",
        "int main() {\n    int value = 2;\n    switch (value) {\n    case 1: return 10;\n    case 2: return 20;\n    default: return 30;\n    }\n}\n",
        20,
    );

    run_qemu_case(
        "switch-default-case",
        "int main() {\n    int value = 9;\n    switch (value) {\n    case 1: return 10;\n    case 2: return 20;\n    default: return 30;\n    }\n}\n",
        30,
    );

    run_qemu_case(
        "switch-case-fallthrough",
        "int main() {\n    int result = 0;\n    switch (1) {\n    case 1: result += 2;\n    case 2: result += 3; break;\n    default: result = 100;\n    }\n    return result;\n}\n",
        5,
    );

    run_qemu_case(
        "switch-case-local-declaration",
        "int main() {\n    switch (1) {\n    case 1: {\n        int result = 42;\n        return result;\n    }\n    default: return 0;\n    }\n}\n",
        42,
    );

    run_qemu_case(
        "nested-switch-restores-outer-plan-and-break-target",
        "int main() {\n    int result = 0;\n    switch (1) {\n    case 1:\n        result += 1;\n        switch (2) {\n        case 2: result += 2; break;\n        default: result = 100;\n        }\n        result += 4;\n        break;\n    case 3:\n        result += 8;\n        break;\n    default:\n        result = 100;\n    }\n    return result;\n}\n",
        7,
    );
}

// C23: 6.8.5.3/dispatch
#[test]
fn qemu_switch_dispatch_edge_cases_return_expected_values() {
    run_qemu_case(
        "switch-unmatched-without-default",
        "int main() {\n    int result = 7;\n    switch (99) {\n    case 1: result = 1; break;\n    case 2: result = 2; break;\n    }\n    return result;\n}\n",
        7,
    );

    run_qemu_case(
        "switch-default-in-middle-falls-through",
        "int main() {\n    int result = 0;\n    switch (99) {\n    case 1: result = 1; break;\n    default: result = 4;\n    case 2: result += 3; break;\n    }\n    return result;\n}\n",
        7,
    );

    run_qemu_case(
        "switch-stacked-case-labels",
        "int main() {\n    switch (2) {\n    case 1:\n    case 2:\n    case 3:\n        return 23;\n    default:\n        return 0;\n    }\n}\n",
        23,
    );

    run_qemu_case(
        "switch-body-is-general-statement",
        "int main() {\n    switch (4)\n    case 4:\n        return 44;\n    return 0;\n}\n",
        44,
    );

    run_qemu_case(
        "switch-jumps-over-statements-before-first-label",
        "int main() {\n    int result = 0;\n    switch (2) {\n        result = 99;\n    case 2:\n        result += 5;\n        break;\n    }\n    return result;\n}\n",
        5,
    );

    run_qemu_case(
        "switch-without-labels-skips-body",
        "int main() {\n    int result = 7;\n    switch (1) {\n        result = 99;\n    }\n    return result;\n}\n",
        7,
    );
}

// C23: 6.8.5.3/dispatch
#[test]
fn qemu_switch_integer_cases_return_expected_values() {
    run_qemu_case(
        "switch-condition-evaluated-once",
        "int main() {\n    int value = 1;\n    switch (value++) {\n    case 1: break;\n    default: return 99;\n    }\n    return value;\n}\n",
        2,
    );

    run_qemu_case(
        "switch-negative-enum-case",
        "enum Mode { Negative = -2, Positive = 3 };\nint main() {\n    enum Mode mode = Negative;\n    switch (mode) {\n    case Negative: return 22;\n    case Positive: return 33;\n    default: return 1;\n    }\n}\n",
        22,
    );

    run_qemu_case(
        "switch-case-converted-to-unsigned-condition-type",
        "int main() {\n    unsigned int value = 4294967295U;\n    switch (value) {\n    case -1: return 31;\n    default: return 1;\n    }\n}\n",
        31,
    );
}

// C23: 6.8.5.3/nesting, 6.8.7.3/continue
#[test]
fn qemu_switch_interacts_with_enclosing_control_flow() {
    run_qemu_case(
        "continue-inside-switch-targets-enclosing-loop",
        "int main() {\n    int i = 0;\n    int result = 0;\n    while (i < 4) {\n        i++;\n        switch (i) {\n        case 2: continue;\n        default: result += i;\n        }\n        result += 10;\n    }\n    return result;\n}\n",
        38,
    );

    run_qemu_case(
        "case-label-inside-if-statement",
        "int main() {\n    int result = 0;\n    switch (2) {\n        if (0) {\n        case 2:\n            result = 42;\n            break;\n        }\n    default:\n        result = 1;\n    }\n    return result;\n}\n",
        42,
    );

    run_qemu_case(
        "case-label-inside-loop-statement",
        "int main() {\n    switch (3) {\n        while (0) {\n        case 3:\n            return 33;\n        }\n    default:\n        return 1;\n    }\n}\n",
        33,
    );
}

// C23: 5.1.2.4/effects, 6.5.18/sequencing
#[test]
fn qemu_comma_evaluates_both_operands_once_in_order() {
    run_qemu_case(
        "comma-order",
        "int main() {
            int x = 2;
            int y = (x++, x++);
            return 10 * y + x;
        }",
        34,
    );
}

// C23: 6.5.18/sequencing
#[test]
fn qemu_parenthesized_comma_returns_a_pointer_in_one_argument() {
    run_qemu_case(
        "comma-pointer-argument",
        "int add(int *p, int n) { return *p + n; }
         int main() {
            int x = 0;
            return add((x = 40, &x), 2);
         }",
        42,
    );
}

// C23: 6.5.16p2/integer, 6.5.16p5/selection
#[test]
fn qemu_conditional_evaluates_condition_once_and_only_selected_branch() {
    run_qemu_case(
        "conditional-side-effects",
        "int main() {
            int n = 0;
            int skipped = 0;
            int a = n++ ? ++skipped : 12;
            int b = n++ ? 30 : ++skipped;
            if (n != 2 || skipped != 0) return 99;
            return a + b;
        }",
        42,
    );
}

// C23: 6.5.16p5/sequencing
#[test]
fn qemu_conditional_branches_see_condition_side_effects() {
    run_qemu_case(
        "conditional-sequencing",
        "int main(void) {
            int n = 0;
            int a = n++ ? 0 : n;
            int b = n++ ? n : 0;
            return a * 10 + b;
        }",
        12,
    );
}

#[test]
fn qemu_conditional_nested_results_feed_arithmetic() {
    run_qemu_case(
        "conditional-nested",
        "int main() {
            int x = -1;
            return 2 * (x ? (x > 0 ? 1 : 20) : 3) + (0 ? 4 : x ? 2 : 5);
        }",
        42,
    );
}

// C23: 6.5.16p2/pointer, 6.5.16p7/pointers
#[test]
fn qemu_conditional_selects_pointer_before_dereference() {
    run_qemu_case(
        "conditional-pointer",
        "int main() {
            int x = 42;
            int *p = &x;
            return *(p ? p : 0);
        }",
        42,
    );
}

#[test]
fn qemu_negative_enumerator_initializes_global_scalar() {
    run_qemu_case(
        "negative-global",
        "enum E { A = -1 }; int x = A; int main(void) { return x == -1; }",
        1,
    );
}

#[test]
fn qemu_negative_enumerator_initializes_global_array_element() {
    run_qemu_case(
        "negative-global-element",
        "enum E { A = -1 }; int a[1] = {A}; int main(void) { return a[0] == -1; }",
        1,
    );
}

// C23: 6.5.16p6/struct
#[test]
#[ignore = "enable when struct-valued conditional expressions are supported"]
fn qemu_reads_member_of_conditional_struct() {
    run_qemu_case(
        "conditional-struct",
        "struct S { int x; };
        int main(void) {
            struct S a;
            struct S b;
            a.x = 7;
            b.x = 42;
            return (0 ? a : b).x;
        }",
        42,
    );
}

// C23: 6.5.16p5/global
#[test]
fn qemu_global_conditional_skips_invalid_unselected_branch() {
    run_qemu_case(
        "conditional-global",
        "int x = 1 ? 42 : 1 / 0; int main(void) { return x; }",
        42,
    );
}

// C23: 6.5.3.4/lvalue
#[test]
fn qemu_conditional_struct_pointer_selects_writable_member() {
    run_qemu_case(
        "conditional-struct-pointer",
        "struct S { int x; };
        int main(void) {
            struct S a;
            struct S b;
            a.x = 7;
            b.x = 1;
            (0 ? &a : &b)->x = 42;
            return b.x;
        }",
        42,
    );
}

#[test]
fn qemu_global_signed_char_initializer() {
    run_qemu_case(
        "global-signed-char",
        "signed char x = -1; int main(void) { return x == -1; }",
        1,
    );
}

// C23: 5.1.2.1/static
#[test]
fn qemu_global_long_initializer() {
    run_qemu_case(
        "global-long",
        "long x = 42; int main(void) { return x; }",
        42,
    );
}

#[test]
fn qemu_global_null_pointer_initializer() {
    run_qemu_case(
        "global-null-pointer",
        "int *x = 0; int main(void) { return x == 0; }",
        1,
    );
}

#[test]
fn qemu_global_unsigned_long_array_initializer() {
    run_qemu_case(
        "global-unsigned-long-array",
        "unsigned long a[2] = {42}; int main(void) { return a[0] + a[1]; }",
        42,
    );
}

// C23: 6.3.1.3/signed
// ABI: ABI.1/returns
#[test]
fn qemu_char_conversion_signed_return() {
    run_qemu_case(
        "signed-char-return",
        "signed char f(void) { return -1; } int main(void) { return f() < 0; }",
        1,
    );
}

// C23: 6.3.1.3/signed, 6.5.17.2/results
#[test]
fn qemu_char_conversion_signed_assignment_value() {
    run_qemu_case(
        "signed-char-assignment-value",
        "int main(void) { signed char c; return (c = -1) < 0; }",
        1,
    );
}

#[test]
fn qemu_char_conversion_plain_cast_matches_load() {
    run_qemu_case(
        "plain-char-cast-and-load",
        "int main(void) { char c = 255; return (char)255 == c && c == 255; }",
        1,
    );
}

// C23: 6.3.1.3/narrowing
#[test]
fn qemu_char_conversion_unsigned_cast_clears_upper_bits() {
    run_qemu_case(
        "unsigned-char-clears-upper-bits",
        "int main(void) { int x = -85; return (unsigned char)x == 171; }",
        1,
    );
}

// C23: 6.3.2.3/objects
#[test]
fn qemu_pointer_cast_preserves_address_through_void_pointer() {
    run_qemu_case(
        "cast-through-void-pointer",
        "int main(void) { int x = 42; return *(int *)(void *)&x; }",
        42,
    );
}

// ABI: ABI.1/returns
#[test]
fn qemu_short_parameters_preserve_low_halfword() {
    run_qemu_case(
        "short-parameters",
        "int check(short x, unsigned short y) { return x == -1234 && y == 60000; }
         int main(void) { return check(-1234, 60000); }",
        1,
    );
}

// C23: 6.2.6.2/representations, 6.3.1.3/signed
#[test]
fn qemu_short_casts_and_returns_match_constant_evaluation() {
    run_qemu_case(
        "short-casts-and-returns",
        "enum { S = (short)65535, U = (unsigned short)-1 };
         short narrow(int x) { return x; }
         int main(void) {
             int x = 65535;
             return S == -1 && U == 65535 && narrow(x) == S
                 && (short)x == S && (unsigned short)S == U;
         }",
        1,
    );
}

// C23: 6.3.1.1/promotions
#[test]
fn qemu_unsigned_short_arithmetic_promotes_to_int() {
    run_qemu_case(
        "short-promotions",
        "int main(void) {
             unsigned short x = 65535;
             unsigned short y = 1;
             return x + y == 65536 && y - x < 0 && sizeof(x + y) == 4;
         }",
        1,
    );
}

// C23: 6.7.3.1/short
#[test]
fn qemu_short_array_stores_preserve_neighbors_and_assignment_value() {
    run_qemu_case(
        "short-array-stores",
        "short a[3] = {7, 0, 42};
         int main(void) {
             short *p = a + 1;
             int x = (*p = 65535);
             return sizeof(a) == 6 && x == -1 && a[1] == -1 && a[0] == 7 && a[2] == 42;
         }",
        1,
    );
}

// C23: 6.7.11p11/zero
#[test]
fn qemu_global_struct_array_is_zero_initialized() {
    run_qemu_case(
        "global-struct-array-zero-fill",
        "struct S { int x; int y; };
         struct S a[2];
         int main(void) { return a[0].x | a[1].y; }",
        0,
    );
}

// C23: 6.2.8/alignment
#[test]
fn qemu_global_int_is_aligned_after_short() {
    run_qemu_case(
        "global-int-alignment",
        "short x = 2; int y = 3;
         int main(void) { return (unsigned int)&y % 4; }",
        0,
    );
}

// C23: 6.2.8/alignment
#[test]
fn qemu_global_alignment_static_short_after_char() {
    run_qemu_case(
        "global-align-static-short",
        "char c = 1; static short x = 42;
         int main(void) { return (unsigned int)&x % 2; }",
        0,
    );
}

// C23: 6.2.8/alignment
// ABI: ABI.2/layout
#[test]
fn qemu_global_alignment_array_and_struct_after_char() {
    run_qemu_case(
        "global-align-aggregates",
        "struct S { char tag; int n; };
         char c = 1; int a[3] = {42};
         char d = 2; struct S s;
         int main(void) {
             return (unsigned int)&a[0] % 4 || (unsigned int)&s % 4;
         }",
        0,
    );
}

// ABI: ABI.1/registers
#[test]
fn qemu_eight_integer_arguments_round_trip() {
    run_qemu_case(
        "eight-arguments",
        "int f(int a,int b,int c,int d,int e,int f,int g,int h) {
            return a + 2*b + 3*c + 4*d + 5*e + 6*f + 7*g + 8*h;
        }
        int main(void) { return f(1,2,3,4,5,6,7,8); }",
        204,
    );
}

// C23: 6.5.4.4/unevaluated
#[test]
fn qemu_sizeof_skips_side_effect() {
    run_qemu_case(
        "sizeof-no-effect",
        "int main(void) { int i = 0; sizeof(i++); return i; }",
        0,
    );
}

// C23: 6.4.4.2/octal
#[test]
#[ignore = "leading zero integer constants are interpreted as decimal"]
fn qemu_octal_integer_constant() {
    run_qemu_case("octal", "int main(void) { return 010; }", 8);
}

// C23: 6.5.3.2p1/reversed
#[test]
#[ignore = "subscript currently requires the pointer first"]
fn qemu_integer_subscripted_by_array() {
    run_qemu_case(
        "reversed-index",
        "int main(void) { int a[2] = {3,7}; return 1[a]; }",
        7,
    );
}

// C23: 6.5.7/difference
#[test]
#[ignore = "subtraction of two pointers is rejected"]
fn qemu_pointer_difference_counts_elements() {
    run_qemu_case(
        "pointer-difference",
        "int main(void) { int a[3]; return &a[2] - &a[0]; }",
        2,
    );
}

// C23: 6.5.4.3/plus
#[test]
#[ignore = "unary plus is not parsed"]
fn qemu_unary_plus_promotes_char() {
    run_qemu_case(
        "positive",
        "int main(void) { char c = 3; return sizeof(+c); }",
        4,
    );
}

// C23: 6.4.4.2/binary
#[test]
#[ignore = "binary constants are split into multiple tokens"]
fn qemu_binary_integer_constant() {
    run_qemu_case("binary", "int main(void) { return 0b101; }", 5);
}

#[test]
fn qemu_mixed_file_scope_declaration_and_matrix_parameter() {
    run_qemu_case(
        "mixed-global-declarators",
        "int matrix[2][3], read_cell(int m[2][3]), answer = 42;
         int read_cell(int m[2][3]) { return m[1][2]; }
         int main(void) {
             matrix[1][2] = answer;
             return read_cell(matrix);
         }",
        42,
    );
}

// C23: 6.7.11/inference
#[test]
fn qemu_infers_global_and_local_array_bounds_from_lists() {
    run_qemu_case(
        "array-list-bounds",
        "int a[] = {10, 20, 30,};
         int main(void) {
             char b[] = {1, 2};
             return sizeof(a) == 12 && sizeof(b) == 2 && a[2] == 30 && b[1] == 2;
         }",
        1,
    );
}

// C23: 6.9.3/tentative, 6.7.2/storage
#[test]
fn qemu_merges_tentative_and_initialized_definitions() {
    run_qemu_case(
        "merged-globals",
        "int x; extern int x = 42; int x;
         int y; int y;
         int main(void) { return x + y; }",
        42,
    );
}

// C23: 5.2.5.2/limits
#[test]
fn qemu_translates_nested_blocks_and_large_identifier_sets() {
    use std::fmt::Write;

    let mut source = "#if 1\n".repeat(63);
    for i in 0..4095 {
        writeln!(source, "#define M{i} {i}").unwrap();
    }
    // main contributes the last external identifier and the outermost block.
    for i in 0..4094 {
        writeln!(source, "int g{i};").unwrap();
    }
    source.push_str("int main(void) {\n");
    for i in 0..511 {
        writeln!(source, "int b{i};").unwrap();
    }
    source.push_str(&"{\n".repeat(126));
    source.push_str("g0 = M0; g4093 = M4094; b0 = g0; b510 = g4093; return ");
    source.push_str(&"(".repeat(63));
    source.push_str("b510 - b0 == 4094 ? 42 : 1");
    source.push_str(&")".repeat(63));
    source.push_str(";\n");
    source.push_str(&"}\n".repeat(127));
    source.push_str(&"#endif\n".repeat(63));
    run_qemu_case("translation-limits", &source, 42);
}

// C23: 6.5.16p6/void
#[test]
fn qemu_void_conditional_performs_only_selected_calls() {
    run_qemu_case(
        "conditional-void",
        "int n;
         void left(void) { n = n * 10 + 4; }
         void right(void) { n = n * 10 + 2; }
         int main(void) { 1 ? left() : right(); 0 ? left() : right(); return n; }",
        42,
    );
}

// C23: 5.2.4/signals
#[test]
fn qemu_raised_signal_reenters_function_with_independent_locals() {
    run_qemu_libc_file("tests/programs/hosted/reentry.c", 42);
}

// C23: 7.24/allocation
#[test]
fn qemu_realloc_preserves_bytes_and_accepts_free() {
    run_qemu_libc_file("tests/programs/hosted/allocation.c", 42);
}

// C23: 5.2.3/display
#[test]
fn qemu_putchar_writes_display_control_bytes() {
    let output = run_qemu_libc_file_with_args("tests/programs/hosted/display.c", 0, &[]);
    let bytes = output
        .strip_suffix("0\n")
        .expect("missing runner exit status");
    assert_eq!(bytes.as_bytes(), b"A\x07\x08\x0c\n\r\t\x0bB");
}
