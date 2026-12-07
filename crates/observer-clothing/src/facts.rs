//! What a file of a project is, read once by `or-io` when it comes in: a model's drawables, a
//! texture dictionary's textures, and whether it reads at all.

use std::collections::BTreeSet;

use observer_domain::clothing::{AssetFacts, DrawableFacts, TextureFacts};
use or_io::Asset;
use or_io::gta5::gen8::EntryData;
use or_io::gta5::texture_listing::Listing;
use or_io::gta5::{GtaDrawable, TextureSlot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Model,
    Textures,
    Other,
}

impl FileKind {
    pub fn of_name(name: &str) -> Self {
        let extension = std::path::Path::new(name)
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default();
        if extension.eq_ignore_ascii_case("ydd") {
            Self::Model
        } else if extension.eq_ignore_ascii_case("ytd") {
            Self::Textures
        } else {
            Self::Other
        }
    }
}

fn size_of(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

pub fn read(kind: FileKind, bytes: &[u8]) -> AssetFacts {
    let size = size_of(bytes);
    match kind {
        FileKind::Model => match or_io::from_bytes_as(bytes, "ydd") {
            Ok(Asset::DrawableDict(dict)) => AssetFacts::Model {
                size,
                drawables: count(dict.entries.len()),
                enhanced: false,
                details: Some(model_facts(&dict, bytes)),
            },
            Ok(Asset::DrawableDictGen9(dict)) => AssetFacts::Model {
                size,
                drawables: count(dict.entries.len()),
                enhanced: true,
                details: None,
            },
            Ok(_) => AssetFacts::Unreadable {
                size,
                reason: "not a drawable dictionary".to_owned(),
            },
            Err(error) => AssetFacts::Unreadable {
                size,
                reason: error.to_string(),
            },
        },
        FileKind::Textures => match Listing::from_bytes(bytes) {
            Ok(listing) => AssetFacts::Textures {
                size,
                enhanced: matches!(listing, Listing::Enhanced(_)),
                textures: listing
                    .textures()
                    .into_iter()
                    .map(|texture| TextureFacts {
                        name: texture.name.to_owned(),
                        width: u32::from(texture.width),
                        height: u32::from(texture.height),
                        mips: u32::from(texture.mip_count),
                        format: format!("{:?}", texture.pixels.pixel_format()),
                    })
                    .collect(),
            },
            Err(error) => AssetFacts::Unreadable {
                size,
                reason: error.to_string(),
            },
        },
        FileKind::Other => AssetFacts::Other { size },
    }
}

fn count(length: usize) -> u16 {
    u16::try_from(length).unwrap_or(u16::MAX)
}

/// The ped shaders, as CodeWalker lists GTA V's: no other draws on a ped.
const PED_SHADERS: [&str; 25] = [
    "ped",
    "ped_alpha",
    "ped_cloth",
    "ped_cloth_enveff",
    "ped_decal",
    "ped_decal_decoration",
    "ped_decal_exp",
    "ped_decal_nodiff",
    "ped_default",
    "ped_default_cloth",
    "ped_default_enveff",
    "ped_default_mp",
    "ped_default_palette",
    "ped_emissive",
    "ped_enveff",
    "ped_fur",
    "ped_hair_cutout_alpha",
    "ped_hair_spiked",
    "ped_nopeddamagedecals",
    "ped_palette",
    "ped_wrinkle",
    "ped_wrinkle_cloth",
    "ped_wrinkle_cloth_enveff",
    "ped_wrinkle_cs",
    "ped_wrinkle_enveff",
];

fn shader_name(hash: u32) -> String {
    PED_SHADERS
        .iter()
        .find(|name| or_io::hash::string_hash_str(name) == hash)
        .map_or_else(|| format!("{hash:#010x}"), |name| (*name).to_owned())
}

/// Each drawable's facts, the embedded textures of one keying several alike bound by pointer.
fn model_facts(dict: &or_io::gta5::PgDictionary<GtaDrawable>, bytes: &[u8]) -> Vec<DrawableFacts> {
    let mut bindings: Option<Option<Vec<crate::bindings::DrawableBindings>>> = None;
    let mut all = Vec::new();
    for (at, drawable) in dict.entries.iter().flatten().enumerate() {
        let mut facts = drawable_facts(drawable);
        if facts.keyed_alike == Some(true)
            && let Some(bound) = bindings
                .get_or_insert_with(|| crate::bindings::of(bytes))
                .as_ref()
                .and_then(|bindings| bindings.get(at))
        {
            let mut used: BTreeSet<String> = facts
                .used
                .iter()
                .filter(|name| {
                    !facts
                        .embedded
                        .iter()
                        .any(|embedded| embedded.eq_ignore_ascii_case(name))
                })
                .cloned()
                .collect();
            used.extend(bound.bound().into_iter().map(str::to_owned));
            facts.used = used.into_iter().collect();
            facts.keyed_alike = Some(false);
        }
        all.push(facts);
    }
    all
}

/// What Vestium's checks of a model read of a drawable, as its engine reads it with CodeWalker.
fn drawable_facts(drawable: &GtaDrawable) -> DrawableFacts {
    let mut skinned = false;
    let mut vertices = Vec::new();
    let lods = drawable
        .lod_group
        .lods
        .iter()
        .map(|level| {
            let geometries: Vec<_> = level
                .models
                .iter()
                .flat_map(|model| model.geometries.iter())
                .collect();
            skinned |= geometries
                .iter()
                .any(|geometry| !geometry.matrix_palette.is_empty());
            let present = !geometries.is_empty();
            vertices.push(present.then(|| {
                let count: usize = geometries
                    .iter()
                    .map(|geometry| geometry.vertex_buffer.vertex_count())
                    .sum();
                u32::try_from(count).unwrap_or(u32::MAX)
            }));
            present.then(|| {
                let triangles: usize = geometries
                    .iter()
                    .map(|geometry| geometry.index_buffer.indices.len() / 3)
                    .sum();
                u32::try_from(triangles).unwrap_or(u32::MAX)
            })
        })
        .collect();

    let diffuse = or_io::hash::string_hash_str("DiffuseSampler");
    let bump = or_io::hash::string_hash_str("BumpSampler");
    let spec = or_io::hash::string_hash_str("SpecSampler");
    let mut facts = DrawableFacts {
        lods,
        vertices,
        skinned,
        shaders: Vec::new(),
        any_sampler: false,
        diffuse_sampler: false,
        normal_sampler: false,
        spec_sampler: false,
        embedded: Vec::new(),
        used: Vec::new(),
        keyed_alike: Some(keyed_alike(drawable)),
    };
    let Some(group) = drawable.shader_group.as_deref() else {
        return facts;
    };
    let mut used = BTreeSet::new();
    for shader in &group.shaders {
        facts.shaders.push(shader_name(shader.basis_hash.get()));
        for entry in &shader.entries {
            let EntryData::Texture(slot) = &entry.data else {
                continue;
            };
            facts.any_sampler = true;
            let name = entry.name_hash.get();
            facts.diffuse_sampler |= name == diffuse;
            facts.normal_sampler |= name == bump;
            facts.spec_sampler |= name == spec;
            if !matches!(slot, TextureSlot::Unbound)
                && let Some(texture) = group.slot_name(slot).filter(|texture| !texture.is_empty())
            {
                used.insert(texture.to_owned());
            }
        }
    }
    facts.used = used.into_iter().collect();
    facts.embedded = group
        .texture_dictionary
        .as_deref()
        .map(|dictionary| {
            dictionary
                .entries
                .iter()
                .flatten()
                .map(|texture| texture.name.clone())
                .collect()
        })
        .unwrap_or_default();
    facts
}

/// A file's facts, a Legacy model read again when they were kept before all of its drawables'
/// facts were read.
pub fn current(store: &crate::store::Store, digest: &str) -> Option<AssetFacts> {
    let found = store.facts(digest)?;
    let stale = match &found {
        AssetFacts::Model {
            enhanced: false,
            details,
            ..
        } => details.as_ref().is_none_or(|drawables| {
            drawables.iter().any(|drawable| {
                drawable.vertices.len() != drawable.lods.len() || drawable.keyed_alike != Some(false)
            })
        }),
        _ => false,
    };
    if !stale {
        return Some(found);
    }
    let Ok(bytes) = store.read_blob(digest) else {
        return Some(found);
    };
    let fresh = read(FileKind::Model, &bytes);
    let _ = store.put_facts(digest, &fresh);
    Some(fresh)
}

/// Whether several embedded textures of the drawable hold one code.
pub fn keyed_alike(drawable: &GtaDrawable) -> bool {
    drawable
        .shader_group
        .as_deref()
        .and_then(|group| group.texture_dictionary.as_deref())
        .is_some_and(|textures| {
            let mut codes = textures.codes.clone();
            codes.sort_unstable();
            codes.windows(2).any(|pair| pair[0] == pair[1])
        })
}
