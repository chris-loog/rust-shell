// Splitting a line like "cd src && ls ; pwd" into separate commands.

#[derive(Clone, Copy)]
pub enum Op {
    Always, // first command or after ";"
    And,    // after "&&": run only if the previous command succeeded
    Or,     // after "||": run only if the previous command failed
}

pub fn split_chain(line: &str) -> Vec<(Op, String)> {
    let mut commands = Vec::new();
    let mut current = String::new();
    let mut op = Op::Always;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        let next_op = if c == ';' {
            Some(Op::Always)
        } else if c == '&' && chars.peek() == Some(&'&') {
            chars.next();
            Some(Op::And)
        } else if c == '|' && chars.peek() == Some(&'|') {
            chars.next();
            Some(Op::Or)
        } else {
            None
        };

        match next_op {
            Some(new_op) => {
                commands.push((op, current));
                current = String::new();
                op = new_op;
            }
            None => current.push(c),
        }
    }

    commands.push((op, current));
    commands
}
