//! Reads a file of a clothing resource and writes it back, to see what `or-io` keeps: the same
//! bytes, or other bytes that read back to the same content and write again unchanged.

use or_io::decl::File;
use or_io::meta::typed::{CCreatureMetaData, CPedVariationInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Drawables,
    Textures,
    Variation,
    CreatureMetadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub identical: bool,
    pub same_content: bool,
    pub stable: bool,
}

pub fn roundtrip(kind: Kind, bytes: &[u8]) -> Result<Outcome, or_io::Error> {
    match kind {
        Kind::Drawables => asset(bytes, "ydd"),
        Kind::Textures => asset(bytes, "ytd"),
        Kind::Variation => typed::<CPedVariationInfo>(bytes),
        Kind::CreatureMetadata => typed::<CCreatureMetaData>(bytes),
    }
}

fn asset(bytes: &[u8], ext: &str) -> Result<Outcome, or_io::Error> {
    let read = or_io::from_bytes_as(bytes, ext)?;
    let written = read.to_bytes()?;
    let again = or_io::from_bytes_as(&written, ext)?;
    let rewritten = again.to_bytes()?;
    Ok(Outcome {
        identical: written == bytes,
        same_content: again == read,
        stable: rewritten == written,
    })
}

fn typed<T: File + PartialEq>(bytes: &[u8]) -> Result<Outcome, or_io::Error> {
    let read = T::from_bytes(bytes)?;
    let written = read.to_bytes()?;
    let again = T::from_bytes(&written)?;
    let rewritten = again.to_bytes()?;
    Ok(Outcome {
        identical: written == bytes,
        same_content: again == read,
        stable: rewritten == written,
    })
}
