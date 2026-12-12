use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub const BUILTINS: [&str; 5] = ["alias", "cd", "exit", "ls", "pwd"];

pub fn cd(args: &[String], err: &mut dyn Write) -> io::Result<bool> {
    if args.len() > 1 {
        writeln!(err, "cd: liiga palju argumente")?;
        return Ok(false);
    }

    let target = match args.first() {
        Some(dir) => dir.clone(),
        None => match env::var("HOME") {
            Ok(home) => home,
            Err(_) => {
                writeln!(err, "cd: HOME pole määratud")?;
                return Ok(false);
            }
        },
    };

    if let Err(e) = env::set_current_dir(&target) {
        writeln!(err, "cd: {target}: {e}")?;
        return Ok(false);
    }

    Ok(true)
}

pub fn ls(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<bool> {
    if args.is_empty() {
        return ls(&[String::from(".")], out, err);
    }

    let mut success = true;

    for arg in args {
        let path = Path::new(arg);

        if path.is_dir() {
            match list_dir(path) {
                Ok(names) => {
                    for name in names {
                        writeln!(out, "{name}")?;
                    }
                }
                Err(e) => {
                    writeln!(err, "ls: {arg}: {e}")?;
                    success = false;
                }
            }
        } else if path.exists() {
            writeln!(out, "{arg}")?;
        } else {
            writeln!(err, "ls: {arg}: No such file or directory")?;
            success = false;
        }
    }

    Ok(success)
}

fn list_dir(dir: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let mut name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if entry.path().is_dir() {
            name.push('/');
        }
        names.push(name);
    }

    names.sort();
    Ok(names)
}

pub fn pwd(out: &mut dyn Write, err: &mut dyn Write) -> io::Result<bool> {
    match env::current_dir() {
        Ok(dir) => {
            writeln!(out, "{}", dir.display())?;
            Ok(true)
        }
        Err(e) => {
            writeln!(err, "pwd: {e}")?;
            Ok(false)
        }
    }
}

pub fn alias(
    args: &[String],
    aliases: &mut HashMap<String, String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<bool> {
    if args.is_empty() {
        let mut names: Vec<&String> = aliases.keys().collect();
        names.sort();
        for name in names {
            writeln!(out, "alias {name}='{}'", aliases[name])?;
        }
        return Ok(true);
    }

    let text = args.join(" ");

    match text.split_once('=') {
        Some((name, value)) => {
            if name.is_empty() {
                writeln!(err, "alias: nimi puudub")?;
                return Ok(false);
            }
            let value = value.trim_matches(['\'', '"']);
            aliases.insert(name.to_string(), value.to_string());
            Ok(true)
        }
        None => match aliases.get(&text) {
            Some(value) => {
                writeln!(out, "alias {text}='{value}'")?;
                Ok(true)
            }
            None => {
                writeln!(err, "alias: {text}: ei leitud")?;
                Ok(false)
            }
        },
    }
}

pub fn split_with_alias(command: &str, aliases: &HashMap<String, String>) -> Vec<String> {
    let mut words: Vec<String> = command.split_whitespace().map(String::from).collect();

    if words.is_empty() {
        return words;
    }

    if let Some(value) = aliases.get(&words[0]) {
        let mut replaced: Vec<String> = value.split_whitespace().map(String::from).collect();
        replaced.extend(words.drain(1..));
        words = replaced;
    }

    words
}
