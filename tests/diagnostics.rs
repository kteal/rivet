use std::fs;
use std::path::Path;
use std::process::Command;

fn run_diagnostic_case(name: &str, source: &str) -> String {
    let tempdir = tempfile::tempdir().expect("failed to create temporary directory");
    let path = tempdir.path().join(format!("{name}.c"));

    fs::write(&path, source).expect("failed to write temporary source file");

    compile_error(&path)
}

fn compile_error(path: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_rivet"))
        .arg(path)
        .output()
        .expect("failed to run compiler");

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_diagnostic_contains(name: &str, source: &str, expected_stderr: &str) {
    let stderr = run_diagnostic_case(name, source);

    assert!(
        stderr.contains(expected_stderr),
        "expected stderr for {name} to contain {expected_stderr:?}, got {stderr:?}"
    );
}

// C23: 5.1.1.3/diagnostics
#[test]
fn lex_errors_include_filename_line_and_column() {
    let stderr = run_diagnostic_case("lex-error-location", "int main() {\n    return @;\n}\n");

    assert!(
        stderr.contains("lex-error-location.c:2:12: error[E0001]:"),
        "stderr should include filename, line, column, and severity, got {stderr:?}"
    );
    assert!(
        stderr.contains("unexpected character '@'"),
        "stderr should explain the lexing problem, got {stderr:?}"
    );
}

// C23: 5.1.1.3/diagnostics
#[test]
fn parse_errors_include_filename_line_and_column() {
    let stderr = run_diagnostic_case(
        "parse-error-location",
        "int main() {\n    return (1 + );\n}\n",
    );

    assert!(
        stderr.contains("parse-error-location.c:2:17: error[E0224]:"),
        "stderr should point at the token that made parsing fail, got {stderr:?}"
    );
    assert!(
        stderr.contains("expected expression"),
        "stderr should explain the parsing problem, got {stderr:?}"
    );
}

// C23: 5.1.1.3/diagnostics
#[test]
fn semantic_errors_include_filename_line_and_column() {
    let stderr = run_diagnostic_case(
        "semantic-error-location",
        "int main() {\n    return x;\n}\n",
    );

    assert!(
        stderr.contains("semantic-error-location.c:2:12: error[E0401]:"),
        "stderr should point at the undeclared identifier, got {stderr:?}"
    );
    assert!(
        stderr.contains("error[E0401]: undeclared identifier 'x'"),
        "stderr should explain the semantic problem, got {stderr:?}"
    );
}

#[test]
fn duplicate_parameter_errors_point_at_duplicate_parameter() {
    let stderr = run_diagnostic_case(
        "semantic-duplicate-parameter-location",
        "int main(int x, int x) {\n    return x;\n}\n",
    );

    assert!(
        stderr.contains("semantic-duplicate-parameter-location.c:1:21: error[E0403]:"),
        "stderr should point at the duplicate parameter, got {stderr:?}"
    );
    assert!(
        stderr.contains("duplicate local variable 'x'"),
        "stderr should explain the semantic problem, got {stderr:?}"
    );
}

#[test]
fn semantic_errors_are_reported_before_codegen() {
    assert_diagnostic_contains(
        "semantic-undeclared-assignment",
        "int main() {\n    x = 1;\n    return 0;\n}\n",
        "error[E0401]: undeclared identifier 'x'",
    );
    assert_diagnostic_contains(
        "semantic-duplicate-local",
        "int main() {\n    int x = 1;\n    int x = 2;\n    return x;\n}\n",
        "error[E0403]: duplicate local variable 'x'",
    );
    assert_diagnostic_contains(
        "semantic-later-local",
        "int main() {\n    int y = x;\n    int x = 1;\n    return y;\n}\n",
        "error[E0401]: undeclared identifier 'x'",
    );
    assert_diagnostic_contains(
        "semantic-block-local-after-scope",
        "int main() {\n    {\n        int x = 1;\n    }\n    return x;\n}\n",
        "error[E0401]: undeclared identifier 'x'",
    );
    assert_diagnostic_contains(
        "semantic-undeclared-function-call",
        "int main() {\n    return helper();\n}\n",
        "error[E0401]: undeclared identifier 'helper'",
    );
    assert_diagnostic_contains(
        "semantic-break-outside-loop",
        "int main() {\n    break;\n}\n",
        "error[E0507]: cannot use 'break' outside of a loop",
    );
    assert_diagnostic_contains(
        "semantic-continue-outside-loop",
        "int main() {\n    continue;\n}\n",
        "error[E0508]: cannot use 'continue' outside of a loop",
    );
}

#[test]
fn diagnoses_unrepresentable_local_frame() {
    for (name, locals) in [
        ("large-slot", "char a[2147483648u];"),
        ("combined-slots", "char a[1073741824]; char b[1073741824];"),
        ("slot-padding", "char a[2147483645]; int b;"),
        ("saved-registers", "char a[2147483647];"),
        ("frame-padding", "char a[2147483625];"),
    ] {
        assert_diagnostic_contains(
            name,
            &format!("int main(void) {{ {locals} return 0; }}"),
            ":1:5: error[E0701]: stack frame exceeds supported size",
        );
    }
}

#[test]
fn nested_headers_keep_their_locations_across_stages() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("main.c");
    let inner = dir.path().join("inner.h");
    fs::write(
        &root,
        "#include \"outer.h\"\nint main(void) { return 0; }\n",
    )
    .unwrap();
    fs::write(dir.path().join("outer.h"), "#include \"inner.h\"\n").unwrap();
    for (source, location) in [
        ("\n/*é*/ @", "2:7: error[E0001]"),
        ("#else\n", "1:2: error[E0117]"),
        ("int f(void) { return x; }", "1:22: error[E0401]"),
    ] {
        fs::write(&inner, source).unwrap();
        let stderr = compile_error(&root);
        assert!(
            stderr.starts_with(&format!("{}:{location}", inner.display())),
            "{stderr}"
        );
    }
}

#[test]
fn missing_input_has_no_source_location() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("absent.c");
    let stderr = compile_error(&path);
    assert!(
        stderr.starts_with(&format!("failed to read path '{}':", path.display())),
        "{stderr}"
    );
    assert!(!stderr.contains("error["));
}

#[test]
fn missing_header_points_to_include() {
    let stderr = run_diagnostic_case("missing-header", "#include \"absent.h\"\n");
    assert!(
        stderr.contains("missing-header.c:1:10: error[E0126]: cannot read included file"),
        "{stderr}"
    );
    assert!(stderr.contains("absent.h"), "{stderr}");
}

#[test]
fn logical_operator_reports_both_types_for_one_non_scalar_operand() {
    assert_diagnostic_contains(
        "logical-operands",
        "int main(void) { struct T { int x; } t; return t && 1; }",
        "error[E0303]: operator '&&' requires scalar operands, got 'struct T' and 'int'",
    );
}

#[test]
fn duplicate_enumerator_is_identified_by_name() {
    assert_diagnostic_contains(
        "duplicate-enumerator",
        "int main(void) { enum A { X, X }; return 0; }",
        "error[E0432]: duplicate enumerator 'X'",
    );
}

#[test]
fn assignment_to_declared_enumerator_is_not_an_unknown_name() {
    assert_diagnostic_contains(
        "assign-enumerator",
        "enum A { X }; int main(void) { X = 1; return 0; }",
        "error[E0404]: 'X' is not an object",
    );
}

#[test]
fn argument_errors_distinguish_functions_and_function_pointers() {
    for (call, expected) in [
        ("f()", "error[E0311]: call to function 'f' has 0 arguments"),
        (
            "fp()",
            "error[E0311]: call to function pointer 'fp' has 0 arguments",
        ),
        (
            "(*fp)()",
            "error[E0311]: call to function pointer has 0 arguments",
        ),
        (
            "fp(1,2,3,4,5,6,7,8,9)",
            "error[E0704]: too many arguments in call to function pointer 'fp'",
        ),
    ] {
        assert_diagnostic_contains(
            "call-target",
            &format!("int f(int x); int main(void) {{ int (*fp)(int) = f; return {call}; }}"),
            expected,
        );
    }
}
