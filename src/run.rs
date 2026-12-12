use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Write};
use std::process::{Child, ChildStdout, Command as Process, Stdio};
use std::thread;

use crate::Shell;
use crate::builtins::{BUILTINS, alias, cd, ls, pwd};
use crate::expand::expand_word;
use crate::parser::{Command, Part, Pipeline, Word};

// Where a command in a pipeline reads its input from.
enum Input {
    Terminal,               // first command: normal keyboard input
    FromChild(ChildStdout), // output of the previous program
    FromBuiltin(Vec<u8>),   // output of the previous builtin, kept in memory
}

// Runs "cmd1 | cmd2 | ...". Returns true if the last command succeeded.
pub fn run_pipeline(pipeline: &Pipeline, shell: &mut Shell) -> bool {
    let mut input = Input::Terminal;
    let mut children: Vec<(String, Child)> = Vec::new();
    let mut last_child: Option<(String, Child)> = None;
    let mut success = true;

    for (i, command) in pipeline.commands.iter().enumerate() {
        let is_last = i == pipeline.commands.len() - 1;

        let words = expand_command(command, shell);
        if words.is_empty() {
            continue;
        }
        let name = words[0].as_str();
        let args = &words[1..];

        let stdout_file = match open_file(&command.stdout, &shell.variables) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("{e}");
                return false;
            }
        };
        let stderr_file = match open_file(&command.stderr, &shell.variables) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("{e}");
                return false;
            }
        };

        if BUILTINS.contains(&name) {
            let mut err = output_or(stderr_file, io::stderr());
            if is_last || stdout_file.is_some() {
                let mut out = output_or(stdout_file, io::stdout());
                success = run_builtin(name, args, shell, &mut out, &mut err);
                input = Input::FromBuiltin(Vec::new());
            } else {
                let mut buffer = Vec::new();
                success = run_builtin(name, args, shell, &mut buffer, &mut err);
                input = Input::FromBuiltin(buffer);
            }
            continue;
        }

        let mut process = Process::new(name);
        process.args(args);

        let mut bytes_for_stdin = None;
        match input {
            Input::Terminal => {}
            Input::FromChild(previous_output) => {
                process.stdin(previous_output);
            }
            Input::FromBuiltin(bytes) => {
                process.stdin(Stdio::piped());
                bytes_for_stdin = Some(bytes);
            }
        }

        if let Some(file) = stdout_file {
            process.stdout(file);
        } else if !is_last {
            process.stdout(Stdio::piped());
        }
        if let Some(file) = stderr_file {
            process.stderr(file);
        }

        let mut child = match process.spawn() {
            Ok(child) => child,
            Err(e) => {
                if e.kind() == io::ErrorKind::NotFound {
                    eprintln!("{name}: käsku ei leitud");
                } else {
                    eprintln!("{name}: {e}");
                }
                success = false;
                input = Input::FromBuiltin(Vec::new());
                continue;
            }
        };

        // Give the builtin's output to the program in a separate thread,
        // so a big output can not block the shell.
        if let Some(bytes) = bytes_for_stdin {
            if let Some(mut stdin) = child.stdin.take() {
                thread::spawn(move || {
                    let _ = stdin.write_all(&bytes);
                });
            }
        }

        input = match child.stdout.take() {
            Some(output) => Input::FromChild(output),
            None => Input::FromBuiltin(Vec::new()),
        };

        if is_last {
            last_child = Some((name.to_string(), child));
        } else {
            children.push((name.to_string(), child));
        }
    }

    if pipeline.background {
        if let Some(child) = last_child {
            children.push(child);
        }
        for (_, child) in children {
            eprintln!("[{}]", child.id());
            shell.background.push(child);
        }
        return true;
    }

    for (name, mut child) in children {
        wait_for(&name, &mut child);
    }
    // If the last command is a program, its exit code decides the result.
    if let Some((name, mut child)) = last_child {
        success = wait_for(&name, &mut child);
    }
    success
}

fn expand_command(command: &Command, shell: &Shell) -> Vec<String> {
    let mut words = Vec::new();

    for (i, word) in command.words.iter().enumerate() {
        if i == 0 {
            if let Some(value) = find_alias(word, &shell.aliases) {
                for alias_word in value.split_whitespace() {
                    let alias_word = Word {
                        parts: vec![Part::Text(alias_word.to_string())],
                    };
                    words.extend(expand_word(&alias_word, &shell.variables));
                }
                continue;
            }
        }
        words.extend(expand_word(word, &shell.variables));
    }

    words
}

// An alias is used only when the first word is plain text, e.g. ll (not "ll").
fn find_alias(word: &Word, aliases: &HashMap<String, String>) -> Option<String> {
    if word.parts.len() != 1 {
        return None;
    }
    match &word.parts[0] {
        Part::Text(name) => aliases.get(name).cloned(),
        _ => None,
    }
}

fn run_builtin(
    name: &str,
    args: &[String],
    shell: &mut Shell,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> bool {
    let result = match name {
        "cd" => cd(args, err),
        "ls" => ls(args, out, err),
        "pwd" => pwd(out, err),
        "alias" => alias(args, &mut shell.aliases, out, err),
        _ => {
            // exit
            shell.exit = true;
            Ok(true)
        }
    };

    match result {
        Ok(success) => success,
        Err(e) => {
            eprintln!("{name}: väljundi kirjutamine ebaõnnestus: {e}");
            false
        }
    }
}

fn wait_for(name: &str, child: &mut Child) -> bool {
    match child.wait() {
        Ok(status) => {
            if !status.success() {
                match status.code() {
                    Some(code) => eprintln!("{name}: lõpetas koodiga {code}"),
                    None => eprintln!("{name}: katkestati signaaliga"),
                }
            }
            status.success()
        }
        Err(e) => {
            eprintln!("{name}: {e}");
            false
        }
    }
}

fn open_file(
    target: &Option<Word>,
    variables: &HashMap<String, String>,
) -> Result<Option<File>, String> {
    let word = match target {
        Some(word) => word,
        None => return Ok(None),
    };

    let path = expand_word(word, variables).join(" ");
    match File::create(&path) {
        Ok(file) => Ok(Some(file)),
        Err(e) => Err(format!("{path}: {e}")),
    }
}

fn output_or(file: Option<File>, default: impl Write + 'static) -> Box<dyn Write> {
    match file {
        Some(file) => Box::new(file),
        None => Box::new(default),
    }
}
