use std::env;
use std::fs;

pub fn expand(word: &str) -> Vec<String> {
    let word = expand_tilde(word);

    if word.contains('*') {
        expand_star(&word)
    } else {
        vec![word]
    }
}

fn expand_tilde(word: &str) -> String {
    let home = match env::var("HOME") {
        Ok(home) => home,
        Err(_) => return word.to_string(),
    };

    if word == "~" {
        home
    } else if let Some(rest) = word.strip_prefix("~/") {
        format!("{home}/{rest}")
    } else {
        word.to_string()
    }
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