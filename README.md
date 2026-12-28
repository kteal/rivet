# rivet

[![CI](https://github.com/kteal/rivet/actions/workflows/ci.yml/badge.svg)](https://github.com/kteal/rivet/actions/workflows/ci.yml)
[![C23 tracked claims supported](https://img.shields.io/endpoint?url=https%3A%2F%2Fkteal.github.io%2Frivet%2Fc23-claims.json)](https://kteal.github.io/rivet/)
[![C23 claims audited](https://img.shields.io/endpoint?url=https%3A%2F%2Fkteal.github.io%2Frivet%2Fc23-audit.json)](https://kteal.github.io/rivet/)
![Nix Flake](https://img.shields.io/badge/Nix-Flake-5277C3?logo=nixos)
![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust)

rivet is a C compiler written in Rust. It compiles a subset of C to
RV32IM assembly, with C23 as the long-term target.

## Motivation

I started rivet to learn compiler construction and deepen my understanding
of C, Rust, and RISC-V. I write the compiler by hand and use AI as a tutor
to explore compiler theory and design tradeoffs. I also use AI for tests,
documentation and development tools. The numbered diagnostics refactor
was a one-time exception where I used AI to implement compiler changes.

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
example.c:2:12: error[E0401]: undeclared identifier 'x'
```

See [numbered diagnostics](docs/DIAGNOSTICS.md) to look up an error code.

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

The [report](https://kteal.github.io/rivet/) shows how many [tracked language
claims](docs/CONFORMANCE.md) Rivet supports and how many have been reviewed.
Library compatibility and the RV32 ABI are tracked separately.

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
