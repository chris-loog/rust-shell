mod builtins;
mod expand;
mod helper;
mod parser;
mod run;

use std::collections::HashMap;
use std::env;
use std::process::Child;

use rustyline::error::ReadlineError;
use rustyline::history::DefaultHistory;
use rustyline::Editor;

use expand::expand_word;
use helper::ShellHelper;
use parser::{Op, Statement, parse_line};
use run::run_pipeline;

// Everything the shell remembers between commands.
pub struct Shell {
    pub aliases: HashMap<String, String>,
    pub variables: HashMap<String, String>,
    pub background: Vec<Child>,
    pub exit: bool,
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

    let history_path = match env::var("HOME") {
        Ok(home) => Some(format!("{home}/.rshell_history")),
        Err(_) => None,
    };
    if let Some(path) = &history_path {
        let _ = editor.load_history(path);
    }

    let mut shell = Shell {
        aliases: HashMap::new(),
        variables: HashMap::new(),
        background: Vec::new(),
        exit: false,
    };

    loop {
        check_background(&mut shell);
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

        run_line(&line, &mut shell);
        if shell.exit {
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

// Runs every statement of a line like "X=1 ; cd src && ls | sort".
fn run_line(line: &str, shell: &mut Shell) {
    let statements = match parse_line(line) {
        Ok(statements) => statements,
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };

    let mut last_success = true;

    for (op, statement) in statements {
        let should_run = match op {
            Op::Always => true,
            Op::And => last_success,
            Op::Or => !last_success,
        };
        if !should_run {
            continue;
        }

        last_success = match statement {
            Statement::Assign(name, value) => {
                let value = expand_word(&value, &shell.variables).join(" ");
                shell.variables.insert(name, value);
                true
            }
            Statement::Run(pipeline) => run_pipeline(&pipeline, shell),
        };

        if shell.exit {
            return;
        }
    }
}

// Prints a message for every background program that has finished.
fn check_background(shell: &mut Shell) {
    let mut still_running = Vec::new();

    for mut child in shell.background.drain(..) {
        match child.try_wait() {
            Ok(Some(status)) => eprintln!("[{}] valmis ({status})", child.id()),
            Ok(None) => still_running.push(child),
            Err(e) => eprintln!("[{}] {e}", child.id()),
        }
    }

    shell.background = still_running;
}
