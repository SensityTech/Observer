//! What a file of a project is, read once by `or-io` when it comes in: a model's drawables, a
//! texture dictionary's textures, and whether it reads at all.

use observer_domain::clothing::{AssetFacts, TextureFacts};
use or_io::Asset;
use or_io::gta5::texture_listing::Listing;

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
            },
            Ok(Asset::DrawableDictGen9(dict)) => AssetFacts::Model {
                size,
                drawables: count(dict.entries.len()),
                enhanced: true,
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
