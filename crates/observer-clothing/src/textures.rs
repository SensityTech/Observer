//! Textures made and remade by `or-io`'s authoring, as Vestium's engine makes them: an image
//! (PNG, JPEG, TGA, BMP, TIFF, DDS, PSD) into a one-texture `.ytd`, and a `.ytd` optimised —
//! resized, rounded to powers of two, compressed to BC1 or BC3 and given its mips.

use std::path::Path;

use image::imageops::FilterType;
use observer_domain::clothing::{TextureCompression, TextureFacts, TextureOptimise, UnchangedCause};
use or_io::authoring::texture_import::{self, SourceFormat};
use or_io::authoring::{TextureBuildOptions, automatic_format, is_encodable};
use or_io::codec::texture::{GrcTextureFormat, RgbaImage, TextureSource, decode_level};
use or_io::decl::File as _;
use or_io::gta5::PgDictionary;
use or_io::gta5::gen8::GrcTexture;

const MIN_SIDE: u32 = 4;
const MAX_SIDE: u32 = 8192;

#[derive(Debug, thiserror::Error)]
pub enum TextureError {
    #[error("{0} is not an image a texture is made from")]
    NotAnImage(String),
    #[error("the .ytd holds no texture")]
    Empty,
    #[error("the texture is laid out for Enhanced")]
    Enhanced,
    #[error(transparent)]
    OrIo(#[from] or_io::Error),
    #[error("the image could not be resized")]
    Resize,
    #[error("the dictionary holds no texture at position {0}")]
    NoTexture(usize),
    #[error(
        "the texture {0} is not one Observer remakes: a cube, a volume, a cut texture or a format it does not encode"
    )]
    NotReducible(String),
}

impl TextureError {
    pub fn cause(&self) -> UnchangedCause {
        match self {
            Self::NotAnImage(_) | Self::OrIo(_) => UnchangedCause::Unreadable,
            Self::Empty => UnchangedCause::Empty,
            Self::Enhanced => UnchangedCause::Enhanced,
            Self::Resize => UnchangedCause::Resize,
            Self::NoTexture(_) => UnchangedCause::NoTexture,
            Self::NotReducible(_) => UnchangedCause::Unwritable,
        }
    }
}

/// Whether `name` is an image `image_to_ytd` reads.
pub fn is_image(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(SourceFormat::from_extension)
        .is_some_and(|format| !matches!(format, SourceFormat::Hdr | SourceFormat::Exr))
}

/// Levels down to the one whose shorter side is a single 4×4 block, Vestium's rule: deeper ones
/// are declared longer than they are stored.
fn mip_levels(width: u32, height: u32) -> u32 {
    let mut levels = 1;
    let mut shorter = width.min(height);
    while shorter / 2 >= MIN_SIDE {
        shorter /= 2;
        levels += 1;
    }
    levels
}

fn nearest_power_of_two(value: u32) -> u32 {
    if value <= MIN_SIDE {
        return MIN_SIDE;
    }
    let lower = 1_u32 << value.ilog2();
    let upper = lower.saturating_mul(2);
    if value - lower <= upper - value {
        lower
    } else {
        upper
    }
}

/// A side as Vestium's optimiser sizes it: halved, capped, rounded to a power of two, and a
/// multiple of 4 for the BC blocks.
fn target_side(side: u32, options: &TextureOptimise) -> u32 {
    let mut result = side;
    if options.halve {
        result = (result / 2).max(MIN_SIDE);
    }
    if let Some(most) = options.max_size.filter(|most| *most > 0) {
        result = result.min(most);
    }
    if options.power_of_two {
        result = nearest_power_of_two(result);
    }
    result = (result - result % 4).max(MIN_SIDE);
    result.clamp(MIN_SIDE, MAX_SIDE)
}

fn resized(image: RgbaImage, width: u32, height: u32) -> Result<RgbaImage, TextureError> {
    if image.width == width && image.height == height {
        return Ok(image);
    }
    let is_srgb = image.is_srgb;
    let buffer =
        image::RgbaImage::from_raw(image.width, image.height, image.data).ok_or(TextureError::Resize)?;
    let out = image::imageops::resize(&buffer, width, height, FilterType::Lanczos3);
    Ok(RgbaImage {
        width,
        height,
        data: out.into_raw(),
        is_srgb,
    })
}

fn encode(
    texture: &mut GrcTexture,
    image: &RgbaImage,
    format: GrcTextureFormat,
    mipmaps: bool,
) -> Result<(), TextureError> {
    let options = TextureBuildOptions {
        mip_levels: Some(if mipmaps {
            mip_levels(image.width, image.height)
        } else {
            1
        }),
        srgb: image.is_srgb,
        allow_npot: true,
        ..TextureBuildOptions::default()
    };
    crate::work::encode(|| texture.set_pixels(format, image, &options))?;
    Ok(())
}

fn facts(texture: &GrcTexture) -> TextureFacts {
    TextureFacts {
        name: texture.name.clone(),
        width: u32::from(texture.width),
        height: u32::from(texture.height),
        mips: u32::from(texture.mip_count),
        format: format!("{:?}", texture.pixel_format()),
    }
}

/// An image file's pixels, by its extension.
pub fn decode_image(file_name: &str, bytes: &[u8]) -> Result<RgbaImage, TextureError> {
    let format = Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(SourceFormat::from_extension)
        .ok_or_else(|| TextureError::NotAnImage(file_name.to_owned()))?;
    Ok(texture_import::decode(format, bytes)?)
}

/// An image as a one-texture `.ytd`, the texture named `name`, at its size, BC1 or BC3 by its
/// alpha, with its mips.
pub fn image_to_ytd(file_name: &str, bytes: &[u8], name: &str) -> Result<Vec<u8>, TextureError> {
    let image = decode_image(file_name, bytes)?;
    let mut texture = GrcTexture {
        name: name.to_owned(),
        ..GrcTexture::default()
    };
    let compression = automatic_format(&image);
    encode(&mut texture, &image, compression, true)?;
    let mut dictionary = PgDictionary::<GrcTexture>::default();
    dictionary.insert(texture);
    Ok(dictionary.to_bytes()?)
}

/// A `.ytd` with every texture remade as the options say, and what each became.
pub fn optimise_ytd(
    bytes: &[u8],
    options: &TextureOptimise,
) -> Result<(Vec<u8>, Vec<TextureFacts>), TextureError> {
    let mut dictionary = legacy_dictionary(bytes)?;
    if dictionary.entries.iter().flatten().next().is_none() {
        return Err(TextureError::Empty);
    }
    let mut made = Vec::new();
    for texture in dictionary.entries.iter_mut().flatten() {
        let current = texture.pixel_format();
        let image = decode_level(&**texture, 0)?;
        let width = target_side(image.width, options);
        let height = target_side(image.height, options);
        let image = resized(image, width, height)?;
        let format = match options.compression {
            TextureCompression::Keep if is_encodable(current) => current,
            TextureCompression::Automatic | TextureCompression::Keep => automatic_format(&image),
            TextureCompression::Bc1 => GrcTextureFormat::DXT1,
            TextureCompression::Bc3 => GrcTextureFormat::DXT5,
        };
        encode(texture, &image, format, options.mipmaps)?;
        made.push(facts(texture));
    }
    Ok((dictionary.to_bytes()?, made))
}

/// A texture of a dictionary, as the server tools weigh it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weighed {
    /// Its position in the dictionary.
    pub index: usize,
    /// The hash the dictionary keys it by.
    pub hash: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub mips: u32,
    /// `DXT1`, `DXT5`, `A8R8G8B8`…
    pub format: String,
    /// Its pixels and mips, in bytes.
    pub bytes: u64,
    /// Its sides can be halved here: a flat texture, no level cut from it, in a format `or-io`
    /// encodes again.
    pub reducible: bool,
}

/// The hash a dictionary keys a texture named `name` by.
pub fn texture_hash(name: &str) -> u32 {
    or_io::hash::string_hash_str(name)
}

/// The textures of a GTA V `.ytd`, in its order. A dictionary laid out for Enhanced is refused.
pub fn weigh_ytd(bytes: &[u8]) -> Result<Vec<Weighed>, TextureError> {
    let dictionary = legacy_dictionary(bytes)?;
    Ok(dictionary
        .codes
        .iter()
        .zip(&dictionary.entries)
        .enumerate()
        .filter_map(|(index, (hash, texture))| {
            let texture = texture.as_deref()?;
            Some(Weighed {
                index,
                hash: *hash,
                name: texture.name.clone(),
                width: u32::from(texture.width),
                height: u32::from(texture.height),
                mips: u32::from(texture.mip_count),
                format: format!("{:?}", texture.pixel_format()),
                bytes: texture.payload_size() as u64,
                reducible: reducible(texture),
            })
        })
        .collect())
}

/// A texture's sides once halved `levels` times, kept to whole 4×4 blocks.
pub fn reduced_sides(width: u32, height: u32, levels: u8) -> (u32, u32) {
    let side = |side: u32| {
        let halved = side >> levels.min(31);
        (halved - halved % 4).max(MIN_SIDE)
    };
    (side(width), side(height))
}

/// A GTA V `.ytd` with the textures `cuts` names (position, levels) made smaller: their sides
/// halved that many times, from the level the texture already stores at that size when it has
/// one, else resized; their format kept and their mips made again. The other textures keep their
/// pixels.
pub fn reduce_ytd(bytes: &[u8], cuts: &[(usize, u8)]) -> Result<Vec<u8>, TextureError> {
    let mut dictionary = legacy_dictionary(bytes)?;
    for &(index, levels) in cuts {
        let texture = dictionary
            .entries
            .get_mut(index)
            .and_then(Option::as_deref_mut)
            .ok_or(TextureError::NoTexture(index))?;
        if levels == 0 {
            continue;
        }
        if !reducible(texture) {
            return Err(TextureError::NotReducible(texture.name.clone()));
        }
        let format = texture.pixel_format();
        let (full_width, full_height) = (u32::from(texture.width), u32::from(texture.height));
        let (width, height) = reduced_sides(full_width, full_height, levels);
        let level = u32::from(levels);
        let stored = level < texture.stored_levels()
            && format.mip_dimensions(full_width, full_height, level) == (width, height);
        let image = if stored {
            decode_level(&*texture, level)?
        } else {
            resized(decode_level(&*texture, 0)?, width, height)?
        };
        encode(texture, &image, format, true)?;
    }
    Ok(dictionary.to_bytes()?)
}

fn legacy_dictionary(bytes: &[u8]) -> Result<PgDictionary<GrcTexture>, TextureError> {
    PgDictionary::<GrcTexture>::from_bytes(bytes).map_err(|error| {
        if or_io::gta5::texture_listing::Listing::from_bytes(bytes)
            .is_ok_and(|listing| matches!(listing, or_io::gta5::texture_listing::Listing::Enhanced(_)))
        {
            TextureError::Enhanced
        } else {
            TextureError::OrIo(error)
        }
    })
}

/// Only such a texture is remade without changing its kind.
fn reducible(texture: &GrcTexture) -> bool {
    texture.image_type == 0
        && texture.depth <= 1
        && texture.layer_count == 0
        && texture.cut_mip_levels == 0
        && is_encodable(texture.pixel_format())
}

/// A dictionary of flat textures, each named, sized and filled with a gradient, BC1 with its mips:
/// what other crates' tests work on.
#[cfg(any(test, feature = "test-support"))]
pub fn sample_ytd(textures: &[(&str, u32, u32)]) -> Vec<u8> {
    let mut dictionary = PgDictionary::<GrcTexture>::default();
    for &(name, width, height) in textures {
        let data = (0..width * height)
            .flat_map(|at| {
                let [low, high, ..] = at.to_le_bytes();
                [low, high, 128, 255]
            })
            .collect();
        let image = RgbaImage {
            width,
            height,
            data,
            is_srgb: true,
        };
        let mut texture = GrcTexture {
            name: name.to_owned(),
            ..GrcTexture::default()
        };
        #[allow(clippy::expect_used, reason = "test support: a gradient always encodes")]
        encode(&mut texture, &image, GrcTextureFormat::DXT1, true).expect("a gradient encodes");
        dictionary.insert(texture);
    }
    #[allow(clippy::expect_used, reason = "test support: a dictionary always writes")]
    dictionary.to_bytes().expect("a dictionary writes")
}

#[cfg(test)]
mod tests;
