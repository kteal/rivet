use std::env;
use std::path::Path;
use std::process;

use rivet::codegen::{CodegenTarget, generate};
use rivet::diagnostics::Diagnostic;
use rivet::parser::parse;
use rivet::preprocess::{PreprocessFileError, preprocess_file};
use rivet::sema::check;
use rivet::source::SourceMap;

fn report_error(sources: &SourceMap, error: &Diagnostic) -> ! {
    eprintln!("{}", error.render(sources));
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

    let mut sources = SourceMap::new();
    let tokens = preprocess_file(Path::new(&path), &mut sources).unwrap_or_else(|err| match err {
        PreprocessFileError::Io { path, source } => {
            eprintln!("failed to read path '{}': {source}", path.display());
            process::exit(1);
        }
        PreprocessFileError::Diagnostic(err) => report_error(&sources, &err),
    });
    let assembly = parse(tokens)
        .and_then(|program| check(&program))
        .and_then(|program| generate(&program, CodegenTarget::Rv32))
        .unwrap_or_else(|err| report_error(&sources, &err));
    print!("{assembly}");
}
