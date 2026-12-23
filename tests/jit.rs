// The compiled program must print exactly what the interpreter prints.
use std::process::Command;

fn run(example: &str, engine: &str) -> (String, i32) {
    let bin = env!("CARGO_BIN_EXE_chyls");
    let dir = std::env::temp_dir();
    let file = format!("{}/examples/{}.cqs", env!("CARGO_MANIFEST_DIR"), example);
    let out = Command::new(bin)
        .args([file.as_str(), "--run", engine])
        .current_dir(dir)
        .output()
        .expect("chyls runs");
    (String::from_utf8_lossy(&out.stdout).to_string(), out.status.code().unwrap_or(-1))
}

#[test]
fn compiled_programs_print_what_the_interpreter_prints() {
    for name in ["hello", "func", "math", "vars", "compute", "words"] {
        let (jit, code) = run(name, "--jit");
        assert_eq!(code, 0, "{} should compile", name);
        let (int, _) = run(name, "--interp");
        assert_eq!(jit, int, "{}: the compiled output differs", name);
    }
}

#[test]
fn compute_example_has_the_expected_output() {
    let (jit, _) = run("compute", "--jit");
    assert_eq!(jit, "385\n3.5\n4 5 \n1 2 4 8 \n1.4142135623730951\n5\n3\n?0\n");
}

#[test]
fn unsupported_programs_are_reported_with_exit_code_3() {
    let (_, code) = run("text", "--jit");
    assert_eq!(code, 3);
}

#[test]
fn programs_the_compiler_cannot_do_still_run_automatically() {
    let (out, code) = run("text", "--interp");
    assert_eq!(code, 0);
    assert!(out.starts_with("12\n"));
}
