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
    #[error("the model carries no embedded texture named {0}")]
    NoTexture(String),
    /// Several embedded textures hold one code: a shader binds one of them by its place in the
    /// file, which `or-io` does not keep, so it is not written again. Measured on Sensity
    /// against CodeWalker; to correct in OpenRage, whose reader turns the pointer into the code.
    #[error("several embedded textures hold one code, and which one a shader binds is not known")]
    KeyedAlike,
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
    if dictionary
        .entries
        .iter()
        .flatten()
        .any(|drawable| crate::facts::keyed_alike(drawable))
    {
        return Err(ModelError::KeyedAlike);
    }
    let removed = drop_unused(&mut dictionary);
    if removed == 0 {
        return Err(ModelError::NothingToDo);
    }
    Ok((write(&dictionary)?, removed))
}

/// Takes out the embedded textures no shader binds; how many went.
fn drop_unused(dictionary: &mut PgDictionary<GtaDrawable>) -> u32 {
    let mut removed = 0_u32;
    for drawable in dictionary.entries.iter_mut().flatten() {
        if crate::facts::keyed_alike(drawable) {
            continue;
        }
        let names = unused(drawable);
        let Some(textures) = drawable
            .base
            .shader_group
            .as_deref_mut()
            .and_then(|group| group.texture_dictionary.as_deref_mut())
        else {
            continue;
        };
        // By position, not by code: many shipped models key every embedded texture 0, and a
        // shader's binding of 0 reaches the first of them, which `unused` counts as used.
        for at in (0..textures.entries.len()).rev() {
            let unbound = textures.entries[at]
                .as_deref()
                .is_some_and(|texture| names.contains(&texture.name));
            if unbound && at < textures.codes.len() {
                textures.entries.remove(at);
                textures.codes.remove(at);
                removed += 1;
            }
        }
    }
    removed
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

/// A change of a model Vestium makes without Blender.
#[derive(Debug, Clone)]
pub enum ModelChange {
    /// The distances each level of detail switches at, high to very low.
    LodDistances([f32; 4]),
    /// An embedded texture taken out; the shaders binding it bind a `.ytd`'s by its name instead.
    DeleteEmbedded(String),
    /// An embedded texture renamed, the shaders that bound it binding it again.
    RenameEmbedded { from: String, to: String },
    /// An embedded texture's pixels made again from an image, in its format, with its mips.
    ReplaceEmbedded {
        name: String,
        image: or_io::codec::texture::RgbaImage,
    },
}

fn missing(name: &str) -> ModelError {
    ModelError::NoTexture(name.to_owned())
}

fn embedded_names(drawable: &GtaDrawable) -> Vec<String> {
    drawable
        .shader_group
        .as_deref()
        .and_then(|group| group.texture_dictionary.as_deref())
        .map(|dictionary| {
            dictionary
                .entries
                .iter()
                .flatten()
                .map(|texture| texture.name.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// The model with `change` made, written again and read back; refused, and left as it is, when a
/// texture it names is not in it, when several of its embedded textures hold one code, or when
/// `or-io` will not write it again.
pub fn change(bytes: &[u8], change: &ModelChange) -> Result<Vec<u8>, ModelError> {
    let mut dictionary = PgDictionary::<GtaDrawable>::from_bytes(bytes)
        .map_err(|error| ModelError::Unreadable(error.to_string()))?;
    if dictionary
        .entries
        .iter()
        .flatten()
        .any(|drawable| crate::facts::keyed_alike(drawable))
    {
        return Err(ModelError::KeyedAlike);
    }
    let mut done = false;
    for drawable in dictionary.entries.iter_mut().flatten() {
        if let ModelChange::LodDistances(distances) = change {
            drawable.base.lod_group.lod_distances = *distances;
            done = true;
            continue;
        }
        let held = embedded_names(drawable);
        let Some(group) = drawable.base.shader_group.as_deref_mut() else {
            continue;
        };
        match change {
            ModelChange::LodDistances(_) => {}
            ModelChange::DeleteEmbedded(name) => {
                if held.iter().any(|held| held.eq_ignore_ascii_case(name)) {
                    group.unembed(name).ok_or_else(|| missing(name))?;
                    done = true;
                }
            }
            ModelChange::RenameEmbedded { from, to } => {
                if held.iter().any(|held| held.eq_ignore_ascii_case(from)) {
                    let mut texture = group.unembed(from).ok_or_else(|| missing(from))?;
                    texture.name.clone_from(to);
                    group.embed(texture);
                    let binding = group.binding(to);
                    for slot in group.shaders.iter_mut().flat_map(|shader| shader.textures_mut()) {
                        if matches!(slot, TextureSlot::Reference(reference) if reference.name.eq_ignore_ascii_case(from))
                        {
                            *slot = binding.clone();
                        }
                    }
                    done = true;
                }
            }
            ModelChange::ReplaceEmbedded { name, image } => {
                let Some(texture) = group
                    .texture_dictionary
                    .as_deref_mut()
                    .and_then(|dictionary| dictionary.get_mut(name))
                else {
                    continue;
                };
                let current = or_io::codec::texture::TextureSource::pixel_format(texture);
                let format = if or_io::authoring::is_encodable(current) {
                    current
                } else {
                    or_io::authoring::automatic_format(image)
                };
                let options = or_io::authoring::TextureBuildOptions {
                    srgb: image.is_srgb,
                    allow_npot: true,
                    ..or_io::authoring::TextureBuildOptions::default()
                };
                texture
                    .set_pixels(format, image, &options)
                    .map_err(|error| ModelError::Unwritable(error.to_string()))?;
                done = true;
            }
        }
    }
    if !done {
        return Err(match change {
            ModelChange::LodDistances(_) => ModelError::NothingToDo,
            ModelChange::DeleteEmbedded(name)
            | ModelChange::RenameEmbedded { from: name, .. }
            | ModelChange::ReplaceEmbedded { name, .. } => missing(name),
        });
    }
    write(&dictionary)
}
