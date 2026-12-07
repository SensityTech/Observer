//! What the panel draws of a garment: its model as a binary glTF, written by OpenRage's
//! `or-interchange`, and its textures as PNG, decoded by `or-io`. A garment's textures live in their
//! own `.ytd`, so the model comes without them; the panel lays the letter it shows on it.

pub use or_interchange::Bone;
use or_interchange::gltf::{self, Container};
use or_interchange::{ExtractOptions, LodSelection};
use or_io::codec::texture::{TextureSource, decode_level, encode_png};
use or_io::gta5::texture_listing::Listing;

#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    #[error(transparent)]
    Model(#[from] or_interchange::InterchangeError),
    #[error(transparent)]
    Texture(#[from] or_io::Error),
    #[error("the dictionary holds no texture")]
    NoTexture,
    #[error("the fragment carries no skeleton")]
    NoSkeleton,
}

/// The highest level of detail of every drawable of a `.ydd`, or every level with `all_levels`
/// (each mesh named after its level, `High`, `Medium`…), as one `.glb`.
pub fn model_glb(bytes: &[u8], all_levels: bool) -> Result<Vec<u8>, PreviewError> {
    let options = ExtractOptions {
        lods: if all_levels {
            LodSelection::All
        } else {
            LodSelection::Highest
        },
        textures: true,
    };
    let exported = or_interchange::export_scene("garment.ydd", bytes, "garment", None, &options)?;
    Ok(gltf::write(&exported.scene, "garment", Container::Glb).primary)
}

/// The first texture of a `.ytd` as PNG, from the largest stored level no wider nor taller than
/// `most`, or the smallest when none is.
pub fn texture_png(bytes: &[u8], most: u32) -> Result<Vec<u8>, PreviewError> {
    let listing = Listing::from_bytes(bytes)?;
    let textures = listing.textures();
    let texture = textures.first().ok_or(PreviewError::NoTexture)?;
    let source: &dyn TextureSource = texture.pixels;
    let (width, height) = source.stored_size();
    let levels = source.stored_levels().max(1);
    let level = (0..levels).find(|level| (width >> level).max(1) <= most && (height >> level).max(1) <= most);
    let image = decode_level(source, level.unwrap_or(levels - 1))?;
    Ok(encode_png(&image)?)
}

/// The size of a garment's card on the panel.
pub const THUMBNAIL: u32 = 128;

/// The skeleton of the freemode ped, read from its `.yft`: every body part and garment skins
/// against it, as none carries one of its own.
pub fn skeleton_of(yft: &[u8]) -> Result<Vec<Bone>, PreviewError> {
    use or_io::decl::File as _;
    let fragment = or_io::gta5::GtaFragType::<or_io::decl::Gen8>::from_bytes(yft)?;
    or_interchange::file::fragment_drawables(&fragment)
        .into_iter()
        .find_map(|drawable| drawable.skeleton.as_deref())
        .map(or_interchange::extract::bones_of)
        .filter(|bones| !bones.is_empty())
        .ok_or(PreviewError::NoSkeleton)
}

/// A model to draw on the ped, with the dictionary its diffuse texture lives in.
pub struct Part<'a> {
    pub name: &'a str,
    pub model: &'a [u8],
    pub diffuse: Option<&'a [u8]>,
}

/// The parts as one `.glb` skinned on `skeleton`, each part's diffuse texture laid on the
/// materials that carry none of their own: what Vestium draws of the ped and the garment on it.
pub fn dressed_glb(skeleton: &[Bone], parts: &[Part<'_>]) -> Result<Vec<u8>, PreviewError> {
    use or_io::decl::File as _;
    let options = ExtractOptions {
        lods: LodSelection::Highest,
        textures: true,
    };
    let mut builder = or_interchange::SceneBuilder::new("ped").with_reference_skeleton(skeleton.to_vec());
    let mut diffuses = Vec::new();
    for part in parts {
        let dictionary = or_io::gta5::PgDictionary::<or_io::gta5::GtaDrawable>::from_bytes(part.model)?;
        let first = builder.material_count();
        for drawable in dictionary.entries.iter().flatten() {
            builder.push(part.name, &drawable.base, &options);
        }
        if let Some(ytd) = part.diffuse {
            diffuses.push((
                first..builder.material_count(),
                texture_png(ytd, 1024)?,
                part.name,
            ));
        }
    }
    let mut scene = builder.finish();
    for (materials, png, name) in diffuses {
        let image = scene.images.len();
        scene.images.push(or_interchange::Image {
            name: format!("{name}_diffuse"),
            png,
        });
        for material in &mut scene.materials[materials] {
            material.base_colour.get_or_insert(image);
        }
    }
    Ok(gltf::write(&scene, "ped", Container::Glb).primary)
}
