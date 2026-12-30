// couqs (.cqs) command line tool.
//
//   chyls <file.cqs> --run     check the file, then run it
//   chyls <file.cqs>           check only
//
// Every error found in a phase is shown at once, and the program does not
// run at all until the file has no errors.

use couqs::{analyze_at, error, jit};
use std::env;
use std::fs;
use std::process;

fn help() {
    println!("couqs {} - the couqs (.cqs) language", env!("CARGO_PKG_VERSION"));
    println!();
    println!("usage:");
    println!("  chyls <file.cqs> --run    check the file, then run it");
    println!("  chyls <file.cqs>          check only");
    println!("  chyls --version           show the version");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut file: Option<String> = None;
    let mut run = false;

    for a in args.iter().skip(1) {
        let flag = a.trim_start_matches('.').trim_end_matches('.');
        if flag == "--run" {
            run = true;
        } else if a == "--help" || a == "-h" {
            help();
            return;
        } else if a == "--version" || a == "-V" {
            println!("couqs {}", env!("CARGO_PKG_VERSION"));
            return;
        } else if a.starts_with("--") {
            eprintln!("unknown option: {}", a);
            process::exit(2);
        } else {
            file = Some(a.clone());
        }
    }

    let path = match file {
        Some(p) => p,
        None => {
            help();
            process::exit(2);
        }
    };

    let src = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot read {}: {}", path, e);
            process::exit(2);
        }
    };
    let lines: Vec<String> = src.lines().map(|l| l.to_string()).collect();

    let (errs, program) = analyze_at(Some(std::path::Path::new(&path)), &src);
    if !errs.is_empty() {
        for e in &errs {
            eprint!("{}", error::render(&path, &lines, e));
        }
        eprintln!("{} error(s) found. The program did not run.", errs.len());
        process::exit(1);
    }

    let items = program.unwrap_or_default();

    if run {
        match jit::compile(&items, &path, &lines) {
            Ok(compiled) => compiled.run(),
            Err(jit::JitError::Unsupported(why)) | Err(jit::JitError::Internal(why)) => {
                eprintln!("the compiler failed: {}", why);
                process::exit(3);
            }
        }
    } else {
        println!("OK: {} has no errors.", path);
    }
}
