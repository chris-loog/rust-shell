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
    let mut names: Vec<String> = BUILTINS.iter().map(|name| name.to_string()).collect();

    if let Ok(path) = env::var("PATH") {
        for dir in path.split(':') {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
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
        let before_cursor = line.get(..pos).unwrap_or(line);

        if before_cursor.trim_start().contains(' ') {
            return self.files.complete(line, pos, ctx);
        }

        let typed = before_cursor.trim_start();
        let start = before_cursor.len() - typed.len();

        let candidates = command_names()
            .into_iter()
            .filter(|name| name.starts_with(typed))
            .map(|name| Pair {
                display: name.clone(),
                replacement: name,
            })
            .collect();

        Ok((start, candidates))
    }
}

fn paint(text: &str, color: &str) -> String {
    format!("{color}{text}{RESET}")
}

impl Highlighter for ShellHelper {
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> Cow<'l, str> {
        let mut command_seen = false;

        let words: Vec<String> = line
            .split(' ')
            .map(|word| {
                if word.is_empty() {
                    String::new()
                } else if !command_seen {
                    command_seen = true;
                    paint(word, GREEN)
                } else if word == ">" || word == "2>" {
                    paint(word, YELLOW)
                } else {
                    word.to_string()
                }
            })
            .collect();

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