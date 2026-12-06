//! What the panel draws of a garment: its model as a binary glTF, written by OpenRage's
//! `or-interchange`, and its textures as PNG, decoded by `or-io`. A garment's textures live in their
//! own `.ytd`, so the model comes without them; the panel lays the letter it shows on it.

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
}

/// The highest level of detail of every drawable of a `.ydd`, as one `.glb`.
pub fn model_glb(bytes: &[u8]) -> Result<Vec<u8>, PreviewError> {
    let options = ExtractOptions {
        lods: LodSelection::Highest,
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
