//! Models remade by `or-io`: the embedded textures no shader binds taken out, as Vestium's
//! « textures embarquées » does. A model `or-io` will not write again is left as it is and named.

use std::collections::BTreeSet;

use observer_domain::clothing::UnchangedCause;
use or_io::decl::{File as _, Keyed};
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
    #[error("no level of detail was made: {0}")]
    NoLevel(String),
    /// Several embedded textures hold one code, and the file's pointers, which say which one a
    /// shader binds, do not read or do not match what `or-io` read: it is not written again.
    #[error("several embedded textures hold one code, and which one a shader binds is not known")]
    KeyedAlike,
}

impl ModelError {
    pub fn cause(&self) -> UnchangedCause {
        match self {
            Self::Unreadable(_) => UnchangedCause::Unreadable,
            Self::Unwritable(_) => UnchangedCause::Unwritable,
            Self::NothingToDo => UnchangedCause::NothingToDo,
            Self::NoTexture(_) => UnchangedCause::NoTexture,
            Self::NoLevel(_) => UnchangedCause::NoLevel,
            Self::KeyedAlike => UnchangedCause::KeyedAlike,
        }
    }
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

/// The model read, each drawable keying several embedded textures alike keyed again by their
/// names, each shader binding again the texture its pointer reaches in the file.
pub(crate) fn read(bytes: &[u8]) -> Result<PgDictionary<GtaDrawable>, ModelError> {
    let mut dictionary = PgDictionary::<GtaDrawable>::from_bytes(bytes)
        .map_err(|error| ModelError::Unreadable(error.to_string()))?;
    if !dictionary
        .entries
        .iter()
        .flatten()
        .any(|drawable| crate::facts::keyed_alike(drawable))
    {
        return Ok(dictionary);
    }
    let bindings = crate::bindings::of(bytes).ok_or(ModelError::KeyedAlike)?;
    let drawables: Vec<&mut GtaDrawable> = dictionary
        .entries
        .iter_mut()
        .flatten()
        .map(|drawable| &mut **drawable)
        .collect();
    if drawables.len() != bindings.len() {
        return Err(ModelError::KeyedAlike);
    }
    for (drawable, bindings) in drawables.into_iter().zip(&bindings) {
        if crate::facts::keyed_alike(drawable) {
            rekey(drawable, bindings)?;
        }
    }
    Ok(dictionary)
}

/// Keys each embedded texture of `drawable` by its name and binds each shader slot again to the
/// texture `bindings` read; refused when the file and `or-io` do not agree on what is there.
fn rekey(drawable: &mut GtaDrawable, bindings: &crate::bindings::DrawableBindings) -> Result<(), ModelError> {
    let group = drawable
        .base
        .shader_group
        .as_deref_mut()
        .ok_or(ModelError::KeyedAlike)?;
    let textures = group
        .texture_dictionary
        .as_deref_mut()
        .ok_or(ModelError::KeyedAlike)?;
    let names: Vec<Option<String>> = textures
        .entries
        .iter()
        .map(|texture| texture.as_ref().map(|texture| texture.name.clone()))
        .collect();
    if names != bindings.textures || textures.codes.len() != names.len() {
        return Err(ModelError::KeyedAlike);
    }
    let codes: Vec<u32> = names
        .iter()
        .map(|name| {
            name.as_deref()
                .map(|name| or_io::hash::string_hash_str(&name.to_ascii_lowercase()))
        })
        .collect::<Option<_>>()
        .ok_or(ModelError::KeyedAlike)?;
    if group.shaders.len() != bindings.shaders.len() {
        return Err(ModelError::KeyedAlike);
    }
    // A texture the dictionary holds twice under one name: the copy no shader points at is never
    // drawn, and goes; two copies both bound leave the model as it is.
    let bound: BTreeSet<usize> = bindings.shaders.iter().flatten().flatten().copied().collect();
    let mut kept = vec![true; codes.len()];
    for (at, code) in codes.iter().enumerate() {
        let alike: Vec<usize> = (0..codes.len()).filter(|other| codes[*other] == *code).collect();
        if alike.len() < 2 || alike[0] != at {
            continue;
        }
        let used: Vec<usize> = alike
            .iter()
            .copied()
            .filter(|place| bound.contains(place))
            .collect();
        if used.len() > 1 {
            return Err(ModelError::KeyedAlike);
        }
        let stays = used.first().copied().unwrap_or(at);
        for place in alike.into_iter().filter(|place| *place != stays) {
            kept[place] = false;
        }
    }
    let mut remap = vec![None; codes.len()];
    let mut next = 0;
    for (place, stays) in kept.iter().enumerate() {
        if *stays {
            remap[place] = Some(next);
            next += 1;
        }
    }
    let mut at = 0;
    textures.entries.retain(|_| {
        at += 1;
        kept[at - 1]
    });
    let codes: Vec<u32> = codes
        .iter()
        .zip(&kept)
        .filter_map(|(code, stays)| stays.then_some(*code))
        .collect();
    for (shader, bound) in group.shaders.iter_mut().zip(&bindings.shaders) {
        let bound: Vec<Option<usize>> = bound
            .iter()
            .map(|place| place.and_then(|place| remap[place]))
            .collect();
        let slots: Vec<_> = shader.textures_mut().collect();
        if slots.len() != bound.len() {
            return Err(ModelError::KeyedAlike);
        }
        for (slot, place) in slots.into_iter().zip(bound) {
            match (&*slot, place) {
                (TextureSlot::Embedded(_), Some(place)) => {
                    *slot = TextureSlot::Embedded(Keyed::to(codes[place]));
                }
                (TextureSlot::Embedded(_), None) | (_, Some(_)) => return Err(ModelError::KeyedAlike),
                _ => {}
            }
        }
    }
    let mut order: Vec<usize> = (0..codes.len()).collect();
    order.sort_by_key(|at| codes[*at]);
    let mut entries: Vec<_> = textures.entries.drain(..).map(Some).collect();
    textures.entries = order.iter().map(|at| entries[*at].take().flatten()).collect();
    textures.codes = order.iter().map(|at| codes[*at]).collect();
    Ok(())
}

/// The names each shader of each drawable binds among its embedded textures, by pointer.
fn bound_names(bytes: &[u8]) -> Option<Vec<Vec<Vec<Option<String>>>>> {
    Some(
        crate::bindings::of(bytes)?
            .into_iter()
            .map(|drawable| {
                drawable
                    .shaders
                    .iter()
                    .map(|shader| {
                        shader
                            .iter()
                            .map(|place| {
                                place.and_then(|place| drawable.textures.get(place).cloned().flatten())
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect(),
    )
}

/// The model without the embedded textures no shader binds, read back to be sure, and how many
/// went.
pub fn drop_unused_embedded(bytes: &[u8]) -> Result<(Vec<u8>, u32), ModelError> {
    let mut dictionary = read(bytes)?;
    let removed = drop_unused(&mut dictionary);
    if removed == 0 {
        return Err(ModelError::NothingToDo);
    }
    let out = write(&dictionary)?;
    keeps_bindings(bytes, &out)?;
    Ok((out, removed))
}

/// Refuses a model written again whose shaders do not bind, by pointer, the embedded textures
/// they bound before.
pub(crate) fn keeps_bindings(before: &[u8], after: &[u8]) -> Result<(), ModelError> {
    if bound_names(before) == bound_names(after) {
        return Ok(());
    }
    Err(ModelError::Unwritable(
        "a shader would bind another embedded texture".into(),
    ))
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
    let mut dictionary = read(bytes)?;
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
    let out = write(&dictionary)?;
    if matches!(
        change,
        ModelChange::LodDistances(_) | ModelChange::ReplaceEmbedded { .. }
    ) {
        keeps_bindings(bytes, &out)?;
    }
    Ok(out)
}
