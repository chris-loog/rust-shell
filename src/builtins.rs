use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub const BUILTINS: [&str; 3] = ["cd", "ls", "exit"];

pub fn cd(args: &[String], err: &mut dyn Write) -> io::Result<()> {
    if args.len() > 1 {
        return writeln!(err, "cd: liiga palju argumente");
    }

    let target = match args.first() {
        Some(dir) => dir.clone(),
        None => match env::var("HOME") {
            Ok(home) => home,
            Err(_) => return writeln!(err, "cd: HOME pole määratud"),
        },
    };

    if let Err(e) = env::set_current_dir(&target) {
        writeln!(err, "cd: {target}: {e}")?;
    }

    Ok(())
}

pub fn ls(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> io::Result<()> {
    if args.is_empty() {
        return ls(&[String::from(".")], out, err);
    }

    for arg in args {
        let path = Path::new(arg);

        if path.is_dir() {
            match list_dir(path) {
                Ok(names) => {
                    for name in names {
                        writeln!(out, "{name}")?;
                    }
                }
                Err(e) => writeln!(err, "ls: {arg}: {e}")?,
            }
        } else if path.exists() {
            writeln!(out, "{arg}")?;
        } else {
            writeln!(err, "ls: {arg}: No such file or directory")?;
        }
    }

    Ok(())
}

fn list_dir(dir: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let mut name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if entry.file_type()?.is_dir() {
            name.push('/');
        }
        names.push(name);
    }

    names.sort();
    Ok(names)
}