#!/usr/bin/env bash
set -euo pipefail

expected_status=""

if [ "$#" -eq 3 ] && [ "$1" = "--expect" ]; then
    expected_status="$2"
    shift 2
fi

if [ "$#" -ne 1 ]; then
    echo "usage: $0 [--expect <exit-code>] <source.c>" >&2
    exit 2
fi

source_file="$1"

if [ ! -f "$source_file" ]; then
    echo "error: source file not found: $source_file" >&2
    exit 1
fi

rivet=(cargo run --quiet --)
if [[ -n "${RIVET_BIN:-}" ]]; then
    rivet=("$RIVET_BIN")
fi

for tool in "${rivet[0]}" riscv32-unknown-linux-gnu-as riscv32-unknown-linux-gnu-ld qemu-riscv32; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "error: missing required tool: $tool" >&2
        echo "run this script inside: nix develop" >&2
        exit 1
    fi
done

workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

asm_file="$workdir/program.s"
start_file="$workdir/start.s"
exe_file="$workdir/program"

"${rivet[@]}" "$source_file" > "$asm_file"

cat > "$start_file" <<'EOF'
.globl _start
_start:
    # Relaxed global accesses use gp. Its own initialization must stay PC-relative.
    .option push
    .option norelax
    la gp, __global_pointer$
    .option pop
    call main
    li a7, 93
    ecall
EOF

riscv32-unknown-linux-gnu-as \
    -march=rv32im -mabi=ilp32 \
    -o "$workdir/program.o" "$start_file" "$asm_file"

riscv32-unknown-linux-gnu-ld \
    -m elf32lriscv -e _start \
    -o "$exe_file" "$workdir/program.o"

set +e
qemu-riscv32 "$exe_file"
status="$?"
set -e

echo "$status"

if [ -n "$expected_status" ]; then
    if [ "$status" -eq "$expected_status" ]; then
        exit 0
    fi

    echo "error: expected exit code $expected_status, got $status" >&2
    exit 1
fi

exit "$status"
