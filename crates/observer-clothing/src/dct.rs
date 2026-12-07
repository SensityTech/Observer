//! DurtyClothTool's `.dctpackage`, read as Vestium reads it (`dctPackage.ts`): a MessagePack
//! document, compressed in LZ4 blocks the way MessagePack-CSharp writes them, whose garments name
//! their files by id in `AppearanceItemsData`. Its garments are added at the end of their slots: a
//! package is a bag of garments, not a layout. Tattoos and facial overlays have no place here and
//! are counted, not read.

use std::collections::BTreeMap;

use observer_domain::clothing::{
    Gender, HairSwitch, Item, ItemKind, PackageSkipped, Skin, Slot, TextureKind, TextureRef,
};

pub const EXTENSION: &str = "dctpackage";
const EXT_LZ4_BLOCK_ARRAY: i8 = 98;
const EXT_LZ4_BLOCK: i8 = 99;
/// Far past a real package, whose garments' files LZ4 barely shrinks, and short of what a file
/// of a few bytes may make Observer hold.
const MAX_DECOMPRESSED: usize = 512 * 1024 * 1024;
const MAX_TEXTURES: usize = 26;
const MAX_DEPTH: usize = 64;
/// Each value read takes up to 64 bytes in memory whatever it took in the file.
const MAX_VALUES: usize = 2_000_000;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DctError {
    #[error("not a DurtyClothTool package")]
    NotAPackage,
    #[error("the package is cut short or broken: {0}")]
    Broken(&'static str),
}

/// A MessagePack value; the integers DurtyClothTool writes fit an `i64`.
#[derive(Debug, Clone, PartialEq)]
pub enum Value<'a> {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(&'a str),
    Bin(&'a [u8]),
    Ext(i8, &'a [u8]),
    Array(Vec<Value<'a>>),
    Map(Vec<(Value<'a>, Value<'a>)>),
}

impl<'a> Value<'a> {
    fn get(&self, key: &str) -> &Value<'a> {
        static NIL: Value<'static> = Value::Nil;
        match self {
            Value::Map(entries) => entries
                .iter()
                .find(|(name, _)| matches!(name, Value::Str(name) if *name == key))
                .map_or(&NIL, |(_, value)| value),
            _ => &NIL,
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            #[expect(
                clippy::cast_precision_loss,
                reason = "positions, flags and heights are small"
            )]
            Value::Int(value) => Some(*value as f64),
            Value::Float(value) if value.is_finite() => Some(*value),
            _ => None,
        }
    }

    fn int(&self) -> Option<i64> {
        match self {
            Value::Int(value) => Some(*value),
            #[expect(clippy::cast_possible_truncation, reason = "Vestium truncates the same way")]
            Value::Float(value) if value.is_finite() => Some(value.trunc() as i64),
            _ => None,
        }
    }

    fn text(&self) -> Option<&'a str> {
        match self {
            Value::Str(text) if !text.is_empty() => Some(text),
            _ => None,
        }
    }

    fn truthy(&self) -> bool {
        matches!(self, Value::Bool(true))
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    values: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            values: 0,
        }
    }

    fn done(&self) -> bool {
        self.at >= self.bytes.len()
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], DctError> {
        let end = self
            .at
            .checked_add(length)
            .filter(|end| *end <= self.bytes.len())
            .ok_or(DctError::Broken("MessagePack payload"))?;
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    fn unsigned(&mut self, width: usize) -> Result<u64, DctError> {
        Ok(self
            .take(width)?
            .iter()
            .fold(0_u64, |value, byte| (value << 8) | u64::from(*byte)))
    }

    fn length(&mut self, width: usize) -> Result<usize, DctError> {
        usize::try_from(self.unsigned(width)?).map_err(|_| DctError::Broken("MessagePack length"))
    }

    fn signed(&mut self, width: usize) -> Result<i64, DctError> {
        let raw = self.unsigned(width)?;
        let shift = 64 - 8 * u32::try_from(width).unwrap_or(8);
        #[expect(clippy::cast_possible_wrap, reason = "sign extension of a big-endian integer")]
        Ok(((raw << shift) as i64) >> shift)
    }

    fn ext(&mut self, length: usize) -> Result<Value<'a>, DctError> {
        #[expect(clippy::cast_possible_truncation, reason = "one byte, read as signed")]
        let kind = self.signed(1)? as i8;
        Ok(Value::Ext(kind, self.take(length)?))
    }

    fn str(&mut self, length: usize) -> Result<Value<'a>, DctError> {
        std::str::from_utf8(self.take(length)?)
            .map(Value::Str)
            .map_err(|_| DctError::Broken("MessagePack string"))
    }

    fn array(&mut self, count: usize, depth: usize) -> Result<Value<'a>, DctError> {
        let mut values = Vec::with_capacity(count.min(4096));
        for _ in 0..count {
            values.push(self.read(depth + 1)?);
        }
        Ok(Value::Array(values))
    }

    fn map(&mut self, count: usize, depth: usize) -> Result<Value<'a>, DctError> {
        let mut entries = Vec::with_capacity(count.min(4096));
        for _ in 0..count {
            let key = self.read(depth + 1)?;
            let value = self.read(depth + 1)?;
            entries.push((key, value));
        }
        Ok(Value::Map(entries))
    }

    fn read(&mut self, depth: usize) -> Result<Value<'a>, DctError> {
        if depth > MAX_DEPTH {
            return Err(DctError::Broken("MessagePack nesting"));
        }
        self.values += 1;
        if self.values > MAX_VALUES {
            return Err(DctError::Broken("MessagePack values"));
        }
        let byte = self.take(1)?[0];
        Ok(match byte {
            0x00..=0x7f => Value::Int(i64::from(byte)),
            0xe0..=0xff => Value::Int(i64::from(byte) - 0x100),
            0x80..=0x8f => self.map(usize::from(byte & 0x0f), depth)?,
            0x90..=0x9f => self.array(usize::from(byte & 0x0f), depth)?,
            0xa0..=0xbf => self.str(usize::from(byte & 0x1f))?,
            0xc0 => Value::Nil,
            0xc2 => Value::Bool(false),
            0xc3 => Value::Bool(true),
            0xc4 => Value::Bin(self.take_length(1)?),
            0xc5 => Value::Bin(self.take_length(2)?),
            0xc6 => Value::Bin(self.take_length(4)?),
            0xc7 => {
                let length = self.length(1)?;
                self.ext(length)?
            }
            0xc8 => {
                let length = self.length(2)?;
                self.ext(length)?
            }
            0xc9 => {
                let length = self.length(4)?;
                self.ext(length)?
            }
            0xca => {
                let bits = u32::try_from(self.unsigned(4)?).unwrap_or(0);
                Value::Float(f64::from(f32::from_bits(bits)))
            }
            0xcb => Value::Float(f64::from_bits(self.unsigned(8)?)),
            0xcc => Value::Int(i64::try_from(self.unsigned(1)?).unwrap_or(0)),
            0xcd => Value::Int(i64::try_from(self.unsigned(2)?).unwrap_or(0)),
            0xce => Value::Int(i64::try_from(self.unsigned(4)?).unwrap_or(0)),
            0xcf => Value::Int(i64::try_from(self.unsigned(8)?).unwrap_or(i64::MAX)),
            0xd0 => Value::Int(self.signed(1)?),
            0xd1 => Value::Int(self.signed(2)?),
            0xd2 => Value::Int(self.signed(4)?),
            0xd3 => Value::Int(self.signed(8)?),
            0xd4 => self.ext(1)?,
            0xd5 => self.ext(2)?,
            0xd6 => self.ext(4)?,
            0xd7 => self.ext(8)?,
            0xd8 => self.ext(16)?,
            0xd9 => {
                let length = self.length(1)?;
                self.str(length)?
            }
            0xda => {
                let length = self.length(2)?;
                self.str(length)?
            }
            0xdb => {
                let length = self.length(4)?;
                self.str(length)?
            }
            0xdc => {
                let count = self.length(2)?;
                self.array(count, depth)?
            }
            0xdd => {
                let count = self.length(4)?;
                self.array(count, depth)?
            }
            0xde => {
                let count = self.length(2)?;
                self.map(count, depth)?
            }
            0xdf => {
                let count = self.length(4)?;
                self.map(count, depth)?
            }
            _ => return Err(DctError::Broken("MessagePack type")),
        })
    }

    fn take_length(&mut self, width: usize) -> Result<&'a [u8], DctError> {
        let length = self.length(width)?;
        self.take(length)
    }
}

/// One raw LZ4 block into `out`, which it must fill exactly.
fn lz4_block(src: &[u8], out: &mut Vec<u8>, size: usize) -> Result<(), DctError> {
    let start = out.len();
    let end = start + size;
    let mut s = 0;
    let run_length = |s: &mut usize, mut length: usize| -> Result<usize, DctError> {
        if length == 15 {
            loop {
                let more = *src.get(*s).ok_or(DctError::Broken("LZ4 length"))?;
                *s += 1;
                length += usize::from(more);
                if more != 255 {
                    break;
                }
            }
        }
        Ok(length)
    };
    while s < src.len() {
        let token = src[s];
        s += 1;
        let literals = run_length(&mut s, usize::from(token >> 4))?;
        let literal = src
            .get(s..s + literals)
            .filter(|_| out.len() + literals <= end)
            .ok_or(DctError::Broken("LZ4 literal run"))?;
        out.extend_from_slice(literal);
        s += literals;
        if s >= src.len() {
            break;
        }
        let offset = usize::from(*src.get(s).ok_or(DctError::Broken("LZ4 offset"))?)
            | usize::from(*src.get(s + 1).ok_or(DctError::Broken("LZ4 offset"))?) << 8;
        s += 2;
        if offset == 0 || out.len() < start + offset {
            return Err(DctError::Broken("LZ4 offset"));
        }
        let length = run_length(&mut s, usize::from(token & 0x0f))? + 4;
        if out.len() + length > end {
            return Err(DctError::Broken("LZ4 match run"));
        }
        for from in (out.len() - offset..).take(length) {
            let byte = out[from];
            out.push(byte);
        }
    }
    if out.len() == end {
        Ok(())
    } else {
        Err(DctError::Broken("LZ4 block size"))
    }
}

fn inflate(sizes: &[usize], blocks: &[&[u8]]) -> Result<Vec<u8>, DctError> {
    let total = sizes
        .iter()
        .try_fold(0_usize, |sum, size| sum.checked_add(*size))
        .filter(|total| *total <= MAX_DECOMPRESSED)
        .ok_or(DctError::Broken("declared size"))?;
    let packed = blocks.iter().map(|block| block.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total.min(packed.saturating_mul(4)));
    for (size, block) in sizes.iter().zip(blocks) {
        lz4_block(block, &mut out, *size)?;
    }
    Ok(out)
}

/// The MessagePack document, out of the LZ4 envelope `MessagePack-CSharp` writes; a plain one as it is.
pub fn decompress(data: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>, DctError> {
    if data.is_empty() {
        return Err(DctError::NotAPackage);
    }
    let outer = Reader::new(data).read(0)?;
    if let Value::Ext(EXT_LZ4_BLOCK, payload) = outer {
        let mut header = Reader::new(payload);
        let size = header
            .read(0)?
            .int()
            .and_then(|size| usize::try_from(size).ok())
            .ok_or(DctError::Broken("LZ4 block header"))?;
        return inflate(&[size], &[&payload[header.at..]]).map(std::borrow::Cow::Owned);
    }
    let Value::Array(parts) = outer else {
        return Ok(std::borrow::Cow::Borrowed(data));
    };
    let Some(Value::Ext(EXT_LZ4_BLOCK_ARRAY, table)) = parts.first() else {
        return Ok(std::borrow::Cow::Borrowed(data));
    };
    let mut header = Reader::new(table);
    let mut sizes = Vec::new();
    while !header.done() {
        let size = header
            .read(0)?
            .int()
            .and_then(|size| usize::try_from(size).ok())
            .ok_or(DctError::Broken("LZ4 block length"))?;
        sizes.push(size);
    }
    let blocks = (1..=sizes.len())
        .map(|index| match parts.get(index) {
            Some(Value::Bin(block)) => Ok(*block),
            _ => Err(DctError::Broken("LZ4 block missing")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    inflate(&sizes, &blocks).map(std::borrow::Cow::Owned)
}

/// A file of a garment: its key among the package's files, and its kind of file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub blob: String,
    pub extension: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    pub file: Option<File>,
    pub source_letter: Option<String>,
}

/// A garment of a package, in Observer's terms.
#[derive(Debug, Clone, PartialEq)]
pub struct Garment {
    pub gender: Gender,
    pub slot: Slot,
    pub skin: Option<Skin>,
    pub label: String,
    pub source_file_name: Option<String>,
    pub position: i64,
    pub high_heels: Option<f32>,
    pub hair_switch: Option<HairSwitch>,
    pub hair_scale: Option<f32>,
    pub behaviour_flags: u32,
    pub creator: Option<String>,
    pub creator_url: Option<String>,
    pub model: File,
    pub first_person: Option<File>,
    pub physics: Option<File>,
    pub alternates: Vec<File>,
    pub textures: Vec<Texture>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub version: i64,
    pub garments: Vec<Garment>,
    pub blobs: BTreeMap<String, Vec<u8>>,
    pub skipped: PackageSkipped,
}

/// `…^p_ears_diff_003_a_uni` → `a`, a trailing extension or suffix allowed.
fn texture_letter(name: &str) -> Option<String> {
    let name = name.to_ascii_lowercase();
    let stem = match name.rsplit_once('.') {
        Some((stem, extension))
            if !extension.is_empty() && extension.bytes().all(|byte| byte.is_ascii_alphanumeric()) =>
        {
            stem
        }
        _ => name.as_str(),
    };
    let letter_of = |stem: &str| -> Option<String> {
        let (head, letter) = stem.rsplit_once('_')?;
        let (head, number) = head.rsplit_once('_')?;
        (letter.len() == 1
            && letter.bytes().all(|byte| byte.is_ascii_lowercase())
            && number.len() == 3
            && number.bytes().all(|byte| byte.is_ascii_digit())
            && head.ends_with("_diff"))
        .then(|| letter.to_owned())
    };
    letter_of(stem).or_else(|| {
        let (rest, suffix) = stem.rsplit_once('_')?;
        (!suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_lowercase()))
            .then(|| letter_of(rest))
            .flatten()
    })
}

/// `mp_m_freemode_01_mp_m_test^jbib_012_u.ydd` → `jbib_012`, else the slot and position.
fn label_from(name: Option<&str>, slot: Slot, position: i64) -> String {
    let parsed = name.and_then(|name| {
        let (_, rest) = name.rsplit_once('^')?;
        let (mut stem, extension) = rest.rsplit_once('.')?;
        if extension.is_empty() || !extension.bytes().all(|byte| byte.is_ascii_lowercase()) {
            return None;
        }
        let strip = |stem: &str, suffix: &dyn Fn(&str) -> bool| -> Option<String> {
            let (head, tail) = stem.rsplit_once('_')?;
            suffix(tail).then(|| head.to_owned())
        };
        let alternate = strip(stem, &|tail| {
            tail.len() == 1 && tail.bytes().all(|byte| byte.is_ascii_digit())
        });
        let owned;
        if let Some(head) = alternate {
            owned = head;
            stem = &owned;
        }
        let skin = strip(stem, &|tail| tail == "u" || tail == "r");
        let base = skin.unwrap_or_else(|| stem.to_owned());
        let (prefix, number) = base.rsplit_once('_')?;
        (number.len() == 3
            && number.bytes().all(|byte| byte.is_ascii_digit())
            && !prefix.is_empty()
            && prefix
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'))
        .then_some(base)
    });
    parsed.unwrap_or_else(|| format!("{}_{position:03}", slot.name()))
}

fn slot_of(drawable_type: i64, prop: bool) -> Option<Slot> {
    let index = usize::try_from(drawable_type).ok()?;
    if prop || index >= 12 {
        Slot::ALL.get(index).copied().filter(|slot| slot.is_prop())
    } else {
        Slot::ALL.get(index).copied()
    }
}

fn extension_of(path: Option<&str>, fallback: &str) -> String {
    path.and_then(|path| path.rsplit_once('.'))
        .map(|(_, extension)| extension)
        .filter(|extension| {
            !extension.is_empty() && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
        .map_or_else(|| fallback.to_owned(), str::to_ascii_lowercase)
}

/// A secondary file names its blob by `<guid>.ydd`; the bare guid or the whole path is its key.
fn resolve(path: Option<&str>, blobs: &BTreeMap<String, Vec<u8>>, fallback: &str) -> Option<File> {
    let path = path?;
    let extension = extension_of(Some(path), fallback);
    let bare = path
        .rsplit_once('.')
        .filter(|(_, extension)| extension.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        .map_or(path, |(bare, _)| bare);
    [bare, path]
        .into_iter()
        .find(|key| blobs.contains_key(*key))
        .map(|key| File {
            blob: key.to_owned(),
            extension,
        })
}

fn by_id_or_path(
    raw: &Value<'_>,
    blobs: &BTreeMap<String, Vec<u8>>,
    path_key: &str,
    fallback: &str,
) -> Option<File> {
    let path = raw.get(path_key).text();
    match raw.get("Id").text() {
        Some(id) if blobs.contains_key(id) => Some(File {
            blob: id.to_owned(),
            extension: extension_of(path, fallback),
        }),
        _ => resolve(path, blobs, fallback),
    }
}

fn textures(
    raw: &Value<'_>,
    blobs: &BTreeMap<String, Vec<u8>>,
    skipped: &mut PackageSkipped,
) -> Vec<Texture> {
    let Value::Array(rows) = raw else {
        return Vec::new();
    };
    let mut rows: Vec<&Value<'_>> = rows.iter().filter(|row| matches!(row, Value::Map(_))).collect();
    rows.sort_by(|a, b| {
        let position = |row: &Value<'_>| row.get("Position").number().unwrap_or(0.0);
        position(a).total_cmp(&position(b))
    });
    let mut out = Vec::new();
    for row in rows {
        let source_letter = row.get("OriginalFileName").text().and_then(texture_letter);
        if row.get("IsDummy").truthy() {
            out.push(Texture {
                file: None,
                source_letter,
            });
            continue;
        }
        let file = by_id_or_path(row, blobs, "FilePath", "ytd");
        if file.is_none() {
            skipped.unresolved_files += 1;
        }
        out.push(Texture { file, source_letter });
    }
    if out.len() > MAX_TEXTURES {
        skipped.excess_textures += u32::try_from(out.len() - MAX_TEXTURES).unwrap_or(u32::MAX);
        out.truncate(MAX_TEXTURES);
    }
    out
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "heights and squashes are small floats"
)]
fn garment(
    raw: &Value<'_>,
    blobs: &BTreeMap<String, Vec<u8>>,
    skipped: &mut PackageSkipped,
) -> Option<Garment> {
    if !matches!(raw, Value::Map(_)) {
        return None;
    }
    if raw.get("IsDummy").truthy() {
        skipped.dummies += 1;
        return None;
    }
    let prop = raw.get("ClothType").int() == Some(1);
    let Some(slot) = slot_of(raw.get("DrawableType").int().unwrap_or(-1), prop) else {
        skipped.invalid += 1;
        return None;
    };
    let Some(model) = by_id_or_path(raw, blobs, "MainPath", "ydd") else {
        skipped.invalid += 1;
        return None;
    };
    let options = raw.get("PedComponentOptions");
    let prop_options = raw.get("PedPropOptions");
    let flags = raw.get("PedComponentFlags");
    let creator = raw.get("CreatorInfoData");
    let source_file_name = raw.get("OriginalFileName").text().map(str::to_owned);
    let position = raw.get("Position").int().unwrap_or(0);
    let heel = flags.get("HighHeelHeight").number().unwrap_or(0.0);
    let hair_scale = prop_options.get("HairCutValue").number().unwrap_or(0.0);
    let mut secondary = |key: &str, fallback: &str| -> Option<File> {
        let path = raw.get(key).text()?;
        let file = resolve(Some(path), blobs, fallback);
        if file.is_none() {
            skipped.unresolved_files += 1;
        }
        file
    };
    let alternates = ["AlternationModelFilePathTwo", "AlternationModelFilePathThree"]
        .into_iter()
        .filter_map(|key| secondary(key, "ydd"))
        .collect();
    let first_person = secondary("FirstPersonModelFilePath", "ydd");
    let physics = secondary("MeshPhysicsFilePath", "yld");
    let textures = textures(raw.get("Textures"), blobs, skipped);
    let hair_switch = if options.get("HideHairs").truthy() {
        Some(HairSwitch::Full)
    } else if options.get("CutHairs").truthy() || options.get("HoodieHars").truthy() {
        Some(HairSwitch::Partial)
    } else {
        None
    };
    let behaviour = if slot.is_prop() {
        prop_options.get("PropFlags")
    } else {
        options.get("Flags")
    };
    Some(Garment {
        gender: if raw.get("TargetGender").int() == Some(1) {
            Gender::Female
        } else {
            Gender::Male
        },
        slot,
        skin: (!slot.is_prop()).then(|| {
            if raw.get("DrawableSkinType").int() == Some(1) {
                Skin::R
            } else {
                Skin::U
            }
        }),
        label: label_from(source_file_name.as_deref(), slot, position),
        source_file_name,
        position,
        high_heels: (slot == Slot::Feet && flags.get("Flag5").truthy() && heel > 0.0).then_some(heel as f32),
        hair_switch: if slot == Slot::Berd { hair_switch } else { None },
        hair_scale: (slot == Slot::PHead && hair_scale != 0.0).then_some(hair_scale as f32),
        behaviour_flags: u32::try_from(behaviour.int().unwrap_or(0)).unwrap_or(0),
        creator: creator.get("Name").text().map(str::to_owned),
        creator_url: creator
            .get("SupportUrl")
            .text()
            .or_else(|| creator.get("WebsiteUrl").text())
            .map(str::to_owned),
        model,
        first_person,
        physics,
        alternates,
        textures,
    })
}

pub fn decode(data: &[u8]) -> Result<Package, DctError> {
    let plain = decompress(data)?;
    let document = Reader::new(&plain).read(0).map_err(|_| DctError::NotAPackage)?;
    let Value::Array(cloth) = document.get("ClothData") else {
        return Err(DctError::NotAPackage);
    };
    let mut blobs = BTreeMap::new();
    if let Value::Map(entries) = document.get("AppearanceItemsData") {
        for (key, value) in entries {
            if let (Value::Str(key), Value::Bin(bytes)) = (key, value) {
                blobs.insert((*key).to_owned(), bytes.to_vec());
            }
        }
    }
    let count = |value: &Value<'_>| match value {
        Value::Array(values) => u32::try_from(values.len()).unwrap_or(u32::MAX),
        _ => 0,
    };
    let mut skipped = PackageSkipped {
        decorations: count(document.get("DecorationData")),
        facial_overlays: count(document.get("FacialOverlayData")),
        ..PackageSkipped::default()
    };
    let mut garments: Vec<Garment> = cloth
        .iter()
        .filter_map(|raw| garment(raw, &blobs, &mut skipped))
        .collect();
    garments.sort_by_key(|garment| garment.position);
    Ok(Package {
        version: document.get("Version").int().unwrap_or(0),
        garments,
        blobs,
        skipped,
    })
}

/// A package's garment as an item, each file named by the digest `keep` gives it; its place is
/// left to the caller.
pub fn item(
    garment: &Garment,
    blobs: &BTreeMap<String, Vec<u8>>,
    id: String,
    keep: &mut dyn FnMut(&str, &[u8]) -> Option<String>,
) -> Option<Item> {
    let mut take = |file: &File| -> Option<String> {
        let bytes = blobs.get(&file.blob)?;
        keep(&format!("{}.{}", file.blob, file.extension), bytes)
    };
    let asset = take(&garment.model)?;
    let first_person = garment.first_person.as_ref().and_then(&mut take);
    let physics = garment.physics.as_ref().and_then(&mut take);
    let alternates = garment.alternates.iter().filter_map(&mut take).collect();
    let textures = garment
        .textures
        .iter()
        .enumerate()
        .map(|(index, texture)| {
            let asset = texture.file.as_ref().and_then(&mut take);
            TextureRef {
                id: format!("{id}-t{index}"),
                kind: if asset.is_some() {
                    TextureKind::File
                } else {
                    TextureKind::Dummy
                },
                asset,
                source_letter: texture.source_letter.clone(),
            }
        })
        .collect();
    Some(Item {
        kind: ItemKind::Drawable,
        gender: garment.gender,
        slot: garment.slot,
        skin: garment.skin,
        label: garment.label.clone(),
        asset: Some(asset),
        first_person,
        physics,
        alternates,
        textures,
        high_heels: garment.high_heels,
        hair_switch: garment.hair_switch,
        hair_scale: garment.hair_scale,
        behaviour_flags: garment.behaviour_flags,
        audio_preset: None,
        prop_render_alpha: false,
        shop_hidden: false,
        tags: Vec::new(),
        source_file_name: garment.source_file_name.clone(),
        creator: garment.creator.clone(),
        creator_url: garment.creator_url.clone(),
        set_aside: None,
        enhanced: None,
        pack_id: None,
        id,
    })
}

#[cfg(test)]
mod tests;
