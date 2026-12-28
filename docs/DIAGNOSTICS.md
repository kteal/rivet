# Numbered diagnostics

Rivet prints the first source error to stderr and exits with status 1.

```text
example.c:2:12: error[E0401]: undeclared identifier 'x'
```

Search the [catalog](../src/diagnostics.rs) for the numeric part of a code
without leading zeros. For example, look up `401` for `E0401`. Search the
compiler for the corresponding Rust name to find where it occurs.

Each category starts at 01 within its hundred. The unused tail of each
range leaves room for new conditions without changing other categories.

| Range | Category |
| --- | --- |
| `E00xx` | Lexing |
| `E01xx` | Preprocessing |
| `E02xx` | Syntax |
| `E03xx` | Types and conversions |
| `E04xx` | Declarations and names |
| `E05xx` | Expressions and statements |
| `E06xx` | Constant evaluation |
| `E07xx` | RV32 limits |

## Reporting an error

Choose a named condition, supply the facts it needs, and attach the span of
the offending token or expression. For example, a missing bound needs only
a span. An unexpected character also needs the character itself.

```rust
return Err(ErrorKind::MissingArrayBound.at(span));
```

```rust
return Err(ErrorKind::UnexpectedCharacter { ch }.at(span));
```

The catalog generates both `ErrorKind`, which owns those facts, and
`ErrorCode`, which identifies the condition. A `Diagnostic` stores the kind
and span. Its `code()` comes from the kind, so the two always agree.
Rust checks the required fields, format arguments, and uniqueness of the
numeric codes at compile time.

Use typed fields for values such as counts and operators. Capture type
names with `types.display(&ty).to_string()` while the type table is in
scope. This keeps the diagnostic usable after the checker returns.

## Rendering and source locations

The driver owns a `SourceMap` and passes it to `preprocess_file` by mutable
reference. The map retains the root file and included headers even on
failure. Pass the same map to `diagnostic.render(&sources)`. Spans use byte
offsets into the spliced source. Displayed lines and character columns start
at one.

When calling `preprocess(tokens, &mut sources)` directly, register the
spliced text in `sources` first and pass its file ID to `lex`. The
preprocessor uses that file's path to resolve quoted includes and registers
each header in the same map.

An unreadable header points to the include in its parent file. An unreadable
root file has no span, so the driver reports the path and I/O error directly.
Command-line usage errors also have no diagnostic number.

Constant evaluation can probe whether an expression is constant. Keep
`ConstEvalError` for these probes. Convert it to a diagnostic when the
language requires a constant, preserving the original span.

## Adding a condition

1. Check whether an existing condition fits. Different stages can report
   the same code.
2. Use the next number in the category. Add the name, required fields and
   message to `diagnostics!`. Once published, keep numbers stable and
   document any retired numbers in the catalog.
3. Test the kind, important fields, and span where the error is detected.
   Use [CLI tests](../tests/diagnostics.rs) for wording and rendered locations.
   Keep C23 claim tags independent of diagnostic numbers.
