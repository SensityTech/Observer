//! The changes a tool plans in the server folder, file by file. A plan names every entry it takes out
//! of a file and the copy that stays in its place, so that the change can be checked again later and
//! undone when the copy kept is gone, or every texture it makes smaller and by how much. Its digest names it: the owner confirms a fix by the digest of
//! the plan they saw, and nothing is applied unless a fresh scan plans exactly that.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// What a file holds, which says how entries are taken out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// A `.ytyp`: entries are positions in its archetype list.
    Ytyp,
    /// A model-info `.meta`: entries are ordinals of the `Item`s of its `InitDatas`.
    ModelInfo,
    /// A GTA V texture dictionary: entries are positions of its textures, which stay, only
    /// smaller.
    Ytd,
}

/// One file to change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit {
    /// The file, relative to the server folder, components joined by `/`.
    pub path: String,
    /// The resource the file belongs to.
    pub resource: String,
    pub format: Format,
    /// The SHA-256 of the file when the plan was made: a file changed since is left alone.
    pub sha256: [u8; 32],
    /// The entries to take out, in no particular order.
    pub removals: Vec<Removal>,
}

/// One entry taken out of a file, or a texture's largest levels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Removal {
    /// Its position in the file as it was before any change: an archetype index, an item ordinal or
    /// a texture's position in its dictionary.
    pub index: usize,
    /// The name hash it registers, or the one its dictionary keys the texture by.
    pub hash: u32,
    pub taken: Taken,
}

/// What a removal takes out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Taken {
    /// The entry itself; this copy keeps registering its hash once it is gone.
    Entry(Keeper),
    /// That many of a texture's largest levels, each halving its sides: the texture stays.
    Levels(u8),
}

impl Removal {
    /// The copy that stands in for the entry; `None` for a texture's levels.
    pub fn keeper(&self) -> Option<&Keeper> {
        match &self.taken {
            Taken::Entry(keeper) => Some(keeper),
            Taken::Levels(_) => None,
        }
    }
}

/// The copy of an archetype that stays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keeper {
    /// Its file, relative to the server folder; the edited file itself when both copies share it.
    pub path: String,
    pub format: Format,
    /// Its position in its file as it was when the plan was made.
    pub index: usize,
    /// The SHA-256 of its file when the plan was made.
    pub sha256: [u8; 32],
}

impl Format {
    /// Its name in a plan's digest, which must never change.
    const fn digest_name(self) -> &'static [u8] {
        match self {
            Self::Ytyp => b"ytyp",
            Self::ModelInfo => b"modelInfo",
            Self::Ytd => b"ytd",
        }
    }

    /// A removal takes its entry out of the file, which moves the ones after it; a texture's
    /// levels leave every texture where it was.
    pub const fn takes_entries_out(self) -> bool {
        match self {
            Self::Ytyp | Self::ModelInfo => true,
            Self::Ytd => false,
        }
    }
}

/// The SHA-256 that names a plan: over its files by path, each file's entries by position, and for
/// each entry its hash and the copy kept, every field length-prefixed. The order the analysis lists
/// files and entries in does not change it; any change to what would be written, or to the file it
/// would be written over, does.
pub fn plan_digest(edits: &[Edit]) -> [u8; 32] {
    fn text(digest: &mut Sha256, text: &str) {
        digest.update((text.len() as u64).to_le_bytes());
        digest.update(text.as_bytes());
    }
    fn number(digest: &mut Sha256, value: usize) {
        digest.update((value as u64).to_le_bytes());
    }

    let mut ordered: Vec<&Edit> = edits.iter().collect();
    ordered.sort_by(|a, b| a.path.cmp(&b.path));
    let mut digest = Sha256::new();
    digest.update(b"observer-plan-1");
    number(&mut digest, ordered.len());
    for edit in ordered {
        text(&mut digest, &edit.path);
        text(&mut digest, &edit.resource);
        digest.update(edit.format.digest_name());
        digest.update(edit.sha256);
        let mut removals: Vec<&Removal> = edit.removals.iter().collect();
        removals.sort_by_key(|removal| removal.index);
        number(&mut digest, removals.len());
        for removal in removals {
            number(&mut digest, removal.index);
            digest.update(removal.hash.to_le_bytes());
            match &removal.taken {
                Taken::Entry(keeper) => {
                    text(&mut digest, &keeper.path);
                    digest.update(keeper.format.digest_name());
                    number(&mut digest, keeper.index);
                    digest.update(keeper.sha256);
                }
                Taken::Levels(levels) => {
                    // No path is that long: a texture's levels never read as a copy kept.
                    digest.update(u64::MAX.to_le_bytes());
                    digest.update([*levels]);
                }
            }
        }
    }
    digest.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn removal(index: usize, hash: u32) -> Removal {
        Removal {
            index,
            hash,
            taken: Taken::Entry(Keeper {
                path: "resources/props/stream/props.ytyp".to_owned(),
                format: Format::Ytyp,
                index: 7,
                sha256: [3; 32],
            }),
        }
    }

    fn edit(path: &str, removals: Vec<Removal>) -> Edit {
        Edit {
            path: path.to_owned(),
            resource: "props".to_owned(),
            format: Format::Ytyp,
            sha256: [1; 32],
            removals,
        }
    }

    #[test]
    fn a_plan_s_digest_ignores_the_order_it_was_listed_in() {
        let a = edit(
            "resources/props/stream/a.ytyp",
            vec![removal(0, 1), removal(4, 2)],
        );
        let b = edit("resources/props/stream/b.ytyp", vec![removal(2, 3)]);
        let reversed = edit(
            "resources/props/stream/a.ytyp",
            vec![removal(4, 2), removal(0, 1)],
        );

        assert_eq!(
            plan_digest(&[a.clone(), b.clone()]),
            plan_digest(&[b.clone(), reversed])
        );
        assert_ne!(plan_digest(std::slice::from_ref(&a)), plan_digest(&[a, b]));
    }

    #[test]
    fn a_plan_s_digest_changes_with_any_file_entry_or_copy_kept() {
        fn keeper(edit: &mut Edit) -> &mut Keeper {
            match &mut edit.removals[0].taken {
                Taken::Entry(keeper) => keeper,
                Taken::Levels(_) => unreachable!(),
            }
        }
        let base = edit("resources/props/stream/a.ytyp", vec![removal(0, 1)]);
        let digest = plan_digest(std::slice::from_ref(&base));
        let mut other_file = base.clone();
        other_file.sha256 = [2; 32];
        let mut other_entry = base.clone();
        other_entry.removals[0].index = 1;
        let mut other_keeper = base.clone();
        keeper(&mut other_keeper).sha256 = [4; 32];
        let mut other_format = base.clone();
        keeper(&mut other_format).format = Format::ModelInfo;
        let mut levels = base.clone();
        levels.removals[0].taken = Taken::Levels(1);
        let mut more_levels = base.clone();
        more_levels.removals[0].taken = Taken::Levels(2);

        for changed in [
            other_file,
            other_entry,
            other_keeper,
            other_format,
            levels.clone(),
        ] {
            assert_ne!(plan_digest(&[changed]), digest);
        }
        assert_ne!(plan_digest(&[]), digest);
        assert_eq!(plan_digest(&[]), plan_digest(&[]));
        assert_ne!(plan_digest(&[levels]), plan_digest(&[more_levels]));
    }

    #[test]
    fn an_archetype_plan_s_digest_is_the_one_it_was_before_textures_were_planned() {
        // Staged before an upgrade, a plan must still be found the same after it.
        let plan = [edit("resources/props/stream/a.ytyp", vec![removal(0, 1)])];

        assert_eq!(
            observer_domain::tools::sha256_hex(&plan_digest(&plan)),
            "cad70d023589835fbec58efe5e8701f8ef5cd96dbc3a6d7fd875d4648da485bb"
        );
    }
}
