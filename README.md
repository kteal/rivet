# rivet

[![CI](https://github.com/kteal/rivet/actions/workflows/ci.yml/badge.svg)](https://github.com/kteal/rivet/actions/workflows/ci.yml)
[![C23 tracked claims supported](https://img.shields.io/endpoint?url=https%3A%2F%2Fkteal.github.io%2Frivet%2Fc23-claims.json)](docs/CONFORMANCE.md)
![Nix Flake](https://img.shields.io/badge/Nix-Flake-5277C3?logo=nixos)
![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust)

rivet is a C compiler written in Rust. It compiles a subset of C to
RV32IM assembly, with C23 as the long-term target.

## Motivation

I started rivet to learn compiler construction and deepen my understanding
of C, Rust, and RISC-V. I write the compiler itself entirely by hand and
use AI as a tutor to explore compiler theory and design tradeoffs. I also
use AI to generate tests and help write documentation and development tools.

See the [architecture guide](docs/ARCHITECTURE.md) to follow a C program from
source text to RV32IM assembly.

## Quick start

I recommend using the Nix development shell. It includes the Rust tools,
RV32 cross compiler, glibc, and QEMU. From the repository root, run

```bash
nix develop
```

Compile the Adler-32 example and save the generated assembly to `adler.s`.

```bash
cargo run --quiet -- tests/programs/adler/full_harness.c > adler.s
```

If you only want to generate assembly, you can skip the Nix shell and run
the Cargo command with a local Rust toolchain.

To compile your own program, replace the example path with your C source
file. rivet writes assembly to stdout and diagnostics to stderr.

```text
example.c:2:12: error: undeclared variable 'x'
```

## Run programs under QEMU

Both runners compile the source with rivet, assemble and link the result
with the GNU cross toolchain, and run it under `qemu-riscv32`. The optional
`--expect` flag checks the program's exit code.

**Freestanding.** The Adler-32 example uses a minimal `_start` entry point
and runs without libc.

```bash
scripts/run-rv32.sh --expect 0 tests/programs/adler/full_harness.c
```

**Hosted.** The `inih` examples link against RV32 glibc. The first parses
a string, and the second reads a file.

```bash
scripts/run-rv32-libc.sh --expect 0 tests/programs/inih/harness.c
scripts/run-rv32-libc.sh --expect 0 tests/programs/inih/file_harness.c
```

Without Nix, install Rust, Cargo, and `qemu-riscv32`. The freestanding
runner uses `riscv32-unknown-linux-gnu-as` and `riscv32-unknown-linux-gnu-ld`
from GNU binutils. The hosted runner uses `riscv32-unknown-linux-gnu-gcc`
and a matching RV32 glibc sysroot.

Both scripts use `cargo run` by default. Set `RIVET_BIN` to the path of an
already built Rivet executable to skip Cargo. The QEMU tests set this
automatically using the binary Cargo built for the test suite.

## Development

Run these checks inside the Nix shell or install `rustfmt`, Clippy, and
`cargo-nextest` alongside the tools above. The test suite includes Rust
unit tests and [end-to-end tests](tests/qemu.rs) for both QEMU runners.

```bash
cargo build --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- \
  -D warnings -D clippy::all -D clippy::pedantic -D clippy::nursery
cargo nextest run --locked --all-targets --all-features
```

Use `cargo fmt` to format Rust files or `nix fmt` to format the repository.
[CI](.github/workflows/ci.yml) also runs `nix build` and `nix flake check`.

### C23 conformance

The badge shows the share of [tracked C23 claims](docs/CONFORMANCE.md)
whose tests all pass. CI updates it after successful pushes to `main`.

## Status

rivet supports integer and character types, pointers, fixed-size arrays,
structs, enums, typedefs, function pointers, conditional expressions (`?:`),
and common control flow.
Current limits include reduced headers, up to eight register arguments
per call, and no struct passing by value.

The conditional operator evaluates its condition once and only evaluates the
selected branch. Both branches must type-check. This also applies to integer
constant expressions in enums and `case` labels.

```c
enum { Limit = 1 ? 42 : 1 / 0 };

int main(void) {
    int count = 0;
    int result = count++ ? 0 : Limit;
    return count == 1 && result == 42 ? 0 : 1;
}
```

This program exits with status 0. The enum initializer skips the division,
and the runtime condition increments `count` exactly once.

<details>
<summary>C language support and remaining work</summary>

Lexing and preprocessing:

- [x] integer literals
- [x] integer literal suffixes: `U`, `L`, `UL`
- [x] hexadecimal integer literals
- [x] character constants
- [x] comments
- [x] escaped-newline splicing for continued preprocessing directives
- [x] preprocessing tokens needed for object-like macros
- [x] object-like `#define` macros, including empty replacements
- [x] simple function-like `#define` macros with argument substitution and nested expansion
- [x] conditional compilation with `#ifdef`, `#ifndef`, `#else`, and `#endif`
- [x] `#if` expression evaluation for integer macros, `defined`, logical operators, and comparisons
- [x] `#elif` conditional branches
- [x] local quoted `#include "file.h"` handling
- [x] angle `#include <file.h>` handling through the reduced test include directory
- [x] string literal preprocessing tokens for quoted include paths
- [x] file-aware token spans with `SourceMap` / `FileId`
- [x] byte-backed string literal tokens
- [x] simple, octal, and hexadecimal escapes in character constants and string literals
- [ ] full macro expansion semantics: hide sets, stringification, token pasting, variadics, and exact whitespace-sensitive function-like macro definition rules
- [ ] full `#include` behavior: configurable include paths, real system headers, and macro-expanded include names

Program structure and declarations:

- [x] local variable declarations
- [x] `return` with values and bare `return;` from `void` functions
- [x] blocks
- [x] nested blocks and scope
- [x] declarations without initializers
- [x] multiple local declarators in one declaration
- [x] declaration lists mixed with statements
- [x] multiple translation-unit-level declarations
- [x] file-scope globals
- [x] scalar and fixed-size array global initializers with zero-fill
- [x] top-level typedef aliases with comma-separated declarators
- [x] scoped typedef names with block, parameter, and `for`-scope object-name shadowing
- [ ] full typedef behavior: alias-preserving diagnostics and complete C compatibility
- [x] basic file-scope linkage for `static` functions/globals and `extern` function declarations
- [ ] full storage classes: extern global declarations, static locals, `auto`, `register`, and `thread_local`
- [x] ignored `const` qualifier parsing
- [ ] remaining qualifiers: `volatile`, `restrict`, `_Atomic`
- [x] parenthesized pointer-to-array declarators: `int (*p)[3]`
- [x] parenthesized function pointer declarators: `int (*fp)(int)`
- [x] pointer abstract type-names in casts and `sizeof`: `char *`, `int **`
- [ ] full C declarator grammar

Expressions and operators:

- [x] arithmetic: `+ - * / %`
- [x] operator precedence and left associativity
- [x] parenthesized expressions
- [x] assignment expressions
- [x] unary operators: `- ! ~ & *`
- [x] bitwise operators: `& | ^ << >>`
- [x] comparisons: `== != < <= > >=`
- [x] C-style left-associative chained comparisons
- [x] expression statements
- [x] empty statements
- [x] logical `&&` and `||` with short-circuiting for integer and pointer operands
- [x] compound assignments: `+= -= *= /= %= &= |= ^= <<= >>=`
- [x] prefix and postfix `++` / `--`
- [x] pointer dereference as an rvalue: `*p`
- [x] pointer dereference as an lvalue: `*p = value`
- [x] array indexing as rvalue and lvalue: `a[i]`
- [x] null pointer constants in pointer assignment, calls, returns, and comparisons
- [x] compatible pointer equality and inequality
- [x] compatible pointer relational comparisons: `< <= > >=`
- [x] string literal expressions with array-to-pointer decay
- [x] right-associative conditional operator `?:` with integer and pointer conditions
- [x] comma operator
- [x] scalar casts
- [x] explicit pointer/integer and pointer/pointer casts
- [x] `sizeof` for supported scalar, pointer, array, and function-designator expression types
- [ ] `_Alignof` / `alignof`
- [x] address-of: `&`
- [x] array-to-pointer decay for local and global array expressions
- [x] function-to-pointer decay for function designators
- [x] explicit typed AST conversion nodes for lvalue-to-rvalue, array-to-pointer, and function-to-pointer conversions

Types and semantic analysis:

- [x] semantic errors for undeclared and duplicate locals
- [x] basic type checking and implicit conversions for `int`, `char`, and `unsigned int`
- [x] `char`
- [x] `signed char`
- [x] `unsigned char`
- [x] `unsigned int`
- [x] bare `unsigned` as `unsigned int`
- [x] 16-bit `short`, `signed short`, and `unsigned short` with optional `int`
- [x] `long`
- [x] `unsigned long`
- [x] `signed`, `signed int`, `signed long`, and `signed long int`
- [x] `void` as a non-object type and `void *` as a generic object pointer
- [x] basic pointer types such as `char *` and `int *`
- [x] `void *` compatibility with object pointers, including opaque tagged struct pointers, in assignments, calls, returns, and comparisons
- [x] pointer dereference type checking
- [x] pointer arithmetic with integer offsets
- [x] explicit pointer/integer casts while keeping implicit pointer/integer assignments restricted
- [ ] full integer conversion rules
- [ ] remaining signedness spelling and combinations
- [x] project-local typedef compatibility for integer aliases
- [ ] standard-library and fixed-width typedef compatibility
- [ ] `bool`, `true`, `false`
- [x] enum types and enumerators
- [x] shared integer constant evaluation for enumerators, `case` labels, and null pointer constants
- [x] short-circuit evaluation of `?:`, `&&`, and `||` in constant expressions
- [x] 32-bit unsigned wrapping and diagnostics for signed overflow, invalid shifts, and division or remainder by zero in required integer constant expressions

Control flow:

- [x] `if` / `else`
- [x] `while`
- [x] `break` and `continue`
- [x] `for`
- [x] `do` / `while`
- [x] `switch`, `case`, and `default`
- [ ] `goto` and labels

Functions:

- [x] function definitions beyond `main`
- [x] simple function declarations/prototypes
- [x] unnamed scalar and pointer parameters in function prototypes
- [x] C `void` parameter lists as no-parameter signatures: `int f(void)`
- [x] zero-argument function calls
- [x] function parameters
- [x] function calls with up to 8 register arguments
- [x] register argument passing with `a0`-`a7`
- [x] function pointer calls, including `fp(args)` and `(*fp)(args)`
- [ ] stack-passed function arguments beyond 8
- [ ] full call ABI handling

Objects, aggregate types, and declarators:

- [x] pointer parameters and local declarations
- [x] function declarators for top-level functions
- [x] pointer arithmetic scaled by pointee size
- [x] fixed-size local array declarations and stack allocation
- [x] scalar initializer lists with zero-fill for local arrays
- [x] fixed-size global array declarations and data emission
- [x] scalar initializer lists with zero-fill for global arrays
- [x] trailing commas in initializer lists
- [x] array indexing
- [x] address-of arrays in semantic analysis: `&arr` has pointer-to-array type
- [x] parenthesized pointer-to-array declarators and indexing through them: `(*p)[i]`
- [x] function pointer declarators, typedefs, initialization from function designators, and indirect calls
- [x] pointer abstract type-names for `sizeof(type-name)` and casts
- [x] static `.rodata` storage for string literal expressions
- [x] string literal initialization for explicit-size character arrays: `char buf[4] = "abc"`
- [x] inferred-size local and global character arrays from string literals: `char buf[] = "abc"`
- [x] adjacent string literal concatenation: `"foo" "bar"`
- [x] anonymous struct object types: `struct { int x; char y; }`
- [x] tagged structs, standalone tag declarations/definitions, and incomplete opaque tags: `struct FILE;`
- [x] direct and pointer member access: `obj.field` and `ptr->field`
- [x] anonymous and tagged enum types, standalone enum tag definitions, enumerator constants, and enum object codegen
- [ ] full C declarator grammar
- [ ] unions, forward declarations beyond struct tags, and complete C incomplete-type behavior
- [ ] struct assignment, struct-by-value parameters/returns, and aggregate initializers
- [ ] compound literals

Toolchain and library compatibility:

- [x] diagnostics with source-map-backed file, line, and column locations
- [x] full Adler-32 compatibility fixture with reduced local `zutil.h`
- [x] RV32 dynamic-libc QEMU runner using the Nix-provided cross GCC/glibc toolchain
- [x] reduced standard header fixtures for hosted C compatibility tests
- [x] hosted QEMU coverage for the current `inih` string-parsing harness
- [x] hosted QEMU coverage for file-backed `inih` parsing through `ini_parse`, `fopen`, `fgets`, and `fclose`
- [ ] macro expansion provenance in diagnostics
- [ ] standard header strategy
- [ ] broader hosted C runtime integration
- [ ] broader support for standard library calls through external symbols
- [ ] warnings vs errors
- [ ] separate compilation and object files
- [ ] linker/assembler integration beyond the current assembly output

Backend and portability:

- [ ] RV64 target support
- [ ] RISC-V ABI coverage for calls, returns, stack alignment, and callee-saved registers
- [ ] register allocation
- [ ] intermediate representation
- [ ] basic optimization passes

</details>
