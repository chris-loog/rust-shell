use std::borrow::Cow;
use std::env;
use std::fs;

use rustyline::completion::{Completer, FilenameCompleter, Pair};
use rustyline::highlight::{CmdKind, Highlighter};
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::{Context, Helper};

use crate::builtins::BUILTINS;

const GREEN: &str = "\x1b[1;32m";
const YELLOW: &str = "\x1b[33m";
const RESET: &str = "\x1b[0m";

pub struct ShellHelper {
    files: FilenameCompleter,
}

impl ShellHelper {
    pub fn new() -> Self {
        ShellHelper {
            files: FilenameCompleter::new(),
        }
    }
}

fn command_names() -> Vec<String> {
    let mut names = Vec::new();

    for name in BUILTINS {
        names.push(name.to_string());
    }

    if let Ok(path) = env::var("PATH") {
        for dir in path.split(':') {
            let entries = match fs::read_dir(dir) {
                Ok(entries) => entries,
                Err(_) => continue,
            };
            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(_) => continue,
                };
                names.push(entry.file_name().to_string_lossy().to_string());
            }
        }
    }

    names.sort();
    names.dedup();
    names
}

impl Completer for ShellHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let before_cursor = &line[..pos];
        let typed = before_cursor.trim_start();

        if typed.contains(' ') {
            return self.files.complete(line, pos, ctx);
        }

        let start = before_cursor.len() - typed.len();

        let mut candidates = Vec::new();
        for name in command_names() {
            if name.starts_with(typed) {
                candidates.push(Pair {
                    display: name.clone(),
                    replacement: name,
                });
            }
        }

        Ok((start, candidates))
    }
}

fn paint(text: &str, color: &str) -> String {
    format!("{color}{text}{RESET}")
}

impl Highlighter for ShellHelper {
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> Cow<'l, str> {
        let mut words = Vec::new();
        let mut command_seen = false;

        for word in line.split(' ') {
            if !word.is_empty() && !command_seen {
                command_seen = true;
                words.push(paint(word, GREEN));
            } else if word == ";" || word == "&&" || word == "||" || word == "|" || word == "&" {
                command_seen = false;
                words.push(paint(word, YELLOW));
            } else if word == ">" || word == "2>" {
                words.push(paint(word, YELLOW));
            } else {
                words.push(word.to_string());
            }
        }

        Cow::Owned(words.join(" "))
    }

    fn highlight_char(&self, _line: &str, _pos: usize, _kind: CmdKind) -> bool {
        true
    }
}

impl Hinter for ShellHelper {
    type Hint = String;
}

impl Validator for ShellHelper {}

impl Helper for ShellHelper {}