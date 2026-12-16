//! The output formats: templates the build renders into the resource from its plan, so that the
//! server's scripts read the clothing in the shape they expect. Two come with every project:
//! `clothes_hidden_indexes.lua`, rendered as Vestium writes it, and `clothes_dump.json`, Vestium's
//! dump. Owners change them or add their own.
//!
//! The engine is `minijinja` with no loader: a template reaches no file, no network and no other
//! template, and its work is metered, so that a loop that never ends stops.

use minijinja::syntax::SyntaxConfig;
use minijinja::value::Serde;
use minijinja::{Environment, UndefinedBehavior, Value};
use serde::Serialize;

use observer_domain::clothing::{FormatLanguage, OutputFormat};

use crate::hidden::{self, HiddenIndex};
use crate::plan::BuildPlan;

/// The steps a render may take: far more than the largest pack needs.
const FUEL: u64 = 50_000_000;
/// The longest output a render may give.
pub const MAX_OUTPUT: usize = 64 * 1024 * 1024;

pub const HIDDEN_INDEXES: &str = "clothes_hidden_indexes.lua";
pub const DUMP: &str = "clothes_dump.json";

const HIDDEN_TEMPLATE: &str = include_str!("formats/clothes_hidden_indexes.lua.j2");
const DUMP_TEMPLATE: &str = "{{ dump_json }}";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    #[error("line {line}: {message}")]
    Template { line: u32, message: String },
    #[error("the output is {0} bytes, past the limit")]
    TooLong(usize),
    #[error("line {line}: {message}")]
    Invalid { line: u32, message: String },
}

impl FormatError {
    pub fn line(&self) -> Option<u32> {
        match self {
            Self::Template { line, .. } | Self::Invalid { line, .. } => Some(*line),
            Self::TooLong(_) => None,
        }
    }
}

/// The two formats every project starts with.
pub fn defaults() -> Vec<OutputFormat> {
    vec![
        OutputFormat {
            name: "hiddenIndexes".to_owned(),
            file: HIDDEN_INDEXES.to_owned(),
            language: FormatLanguage::Lua,
            template: HIDDEN_TEMPLATE.to_owned(),
            enabled: true,
        },
        OutputFormat {
            name: "dump".to_owned(),
            file: DUMP.to_owned(),
            language: FormatLanguage::Json,
            template: DUMP_TEMPLATE.to_owned(),
            enabled: true,
        },
    ]
}

/// The formats a project renders: its own, or the defaults when it never changed them.
pub fn of(formats: Option<&Vec<OutputFormat>>) -> Vec<OutputFormat> {
    formats.cloned().unwrap_or_else(defaults)
}

/// Files a format may not take: the ones the build writes itself.
const RESERVED: [&str; 2] = ["fxmanifest.lua", crate::exports::SCRIPT];

/// A format's file: a plain name or a path of plain names inside the resource, outside `stream/`.
pub fn valid_file(file: &str) -> bool {
    let parts: Vec<&str> = file.split('/').collect();
    let plain = |part: &&str| {
        !part.is_empty()
            && *part != "."
            && *part != ".."
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    };
    file.len() <= 128
        && parts.iter().all(plain)
        && parts
            .first()
            .is_some_and(|first| !first.eq_ignore_ascii_case("stream"))
        && !RESERVED
            .iter()
            .any(|reserved| file.eq_ignore_ascii_case(reserved))
}

#[derive(Serialize)]
struct Index {
    index: u16,
    replaceable: bool,
}

#[derive(Serialize)]
struct HiddenSlot {
    id: u8,
    comment: String,
    indices: Vec<Index>,
}

#[derive(Serialize)]
struct HiddenBranch {
    name: &'static str,
    slots: Vec<HiddenSlot>,
}

#[derive(Serialize)]
struct HiddenCollection {
    name: String,
    lua_key: String,
    branches: Vec<HiddenBranch>,
}

#[derive(Serialize)]
struct HiddenGender {
    gender: &'static str,
    sex_enum: &'static str,
    collections: Vec<HiddenCollection>,
}

fn hidden_tree(entries: &[HiddenIndex]) -> Vec<HiddenGender> {
    hidden::table(entries)
        .into_iter()
        .map(|(gender, collections)| HiddenGender {
            gender: gender.as_str(),
            sex_enum: hidden::gender_enum(gender),
            collections: collections
                .into_iter()
                .map(|(name, kinds)| HiddenCollection {
                    lua_key: hidden::lua_key(&name),
                    name,
                    branches: kinds
                        .into_iter()
                        .map(|(kind, slots)| HiddenBranch {
                            name: match kind {
                                observer_domain::clothing::SlotKind::Component => "components",
                                observer_domain::clothing::SlotKind::Prop => "props",
                            },
                            slots: slots
                                .into_iter()
                                .map(|(id, indices)| HiddenSlot {
                                    id,
                                    comment: hidden::slot_comment(kind, id),
                                    indices: indices
                                        .into_iter()
                                        .map(|(index, replaceable)| Index { index, replaceable })
                                        .collect(),
                                })
                                .collect(),
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

/// What a template reads: the resource, its packs, each gender's collections with every place, the
/// places a shop must not offer, and Vestium's dump as text.
pub fn context(plan: &BuildPlan) -> Value {
    let dump_json = crate::dump::clothes_dump(plan);
    let dump: serde_json::Value = serde_json::from_str(&dump_json).unwrap_or_default();
    let hidden = hidden::hidden_indexes(&plan.genders);
    Value::from(Serde(serde_json::json!({
        "resource": plan.resource,
        "packs": dump.get("packs").cloned().unwrap_or_default(),
        "genders": dump.get("genders").cloned().unwrap_or_default(),
        "hidden": hidden_tree(&hidden),
        "dump_json": dump_json,
    })))
}

fn environment() -> Result<Environment<'static>, minijinja::Error> {
    let mut environment = Environment::new();
    environment.set_undefined_behavior(UndefinedBehavior::Strict);
    environment.set_fuel(Some(FUEL));
    environment.set_syntax(
        SyntaxConfig::builder()
            .keep_trailing_newline(true)
            // A line that holds only a block tag leaves nothing behind it, as most Jinja users expect.
            .trim_blocks(true)
            .lstrip_blocks(true)
            .build()?,
    );
    Ok(environment)
}

fn template_error(error: &minijinja::Error) -> FormatError {
    FormatError::Template {
        line: u32::try_from(error.line().unwrap_or(0)).unwrap_or(0),
        message: error
            .detail()
            .map_or_else(|| error.kind().to_string(), str::to_owned),
    }
}

/// Renders a format, then checks the output is valid for its language.
pub fn render(format: &OutputFormat, context: &Value) -> Result<String, FormatError> {
    let environment = environment().map_err(|error| template_error(&error))?;
    let template = environment
        .template_from_str(&format.template)
        .map_err(|error| template_error(&error))?;
    let output = template.render(context).map_err(|error| template_error(&error))?;
    if output.len() > MAX_OUTPUT {
        return Err(FormatError::TooLong(output.len()));
    }
    validate(format.language, &output)?;
    Ok(output)
}

pub fn validate(language: FormatLanguage, text: &str) -> Result<(), FormatError> {
    match language {
        FormatLanguage::Json => serde_json::from_str::<serde_json::Value>(text)
            .map(drop)
            .map_err(|error| FormatError::Invalid {
                line: u32::try_from(error.line()).unwrap_or(0),
                message: error.to_string(),
            }),
        FormatLanguage::Lua => {
            crate::lua::check(text).map_err(|(line, message)| FormatError::Invalid { line, message })
        }
        FormatLanguage::Text => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(template: &str) -> OutputFormat {
        OutputFormat {
            name: "shop".to_owned(),
            file: "shop.txt".to_owned(),
            language: FormatLanguage::Text,
            template: template.to_owned(),
            enabled: true,
        }
    }

    #[test]
    fn a_template_that_divides_by_zero_fails_with_its_line() {
        let context = Value::from(Serde(serde_json::json!({ "resource": "clothes" })));

        for template in [
            "{{ resource }}\n{{ 5 is divisibleby 0 }}",
            "{{ resource }}\n{{ 1 / 0 }}",
        ] {
            let error = render(&text(template), &context).unwrap_err();
            assert_eq!(error.line(), Some(2), "{template}: {error}");
        }
    }
}
