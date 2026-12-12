use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "shell.pest"]
struct ShellParser;

// How a statement depends on the one before it.
#[derive(Clone, Copy)]
pub enum Op {
    Always, // first statement or after ";" or "&"
    And,    // after "&&"
    Or,     // after "||"
}

#[derive(Clone)]
pub enum Part {
    Text(String),   // unquoted text, ~ . and * are expanded
    Quoted(String), // text inside quotes, used as it is
    Var(String),    // $NAME
}

#[derive(Clone)]
pub struct Word {
    pub parts: Vec<Part>,
}

pub struct Command {
    pub words: Vec<Word>,
    pub stdout: Option<Word>,
    pub stderr: Option<Word>,
}

pub struct Pipeline {
    pub commands: Vec<Command>,
    pub background: bool,
}

pub enum Statement {
    Assign(String, Word),
    Run(Pipeline),
}

pub fn parse_line(line: &str) -> Result<Vec<(Op, Statement)>, String> {
    let mut pairs = match ShellParser::parse(Rule::line, line) {
        Ok(pairs) => pairs,
        Err(e) => return Err(format!("süntaksiviga:\n{e}")),
    };
    let line_pair = pairs.next().unwrap();

    let mut statements: Vec<(Op, Statement)> = Vec::new();
    let mut next_op = Op::Always;

    for pair in line_pair.into_inner() {
        match pair.as_rule() {
            Rule::assignment => {
                statements.push((next_op, parse_assignment(pair)));
                next_op = Op::Always;
            }
            Rule::pipeline => {
                statements.push((next_op, Statement::Run(parse_pipeline(pair))));
                next_op = Op::Always;
            }
            Rule::separator => match pair.as_str() {
                "&&" => next_op = Op::And,
                "||" => next_op = Op::Or,
                "&" => {
                    // "&" means: run the previous pipeline in the background
                    if let Some((_, Statement::Run(pipeline))) = statements.last_mut() {
                        pipeline.background = true;
                    }
                    next_op = Op::Always;
                }
                _ => next_op = Op::Always,
            },
            _ => {} // end of input
        }
    }

    Ok(statements)
}

fn parse_assignment(pair: Pair<Rule>) -> Statement {
    let mut inner = pair.into_inner();
    let name = inner.next().unwrap().as_str().to_string();
    let value = match inner.next() {
        Some(word) => parse_word(word),
        None => Word { parts: Vec::new() },
    };
    Statement::Assign(name, value)
}

fn parse_pipeline(pair: Pair<Rule>) -> Pipeline {
    let mut commands = Vec::new();
    for command in pair.into_inner() {
        commands.push(parse_command(command));
    }
    Pipeline {
        commands,
        background: false,
    }
}

fn parse_command(pair: Pair<Rule>) -> Command {
    let mut command = Command {
        words: Vec::new(),
        stdout: None,
        stderr: None,
    };

    for item in pair.into_inner() {
        if item.as_rule() == Rule::word {
            command.words.push(parse_word(item));
        } else {
            // redirect: first the arrow, then the file name
            let mut inner = item.into_inner();
            let arrow = inner.next().unwrap();
            let file = parse_word(inner.next().unwrap());
            if arrow.as_rule() == Rule::stderr_to {
                command.stderr = Some(file);
            } else {
                command.stdout = Some(file);
            }
        }
    }

    command
}

fn parse_word(pair: Pair<Rule>) -> Word {
    let mut parts = Vec::new();

    for part in pair.into_inner() {
        let text = part.as_str().to_string();
        match part.as_rule() {
            Rule::text => parts.push(Part::Text(text)),
            Rule::variable => parts.push(Part::Var(text[1..].to_string())), // drop the $
            _ => parts.push(Part::Quoted(text)),
        }
    }

    Word { parts }
}
