//! `cobfront`: the front end from the command line.

use std::path::PathBuf;
use std::process::ExitCode;

use cobfront::source::SourceFormat;
use cobfront::{parse_file, Options};

const USAGE: &str = "\
usage: cobfront COMMAND [options] FILE

commands:
  check       parse and print diagnostics (exit 1 on errors)
  parse       print the AST as JSON (with files, copybooks, directives, diagnostics)
  print       print the program back as free-format COBOL, from the AST
  preprocess  print the source after COPY and REPLACE (like cobc -E), one sentence per line
  tokens      print the preprocessed tokens, one per line
  deps        print the copybook files the program uses

options:
  -I DIR        look for copybooks in DIR too (also $COBCPY)
  --free        free-format source      --fixed     fixed-format source (default: guess)
  --variable    fixed format without the column-72 limit
  --debug-lines compile D lines (WITH DEBUGGING MODE)
  --ext NAME    accept a tool's extensions to GnuCOBOL's syntax: ferrobol,
                cobol2rust, all (default: none, what cobc accepts)
  --compact     JSON on one line
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        eprint!("{}", USAGE);
        return if args.is_empty() {
            ExitCode::from(2)
        } else {
            ExitCode::SUCCESS
        };
    }
    let cmd = args[0].clone();
    let mut incs = vec![];
    let mut opts = Options::default();
    let mut file = None;
    let mut compact = false;
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "-I" => {
                i += 1;
                if let Some(d) = args.get(i) {
                    incs.push(PathBuf::from(d));
                }
            }
            s if s.starts_with("-I") => incs.push(PathBuf::from(&s[2..])),
            "--free" => opts.read.format = Some(SourceFormat::Free),
            "--fixed" => opts.read.format = Some(SourceFormat::Fixed),
            "--variable" => opts.read.format = Some(SourceFormat::Variable),
            "--debug-lines" => opts.read.debugging_lines = true,
            "--ext" | "--extensions" => {
                i += 1;
                let name = args.get(i).map(String::as_str).unwrap_or("");
                match cobfront::Extensions::preset(name) {
                    Some(e) => opts.ext = e,
                    None => {
                        eprintln!(
                            "cobfront: unknown extension set '{}': use ferrobol, cobol2rust, all or none",
                            name
                        );
                        return ExitCode::from(2);
                    }
                }
            }
            s if s.starts_with("--ext=") => match cobfront::Extensions::preset(&s[6..]) {
                Some(e) => opts.ext = e,
                None => {
                    eprintln!(
                        "cobfront: unknown extension set '{}': use ferrobol, cobol2rust, all or none",
                        &s[6..]
                    );
                    return ExitCode::from(2);
                }
            },
            "--compact" => compact = true,
            s if s.starts_with('-') => {
                eprintln!("cobfront: unknown option {}\n{}", s, USAGE);
                return ExitCode::from(2);
            }
            _ => file = Some(PathBuf::from(a)),
        }
        i += 1;
    }
    let Some(file) = file else {
        eprintln!("cobfront: no input file\n{}", USAGE);
        return ExitCode::from(2);
    };
    let parsed = match parse_file(&file, &incs, &opts) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("cobfront: cannot read {}: {}", file.display(), e);
            return ExitCode::from(2);
        }
    };
    let report = |p: &cobfront::Parsed| {
        for d in p.render_diagnostics() {
            eprintln!("{}", d);
        }
    };
    match cmd.as_str() {
        "check" => {
            report(&parsed);
        }
        "parse" => {
            report(&parsed);
            let v = serde_json::json!({
                "files": parsed.pre.files,
                "format": parsed.pre.format,
                "copies": parsed.pre.copies,
                "directives": parsed.pre.directives,
                "diagnostics": parsed.diagnostics,
                "programs": parsed.unit.programs,
            });
            let s = if compact {
                serde_json::to_string(&v)
            } else {
                serde_json::to_string_pretty(&v)
            };
            println!("{}", s.expect("JSON"));
        }
        "print" => {
            report(&parsed);
            print!("{}", cobfront::printer::print_unit(&parsed.unit));
        }
        "preprocess" | "-E" => {
            report(&parsed);
            print!("{}", cobfront::preprocess::render(&parsed.pre.tokens));
        }
        "tokens" => {
            report(&parsed);
            for t in &parsed.pre.tokens {
                let f = &parsed.pre.files[t.pos.file as usize];
                println!("{}:{}:{}\t{:?}\t{}", f, t.pos.line, t.pos.col, t.kind, t.text);
            }
        }
        "deps" => {
            report(&parsed);
            for f in parsed.pre.files.iter().skip(1) {
                println!("{}", f);
            }
        }
        other => {
            eprintln!("cobfront: unknown command {}\n{}", other, USAGE);
            return ExitCode::from(2);
        }
    }
    if parsed.has_errors() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
