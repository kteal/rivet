use std::env;
use std::path::Path;
use std::process;

use rivet::codegen::{CodegenTarget, generate};

use rivet::parser::parse;
use rivet::preprocess::PreprocessFileError;
use rivet::preprocess::preprocess_file;
use rivet::sema::check;
use rivet::source::{SourceMap, Span};

fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;

    for (byte_index, ch) in source.char_indices() {
        if byte_index >= offset {
            break;
        }

        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }

    (line, col)
}

fn report_error(source_map: &SourceMap, span: Span, message: &str) -> ! {
    let location = source_map.location(span);
    eprintln!(
        "{}:{}:{}: error: {}",
        location.path.display(),
        location.line,
        location.column,
        message
    );
    process::exit(1);
}

fn main() {
    let mut args = env::args();
    let program_name = args.next().unwrap_or_else(|| "rivet".to_string());

    let Some(path) = args.next() else {
        eprintln!("usage: {program_name} <source.c>");
        process::exit(2);
    };

    if args.next().is_some() {
        eprintln!("usage: {program_name} <source.c>");
        process::exit(2);
    }

    let preprocessed = preprocess_file(Path::new(&path)).unwrap_or_else(|err| {
        match err {
            PreprocessFileError::Io { path, message } => {
                eprintln!("failed to read path '{}': {message}", path.display());
            }
            PreprocessFileError::Lex {
                path,
                source,
                span,
                message,
            }
            | PreprocessFileError::Preprocess {
                path,
                source,
                span,
                message,
            } => {
                let (line, col) = line_col(&source, span.start);
                eprintln!("{}:{line}:{col}: error: {message}", path.display());
            }
        }
        process::exit(1);
    });
    let tokens = preprocessed.tokens;
    let source_map = preprocessed.source_map;

    let program =
        parse(tokens).unwrap_or_else(|err| report_error(&source_map, err.span, &err.message));

    let typed_program =
        check(&program).unwrap_or_else(|err| report_error(&source_map, err.span, &err.message));

    let compiled_program = generate(&typed_program, CodegenTarget::Rv32)
        .unwrap_or_else(|err| report_error(&source_map, err.span, &err.message));
    print!("{compiled_program}");
}
