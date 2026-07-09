//! Tokenizer for al. Newlines/`;` collapse to `Sep`; suppressed inside `(`.

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Int(i64),
    Float(f64),
    Str(String),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Pipe,
    PipeGt,
    Amp,
    Comma,
    Colon,
    Eq,
    EqEq,
    Lt,
    Gt,
    Arrow,
    Dot,
    Question,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Sep,
    Eof,
}

impl std::fmt::Display for Tok {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Tok::Int(value) => return write!(formatter, "integer `{value}`"),
            Tok::Float(value) => return write!(formatter, "float `{value}`"),
            Tok::Str(value) => return write!(formatter, "string {value:?}"),
            Tok::Ident(name) => return write!(formatter, "`{name}`"),
            Tok::Plus => "`+`",
            Tok::Minus => "`-`",
            Tok::Star => "`*`",
            Tok::Slash => "`/`",
            Tok::Percent => "`%`",
            Tok::Caret => "`^`",
            Tok::Pipe => "`|`",
            Tok::PipeGt => "`|>`",
            Tok::Amp => "`&`",
            Tok::Comma => "`,`",
            Tok::Colon => "`:`",
            Tok::Eq => "`=`",
            Tok::EqEq => "`==`",
            Tok::Lt => "`<`",
            Tok::Gt => "`>`",
            Tok::Arrow => "`->`",
            Tok::Dot => "`.`",
            Tok::Question => "`?`",
            Tok::LParen => "`(`",
            Tok::RParen => "`)`",
            Tok::LBrace => "`{`",
            Tok::RBrace => "`}`",
            Tok::LBracket => "`[`",
            Tok::RBracket => "`]`",
            Tok::Sep => "end of statement",
            Tok::Eof => "end of input",
        };
        formatter.write_str(text)
    }
}

pub fn lex(src: &str) -> anyhow::Result<Vec<Tok>> {
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<Tok> = Vec::new();
    let mut idx = 0;
    // Bracket nesting stack. Newlines separate statements only when the
    // innermost open bracket is `{` (a block) or none (top level); they are
    // insignificant inside `(` and `[` so expressions can wrap freely.
    let mut brackets: Vec<char> = Vec::new();

    let push_sep = |out: &mut Vec<Tok>| {
        if !matches!(out.last(), None | Some(Tok::Sep)) {
            out.push(Tok::Sep);
        }
    };

    while idx < chars.len() {
        let chr = chars[idx];
        match chr {
            ' ' | '\t' | '\r' => idx += 1,
            '\n' | ';' => {
                if !matches!(brackets.last(), Some('(' | '[')) {
                    push_sep(&mut out);
                }
                idx += 1;
            }
            '/' if chars.get(idx + 1) == Some(&'/') => {
                while idx < chars.len() && chars[idx] != '\n' {
                    idx += 1;
                }
            }
            '(' => {
                brackets.push('(');
                out.push(Tok::LParen);
                idx += 1;
            }
            ')' => {
                brackets.pop();
                out.push(Tok::RParen);
                idx += 1;
            }
            '[' => {
                brackets.push('[');
                out.push(Tok::LBracket);
                idx += 1;
            }
            ']' => {
                brackets.pop();
                out.push(Tok::RBracket);
                idx += 1;
            }
            '{' => {
                brackets.push('{');
                out.push(Tok::LBrace);
                idx += 1;
            }
            '}' => {
                brackets.pop();
                out.push(Tok::RBrace);
                idx += 1;
            }
            '+' => {
                out.push(Tok::Plus);
                idx += 1;
            }
            '-' if chars.get(idx + 1) == Some(&'>') => {
                out.push(Tok::Arrow);
                idx += 2;
            }
            '-' => {
                out.push(Tok::Minus);
                idx += 1;
            }
            '*' => {
                out.push(Tok::Star);
                idx += 1;
            }
            '/' => {
                out.push(Tok::Slash);
                idx += 1;
            }
            '%' => {
                out.push(Tok::Percent);
                idx += 1;
            }
            '^' => {
                out.push(Tok::Caret);
                idx += 1;
            }
            '|' if chars.get(idx + 1) == Some(&'>') => {
                out.push(Tok::PipeGt);
                idx += 2;
            }
            '|' => {
                out.push(Tok::Pipe);
                idx += 1;
            }
            '&' => {
                out.push(Tok::Amp);
                idx += 1;
            }
            ',' => {
                out.push(Tok::Comma);
                idx += 1;
            }
            ':' => {
                out.push(Tok::Colon);
                idx += 1;
            }
            '=' if chars.get(idx + 1) == Some(&'=') => {
                out.push(Tok::EqEq);
                idx += 2;
            }
            '=' => {
                out.push(Tok::Eq);
                idx += 1;
            }
            '<' => {
                out.push(Tok::Lt);
                idx += 1;
            }
            '>' => {
                out.push(Tok::Gt);
                idx += 1;
            }
            '.' => {
                out.push(Tok::Dot);
                idx += 1;
            }
            '?' => {
                out.push(Tok::Question);
                idx += 1;
            }
            '"' => {
                idx += 1;
                let mut buf = String::new();
                while idx < chars.len() && chars[idx] != '"' {
                    if chars[idx] == '\\' && idx + 1 < chars.len() {
                        idx += 1;
                        buf.push(match chars[idx] {
                            'n' => '\n',
                            't' => '\t',
                            'r' => '\r',
                            '\\' => '\\',
                            '"' => '"',
                            '0' => '\0',
                            other => anyhow::bail!(
                                "unknown string escape `\\{}`",
                                other.escape_default()
                            ),
                        });
                    } else {
                        buf.push(chars[idx]);
                    }
                    idx += 1;
                }
                anyhow::ensure!(idx < chars.len(), "unterminated string");
                idx += 1;
                out.push(Tok::Str(buf));
            }
            chr if chr.is_ascii_digit() => {
                let mut buf = String::new();
                while idx < chars.len() && chars[idx].is_ascii_digit() {
                    buf.push(chars[idx]);
                    idx += 1;
                }
                // A `.` followed by a digit makes this a float (`3.14`); a `.`
                // followed by anything else stays the pipe/projection operator
                // (`3.inc`, `pair.0` is `Int` 3 then `.0`), so the literal ends.
                if chars.get(idx) == Some(&'.')
                    && chars.get(idx + 1).is_some_and(char::is_ascii_digit)
                {
                    buf.push('.');
                    idx += 1;
                    while idx < chars.len() && chars[idx].is_ascii_digit() {
                        buf.push(chars[idx]);
                        idx += 1;
                    }
                    out.push(Tok::Float(buf.parse()?));
                } else {
                    out.push(Tok::Int(buf.parse()?));
                }
            }
            chr if chr.is_alphabetic() || chr == '_' => {
                let mut buf = String::new();
                while idx < chars.len() && (chars[idx].is_alphanumeric() || chars[idx] == '_') {
                    buf.push(chars[idx]);
                    idx += 1;
                }
                out.push(Tok::Ident(buf));
            }
            other => anyhow::bail!("unexpected character {other:?}"),
        }
    }

    out.push(Tok::Eof);
    Ok(out)
}
