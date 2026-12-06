//! Vestium's `.vestfile`, one garment in one file: its model, its textures, physics, first-person
//! and alternate models, and its settings. The layout is Vestium's own, so a garment goes from one
//! to the other: `VESTFIL1`, the header's length as a little-endian `u32`, the header as JSON, then
//! each blob in the header's order.

use std::collections::BTreeMap;

use observer_domain::clothing::{Gender, HairSwitch, Item, ItemKind, Skin, Slot, TextureKind, TextureRef};
use serde::{Deserialize, Serialize};

pub const EXTENSION: &str = "vestfile";
const VERSION: u32 = 1;
const MAGIC: &[u8; 8] = b"VESTFIL1";
const HEADER_LIMIT: usize = 4 * 1024 * 1024;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum VestfileError {
    #[error("not a Vestium garment file")]
    NotAVestfile,
    #[error("made by a newer Vestium")]
    Newer,
    #[error("the file is cut short or its header is broken")]
    Broken,
    #[error("a dummy has no files to carry")]
    Dummy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Texture {
    /// `file` or `dummy`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_letter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub version: u32,
    pub gender: Gender,
    /// `component` or `prop`.
    pub slot_type: String,
    pub slot: Slot,
    pub skin_type: Option<Skin>,
    pub label: String,
    pub source_file_name: Option<String>,
    #[serde(default)]
    pub high_heels: Option<f32>,
    #[serde(default)]
    pub hair_switch: Option<HairSwitch>,
    #[serde(default)]
    pub hair_scale: Option<f32>,
    #[serde(default)]
    pub behaviour_flags: u32,
    #[serde(default)]
    pub audio_preset: Option<String>,
    #[serde(default)]
    pub prop_render_alpha: bool,
    #[serde(default)]
    pub creator: Option<String>,
    #[serde(default)]
    pub creator_url: Option<String>,
    pub textures: Vec<Texture>,
    pub model: String,
    pub first_person: Option<String>,
    pub physics: Option<String>,
    pub alternations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blob {
    pub key: String,
    /// The file's name where it came from.
    pub name: String,
    pub length: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Header {
    pub meta: Meta,
    pub blobs: Vec<Blob>,
}

/// A garment as one file, its files read by their digest; the names they get are the garment's
/// game names.
pub fn encode(
    item: &Item,
    read: &mut dyn FnMut(&str) -> std::io::Result<Vec<u8>>,
) -> Result<Vec<u8>, VestfileError> {
    let Some(model_digest) = item.asset.as_deref().filter(|_| item.kind == ItemKind::Drawable) else {
        return Err(VestfileError::Dummy);
    };
    let mut blobs: Vec<(Blob, Vec<u8>)> = Vec::new();
    let mut add = |key: String, name: String, digest: &str| -> Result<String, VestfileError> {
        let bytes = read(digest).map_err(|_| VestfileError::Broken)?;
        blobs.push((
            Blob {
                key: key.clone(),
                name,
                length: bytes.len(),
            },
            bytes,
        ));
        Ok(key)
    };
    let model = add("model".to_owned(), format!("{}.ydd", item.label), model_digest)?;
    let first_person = item
        .first_person
        .as_deref()
        .map(|digest| add("firstPerson".to_owned(), format!("{}_1.ydd", item.label), digest))
        .transpose()?;
    let physics = item
        .physics
        .as_deref()
        .map(|digest| add("physics".to_owned(), format!("{}.yld", item.label), digest))
        .transpose()?;
    let alternations = item
        .alternates
        .iter()
        .enumerate()
        .map(|(index, digest)| {
            add(
                format!("alt:{index}"),
                format!("{}_{}.ydd", item.label, index + 2),
                digest,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut textures = Vec::new();
    let mut files = 0;
    for texture in &item.textures {
        match (texture.kind, texture.asset.as_deref()) {
            (TextureKind::File, Some(digest)) => {
                let key = add(
                    format!("tex:{files}"),
                    format!("{}_{files}.ytd", item.label),
                    digest,
                )?;
                files += 1;
                textures.push(Texture {
                    kind: "file".to_owned(),
                    source_letter: texture.source_letter.clone(),
                    blob: Some(key),
                });
            }
            _ => textures.push(Texture {
                kind: "dummy".to_owned(),
                source_letter: texture.source_letter.clone(),
                blob: None,
            }),
        }
    }
    let header = Header {
        meta: Meta {
            version: VERSION,
            gender: item.gender,
            slot_type: if item.slot.is_prop() { "prop" } else { "component" }.to_owned(),
            slot: item.slot,
            skin_type: item.skin,
            label: item.label.clone(),
            source_file_name: item.source_file_name.clone(),
            high_heels: item.high_heels,
            hair_switch: item.hair_switch,
            hair_scale: item.hair_scale,
            behaviour_flags: item.behaviour_flags,
            audio_preset: item.audio_preset.clone(),
            prop_render_alpha: item.prop_render_alpha,
            creator: item.creator.clone(),
            creator_url: item.creator_url.clone(),
            textures,
            model,
            first_person,
            physics,
            alternations,
        },
        blobs: blobs.iter().map(|(blob, _)| blob.clone()).collect(),
    };
    let json = serde_json::to_vec(&header).map_err(|_| VestfileError::Broken)?;
    let length = u32::try_from(json.len()).map_err(|_| VestfileError::Broken)?;
    let mut out =
        Vec::with_capacity(12 + json.len() + blobs.iter().map(|(_, bytes)| bytes.len()).sum::<usize>());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(&json);
    for (_, bytes) in &blobs {
        out.extend_from_slice(bytes);
    }
    Ok(out)
}

/// The header and each blob by its key.
pub fn decode(data: &[u8]) -> Result<(Header, BTreeMap<String, &[u8]>), VestfileError> {
    if data.len() < MAGIC.len() + 4 || !data.starts_with(MAGIC) {
        return Err(VestfileError::NotAVestfile);
    }
    let mut length = [0_u8; 4];
    length.copy_from_slice(&data[MAGIC.len()..MAGIC.len() + 4]);
    let length = usize::try_from(u32::from_le_bytes(length)).map_err(|_| VestfileError::Broken)?;
    let start = MAGIC.len() + 4;
    if length == 0 || length > HEADER_LIMIT || data.len() < start + length {
        return Err(VestfileError::Broken);
    }
    let header: Header =
        serde_json::from_slice(&data[start..start + length]).map_err(|_| VestfileError::Broken)?;
    if header.meta.version > VERSION {
        return Err(VestfileError::Newer);
    }
    let mut blobs = BTreeMap::new();
    let mut offset = start + length;
    for blob in &header.blobs {
        let end = offset.checked_add(blob.length).ok_or(VestfileError::Broken)?;
        let bytes = data.get(offset..end).ok_or(VestfileError::Broken)?;
        blobs.insert(blob.key.clone(), bytes);
        offset = end;
    }
    if !blobs.contains_key(&header.meta.model) {
        return Err(VestfileError::Broken);
    }
    Ok((header, blobs))
}

/// The garment a `.vestfile` describes, each blob named by the digest `keep` gives it; its place
/// is left to the caller.
pub fn item(
    header: &Header,
    blobs: &BTreeMap<String, &[u8]>,
    id: String,
    keep: &mut dyn FnMut(&str, &[u8]) -> Option<String>,
) -> Result<Item, VestfileError> {
    let meta = &header.meta;
    let mut take = |key: &str| -> Result<String, VestfileError> {
        let bytes = blobs.get(key).ok_or(VestfileError::Broken)?;
        let name = header
            .blobs
            .iter()
            .find(|blob| blob.key == key)
            .map_or(key, |blob| blob.name.as_str());
        keep(name, bytes).ok_or(VestfileError::Broken)
    };
    let asset = take(&meta.model)?;
    let first_person = meta.first_person.as_deref().map(&mut take).transpose()?;
    let physics = meta.physics.as_deref().map(&mut take).transpose()?;
    let alternates = meta
        .alternations
        .iter()
        .map(|key| take(key))
        .collect::<Result<Vec<_>, _>>()?;
    let mut textures = Vec::new();
    for (index, texture) in meta.textures.iter().enumerate() {
        let file = texture.kind == "file";
        let asset = match (&texture.blob, file) {
            (Some(key), true) => Some(take(key)?),
            _ => None,
        };
        textures.push(TextureRef {
            id: format!("{id}-t{index}"),
            kind: if asset.is_some() {
                TextureKind::File
            } else {
                TextureKind::Dummy
            },
            asset,
            source_letter: texture.source_letter.clone(),
        });
    }
    Ok(Item {
        kind: ItemKind::Drawable,
        gender: meta.gender,
        slot: meta.slot,
        skin: if meta.slot.is_prop() {
            None
        } else {
            Some(meta.skin_type.unwrap_or(Skin::U))
        },
        label: meta.label.clone(),
        asset: Some(asset),
        first_person,
        physics,
        alternates,
        textures,
        high_heels: meta.high_heels,
        hair_switch: meta.hair_switch,
        hair_scale: meta.hair_scale,
        behaviour_flags: meta.behaviour_flags,
        audio_preset: meta.audio_preset.clone(),
        prop_render_alpha: meta.prop_render_alpha,
        shop_hidden: false,
        tags: Vec::new(),
        source_file_name: meta.source_file_name.clone(),
        creator: meta.creator.clone(),
        creator_url: meta.creator_url.clone(),
        set_aside: None,
        enhanced: None,
        pack_id: None,
        id,
    })
}

/// Vestium's name for an exported garment: its label as a slug, `m` or `f`, and a token that keeps
/// two exports apart.
pub fn file_name(label: &str, gender: Gender, token: &str) -> String {
    let mut slug = String::new();
    for character in label.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
        } else if !slug.ends_with('_') {
            slug.push('_');
        }
    }
    let slug = slug.trim_matches('_');
    let slug = if slug.is_empty() { "garment" } else { slug };
    let gender = match gender {
        Gender::Male => 'm',
        Gender::Female => 'f',
    };
    format!("{slug}_{gender}_{token}.{EXTENSION}")
}

#[cfg(test)]
mod tests;
