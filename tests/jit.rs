// Every example must print what is recorded in tests/expected.
use std::process::Command;

fn run(example: &str) -> (String, i32) {
    let bin = env!("CARGO_BIN_EXE_chyls");
    let file = format!("{}/examples/{}.cqs", env!("CARGO_MANIFEST_DIR"), example);
    let out = Command::new(bin)
        .args([file.as_str(), "--run"])
        .current_dir(std::env::temp_dir())
        .output()
        .expect("chyls runs");
    (String::from_utf8_lossy(&out.stdout).to_string(), out.status.code().unwrap_or(-1))
}

#[test]
fn examples_print_the_expected_output() {
    for name in ["compute", "convert", "fold", "func", "hello", "math", "repeat", "sumrange", "text", "vars", "words", "shapes", "tree", "recurse", "pick", "carry", "loops", "drop", "many", "join"] {
        let file = format!("{}/tests/expected/{}.out", env!("CARGO_MANIFEST_DIR"), name);
        let expected = std::fs::read_to_string(file).unwrap();
        assert_eq!(run(name), (expected, 0), "{}", name);
    }
}

// The checker written in couqs reads input.cqs from the current folder.
#[test]
fn the_checker_written_in_couqs_finds_the_mistakes() {
    let root = env!("CARGO_MANIFEST_DIR");
    let dir = std::env::temp_dir().join(format!("couqs-selfhost-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(format!("{}/tests/expected/selfhost_input.cqs", root), dir.join("input.cqs")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_chyls"))
        .args([format!("{}/examples/selfhost/check.cqs", root).as_str(), "--run"])
        .current_dir(&dir)
        .output()
        .expect("chyls runs");
    std::fs::remove_dir_all(&dir).ok();
    let expected = std::fs::read_to_string(format!("{}/tests/expected/selfhost.out", root)).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
}

// The compiler written in couqs: its program must print what chyls prints.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn the_compiler_written_in_couqs_makes_a_working_program() {
    let root = env!("CARGO_MANIFEST_DIR");
    let dir = std::env::temp_dir().join(format!("couqs-compile-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(format!("{}/tests/expected/compile_input.cqs", root), dir.join("input.cqs")).unwrap();
    let run = |cmd: &str, args: &[&str]| {
        let out = Command::new(cmd).args(args).current_dir(&dir).output().expect("runs");
        assert!(out.status.success(), "{} failed: {}", cmd, String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    let chyls = env!("CARGO_BIN_EXE_chyls");
    run(chyls, &[format!("{}/examples/selfhost/compile.cqs", root).as_str(), "--run"]);
    run("as", &["out.s", "-o", "out.o"]);
    run("ld", &["out.o", "-o", "program"]);
    let native = run(dir.join("program").to_str().unwrap(), &[]);
    let expected = run(chyls, &["input.cqs", "--run"]);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(native, expected);
}

// The compiler written in couqs: its program must print what chyls prints.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn the_couqs_compiler_handles_carried_values() {
    let root = env!("CARGO_MANIFEST_DIR");
    let dir = std::env::temp_dir().join(format!("couqs-compile2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(format!("{}/tests/expected/compile_input2.cqs", root), dir.join("input.cqs")).unwrap();
    let run = |cmd: &str, args: &[&str]| {
        let out = Command::new(cmd).args(args).current_dir(&dir).output().expect("runs");
        assert!(out.status.success(), "{} failed: {}", cmd, String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    let chyls = env!("CARGO_BIN_EXE_chyls");
    run(chyls, &[format!("{}/examples/selfhost/compile.cqs", root).as_str(), "--run"]);
    run("as", &["out.s", "-o", "out.o"]);
    run("ld", &["out.o", "-o", "program"]);
    let native = run(dir.join("program").to_str().unwrap(), &[]);
    let expected = run(chyls, &["input.cqs", "--run"]);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(native, expected);
}

// The compiler written in couqs: its program must print what chyls prints.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn the_couqs_compiler_handles_texts() {
    let root = env!("CARGO_MANIFEST_DIR");
    let dir = std::env::temp_dir().join(format!("couqs-compile3-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(format!("{}/tests/expected/compile_input3.cqs", root), dir.join("input.cqs")).unwrap();
    let run = |cmd: &str, args: &[&str]| {
        let out = Command::new(cmd).args(args).current_dir(&dir).output().expect("runs");
        assert!(out.status.success(), "{} failed: {}", cmd, String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    let chyls = env!("CARGO_BIN_EXE_chyls");
    run(chyls, &[format!("{}/examples/selfhost/compile.cqs", root).as_str(), "--run"]);
    run("as", &["out.s", "-o", "out.o"]);
    run("ld", &["out.o", "-o", "program"]);
    let native = run(dir.join("program").to_str().unwrap(), &[]);
    let expected = run(chyls, &["input.cqs", "--run"]);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(native, expected);
}
