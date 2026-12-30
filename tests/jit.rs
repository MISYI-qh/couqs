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
