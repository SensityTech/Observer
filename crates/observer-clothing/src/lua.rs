//! A check of Lua text for what a template most often breaks: every string, long string and
//! comment closed, every bracket closed by its own kind, and every block closed by its keyword
//! (`end`, or `until` for `repeat`). It reads Lua 5.4's tokens; it is not a parser, and a file it
//! passes can still fail to load.

/// The line and the reason of the first fault found.
pub type Fault = (u32, String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Bracket(u8),
    /// `function`, `do`, `then` blocks close with `end`; `repeat` with `until`.
    Block(&'static str),
}

fn closer(open: u8) -> u8 {
    match open {
        b'(' => b')',
        b'[' => b']',
        _ => b'}',
    }
}

/// The length of a long bracket's level at `at` (`[[`, `[=[`…), if one starts there.
fn long_bracket(bytes: &[u8], at: usize) -> Option<usize> {
    if bytes.get(at) != Some(&b'[') {
        return None;
    }
    let level = bytes[at + 1..].iter().take_while(|byte| **byte == b'=').count();
    (bytes.get(at + 1 + level) == Some(&b'[')).then_some(level)
}

fn skip_long(bytes: &[u8], from: usize, level: usize, line: &mut u32) -> Option<usize> {
    let mut at = from;
    while at < bytes.len() {
        if bytes[at] == b'\n' {
            *line += 1;
        }
        if bytes[at] == b']'
            && bytes[at + 1..].iter().take(level).all(|byte| *byte == b'=')
            && bytes.get(at + 1 + level) == Some(&b']')
        {
            return Some(at + 2 + level);
        }
        at += 1;
    }
    None
}

pub fn check(text: &str) -> Result<(), Fault> {
    let bytes = text.as_bytes();
    let mut stack: Vec<(Open, u32)> = Vec::new();
    let mut line = 1_u32;
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        match byte {
            b'\n' => {
                line += 1;
                at += 1;
            }
            b'-' if bytes.get(at + 1) == Some(&b'-') => {
                let start = line;
                if let Some(level) = long_bracket(bytes, at + 2) {
                    at = skip_long(bytes, at + 4 + level, level, &mut line)
                        .ok_or((start, "a long comment is never closed".to_owned()))?;
                } else {
                    while at < bytes.len() && bytes[at] != b'\n' {
                        at += 1;
                    }
                }
            }
            b'"' | b'\'' => {
                let start = line;
                at += 1;
                loop {
                    match bytes.get(at) {
                        None | Some(b'\n') => return Err((start, "a string is never closed".to_owned())),
                        Some(b'\\') => at += 2,
                        Some(quote) if *quote == byte => break,
                        Some(_) => at += 1,
                    }
                }
                at += 1;
            }
            b'[' if long_bracket(bytes, at).is_some() => {
                let level = long_bracket(bytes, at).unwrap_or(0);
                let start = line;
                at = skip_long(bytes, at + 2 + level, level, &mut line)
                    .ok_or((start, "a long string is never closed".to_owned()))?;
            }
            b'(' | b'[' | b'{' => {
                stack.push((Open::Bracket(byte), line));
                at += 1;
            }
            b')' | b']' | b'}' => {
                match stack.pop() {
                    Some((Open::Bracket(open), _)) if closer(open) == byte => {}
                    Some((_, opened)) => {
                        return Err((
                            line,
                            format!(
                                "`{}` closes what line {opened} opened otherwise",
                                char::from(byte)
                            ),
                        ));
                    }
                    None => return Err((line, format!("`{}` closes nothing", char::from(byte)))),
                }
                at += 1;
            }
            _ if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = at;
                while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                    at += 1;
                }
                // A name after `.` or `:` is a field, never a keyword.
                let field = start > 0 && matches!(bytes[start - 1], b'.' | b':');
                if !field {
                    keyword(&text[start..at], line, &mut stack)?;
                }
            }
            _ => at += 1,
        }
    }
    match stack.pop() {
        None => Ok(()),
        Some((Open::Bracket(open), opened)) => {
            Err((opened, format!("`{}` is never closed", char::from(open))))
        }
        Some((Open::Block(word), opened)) => Err((opened, format!("this block is never closed by `{word}`"))),
    }
}

fn keyword(word: &str, line: u32, stack: &mut Vec<(Open, u32)>) -> Result<(), Fault> {
    match word {
        "function" | "if" | "do" => {
            // `while … do` and `for … do` open one block, at their `do`.
            if word == "do" && matches!(stack.last(), Some((Open::Block("do"), _))) {
                stack.pop();
            }
            stack.push((Open::Block("end"), line));
        }
        "while" | "for" => stack.push((Open::Block("do"), line)),
        "repeat" => stack.push((Open::Block("until"), line)),
        "end" | "until" => match stack.pop() {
            Some((Open::Block(closing), _)) if closing == word => {}
            Some((_, opened)) => {
                return Err((
                    line,
                    format!("`{word}` closes what line {opened} opened otherwise"),
                ));
            }
            None => return Err((line, format!("`{word}` closes nothing"))),
        },
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_lua_passes_and_a_broken_one_says_where() {
        let good = "local t = { [1] = 'a', b = \"c\" } -- note\nfor k, v in pairs(t) do\n  if v then print(v) end\nend\n--[[ long\ncomment ]]\nlocal s = [==[ ] ]==]\nrepeat local x = 1 until x\n";
        assert_eq!(check(good), Ok(()));
        assert_eq!(
            check("local t = {\n  a = 1,\n"),
            Err((1, "`{` is never closed".to_owned()))
        );
        assert_eq!(
            check("if x then\nprint('a)\nend"),
            Err((2, "a string is never closed".to_owned()))
        );
        assert!(check("function f()\nreturn 1\n").is_err());
        assert_eq!(check("t.end = 1\nlocal x = t:end()"), Ok(()));
    }
}
