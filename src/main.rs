use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use gmatch::Matcher;

const USAGE: &str = "usage: gmatch <pattern>... [--root <dir>] [--null]";

struct Args {
    root: PathBuf,
    null: bool,
    help: bool,
    patterns: Vec<String>,
}

fn parse(argv: Vec<String>) -> Result<Args, String> {
    let mut root = PathBuf::from(".");
    let mut null = false;
    let mut help = false;
    let mut patterns = Vec::new();
    let mut it = argv.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--root" | "-C" => {
                let value = it.next().ok_or("--root needs a directory")?;
                root = PathBuf::from(value);
            }
            "--null" | "-0" => null = true,
            "--help" | "-h" => help = true,
            other if other.len() > 1 && other.starts_with('-') => {
                return Err(format!("unknown flag {other}"));
            }
            other => patterns.push(other.to_string()),
        }
    }
    if patterns.is_empty() && !help {
        return Err(USAGE.to_string());
    }
    Ok(Args { root, null, help, patterns })
}

fn run(args: Args) -> Result<bool, String> {
    let matcher = Matcher::new(&args.patterns, &args.root).map_err(|e| e.to_string())?;
    let hits = matcher.collect().map_err(|e| e.to_string())?;
    let sep = if args.null { "\0" } else { "\n" };
    for hit in &hits {
        print!("{hit}{sep}");
    }
    Ok(!hits.is_empty())
}

fn main() -> ExitCode {
    let argv: Vec<String> = env::args().skip(1).collect();
    let args = match parse(argv) {
        Ok(args) => args,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    if args.help {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match run(args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(msg) => {
            eprintln!("gmatch: {msg}");
            ExitCode::from(2)
        }
    }
}
