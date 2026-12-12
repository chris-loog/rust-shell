mod builtins;
mod chain;
mod expand;
mod external;
mod helper;

use std::collections::HashMap;
use std::env;
use std::fs::File;
use std::io::{self, Write};

use rustyline::error::ReadlineError;
use rustyline::history::DefaultHistory;
use rustyline::Editor;

use builtins::{alias, cd, ls, pwd, split_with_alias};
use chain::{split_chain, Op};
use expand::expand;
use external::run_external;
use helper::ShellHelper;

fn main() {
    let mut editor: Editor<ShellHelper, DefaultHistory> = match Editor::new() {
        Ok(editor) => editor,
        Err(e) => {
            eprintln!("terminali avamine ebaõnnestus: {e}");
            return;
        }
    };
    editor.set_helper(Some(ShellHelper::new()));

    let history_path = match env::var("HOME") {
        Ok(home) => Some(format!("{home}/.rshell_history")),
        Err(_) => None,
    };
    if let Some(path) = &history_path {
        let _ = editor.load_history(path);
    }

    let mut aliases: HashMap<String, String> = HashMap::new();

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

        let exit_requested = run_line(&line, &mut aliases);
        if exit_requested {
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

// Runs every command of a chain like "cd src && ls ; pwd".
// Returns true when the user typed "exit".
fn run_line(line: &str, aliases: &mut HashMap<String, String>) -> bool {
    let mut last_success = true;

    for (op, command) in split_chain(line) {
        let should_run = match op {
            Op::Always => true,
            Op::And => last_success,
            Op::Or => !last_success,
        };
        if !should_run {
            continue;
        }

        if command.split_whitespace().next() == Some("exit") {
            return true;
        }

        last_success = match execute(&command, aliases) {
            Ok(success) => success,
            Err(e) => {
                eprintln!("{e}");
                false
            }
        };
    }

    false
}

// Runs one command. Returns Ok(true) if it succeeded.
fn execute(command: &str, aliases: &mut HashMap<String, String>) -> Result<bool, String> {
    let mut words = Vec::new();
    for word in split_with_alias(command, aliases) {
        words.extend(expand(&word));
    }

    let (words, redirects) = parse_redirects(words)?;

    if words.is_empty() {
        return Ok(true);
    }
    let cmd = words[0].as_str();
    let args = &words[1..];

    let stdout_file = create_file(&redirects.stdout)?;
    let stderr_file = create_file(&redirects.stderr)?;

    let result = match cmd {
        "cd" => {
            let mut err = output_or(stderr_file, io::stderr());
            cd(args, &mut err)
        }
        "ls" => {
            let mut out = output_or(stdout_file, io::stdout());
            let mut err = output_or(stderr_file, io::stderr());
            ls(args, &mut out, &mut err)
        }
        "pwd" => {
            let mut out = output_or(stdout_file, io::stdout());
            let mut err = output_or(stderr_file, io::stderr());
            pwd(&mut out, &mut err)
        }
        "alias" => {
            let mut out = output_or(stdout_file, io::stdout());
            let mut err = output_or(stderr_file, io::stderr());
            alias(args, aliases, &mut out, &mut err)
        }
        _ => return Ok(run_external(cmd, args, stdout_file, stderr_file)),
    };

    Ok(report_write_error(cmd, result))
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

fn create_file(path: &Option<String>) -> Result<Option<File>, String> {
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

fn report_write_error(cmd: &str, result: io::Result<bool>) -> bool {
    match result {
        Ok(success) => success,
        Err(e) => {
            eprintln!("{cmd}: väljundi kirjutamine ebaõnnestus: {e}");
            false
        }
    }
}