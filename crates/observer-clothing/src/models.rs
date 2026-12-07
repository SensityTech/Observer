//! Models remade by `or-io`: the embedded textures no shader binds taken out, as Vestium's
//! « textures embarquées » does. A model `or-io` will not write again is left as it is and named.

use std::collections::BTreeSet;

use or_io::decl::File as _;
use or_io::gta5::gen8::EntryData;
use or_io::gta5::{GtaDrawable, PgDictionary, TextureSlot};

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("or-io does not read the model: {0}")]
    Unreadable(String),
    #[error("or-io does not write the model again: {0}")]
    Unwritable(String),
    #[error("the model carries no texture that no shader binds")]
    NothingToDo,
}

/// The names of the embedded textures of `drawable` that no shader binds.
fn unused(drawable: &GtaDrawable) -> Vec<String> {
    let Some(group) = drawable.shader_group.as_deref() else {
        return Vec::new();
    };
    let mut used = BTreeSet::new();
    for shader in &group.shaders {
        for entry in &shader.entries {
            if let EntryData::Texture(slot) = &entry.data
                && !matches!(slot, TextureSlot::Unbound)
                && let Some(name) = group.slot_name(slot)
            {
                used.insert(name.to_ascii_lowercase());
            }
        }
    }
    group
        .texture_dictionary
        .as_deref()
        .map(|dictionary| {
            dictionary
                .entries
                .iter()
                .flatten()
                .map(|texture| texture.name.clone())
                .filter(|name| !used.contains(&name.to_ascii_lowercase()))
                .collect()
        })
        .unwrap_or_default()
}

/// The model without the embedded textures no shader binds, read back to be sure, and how many
/// went.
pub fn drop_unused_embedded(bytes: &[u8]) -> Result<(Vec<u8>, u32), ModelError> {
    let mut dictionary = PgDictionary::<GtaDrawable>::from_bytes(bytes)
        .map_err(|error| ModelError::Unreadable(error.to_string()))?;
    let mut removed = 0_u32;
    for drawable in dictionary.entries.iter_mut().flatten() {
        let names = unused(drawable);
        let Some(dictionary) = drawable
            .base
            .shader_group
            .as_deref_mut()
            .and_then(|group| group.texture_dictionary.as_deref_mut())
        else {
            continue;
        };
        // By position, not by code: many shipped models key every embedded texture 0, and a
        // shader's binding of 0 reaches the first of them, which `unused` counts as used.
        for at in (0..dictionary.entries.len()).rev() {
            let unbound = dictionary.entries[at]
                .as_deref()
                .is_some_and(|texture| names.contains(&texture.name));
            if unbound && at < dictionary.codes.len() {
                dictionary.entries.remove(at);
                dictionary.codes.remove(at);
                removed += 1;
            }
        }
    }
    if removed == 0 {
        return Err(ModelError::NothingToDo);
    }
    Ok((write(&dictionary)?, removed))
}

/// A model as `or-io` writes it again, a count the file states against its run rewritten when
/// that loses and reinterprets no byte, and read back to be sure.
pub fn write(dictionary: &PgDictionary<GtaDrawable>) -> Result<Vec<u8>, ModelError> {
    let (out, _) = dictionary
        .to_bytes_repairing(or_io::decl::Repair::Lossless)
        .map_err(|error| ModelError::Unwritable(error.to_string()))?;
    PgDictionary::<GtaDrawable>::from_bytes(&out)
        .map_err(|error| ModelError::Unwritable(error.to_string()))?;
    Ok(out)
}
