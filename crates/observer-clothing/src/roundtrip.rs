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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub identical: bool,
    pub same_content: bool,
    pub stable: bool,
}

/// Where a round trip stopped.
#[derive(Debug, thiserror::Error)]
pub enum Stop {
    #[error("read: {0}")]
    Read(or_io::Error),
    #[error("write: {0}")]
    Write(or_io::Error),
    #[error("read back: {0}")]
    ReadBack(or_io::Error),
}

pub fn roundtrip(kind: Kind, bytes: &[u8]) -> Result<Outcome, Stop> {
    match kind {
        Kind::Drawables => asset(bytes, "ydd"),
        Kind::Textures => asset(bytes, "ytd"),
        Kind::Variation => typed::<CPedVariationInfo>(bytes),
        Kind::CreatureMetadata => typed::<CCreatureMetaData>(bytes),
    }
}

fn asset(bytes: &[u8], ext: &str) -> Result<Outcome, Stop> {
    let read = or_io::from_bytes_as(bytes, ext).map_err(Stop::Read)?;
    let written = read.to_bytes().map_err(Stop::Write)?;
    let again = or_io::from_bytes_as(&written, ext).map_err(Stop::ReadBack)?;
    let rewritten = again.to_bytes().map_err(Stop::Write)?;
    Ok(Outcome {
        identical: written == bytes,
        same_content: again == read,
        stable: rewritten == written,
    })
}

fn typed<T: File + PartialEq>(bytes: &[u8]) -> Result<Outcome, Stop> {
    let read = T::from_bytes(bytes).map_err(Stop::Read)?;
    let written = read.to_bytes().map_err(Stop::Write)?;
    let again = T::from_bytes(&written).map_err(Stop::ReadBack)?;
    let rewritten = again.to_bytes().map_err(Stop::Write)?;
    Ok(Outcome {
        identical: written == bytes,
        same_content: again == read,
        stable: rewritten == written,
    })
}
