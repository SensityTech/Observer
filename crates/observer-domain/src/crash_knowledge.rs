//! The crash knowledge base: what the staff, or another community, found out about a crash, which
//! signatures each entry explains, and the file entries travel in between servers.
//!
//! Every text here was typed by a person or read from someone else's file: the panel shows it as
//! plain text, and a file is read within the limits below before anything of it is kept.

use std::collections::{HashMap, HashSet};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::drops::signature::{MAX_SIGNATURE_BYTES, SignatureForm};
use crate::drops::{CrashForm, DropPlayer};

/// What a knowledge file says it is, in its `format`.
pub const FILE_FORMAT: &str = "observer.crash-knowledge";
/// The file's schema version: raised when an entry's meaning changes, never for a new optional
/// field.
pub const FILE_VERSION: u32 = 1;
/// The largest file read, in bytes.
pub const MAX_FILE_BYTES: usize = 1024 * 1024;
/// The most entries a file may hold.
pub const MAX_FILE_ENTRIES: usize = 1000;
/// The most entries a server keeps of its own.
pub const MAX_NOTES: usize = 5000;
pub const MAX_TITLE_CHARS: usize = 120;
pub const MAX_TEXT_CHARS: usize = 4000;
pub const MAX_FINDING_CHARS: usize = 2000;
pub const MAX_LINKS: usize = 8;
pub const MAX_LINK_CHARS: usize = 512;
pub const MAX_AUTHOR_CHARS: usize = 64;
/// The longest part of a pattern, a resource named included.
pub const MAX_PART_CHARS: usize = 64;
/// The most hex digits of an offset, as the normaliser keeps them.
const MOST_OFFSET_DIGITS: usize = 16;
/// An entry's key: 32 lowercase hex digits, drawn at random when the entry is written.
pub const KEY_CHARS: usize = 32;

/// How sure the writer is of the cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CrashConfidence {
    /// A guess worth checking.
    Suspected,
    /// Seen to hold more than once.
    Likely,
    /// Fixed by what the entry says.
    Confirmed,
}

impl CrashConfidence {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Suspected => "suspected",
            Self::Likely => "likely",
            Self::Confirmed => "confirmed",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Suspected, Self::Likely, Self::Confirmed]
            .into_iter()
            .find(|confidence| confidence.as_str() == name)
    }
}

/// Which signatures an entry explains: one whole signature, or every signature whose parts match
/// all the parts given. A part left out matches anything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
#[ts(export)]
pub struct CrashMatch {
    /// A whole signature as Observer writes it: `hash:GTA5_b3095.exe+1A2B3C`. Alone when given.
    pub signature: Option<String>,
    pub form: Option<CrashForm>,
    /// The crash's code name: `kilo-ohio-lemon`.
    pub label: Option<String>,
    /// The blamed module without the game's build, whatever its case: `GTA5.exe`.
    pub module: Option<String>,
    pub game_build: Option<u32>,
    /// The blamed offset's range, in hex, both ends included.
    pub offset_from: Option<String>,
    pub offset_to: Option<String>,
    /// For a crash while loading an asset: its resource.
    pub resource: Option<String>,
    /// An error code (`ERR_GFX_D3D_INIT`) or a load's exception code (`c0000005`).
    pub code: Option<String>,
}

/// A signature's parts, as the drop pages have them.
#[derive(Debug, Clone, Copy)]
pub struct CrashSubject<'a> {
    pub signature: &'a str,
    pub form: CrashForm,
    pub label: Option<&'a str>,
    pub module: Option<&'a str>,
    pub game_build: Option<u32>,
    pub resource: Option<&'a str>,
}

impl CrashSubject<'_> {
    /// The blamed offset: after the module of a hash, after the name of a symbol.
    fn offset(&self) -> Option<u64> {
        let body = self.body();
        let digits = match self.form {
            CrashForm::Hash => body.rsplit_once('+')?.1,
            CrashForm::Symbol => body.rsplit_once("+0x")?.1,
            _ => return None,
        };
        hex(digits)
    }

    fn code(&self) -> Option<&str> {
        let body = self.body();
        match self.form {
            CrashForm::Error => Some(body),
            CrashForm::Load => Some(body.split_once(':')?.0),
            _ => None,
        }
    }

    fn body(&self) -> &str {
        self.signature
            .split_once(':')
            .map_or(self.signature, |(_, body)| body)
    }
}

impl CrashMatch {
    /// Whether the entry explains this signature.
    pub fn matches(&self, subject: &CrashSubject<'_>) -> bool {
        if let Some(signature) = &self.signature {
            return signature == subject.signature;
        }
        let same = |wanted: &Option<String>, found: Option<&str>| {
            wanted
                .as_deref()
                .is_none_or(|wanted| found.is_some_and(|found| found == wanted))
        };
        let offset = || {
            let Some(found) = subject.offset() else {
                return false;
            };
            let from = self.offset_from.as_deref().and_then(hex).unwrap_or(0);
            let to = self.offset_to.as_deref().and_then(hex).unwrap_or(u64::MAX);
            (from..=to).contains(&found)
        };
        self.form.is_none_or(|form| form == subject.form)
            && same(&self.label, subject.label)
            && self.module.as_deref().is_none_or(|module| {
                subject
                    .module
                    .is_some_and(|found| found.eq_ignore_ascii_case(module))
            })
            && self
                .game_build
                .is_none_or(|build| subject.game_build == Some(build))
            && same(&self.resource, subject.resource)
            && self.code.as_deref().is_none_or(|code| {
                subject
                    .code()
                    .is_some_and(|found| found.eq_ignore_ascii_case(code))
            })
            && (self.offset_from.is_none() && self.offset_to.is_none() || offset())
    }

    /// How narrow the match is: a whole signature first, then the more parts the better. The
    /// panel shows the narrowest entry first.
    pub fn narrowness(&self) -> u32 {
        if self.signature.is_some() {
            return u32::MAX;
        }
        let offset = u32::from(self.offset_from.is_some() || self.offset_to.is_some());
        [
            self.form.is_some(),
            self.label.is_some(),
            self.module.is_some(),
            self.game_build.is_some(),
            self.resource.is_some(),
            self.code.is_some(),
        ]
        .into_iter()
        .map(u32::from)
        .sum::<u32>()
            + offset * 2
    }

    fn check(&self) -> Result<(), CrashNoteProblem> {
        if let Some(signature) = &self.signature {
            let parts = [
                self.form.is_some(),
                self.label.is_some(),
                self.module.is_some(),
                self.game_build.is_some(),
                self.offset_from.is_some(),
                self.offset_to.is_some(),
                self.resource.is_some(),
                self.code.is_some(),
            ];
            let form = signature
                .split_once(':')
                .and_then(|(form, _)| SignatureForm::from_name(form));
            let shaped = form.is_some()
                && signature.len() <= MAX_SIGNATURE_BYTES
                && signature.chars().all(|c| !c.is_control());
            return if !shaped {
                Err(CrashNoteProblem::Signature)
            } else if parts.contains(&true) {
                Err(CrashNoteProblem::SignatureAlone)
            } else {
                Ok(())
            };
        }
        if *self == Self::default() {
            return Err(CrashNoteProblem::NoPart);
        }
        let parts = [&self.label, &self.module, &self.resource, &self.code];
        if !parts.into_iter().flatten().all(|part| {
            !part.is_empty()
                && part.chars().count() <= MAX_PART_CHARS
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
        }) {
            return Err(CrashNoteProblem::Part);
        }
        let bound = |bound: &Option<String>| {
            bound.as_deref().map_or(Ok(None), |digits| {
                let digits = digits.strip_prefix("0x").unwrap_or(digits);
                if digits.len() > MOST_OFFSET_DIGITS {
                    return Err(CrashNoteProblem::Offset);
                }
                hex(digits).map(Some).ok_or(CrashNoteProblem::Offset)
            })
        };
        match (bound(&self.offset_from)?, bound(&self.offset_to)?) {
            (Some(from), Some(to)) if from > to => Err(CrashNoteProblem::Offset),
            _ => Ok(()),
        }
    }
}

fn hex(digits: &str) -> Option<u64> {
    let digits = digits.strip_prefix("0x").unwrap_or(digits);
    if digits.is_empty() || digits.len() > MOST_OFFSET_DIGITS {
        return None;
    }
    u64::from_str_radix(digits, 16).ok()
}

/// What an entry says: `POST` and `PUT` of the base, and the `note` of a file's entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CrashNoteFields {
    #[serde(rename = "match")]
    pub matcher: CrashMatch,
    pub title: String,
    /// What makes the game crash, as far as the writer knows.
    pub cause: String,
    /// What a player can do.
    pub player_fix: String,
    /// What the server's staff can do.
    pub server_fix: String,
    /// The resource the entry blames, when one is.
    pub resource: Option<String>,
    /// Where to read more: a FiveM source file, a Cfx.re page or forum thread. `http` or `https`.
    pub links: Vec<String>,
    pub confidence: CrashConfidence,
}

/// Why an entry is refused: the API's `params.problem`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CrashNoteProblem {
    /// No title, or a longer one than allowed.
    Title,
    /// None of the cause and the two fixes, or one longer than allowed.
    Text,
    /// More links than allowed, or one that is not a plain `http` or `https` address.
    Link,
    /// A whole signature that is not one Observer writes.
    Signature,
    /// A whole signature, with other parts beside it.
    SignatureAlone,
    /// No part at all: the entry would explain every crash.
    NoPart,
    /// A code name, module, resource or code with more than letters, digits, `_`, `.` and `-`.
    Part,
    /// An offset that is not hex, or a range that ends before it starts.
    Offset,
    /// An author's name empty or longer than allowed.
    Author,
    /// A key that is not 32 lowercase hex digits.
    Key,
    /// A file's entry that is not shaped as one.
    Shape,
}

impl CrashNoteProblem {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Text => "text",
            Self::Link => "link",
            Self::Signature => "signature",
            Self::SignatureAlone => "signatureAlone",
            Self::NoPart => "noPart",
            Self::Part => "part",
            Self::Offset => "offset",
            Self::Author => "author",
            Self::Key => "key",
            Self::Shape => "shape",
        }
    }
}

impl CrashNoteFields {
    /// The entry with its texts' outer whitespace taken off, or why it is refused.
    pub fn checked(mut self) -> Result<Self, CrashNoteProblem> {
        trim_in_place(&mut self.title);
        for text in [&mut self.cause, &mut self.player_fix, &mut self.server_fix] {
            trim_in_place(text);
        }
        self.resource = self
            .resource
            .map(|resource| resource.trim().to_owned())
            .filter(|resource| !resource.is_empty());
        self.links = self
            .links
            .into_iter()
            .map(|link| link.trim().to_owned())
            .filter(|link| !link.is_empty())
            .collect();
        if self.title.is_empty() || self.title.chars().count() > MAX_TITLE_CHARS || !one_line(&self.title) {
            return Err(CrashNoteProblem::Title);
        }
        let texts = [&self.cause, &self.player_fix, &self.server_fix];
        if texts.iter().all(|text| text.is_empty())
            || texts
                .iter()
                .any(|text| text.chars().count() > MAX_TEXT_CHARS || !written(text))
        {
            return Err(CrashNoteProblem::Text);
        }
        if self.links.len() > MAX_LINKS || !self.links.iter().all(|link| plain_link(link)) {
            return Err(CrashNoteProblem::Link);
        }
        if self
            .resource
            .as_ref()
            .is_some_and(|resource| resource.chars().count() > MAX_PART_CHARS || !one_line(resource))
        {
            return Err(CrashNoteProblem::Part);
        }
        self.matcher.check()?;
        Ok(self)
    }
}

fn trim_in_place(text: &mut String) {
    text.truncate(text.trim_end().len());
    let start = text.len() - text.trim_start().len();
    text.drain(..start);
}

/// Text a person typed: lines and tabs, no other control character.
fn written(text: &str) -> bool {
    text.chars().all(|c| !c.is_control() || matches!(c, '\n' | '\t'))
}

fn one_line(text: &str) -> bool {
    text.chars().all(|c| !c.is_control())
}

/// An `http` or `https` address with a host, and nothing a browser would read otherwise.
fn plain_link(link: &str) -> bool {
    let lower = link.to_ascii_lowercase();
    let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    link.chars().count() <= MAX_LINK_CHARS
        && !host.is_empty()
        && !host.contains('@')
        && link
            .chars()
            .all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '<' | '>' | '\\' | '`'))
}

/// A random key, from 16 random bytes.
pub fn key_from(bytes: [u8; 16]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(KEY_CHARS), |mut key, byte| {
            let _ = write!(key, "{byte:02x}");
            key
        })
}

pub fn is_key(key: &str) -> bool {
    key.len() == KEY_CHARS && key.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Where an entry comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CrashNoteOrigin {
    /// Shipped inside Observer, with a source: read only.
    Shipped,
    /// Written by this server's staff.
    Server,
    /// Read from a file someone shared.
    Imported,
}

impl CrashNoteOrigin {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Shipped => "shipped",
            Self::Server => "server",
            Self::Imported => "imported",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Shipped, Self::Server, Self::Imported]
            .into_iter()
            .find(|origin| origin.as_str() == name)
    }
}

/// An entry of the base, as the panel reads it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CrashNote {
    /// `None` for a shipped entry, which is not stored.
    pub id: Option<i64>,
    pub key: String,
    pub origin: CrashNoteOrigin,
    pub note: CrashNoteFields,
    /// Who wrote it: a member of the staff, or the name a file gave.
    pub author: String,
    #[ts(as = "String")]
    pub written: Timestamp,
    /// Who changed it last here, and when.
    pub edited_by: Option<String>,
    #[ts(as = "Option<String>")]
    pub edited: Option<Timestamp>,
    /// What an edit sends back, so that two edits never overwrite each other.
    pub version: i64,
    pub findings: i64,
}

/// `GET /servers/default/crash-knowledge`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CrashKnowledge {
    /// The narrowest first.
    pub notes: Vec<CrashNote>,
}

/// A player's crash the staff looked into, and what they found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CrashFinding {
    pub id: i64,
    /// `None` when no player was named.
    pub player: Option<DropPlayer>,
    pub text: String,
    pub by: String,
    #[ts(as = "String")]
    pub at: Timestamp,
}

/// `GET /servers/default/crash-knowledge/{id}/findings`: newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CrashFindings {
    pub findings: Vec<CrashFinding>,
}

/// `POST /servers/default/crash-knowledge/{id}/findings`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CrashFindingRequest {
    /// The player's profile, which needs `PLAYERS_VIEW`.
    pub player: Option<i64>,
    pub text: String,
}

impl CrashFindingRequest {
    pub fn checked(mut self) -> Option<Self> {
        trim_in_place(&mut self.text);
        (!self.text.is_empty() && self.text.chars().count() <= MAX_FINDING_CHARS && written(&self.text))
            .then_some(self)
    }
}

/// `PUT /servers/default/crash-knowledge/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CrashNoteEdit {
    pub version: i64,
    pub note: CrashNoteFields,
}

/// Which entries explain each signature of a range, and how much of the range's crashes they
/// explain.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CrashExplanations {
    pub crashes: i64,
    /// The crashes whose signature at least one entry explains.
    pub explained: i64,
    /// The signatures the viewer sees that an entry explains.
    pub signatures: Vec<SignatureNotes>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SignatureNotes {
    pub signature: i64,
    /// The entries' keys, the narrowest first.
    pub notes: Vec<String>,
}

/// The keys of the entries that explain `subject`, the narrowest first.
pub fn explain<'a>(notes: &'a [CrashNote], subject: &CrashSubject<'_>) -> Vec<&'a CrashNote> {
    let mut found: Vec<&CrashNote> = notes
        .iter()
        .filter(|note| note.note.matcher.matches(subject))
        .collect();
    found.sort_by_key(|note| std::cmp::Reverse(note.note.matcher.narrowness()));
    found
}

/// A knowledge file, as `GET …/export` writes it and an import reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct KnowledgeFile {
    /// Always `observer.crash-knowledge`.
    pub format: String,
    pub version: u32,
    #[ts(as = "Option<String>")]
    pub exported: Option<Timestamp>,
    pub entries: Vec<KnowledgeFileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct KnowledgeFileEntry {
    /// The same on every server the entry travels to.
    pub key: String,
    pub author: String,
    #[ts(as = "String")]
    pub written: Timestamp,
    #[ts(as = "Option<String>")]
    pub updated: Option<Timestamp>,
    pub note: CrashNoteFields,
}

impl KnowledgeFileEntry {
    fn checked(mut self) -> Result<Self, CrashNoteProblem> {
        if !is_key(&self.key) {
            return Err(CrashNoteProblem::Key);
        }
        trim_in_place(&mut self.author);
        if self.author.is_empty() || self.author.chars().count() > MAX_AUTHOR_CHARS || !one_line(&self.author)
        {
            return Err(CrashNoteProblem::Author);
        }
        self.note = self.note.checked()?;
        Ok(self)
    }
}

/// Why a whole file is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KnowledgeFileProblem {
    TooLarge,
    /// Not JSON, or not shaped as a knowledge file.
    Unreadable,
    /// Another `format`, or a `version` this Observer does not know.
    Format,
    TooManyEntries,
}

impl KnowledgeFileProblem {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TooLarge => "tooLarge",
            Self::Unreadable => "unreadable",
            Self::Format => "format",
            Self::TooManyEntries => "tooManyEntries",
        }
    }
}

/// An entry of a file that was left out, by its place in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SkippedKnowledgeEntry {
    pub index: u32,
    /// `None` for a key the file gives twice.
    pub problem: Option<CrashNoteProblem>,
}

/// A file read within its limits: the entries kept and those left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadFile {
    pub entries: Vec<KnowledgeFileEntry>,
    pub skipped: Vec<SkippedKnowledgeEntry>,
}

/// What a file is read as first: its entries are read one by one, so that one bad entry leaves
/// out only itself.
#[derive(Deserialize)]
struct FileHead {
    format: String,
    version: u32,
    entries: Vec<serde_json::Value>,
}

pub fn read_file(bytes: &[u8]) -> Result<ReadFile, KnowledgeFileProblem> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(KnowledgeFileProblem::TooLarge);
    }
    let head: FileHead = serde_json::from_slice(bytes).map_err(|_| KnowledgeFileProblem::Unreadable)?;
    if head.format != FILE_FORMAT || head.version != FILE_VERSION {
        return Err(KnowledgeFileProblem::Format);
    }
    if head.entries.len() > MAX_FILE_ENTRIES {
        return Err(KnowledgeFileProblem::TooManyEntries);
    }
    let mut seen = HashSet::new();
    let mut read = ReadFile {
        entries: Vec::new(),
        skipped: Vec::new(),
    };
    for (index, value) in head.entries.into_iter().enumerate() {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        let entry = serde_json::from_value::<KnowledgeFileEntry>(value)
            .map_err(|_| CrashNoteProblem::Shape)
            .and_then(KnowledgeFileEntry::checked);
        match entry {
            Ok(entry) if seen.insert(entry.key.clone()) => read.entries.push(entry),
            Ok(_) => read.skipped.push(SkippedKnowledgeEntry { index, problem: None }),
            Err(problem) => read.skipped.push(SkippedKnowledgeEntry {
                index,
                problem: Some(problem),
            }),
        }
    }
    Ok(read)
}

/// What an import would do with a file's entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    /// Nothing like it here: it is added.
    New,
    /// Already here, word for word.
    Same,
    /// Here with other words, or another entry here matches the same signatures: kept as it is
    /// unless the staff takes the file's.
    Conflict { with: usize },
}

/// Where each of a file's entries lands among the server's own, by key then by match.
pub fn plan_import(own: &[CrashNote], entries: &[KnowledgeFileEntry]) -> Vec<Landing> {
    let by_key: HashMap<&str, usize> = own
        .iter()
        .enumerate()
        .map(|(at, note)| (note.key.as_str(), at))
        .collect();
    let by_match: HashMap<&CrashMatch, usize> = own
        .iter()
        .enumerate()
        .map(|(at, note)| (&note.note.matcher, at))
        .collect();
    entries
        .iter()
        .map(|entry| {
            if let Some(&at) = by_key.get(entry.key.as_str()) {
                return if own[at].note == entry.note {
                    Landing::Same
                } else {
                    Landing::Conflict { with: at }
                };
            }
            by_match
                .get(&entry.note.matcher)
                .map_or(Landing::New, |&at| Landing::Conflict { with: at })
        })
        .collect()
}

/// `POST …/import/preview`: what an import of the file would do, before anything is written.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeImportPreview {
    pub new: Vec<KnowledgeFileEntry>,
    pub same: u32,
    pub conflicts: Vec<KnowledgeImportConflict>,
    pub skipped: Vec<SkippedKnowledgeEntry>,
}

/// A file's entry beside the server's own it would replace.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeImportConflict {
    pub theirs: KnowledgeFileEntry,
    pub mine: CrashNote,
}

/// `POST …/import`: the file again, and the keys of the conflicting entries the staff takes from
/// it. Every other conflict keeps the server's own entry.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct KnowledgeImportRequest {
    #[ts(type = "unknown")]
    pub file: serde_json::Value,
    pub take: Vec<String>,
}

/// What an import did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnowledgeImportOutcome {
    pub added: u32,
    pub replaced: u32,
    pub kept: u32,
    pub same: u32,
    pub skipped: u32,
}

#[cfg(test)]
mod tests;
