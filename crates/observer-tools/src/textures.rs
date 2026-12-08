//! The texture optimiser: the heavy texture dictionaries FXServer warned of, made lighter. Each
//! texture over the longest side the owner picks is halved until it fits, from the level it already
//! stores at that size when it has one, its format kept and its mips made again; the other textures
//! keep their pixels. Only GTA V Legacy's dictionaries: one laid out for Enhanced is left, as that
//! format is not measured yet. The plan builds each new file and weighs it as FXServer does, by the
//! memory its header declares: a file that would not come out lighter is left, since `or-io` lays
//! out pages less tightly than the tools most dictionaries come from. Planning reads;
//! [`crate::fix::apply`] writes, through the journal.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use observer_clothing::textures::{self as remake, TextureError, Weighed};
use observer_domain::tools::{PlannedTexture, TextureAsked, TextureFile, TextureLeft, TextureReport};

use observer_gamefiles::rsc7;

use crate::edit::{Edit, Format, Removal, Taken};
use crate::fix::{self, ServerFolder, Unwritable};
use crate::resources::{Resource, ServerIndex, Status, StreamFile};

/// The most halvings a texture takes: a 65 536-pixel side brought to 4.
const MAX_LEVELS: u8 = 14;

/// What the optimiser plans: the report the owner reviews, and the edits a fix applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub report: TextureReport,
    pub edits: Vec<Edit>,
}

/// Whether a plan builds each new file to weigh it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gain {
    /// Built and weighed: a file that would not come out lighter is left. What the owner reviews.
    Measured,
    /// Taken from the plan the owner reviewed: the files are not built, and the write refuses one
    /// that would not come out lighter. Before a start, where time is short.
    Trusted,
}

/// How many halvings bring a texture's longest side to `max_side` or less.
pub fn levels_to(width: u32, height: u32, max_side: u32) -> u8 {
    let mut longest = width.max(height);
    let mut levels = 0;
    while longest > max_side.max(1) && levels < MAX_LEVELS {
        longest /= 2;
        levels += 1;
    }
    levels
}

/// Plans the heavy files `asked`, each found as FXServer streams it from its resource, for a
/// longest side of `max_side`. A file asked twice is planned once. Stops between files once
/// `cancel` is raised, the files left out.
pub fn plan(
    index: &ServerIndex,
    folder: &ServerFolder,
    asked: &[TextureAsked],
    max_side: u32,
    gain: Gain,
    cancel: &AtomicBool,
) -> Plan {
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    let mut edits = Vec::new();
    for asked in asked {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !seen.insert((asked.resource.as_str(), asked.file.as_str())) {
            continue;
        }
        let (file, edit) = plan_file(index, folder, asked, max_side, gain);
        files.push(file);
        edits.extend(edit);
    }
    Plan {
        report: TextureReport { max_side, files },
        edits,
    }
}

fn plan_file(
    index: &ServerIndex,
    folder: &ServerFolder,
    asked: &TextureAsked,
    max_side: u32,
    gain: Gain,
) -> (TextureFile, Option<Edit>) {
    let mut file = TextureFile {
        resource: asked.resource.clone(),
        file: asked.file.clone(),
        path: None,
        memory: 0,
        planned_memory: 0,
        textures: Vec::new(),
        left: None,
    };
    let left = |mut file: TextureFile, why| {
        file.planned_memory = file.memory;
        file.left = Some(why);
        (file, None)
    };
    let Some((resource, stream)) = find(index, asked) else {
        return left(file, TextureLeft::NotFound);
    };
    file.path = Some(stream.path.clone());
    let is_ytd = Path::new(&stream.name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("ytd"));
    if !is_ytd {
        return left(file, TextureLeft::NotYtd);
    }
    if resource.escrowed {
        return left(file, TextureLeft::Escrowed);
    }
    if resource.linked || stream.linked {
        return left(file, TextureLeft::Linked);
    }
    let (bytes, sha256) = match fix::read_writable(folder, index.refused(), &stream.path) {
        Ok(read) => read,
        Err(Unwritable::Refused) => return left(file, TextureLeft::Refused),
        Err(Unwritable::Missing) => return left(file, TextureLeft::NotFound),
        Err(Unwritable::Io(error)) => return left(file, TextureLeft::Unreadable { error }),
    };
    let Some(memory) = declared(&bytes) else {
        return left(
            file,
            TextureLeft::Unreadable {
                error: "not a resource".to_owned(),
            },
        );
    };
    file.memory = memory;
    let weighed = match remake::weigh_ytd(&bytes) {
        Ok(weighed) => weighed,
        Err(TextureError::Enhanced) => return left(file, TextureLeft::Enhanced),
        Err(error) => {
            return left(
                file,
                TextureLeft::Unreadable {
                    error: error.to_string(),
                },
            );
        }
    };
    let removals = match cut(&mut file, &bytes, &weighed, max_side, gain) {
        Ok(removals) => removals,
        Err(why) => return left(file, why),
    };
    let edit = Edit {
        path: stream.path.clone(),
        resource: resource.name.clone(),
        format: Format::Ytd,
        sha256,
        removals,
    };
    (file, Some(edit))
}

/// The removals that bring every texture of `weighed` over `max_side` to fit, each texture over it
/// listed in `file`, and, when measured, the memory the file Observer would write declares; why
/// the file is left otherwise.
fn cut(
    file: &mut TextureFile,
    bytes: &[u8],
    weighed: &[Weighed],
    max_side: u32,
    gain: Gain,
) -> Result<Vec<Removal>, TextureLeft> {
    let mut removals = Vec::new();
    for texture in weighed {
        let levels = levels_to(texture.width, texture.height, max_side);
        if levels == 0 {
            continue;
        }
        let taken = if texture.reducible { levels } else { 0 };
        file.textures.push(planned(texture, taken));
        if taken > 0 {
            removals.push(Removal {
                index: texture.index,
                hash: texture.hash,
                taken: Taken::Levels(taken),
            });
        }
    }
    if removals.is_empty() {
        return Err(if file.textures.is_empty() {
            TextureLeft::Small
        } else {
            TextureLeft::NotReducible
        });
    }
    if gain == Gain::Trusted {
        file.planned_memory = file.memory;
        return Ok(removals);
    }
    let cuts: Vec<(usize, u8)> = removals
        .iter()
        .map(|removal| (removal.index, levels_of(removal)))
        .collect();
    let rebuilt = remake::reduce_ytd(bytes, &cuts).map_err(|error| TextureLeft::Unreadable {
        error: error.to_string(),
    })?;
    match declared(&rebuilt) {
        Some(planned) if planned < file.memory => file.planned_memory = planned,
        _ => return Err(TextureLeft::NoGain),
    }
    Ok(removals)
}

/// What a resource declares it takes in memory: its system segment and its graphics one.
pub fn declared(bytes: &[u8]) -> Option<u64> {
    rsc7::memory(bytes).map(|(system, graphics)| system + graphics)
}

fn levels_of(removal: &Removal) -> u8 {
    match removal.taken {
        Taken::Levels(levels) => levels,
        Taken::Entry(_) => 0,
    }
}

/// The file FXServer streams under `asked`: the one it sends of that name, in the resource of that
/// name it loads.
fn find<'a>(index: &'a ServerIndex, asked: &TextureAsked) -> Option<(&'a Resource, &'a StreamFile)> {
    let resource = index
        .resources()
        .iter()
        .find(|resource| resource.name == asked.resource && resource.status != Status::Duplicate)?;
    let stream = resource
        .stream
        .iter()
        .find(|stream| stream.sent && stream.name == asked.file)?;
    Some((resource, stream))
}

fn planned(texture: &Weighed, levels: u8) -> PlannedTexture {
    let (new_width, new_height) = if levels == 0 {
        (texture.width, texture.height)
    } else {
        remake::reduced_sides(texture.width, texture.height, levels)
    };
    PlannedTexture {
        name: texture.name.clone(),
        width: texture.width,
        height: texture.height,
        format: texture.format.clone(),
        levels,
        new_width,
        new_height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texture_is_halved_until_its_longest_side_fits() {
        assert_eq!(levels_to(4096, 4096, 1024), 2);
        assert_eq!(levels_to(4096, 1024, 2048), 1);
        assert_eq!(levels_to(1024, 4096, 1024), 2);
        assert_eq!(levels_to(1024, 1024, 1024), 0);
        assert_eq!(levels_to(1500, 300, 1024), 1);
        assert_eq!(levels_to(u32::MAX, 4, 512), MAX_LEVELS);
    }
}
