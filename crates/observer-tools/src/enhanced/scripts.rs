//! What a Lua or JavaScript script calls that changes on Enhanced, read from its text without running
//! it: names are found as identifiers outside comments, so a call through a variable or a string
//! (`Citizen.InvokeNative`) is missed, and a name in a string is taken.

use std::collections::BTreeMap;

use crate::resources::ends_with_ignoring_case;

/// A call the report looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Token {
    /// A key-value native (`SetResourceKvp`, `GetResourceKvpString`, `StartFindKvp`…).
    Kvp,
    /// A `Mumble…` native.
    Mumble,
    /// `RegisterNUICallback`, `RegisterNuiCallback` or `RegisterNuiCallbackType`.
    NuiCallback,
    /// `RegisterResourceBuildTaskFactory`, which makes the resource a builder.
    Builder,
    /// A native cfx-server says is deprecated and has no effect.
    Deprecated,
}

/// Where a token is first found in a file, and how often.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub line: u32,
    pub count: u32,
    /// The name as written where it is first found.
    pub name: String,
}

/// The natives cfx-server reported as deprecated with no effect, as its log words it on 2026-12-04:
/// `SetPlayerCullingRadius is deprecated and has no effect. Use SetEntityDistanceCullingRadius on
/// entities instead.`
pub const DEPRECATED: [&str; 1] = ["SetPlayerCullingRadius"];

/// How a file's comments are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Lua,
    JavaScript,
}

impl Language {
    /// The language FiveM runs a script file in, by its extension.
    pub fn of(path: &str) -> Option<Self> {
        if ends_with_ignoring_case(path, ".lua") {
            Some(Self::Lua)
        } else if ends_with_ignoring_case(path, ".js") {
            Some(Self::JavaScript)
        } else {
            None
        }
    }
}

/// The tokens `text` holds, each with its first line and count.
pub fn scan(text: &str, language: Language) -> BTreeMap<Token, Hit> {
    let mut hits: BTreeMap<Token, Hit> = BTreeMap::new();
    let mut comments = Comments::new(language);
    for (index, line) in text.lines().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        for name in identifiers(&comments.code(line)) {
            let Some(token) = token(name) else { continue };
            hits.entry(token)
                .and_modify(|hit| hit.count = hit.count.saturating_add(1))
                .or_insert_with(|| Hit {
                    line: number,
                    count: 1,
                    name: name.to_owned(),
                });
        }
    }
    hits
}

fn token(name: &str) -> Option<Token> {
    if name.contains("ResourceKvp") || matches!(name, "StartFindKvp" | "FindKvp" | "EndFindKvp") {
        return Some(Token::Kvp);
    }
    if name
        .strip_prefix("Mumble")
        .and_then(|rest| rest.chars().next())
        .is_some_and(|next| next.is_ascii_uppercase())
    {
        return Some(Token::Mumble);
    }
    if name.len() >= "RegisterNuiCallback".len()
        && name.as_bytes()[.."RegisterNuiCallback".len()].eq_ignore_ascii_case(b"RegisterNuiCallback")
    {
        return Some(Token::NuiCallback);
    }
    if name == "RegisterResourceBuildTaskFactory" {
        return Some(Token::Builder);
    }
    DEPRECATED.contains(&name).then_some(Token::Deprecated)
}

/// The identifiers of a line of code.
fn identifiers(code: &str) -> impl Iterator<Item = &str> {
    let bytes = code.as_bytes();
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < bytes.len() {
            let start = at;
            if bytes[at].is_ascii_alphabetic() || bytes[at] == b'_' {
                while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                    at += 1;
                }
                return Some(&code[start..at]);
            }
            if bytes[at].is_ascii_digit() {
                while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
                    at += 1;
                }
                continue;
            }
            at += 1;
        }
        None
    })
}

/// Strips comments line by line, carrying a block comment over line ends.
struct Comments {
    language: Language,
    /// The text that closes the block comment open, if one is.
    open: Option<String>,
}

impl Comments {
    fn new(language: Language) -> Self {
        Self { language, open: None }
    }

    /// The code of `line`, comments replaced by a space.
    fn code(&mut self, line: &str) -> String {
        let mut code = String::with_capacity(line.len());
        let mut rest = line;
        loop {
            if let Some(close) = &self.open {
                let Some(at) = rest.find(close.as_str()) else {
                    return code;
                };
                rest = &rest[at + close.len()..];
                self.open = None;
                code.push(' ');
            }
            let Some((at, opener)) = self.next_comment(rest) else {
                code.push_str(rest);
                return code;
            };
            code.push_str(&rest[..at]);
            code.push(' ');
            match opener {
                Opener::Line => return code,
                Opener::Block { length, close } => {
                    rest = &rest[at + length..];
                    self.open = Some(close);
                }
            }
        }
    }

    fn next_comment(&self, text: &str) -> Option<(usize, Opener)> {
        match self.language {
            Language::Lua => {
                let at = text.find("--")?;
                Some((at, lua_block(&text[at + 2..]).unwrap_or(Opener::Line)))
            }
            Language::JavaScript => {
                let line = text.find("//");
                let block = text.find("/*");
                match (line, block) {
                    (Some(line), Some(block)) if block < line => Some((
                        block,
                        Opener::Block {
                            length: 2,
                            close: "*/".to_owned(),
                        },
                    )),
                    (None, Some(block)) => Some((
                        block,
                        Opener::Block {
                            length: 2,
                            close: "*/".to_owned(),
                        },
                    )),
                    (Some(line), _) => Some((line, Opener::Line)),
                    (None, None) => None,
                }
            }
        }
    }
}

enum Opener {
    Line,
    /// `length` bytes from the comment's start open it, `close` ends it.
    Block {
        length: usize,
        close: String,
    },
}

/// After `--`, a long bracket (`[[`, `[==[`) opens a block comment that its matching `]]` closes.
fn lua_block(after: &str) -> Option<Opener> {
    let rest = after.strip_prefix('[')?;
    let level = rest.bytes().take_while(|&byte| byte == b'=').count();
    rest[level..].starts_with('[').then(|| Opener::Block {
        length: 2 + 1 + level + 1,
        close: format!("]{}]", "=".repeat(level)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str, language: Language) -> Vec<(Token, u32, u32, String)> {
        scan(text, language)
            .into_iter()
            .map(|(token, hit)| (token, hit.line, hit.count, hit.name))
            .collect()
    }

    #[test]
    fn key_value_natives_are_found_with_their_first_line_and_count() {
        let text = "local a = 1\nSetResourceKvp('a', 'b')\nlocal v = GetResourceKvpString('a')\n";
        assert_eq!(
            tokens(text, Language::Lua),
            [(Token::Kvp, 2, 2, "SetResourceKvp".to_owned())]
        );
    }

    #[test]
    fn find_kvp_natives_count_as_key_value_calls() {
        let text = "const h = StartFindKvp('x');\nFindKvp(h);\nEndFindKvp(h);\n";
        assert_eq!(
            tokens(text, Language::JavaScript),
            [(Token::Kvp, 1, 3, "StartFindKvp".to_owned())]
        );
    }

    #[test]
    fn mumble_natives_need_an_upper_case_letter_after_the_prefix() {
        let text = "MumbleSetVoiceTarget(1)\nlocal mumbled = true\nMumbleIsConnected()\n";
        assert_eq!(
            tokens(text, Language::Lua),
            [(Token::Mumble, 1, 2, "MumbleSetVoiceTarget".to_owned())]
        );
    }

    #[test]
    fn every_spelling_of_the_nui_callback_registration_is_found() {
        let text = "RegisterNUICallback('a', f)\nRegisterNuiCallback('b', f)\nRegisterNuiCallbackType('c')\n";
        assert_eq!(
            tokens(text, Language::Lua),
            [(Token::NuiCallback, 1, 3, "RegisterNUICallback".to_owned())]
        );
    }

    #[test]
    fn a_builder_and_a_deprecated_native_are_found() {
        let text =
            "RegisterResourceBuildTaskFactory('yarn', () => task);\nSetPlayerCullingRadius(id, 0.0);\n";
        assert_eq!(
            tokens(text, Language::JavaScript),
            [
                (
                    Token::Builder,
                    1,
                    1,
                    "RegisterResourceBuildTaskFactory".to_owned()
                ),
                (Token::Deprecated, 2, 1, "SetPlayerCullingRadius".to_owned()),
            ]
        );
    }

    #[test]
    fn a_name_inside_a_longer_identifier_is_not_a_call() {
        let text = "local MySetPlayerCullingRadiusHelper = 1\nRegisterResourceBuildTaskFactoryX()\n";
        assert_eq!(tokens(text, Language::Lua), []);
    }

    #[test]
    fn lua_line_and_block_comments_are_skipped() {
        let text = "-- SetResourceKvp('a')\n--[[ MumbleSetVoiceTarget(1)\nRegisterNUICallback('x')\n]] FindKvp(h)\n--[==[ a ]] SetPlayerCullingRadius ]==] RegisterNUICallback('y')\n";
        assert_eq!(
            tokens(text, Language::Lua),
            [
                (Token::Kvp, 4, 1, "FindKvp".to_owned()),
                (Token::NuiCallback, 5, 1, "RegisterNUICallback".to_owned()),
            ]
        );
    }

    #[test]
    fn javascript_comments_are_skipped_and_lua_dashes_are_code_there() {
        let text =
            "i--; FindKvp(h); // SetResourceKvp\n/* MumbleSetVoiceTarget\n*/ RegisterNuiCallbackType('a')\n";
        assert_eq!(
            tokens(text, Language::JavaScript),
            [
                (Token::Kvp, 1, 1, "FindKvp".to_owned()),
                (Token::NuiCallback, 3, 1, "RegisterNuiCallbackType".to_owned()),
            ]
        );
    }

    #[test]
    fn script_languages_follow_the_extension_ignoring_case() {
        assert_eq!(Language::of("client/main.LUA"), Some(Language::Lua));
        assert_eq!(Language::of("dist/server.js"), Some(Language::JavaScript));
        assert_eq!(Language::of("Client.net.dll"), None);
    }
}
