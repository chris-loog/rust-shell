use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn shell_binary() -> String {
    env::var("SHELL_UNDER_TEST").unwrap_or_else(|_| env!("CARGO_BIN_EXE_shell").to_string())
}

struct Output {
    stdout: String,
    stderr: String,
}

fn test_dir(name: &str) -> PathBuf {
    let dir = env::temp_dir().join(format!("rshell-test-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("a.txt"), "").unwrap();
    fs::write(dir.join("b.txt"), "").unwrap();
    fs::write(dir.join(".hidden"), "").unwrap();
    fs::canonicalize(dir).unwrap()
}

fn run(dir: &Path, input: &str) -> Output {
    let mut child = Command::new(shell_binary())
        .current_dir(dir)
        .env("HOME", dir)
        .env("TERM", "xterm")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("could not start the shell binary");

    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);

    let output = child.wait_with_output().unwrap();
    Output {
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    }
}

fn path_string(path: &Path) -> String {
    path.display().to_string()
}

#[test]
fn pwd_prints_current_directory() {
    let dir = test_dir("pwd");
    let out = run(&dir, "pwd\n");
    assert_eq!(out.stdout, format!("{}\n", path_string(&dir)));
}

#[test]
fn cd_changes_directory_and_goes_home_without_args() {
    let dir = test_dir("cd");
    let out = run(&dir, "cd sub\npwd\ncd\npwd\n");
    let expected = format!("{}\n{}\n", path_string(&dir.join("sub")), path_string(&dir));
    assert_eq!(out.stdout, expected);
}

#[test]
fn cd_to_missing_directory_fails() {
    let dir = test_dir("cd-missing");
    let out = run(&dir, "cd does-not-exist\npwd\n");
    assert!(!out.stderr.is_empty());
    assert_eq!(out.stdout, format!("{}\n", path_string(&dir)));
}

#[test]
fn ls_lists_sorted_files_without_hidden_ones() {
    let dir = test_dir("ls");
    let out = run(&dir, "ls\n");
    assert_eq!(out.stdout, "a.txt\nb.txt\nsub/\n");
}

#[test]
fn alias_can_be_defined_used_and_listed() {
    let dir = test_dir("alias");
    let out = run(&dir, "alias l=ls\nl\nalias\n");
    assert_eq!(out.stdout, "a.txt\nb.txt\nsub/\nalias l='ls'\n");
}

#[test]
fn alias_with_quotes_keeps_extra_arguments() {
    let dir = test_dir("alias-quotes");
    let out = run(&dir, "alias say='echo hello'\nsay world\n");
    assert_eq!(out.stdout, "hello world\n");
}

#[test]
fn stdout_can_be_piped_to_file() {
    let dir = test_dir("stdout");
    let out = run(&dir, "pwd > out.txt\n");
    assert_eq!(out.stdout, "");
    let file = fs::read_to_string(dir.join("out.txt")).unwrap();
    assert_eq!(file, format!("{}\n", path_string(&dir)));
}

#[test]
fn stderr_can_be_piped_to_file() {
    let dir = test_dir("stderr");
    let out = run(&dir, "ls missing 2> err.txt\n");
    assert_eq!(out.stderr, "");
    let file = fs::read_to_string(dir.join("err.txt")).unwrap();
    assert!(file.contains("missing"));
}

#[test]
fn tilde_and_star_are_expanded() {
    let dir = test_dir("expand");
    let out = run(&dir, "echo ~\necho *.txt\n");
    assert_eq!(out.stdout, format!("{}\na.txt b.txt\n", path_string(&dir)));
}

#[test]
fn commands_can_be_chained() {
    let dir = test_dir("chain");
    let input = "echo one ; echo two\n\
                 cd sub && pwd\n\
                 cd missing && echo not-printed\n\
                 cd missing || echo printed\n\
                 echo last ; exit\n\
                 echo after-exit\n";
    let out = run(&dir, input);
    let expected = format!(
        "one\ntwo\n{}\nprinted\nlast\n",
        path_string(&dir.join("sub"))
    );
    assert_eq!(out.stdout, expected);
}

#[test]
fn variables_can_be_set_and_used() {
    let dir = test_dir("variables");
    let out = run(&dir, "X=hello\necho $X \"$X world\" '$X'\n");
    assert_eq!(out.stdout, "hello hello world $X\n");
}

#[test]
fn quotes_keep_spaces_and_stop_expansion() {
    let dir = test_dir("quotes");
    let out = run(&dir, "echo \"a   b\" '*' \"~\"\n");
    assert_eq!(out.stdout, "a   b * ~\n");
}

#[test]
fn dot_is_expanded_to_current_directory() {
    let dir = test_dir("dot");
    let out = run(&dir, "echo . ./a.txt\n");
    let expected = format!("{} {}\n", path_string(&dir), path_string(&dir.join("a.txt")));
    assert_eq!(out.stdout, expected);
}

#[test]
fn commands_can_be_piped_together() {
    let dir = test_dir("pipe");
    let out = run(&dir, "ls | sort -r\necho hello | tr a-z A-Z | cat\n");
    assert_eq!(out.stdout, "sub/\nb.txt\na.txt\nHELLO\n");
}

#[test]
fn background_command_does_not_block() {
    let dir = test_dir("background");
    let start = Instant::now();
    let out = run(&dir, "sleep 3 > /dev/null 2> /dev/null &\necho done\n");
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(out.stdout, "done\n");
}
