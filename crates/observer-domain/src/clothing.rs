//! Clothing projects for the freemode peds, as the panel edits them and Observer stores them: the
//! packs a project builds into one FiveM resource, their garments, the places held for later and
//! the places Rockstar keeps. Ported from Vestium's project manifest; the rules that number, check
//! and build a project live in `observer-clothing`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The freemode ped a garment is made for: `mp_m_freemode_01` or `mp_f_freemode_01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Gender {
    Male,
    Female,
}

impl Gender {
    pub const ALL: [Self; 2] = [Self::Male, Self::Female];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Male => "male",
            Self::Female => "female",
        }
    }

    /// `m` or `f`, as the game's file names spell it.
    pub const fn letter(self) -> &'static str {
        match self {
            Self::Male => "m",
            Self::Female => "f",
        }
    }

    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Male => Self::Female,
            Self::Female => Self::Male,
        }
    }
}

/// A component is worn on the body; a prop is attached at an anchor (hats, glasses, watches).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SlotKind {
    Component,
    Prop,
}

/// The twelve component slots in the order of their game ids (0 to 11), then the thirteen prop
/// slots in the order of their anchors (0 to 12), named as the game's files name them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Slot {
    #[serde(rename = "head")]
    Head,
    #[serde(rename = "berd")]
    Berd,
    #[serde(rename = "hair")]
    Hair,
    #[serde(rename = "uppr")]
    Uppr,
    #[serde(rename = "lowr")]
    Lowr,
    #[serde(rename = "hand")]
    Hand,
    #[serde(rename = "feet")]
    Feet,
    #[serde(rename = "teef")]
    Teef,
    #[serde(rename = "accs")]
    Accs,
    #[serde(rename = "task")]
    Task,
    #[serde(rename = "decl")]
    Decl,
    #[serde(rename = "jbib")]
    Jbib,
    #[serde(rename = "p_head")]
    PHead,
    #[serde(rename = "p_eyes")]
    PEyes,
    #[serde(rename = "p_ears")]
    PEars,
    #[serde(rename = "p_mouth")]
    PMouth,
    #[serde(rename = "p_lhand")]
    PLhand,
    #[serde(rename = "p_rhand")]
    PRhand,
    #[serde(rename = "p_lwrist")]
    PLwrist,
    #[serde(rename = "p_rwrist")]
    PRwrist,
    #[serde(rename = "p_hip")]
    PHip,
    #[serde(rename = "p_lfoot")]
    PLfoot,
    #[serde(rename = "p_rfoot")]
    PRfoot,
    #[serde(rename = "p_unk1")]
    PUnk1,
    #[serde(rename = "p_unk2")]
    PUnk2,
}

impl Slot {
    pub const ALL: [Self; 25] = [
        Self::Head,
        Self::Berd,
        Self::Hair,
        Self::Uppr,
        Self::Lowr,
        Self::Hand,
        Self::Feet,
        Self::Teef,
        Self::Accs,
        Self::Task,
        Self::Decl,
        Self::Jbib,
        Self::PHead,
        Self::PEyes,
        Self::PEars,
        Self::PMouth,
        Self::PLhand,
        Self::PRhand,
        Self::PLwrist,
        Self::PRwrist,
        Self::PHip,
        Self::PLfoot,
        Self::PRfoot,
        Self::PUnk1,
        Self::PUnk2,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Berd => "berd",
            Self::Hair => "hair",
            Self::Uppr => "uppr",
            Self::Lowr => "lowr",
            Self::Hand => "hand",
            Self::Feet => "feet",
            Self::Teef => "teef",
            Self::Accs => "accs",
            Self::Task => "task",
            Self::Decl => "decl",
            Self::Jbib => "jbib",
            Self::PHead => "p_head",
            Self::PEyes => "p_eyes",
            Self::PEars => "p_ears",
            Self::PMouth => "p_mouth",
            Self::PLhand => "p_lhand",
            Self::PRhand => "p_rhand",
            Self::PLwrist => "p_lwrist",
            Self::PRwrist => "p_rwrist",
            Self::PHip => "p_hip",
            Self::PLfoot => "p_lfoot",
            Self::PRfoot => "p_rfoot",
            Self::PUnk1 => "p_unk1",
            Self::PUnk2 => "p_unk2",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|slot| slot.name() == name)
    }

    /// The slot's place among the 25: its component id, or 12 plus its anchor.
    pub fn index(self) -> u8 {
        let position = Self::ALL
            .iter()
            .position(|slot| *slot == self)
            .unwrap_or_default();
        u8::try_from(position).unwrap_or_default()
    }

    pub fn kind(self) -> SlotKind {
        if self.index() < 12 {
            SlotKind::Component
        } else {
            SlotKind::Prop
        }
    }

    pub fn is_component(self) -> bool {
        self.kind() == SlotKind::Component
    }

    pub fn is_prop(self) -> bool {
        self.kind() == SlotKind::Prop
    }

    pub fn component_id(self) -> Option<u8> {
        self.is_component().then(|| self.index())
    }

    pub fn anchor_id(self) -> Option<u8> {
        self.is_prop().then(|| self.index() - 12)
    }

    /// The component id, or the anchor: the number a slot is listed under in the game's files.
    pub fn game_id(self) -> u8 {
        self.anchor_id().unwrap_or_else(|| self.index())
    }

    pub fn from_component_id(id: u8) -> Option<Self> {
        Self::ALL
            .get(usize::from(id))
            .copied()
            .filter(|slot| slot.is_component())
    }

    pub fn from_anchor_id(id: u8) -> Option<Self> {
        Self::ALL.get(usize::from(id) + 12).copied()
    }
}

/// `u`, universal, or `r`, a drawable that carries skin tone data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Skin {
    #[default]
    #[serde(rename = "u")]
    U,
    #[serde(rename = "r")]
    R,
}

impl Skin {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::U => "u",
            Self::R => "r",
        }
    }
}

/// A garment, or a dummy that holds its place so that the garments after it keep their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ItemKind {
    Drawable,
    Dummy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TextureKind {
    File,
    /// Holds its letter: the letters after it do not move.
    Dummy,
}

/// What a mask does to the vanilla hair under it: `full` takes it off (alt 1), `partial` keeps it,
/// at most lightly reshaped (alt 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum HairSwitch {
    Partial,
    Full,
}

/// Why a garment taken from a resource could not keep its place: it waits outside every pack until
/// someone moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum SetAsideReason {
    /// Its place is one Rockstar keeps for the consoles in the collection the pack replaces.
    Gen9Locked,
    /// Its place is past the slot's limit.
    SlotOverflow,
    /// Another garment holds the same place.
    DuplicatePosition,
    /// Its collection is already another pack's.
    CollectionConflict,
}

/// A texture of a garment; the order of a garment's textures gives their letters, `a` to `z`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TextureRef {
    pub id: String,
    pub kind: TextureKind,
    /// The digest of the `.ytd` in the project's files; none for a dummy.
    pub asset: Option<String>,
    /// The letter the file was named with when it came in, which the checks compare with the
    /// letter its place gives it.
    #[serde(default)]
    pub source_letter: Option<String>,
}

/// A garment or a dummy of a pack. Its place in its slot is its rank among the items of the same
/// pack, gender and slot, in the project's order, the places Rockstar keeps skipped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Item {
    pub id: String,
    pub kind: ItemKind,
    pub gender: Gender,
    pub slot: Slot,
    /// Components only.
    pub skin: Option<Skin>,
    pub label: String,
    /// The digest of the `.ydd`; none for a dummy.
    pub asset: Option<String>,
    /// The first-person model, `_1.ydd`.
    #[serde(default)]
    pub first_person: Option<String>,
    /// The cloth physics, `.yld`.
    #[serde(default)]
    pub physics: Option<String>,
    /// The other alternate models, `_2.ydd`, `_3.ydd`, in order.
    #[serde(default)]
    pub alternates: Vec<String>,
    #[serde(default)]
    pub textures: Vec<TextureRef>,
    /// Feet only: the heel height, written to the ped variation.
    #[serde(default)]
    pub high_heels: Option<f32>,
    /// Masks only.
    #[serde(default)]
    pub hair_switch: Option<HairSwitch>,
    /// Hats only: how far the hair under them is squashed, `-0.5` partly and `-1` fully.
    #[serde(default)]
    pub hair_scale: Option<f32>,
    /// The ped behaviour flags Vestium exposes, as a mask.
    #[serde(default)]
    pub behaviour_flags: u32,
    /// The cloth sound, a name like `shoe_high_heels` or a `hash_XXXXXXXX` literal.
    #[serde(default)]
    pub audio_preset: Option<String>,
    /// Props only: drawn with transparency.
    #[serde(default)]
    pub prop_render_alpha: bool,
    /// Kept out of the shops: listed among the hidden places, as a dummy is.
    #[serde(default)]
    pub shop_hidden: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    /// The name of the `.ydd` it came in as.
    #[serde(default)]
    pub source_file_name: Option<String>,
    #[serde(default)]
    pub creator: Option<String>,
    #[serde(default)]
    pub creator_url: Option<String>,
    /// None while the item waits outside every pack.
    pub pack_id: Option<String>,
    #[serde(default)]
    pub set_aside: Option<SetAsideReason>,
}

impl Item {
    pub fn is_dummy(&self) -> bool {
        self.kind == ItemKind::Dummy
    }
}

/// A new collection of Observer's own, or one that takes the place of a Rockstar collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PackMode {
    Addon,
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LockReason {
    /// No file at all on PC.
    Missing,
    /// A console stub on PC.
    Stub,
}

/// A place of a replaced collection that the PC game refuses, because Rockstar keeps it for the
/// consoles. No item ever takes it; the build writes the vanilla entry there as it was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Gen9Lock {
    pub gender: Gender,
    pub slot: Slot,
    pub position: u16,
    pub texture_count: u8,
    pub behaviour_flags: u32,
    pub heel_height: f32,
    pub skin: Skin,
    pub has_first_person: bool,
    #[serde(default)]
    pub alternate_count: Option<u8>,
    /// Head props: the hair squash of the vanilla entry.
    #[serde(default)]
    pub expression_mod: Option<f32>,
    #[serde(default)]
    pub render_alpha: bool,
    pub reason: LockReason,
}

/// One collection of a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Pack {
    pub id: String,
    /// The collection's name for an addon pack (`c_rivtech_pack_01`), a display name for a
    /// replacement.
    pub name: String,
    pub mode: PackMode,
    /// The Rockstar collection a replacement takes the place of, by its folder name (`mp2024_01`).
    pub replace_target: Option<String>,
    #[serde(default)]
    pub gen9_locks: Vec<Gen9Lock>,
    /// Addon packs only: past the slot limit, the garments go to further collections, `<name>2`,
    /// `<name>3`, instead of being refused.
    #[serde(default)]
    pub auto_split: bool,
}

/// The game a project's resource streams to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ClothingTarget {
    #[default]
    Legacy,
    Enhanced,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
#[expect(clippy::struct_excessive_bools, reason = "one switch per option of the project, as Vestium has them")]
pub struct ProjectOptions {
    /// A deleted garment leaves a dummy in its place.
    pub replace_deleted_with_dummy: bool,
    /// A new garment takes the slot's first dummy before it goes to the end.
    pub replace_dummies_on_add: bool,
    /// 255 drawables a slot instead of 128, for recent FiveM servers.
    pub extended_slots: bool,
    /// No creature metadata: one YMT less, but no heels and no hat hair squash.
    #[serde(default)]
    pub skip_creature_meta: bool,
    /// No `pedalternatevariations.meta`.
    #[serde(default)]
    pub skip_alternate_variations: bool,
    /// The places no longer move: a deleted garment always leaves a dummy, and nothing is reordered
    /// or moved to another slot or pack.
    #[serde(default)]
    pub frozen: bool,
    /// The server build the budget of YMT files is counted for (`3717`).
    #[serde(default)]
    pub gamebuild: Option<u32>,
}

impl Default for ProjectOptions {
    fn default() -> Self {
        Self {
            replace_deleted_with_dummy: true,
            replace_dummies_on_add: true,
            extended_slots: true,
            skip_creature_meta: false,
            skip_alternate_variations: false,
            frozen: false,
            gamebuild: None,
        }
    }
}

/// A clothing project: its packs, built into one resource of the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Project {
    pub id: String,
    /// The resource's folder name, which the generated files are named after.
    pub resource: String,
    /// The folders under `resources/` the resource goes in, such as `[clothes]`; empty for none.
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub target: ClothingTarget,
    #[serde(default)]
    pub description: String,
    pub options: ProjectOptions,
    pub packs: Vec<Pack>,
    /// In the project's order, which numbers each slot.
    pub items: Vec<Item>,
    /// Model digests whose duplicates were judged legitimate.
    #[serde(default)]
    pub duplicate_exclusions: Vec<String>,
}

/// What a build noticed in a project that it built all the same.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "code", rename_all = "camelCase")]
#[ts(export)]
pub enum BuildWarning {
    /// No item holds this place of the slot: an empty entry keeps the YMT in step with the files.
    #[serde(rename_all = "camelCase")]
    PositionHole {
        gender: Gender,
        slot: Slot,
        position: u16,
    },
    /// A dummy texture holds its letter, and no file is streamed for it.
    #[serde(rename_all = "camelCase")]
    DummyTextureSkipped { item_id: String },
    /// The game loads only the first `cap` drawables of the slot.
    #[serde(rename_all = "camelCase")]
    SlotOverflow {
        gender: Gender,
        slot: Slot,
        count: u16,
        cap: u16,
    },
    /// A slot was past its limit, so the pack was built as several collections.
    #[serde(rename_all = "camelCase")]
    SlotSplit {
        gender: Gender,
        collections: Vec<String>,
    },
}

/// Why an incoming file did not resolve by its name alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum UnresolvedReason {
    UnrecognizedName,
    MissingGender,
    /// A texture with no model beside it.
    OrphanTexture,
    /// A first-person model, alternate or physics with no model beside it.
    OrphanLinked,
    /// A second file for the same model.
    ConflictingFile,
    UnsupportedExtension,
}

/// What the name told, to fill in the form that resolves the rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportSuggestion {
    pub slot: Slot,
    pub skin: Option<Skin>,
    pub number: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Unresolved {
    pub file: String,
    pub reason: UnresolvedReason,
    pub gender_hint: Option<Gender>,
    pub suggestion: Option<ImportSuggestion>,
    /// The textures, alternates and physics found for it, which come in with it once resolved.
    pub linked: Vec<String>,
}
