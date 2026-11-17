use std::fs::File;
use std::io;
use std::process::Command;

pub fn run_external(cmd: &str, args: &[String], stdout: Option<File>, stderr: Option<File>) {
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