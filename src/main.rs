mod builtins;
mod expand;
mod helper;

use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::process::Command;

use rustyline::error::ReadlineError;
use rustyline::history::DefaultHistory;
use rustyline::Editor;

use builtins::{cd, ls};
use expand::expand;
use helper::ShellHelper;

enum Flow {
    Continue,
    Exit,
}

fn main() {
    let mut editor: Editor<ShellHelper, DefaultHistory> = match Editor::new() {
        Ok(editor) => editor,
        Err(e) => {
            eprintln!("terminali avamine ebaõnnestus: {e}");
            return;
        }
    };
    editor.set_helper(Some(ShellHelper::new()));

    let history_path = env::var("HOME").ok().map(|home| format!("{home}/.rshell_history"));
    if let Some(path) = &history_path {
        let _ = editor.load_history(path);
    }

    loop {
        let prompt = format!("{}> ", current_dir_name());

        let line = match editor.readline(&prompt) {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => continue,
            Err(ReadlineError::Eof) => break,
            Err(e) => {
                eprintln!("viga sisendi lugemisel: {e}");
                break;
            }
        };

        if !line.trim().is_empty() {
            let _ = editor.add_history_entry(line.as_str());
        }

        if let Flow::Exit = execute(&line) {
            break;
        }
    }

    if let Some(path) = &history_path {
        if let Err(e) = editor.save_history(path) {
            eprintln!("ajaloo salvestamine ebaõnnestus: {e}");
        }
    }
}

fn current_dir_name() -> String {
    match env::current_dir() {
        Ok(dir) => dir.display().to_string(),
        Err(_) => String::from("?"),
    }
}

fn execute(line: &str) -> Flow {
    let words: Vec<String> = line.split_whitespace().flat_map(expand).collect();

    let (words, redirects) = match parse_redirects(words) {
        Ok(result) => result,
        Err(e) => {
            eprintln!("{e}");
            return Flow::Continue;
        }
    };

    let Some((cmd, args)) = words.split_first() else {
        return Flow::Continue;
    };

    if cmd == "exit" {
        return Flow::Exit;
    }

    let stdout_file = match create_file(redirects.stdout.as_deref()) {
        Ok(file) => file,
        Err(e) => {
            eprintln!("{e}");
            return Flow::Continue;
        }
    };
    let stderr_file = match create_file(redirects.stderr.as_deref()) {
        Ok(file) => file,
        Err(e) => {
            eprintln!("{e}");
            return Flow::Continue;
        }
    };

    match cmd.as_str() {
        "cd" => {
            let mut err = output_or(stderr_file, io::stderr());
            report_write_error(cmd, cd(args, &mut err));
        }
        "ls" => {
            let mut out = output_or(stdout_file, io::stdout());
            let mut err = output_or(stderr_file, io::stderr());
            report_write_error(cmd, ls(args, &mut out, &mut err));
        }
        _ => run_external(cmd, args, stdout_file, stderr_file),
    }

    Flow::Continue
}

struct Redirects {
    stdout: Option<String>,
    stderr: Option<String>,
}

fn parse_redirects(words: Vec<String>) -> Result<(Vec<String>, Redirects), String> {
    let mut command = Vec::new();
    let mut redirects = Redirects {
        stdout: None,
        stderr: None,
    };
    let mut words = words.into_iter();

    while let Some(word) = words.next() {
        match word.as_str() {
            ">" => redirects.stdout = Some(words.next().ok_or("> järel puudub failinimi")?),
            "2>" => redirects.stderr = Some(words.next().ok_or("2> järel puudub failinimi")?),
            _ => command.push(word),
        }
    }

    Ok((command, redirects))
}

fn create_file(path: Option<&str>) -> Result<Option<File>, String> {
    match path {
        Some(path) => match File::create(path) {
            Ok(file) => Ok(Some(file)),
            Err(e) => Err(format!("{path}: {e}")),
        },
        None => Ok(None),
    }
}

fn output_or(file: Option<File>, default: impl Write + 'static) -> Box<dyn Write> {
    match file {
        Some(file) => Box::new(file),
        None => Box::new(default),
    }
}

fn report_write_error(cmd: &str, result: io::Result<()>) {
    if let Err(e) = result {
        eprintln!("{cmd}: väljundi kirjutamine ebaõnnestus: {e}");
    }
}

fn run_external(cmd: &str, args: &[String], stdout: Option<File>, stderr: Option<File>) {
    let mut command = Command::new(cmd);
    command.args(args);

    if let Some(file) = stdout {
        command.stdout(file);
    }
    if let Some(file) = stderr {
        command.stderr(file);
    }

    match command.status() {
        Ok(status) if !status.success() => match status.code() {
            Some(code) => eprintln!("{cmd}: lõpetas koodiga {code}"),
            None => eprintln!("{cmd}: katkestati signaaliga"),
        },
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => eprintln!("{cmd}: käsku ei leitud"),
        Err(e) => eprintln!("{cmd}: {e}"),
    }
}
