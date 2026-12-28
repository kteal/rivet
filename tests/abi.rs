// Use an independent assembly caller and callee so two Rivet functions
// cannot accidentally agree on the same incorrect calling convention.
use std::fmt::Write;
use std::fs;
use std::process::Command;

fn run_probe(source: &str, harness: &str) -> i32 {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    fs::write(path.join("case.c"), source).unwrap();
    fs::write(path.join("probe.s"), harness).unwrap();
    let compiler = Command::new(env!("CARGO_BIN_EXE_rivet"))
        .current_dir(path)
        .arg("case.c")
        .output()
        .unwrap();
    assert!(
        compiler.status.success(),
        "{}",
        String::from_utf8_lossy(&compiler.stderr)
    );
    fs::write(path.join("case.s"), compiler.stdout).unwrap();
    let status = Command::new("riscv32-unknown-linux-gnu-gcc")
        .current_dir(path)
        .args([
            "-nostdlib",
            "-static",
            "-march=rv32im",
            "-mabi=ilp32",
            "probe.s",
            "case.s",
            "-o",
            "case",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    Command::new("qemu-riscv32")
        .current_dir(path)
        .arg("./case")
        .status()
        .unwrap()
        .code()
        .expect("probe terminated by a signal")
}

fn read_extern_object(source: &str, data: &str) -> i32 {
    let harness = format!(
        ".data
         {data}
         .text
         .globl _start
         _start:
             .option push
             .option norelax
             la gp, __global_pointer$
             .option pop
             call main
             li a7, 93
             ecall\n"
    );
    run_probe(source, &harness)
}

// C23: 6.7.2/extern-object
#[test]
fn reads_extern_object_defined_in_another_file() {
    let status = read_extern_object(
        "extern int counter; int main(void) { return counter; }",
        ".globl counter\ncounter: .word 42",
    );
    assert_eq!(status, 42);
}

// C23: 6.3.2.1/decay
#[test]
fn reads_extern_array_without_a_known_bound() {
    let status = read_extern_object(
        "extern int values[]; int main(void) { int *p = values; return p[1]; }",
        ".globl values\nvalues: .word 7, 42",
    );
    assert_eq!(status, 42);
}

// ABI: ABI.1/saved
#[test]
fn preserves_saved_registers_across_nested_call() {
    let mut harness = String::from(".text\n.globl _start\n_start:\n");
    for reg in 0..12 {
        writeln!(harness, "li s{reg}, {}", 100 + reg).unwrap();
    }
    harness.push_str("call main\n");
    for reg in 0..12 {
        writeln!(harness, "li t0, {}\nbne s{reg}, t0, failed", 100 + reg).unwrap();
    }
    harness.push_str(
        "li a0, 0\nj exit\nfailed: li a0, 1\nexit: li a7, 93\necall\n.globl probe\nprobe: ret\n",
    );
    assert_eq!(
        run_probe(
            "extern void probe(void); int main(void) { probe(); return 0; }",
            &harness
        ),
        0
    );
}

// ABI: ABI.1/alignment
#[test]
fn stack_is_aligned_when_calling_with_a_live_temporary() {
    let status = run_probe(
        "extern int probe(void); int main(void) { return 1 + probe(); }",
        ".text
         .globl _start
         _start:
             call main
             li a0, 255
             li a7, 93
             ecall
         .globl probe
         probe:
             andi a0, sp, 15
             li a7, 93
             ecall\n",
    );
    assert_eq!(status, 0, "expected sp % 16 == 0 on entry to probe");
}

const CALL_MAIN: &str = ".text\n.globl _start\n_start:\ncall main\nli a7, 93\necall\n";

#[test]
fn handles_2048_byte_frame() {
    let source = "int main(void) { char a[2040]; a[0] = 42; return a[0]; }";
    assert_eq!(run_probe(source, CALL_MAIN), 42);
}

#[test]
fn handles_2064_byte_frame_with_local_initializer() {
    let source = "int main(void) { char a[2041]; int x = 42; return x; }";
    assert_eq!(run_probe(source, CALL_MAIN), 42);
}

#[test]
fn increments_pointer_by_large_element_size() {
    let source = "struct S { char buf[2048]; }; struct S a[2];
                  int main(void) { struct S *p = a; p++; return p == &a[1]; }";
    assert_eq!(run_probe(source, CALL_MAIN), 1);
}

#[test]
fn assembles_member_access_with_high_bit_set() {
    // Compile the access without allocating a multi-gigabyte object.
    let source = "struct S { char pad[2147483648u]; int x; };
                  int read_field(struct S *p) { return p->x; }
                  int main(void) { return 0; }";
    assert_eq!(run_probe(source, CALL_MAIN), 0);
}
