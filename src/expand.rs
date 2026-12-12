use std::collections::HashMap;
use std::env;
use std::fs;

use crate::parser::{Part, Word};

// Turns a parsed word into one or more strings:
// variables are filled in, ~ and . are expanded, * matches file names.
pub fn expand_word(word: &Word, variables: &HashMap<String, String>) -> Vec<String> {
    let mut result = String::new();
    let mut has_star = false;

    for (i, part) in word.parts.iter().enumerate() {
        match part {
            Part::Text(text) => {
                let text = if i == 0 {
                    expand_start(text)
                } else {
                    text.clone()
                };
                if text.contains('*') {
                    has_star = true;
                }
                result.push_str(&text);
            }
            Part::Quoted(text) => result.push_str(text),
            Part::Var(name) => result.push_str(&variable_value(name, variables)),
        }
    }

    if has_star {
        expand_star(&result)
    } else {
        vec![result]
    }
}

// Shell variables first, then environment variables like $HOME.
fn variable_value(name: &str, variables: &HashMap<String, String>) -> String {
    match variables.get(name) {
        Some(value) => value.clone(),
        None => env::var(name).unwrap_or_default(),
    }
}

// "~" -> $HOME, "~/x" -> $HOME/x, "." -> current dir, "./x" -> current dir/x
fn expand_start(word: &str) -> String {
    if word == "~" || word.starts_with("~/") {
        if let Ok(home) = env::var("HOME") {
            return format!("{home}{}", &word[1..]);
        }
    }

    if word == "." || word.starts_with("./") {
        if let Ok(dir) = env::current_dir() {
            return format!("{}{}", dir.display(), &word[1..]);
        }
    }

    word.to_string()
}

fn expand_star(word: &str) -> Vec<String> {
    let (dir, pattern) = match word.rfind('/') {
        Some(i) => word.split_at(i + 1),
        None => ("", word),
    };
    let search_dir = if dir.is_empty() { "." } else { dir };

    let entries = match fs::read_dir(search_dir) {
        Ok(entries) => entries,
        Err(_) => return vec![word.to_string()],
    };

    let mut matches = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };

        let name = entry.file_name().to_string_lossy().to_string();
        let is_hidden = name.starts_with('.') && !pattern.starts_with('.');
        if !is_hidden && matches_pattern(pattern, &name) {
            matches.push(format!("{dir}{name}"));
        }
    }

    if matches.is_empty() {
        return vec![word.to_string()];
    }
    matches.sort();
    matches
}

fn matches_pattern(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();

    if parts.len() < 2 {
        return pattern == name;
    }

    let first = parts[0];
    let last = parts[parts.len() - 1];
    let middle = &parts[1..parts.len() - 1];

    let mut rest = match name.strip_prefix(first) {
        Some(rest) => rest,
        None => return false,
    };

    for part in middle {
        match rest.split_once(part) {
            Some((_, after)) => rest = after,
            None => return false,
        }
    }

    rest.ends_with(last)
}
