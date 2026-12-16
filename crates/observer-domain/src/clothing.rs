//! Clothing projects for the freemode peds, as the panel edits them and Observer stores them: the
//! packs a project builds into one FiveM resource, their garments, the places held for later and
//! the places Rockstar keeps. Ported from Vestium's project manifest; the rules that number, check
//! and build a project live in `observer-clothing`.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The freemode ped a garment is made for: `mp_m_freemode_01` or `mp_f_freemode_01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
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
#[ts(export, export_to = "clothing/")]
pub enum SlotKind {
    Component,
    Prop,
}

/// The twelve component slots in the order of their game ids (0 to 11), then the thirteen prop
/// slots in the order of their anchors (0 to 12), named as the game's files name them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export, export_to = "clothing/")]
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
#[ts(export, export_to = "clothing/")]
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
#[ts(export, export_to = "clothing/")]
pub enum ItemKind {
    Drawable,
    Dummy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum TextureKind {
    File,
    /// Holds its letter: the letters after it do not move.
    Dummy,
}

/// What a mask does to the vanilla hair under it: `full` takes it off (alt 1), `partial` keeps it,
/// at most lightly reshaped (alt 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum HairSwitch {
    Partial,
    Full,
}

/// Why a garment taken from a resource could not keep its place: it waits outside every pack until
/// someone moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, export_to = "clothing/")]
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
#[ts(export, export_to = "clothing/")]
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
#[ts(export, export_to = "clothing/")]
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
    /// The garment's files for FiveM for GTAV Enhanced, which streams Gen9 files from
    /// `stream_enhanced/`. A texture missing here is converted from the Legacy one; a model is
    /// not, since `or-io` drops its shader parameters without the game's shader database.
    #[serde(default)]
    pub enhanced: Option<EnhancedFiles>,
}

/// A garment's Gen9 files, each by its digest.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct EnhancedFiles {
    pub asset: Option<String>,
    #[serde(default)]
    pub first_person: Option<String>,
    #[serde(default)]
    pub alternates: Vec<String>,
    /// By letter, as the garment's textures: none where the Legacy one is converted.
    #[serde(default)]
    pub textures: Vec<Option<String>>,
}

impl Item {
    pub fn is_dummy(&self) -> bool {
        self.kind == ItemKind::Dummy
    }
}

/// A new collection of Observer's own, or one that takes the place of a Rockstar collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum PackMode {
    Addon,
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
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
#[ts(export, export_to = "clothing/")]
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
#[ts(export, export_to = "clothing/")]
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
    /// `<name>3`, instead of being refused; `<name>_2`, `<name>_3` when the name ends with a digit.
    #[serde(default)]
    pub auto_split: bool,
    /// Further collections built as `<name>2` before a name ending with a digit took `<name>_2`:
    /// they keep their name, which players' saved outfits point to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub kept_suites: Vec<String>,
}

/// The game a project's resource streams to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum ClothingTarget {
    #[default]
    Legacy,
    Enhanced,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one switch per option of the project, as Vestium has them"
)]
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
#[ts(export, export_to = "clothing/")]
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
    /// The output formats; none until someone changes them, which means the two every project
    /// starts with.
    #[serde(default)]
    pub formats: Option<Vec<OutputFormat>>,
    /// The checks turned off, and the findings let pass for one garment.
    #[serde(default)]
    pub rules: RuleSettings,
}

/// Which checks a project leaves out: a code turned off everywhere, or let pass for one garment.
/// An error is never left out, since the game breaks on it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct RuleSettings {
    /// Finding codes, `model-no-lod`, `texture-bc2`…
    #[serde(default)]
    pub disabled: Vec<String>,
    #[serde(default)]
    pub waivers: Vec<RuleWaiver>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct RuleWaiver {
    pub code: String,
    pub item_id: String,
}

/// What a format's output must be valid as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum FormatLanguage {
    Lua,
    Json,
    Text,
}

/// A template the build renders into the resource, from its plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct OutputFormat {
    /// The name the panel lists it by.
    pub name: String,
    /// Its path in the resource, `clothes_dump.json`.
    pub file: String,
    pub language: FormatLanguage,
    /// A Jinja template: `minijinja`, with no file, no network and no other template.
    pub template: String,
    pub enabled: bool,
}

/// A format rendered against the project's head, without saving it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct FormatPreview {
    pub output: String,
    pub valid: bool,
    pub error: Option<FormatProblem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct FormatProblem {
    /// 0 when the engine gave none.
    pub line: u32,
    /// As the template engine or the check of the language words it, in English.
    pub message: String,
}

/// What a build noticed in a project that it built all the same.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "code", rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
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
#[ts(export, export_to = "clothing/")]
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
#[ts(export, export_to = "clothing/")]
pub struct ImportSuggestion {
    pub slot: Slot,
    pub skin: Option<Skin>,
    pub number: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct Unresolved {
    pub file: String,
    pub reason: UnresolvedReason,
    pub gender_hint: Option<Gender>,
    pub suggestion: Option<ImportSuggestion>,
    /// The textures, alternates and physics found for it, which come in with it once resolved.
    pub linked: Vec<String>,
}

/// How much a finding matters: an error stops the build, a warning and a message do not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum Severity {
    Error,
    Warning,
    Message,
}

/// What the checks found in a project, ported from Vestium's validation and asset rules. Each
/// carries the item or pack it is about, so that the panel can lead to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "code", rename_all = "kebab-case")]
#[ts(export, export_to = "clothing/")]
pub enum Issue {
    #[serde(rename_all = "camelCase")]
    InvalidResourceName { value: String },
    #[serde(rename_all = "camelCase")]
    DuplicateItemId { item_id: String },
    #[serde(rename_all = "camelCase")]
    MissingSkinType { item_id: String },
    #[serde(rename_all = "camelCase")]
    UnexpectedSkinType { item_id: String },
    #[serde(rename_all = "camelCase")]
    MissingAsset { item_id: String },
    #[serde(rename_all = "camelCase")]
    UnexpectedAsset { item_id: String },
    #[serde(rename_all = "camelCase")]
    TextureMissingAsset { item_id: String, texture_id: String },
    #[serde(rename_all = "camelCase")]
    TextureUnexpectedAsset { item_id: String, texture_id: String },
    #[serde(rename_all = "camelCase")]
    TooManyTextures { item_id: String, count: u16, max: u16 },
    /// The letter a texture's place gives is not the one its file was named with.
    #[serde(rename_all = "camelCase")]
    TextureOrderMismatch {
        item_id: String,
        expected: String,
        found: String,
    },
    /// A garment with no texture still declares one, since an empty list crashes the game.
    #[serde(rename_all = "camelCase")]
    NoTextures { item_id: String },
    #[serde(rename_all = "camelCase")]
    InvalidPackName { pack_id: String, value: String },
    #[serde(rename_all = "camelCase")]
    DuplicatePackId { pack_id: String },
    #[serde(rename_all = "camelCase")]
    DuplicatePackName { pack_id: String, value: String },
    #[serde(rename_all = "camelCase")]
    DuplicateReplaceTarget { pack_id: String, value: String },
    #[serde(rename_all = "camelCase")]
    MissingReplaceTarget { pack_id: String },
    #[serde(rename_all = "camelCase")]
    UnexpectedReplaceTarget { pack_id: String },
    #[serde(rename_all = "camelCase")]
    UnknownPack { item_id: String, pack_id: String },
    #[serde(rename_all = "camelCase")]
    ItemWithoutPack { item_id: String },
    /// A slot of a pack holds more places than the game reads, the places Rockstar keeps counted.
    #[serde(rename_all = "camelCase")]
    PackSlotOverflow {
        pack_id: String,
        gender: Gender,
        slot: Slot,
        count: u16,
        max: u16,
    },
    /// A gender's YMT of a pack would declare more than 255 props.
    #[serde(rename_all = "camelCase")]
    PackPropsOverflow {
        pack_id: String,
        gender: Gender,
        count: u16,
        max: u16,
    },
    /// The packs need more YMT files than the server's game build has room for.
    #[serde(rename_all = "camelCase")]
    YmtBudgetExceeded { gender: Gender, used: u16, free: u16 },
    /// The same model, by its content, in more than one garment.
    #[serde(rename_all = "camelCase")]
    DuplicateModel { asset: String, item_ids: Vec<String> },
    /// `or-io` could not read the file: it is streamed as it is, since OpenRage refuses files the
    /// game reads, and FiveM's escrow protects others.
    #[serde(rename_all = "camelCase")]
    AssetUnreadable { item_id: String, asset: String },
    /// A streamed file past 16 MB, the most the game streams in one.
    #[serde(rename_all = "camelCase")]
    FileTooLarge {
        item_id: String,
        asset: String,
        size_mb: f32,
        max_mb: u16,
    },
    #[serde(rename_all = "camelCase")]
    ModelNoDrawables { item_id: String, asset: String },
    /// The drawable has its high level of detail alone.
    #[serde(rename_all = "camelCase")]
    ModelNoLod { item_id: String, asset: String },
    /// A level of detail past Vestium's count of triangles: `high`, `med` or `low`.
    #[serde(rename_all = "camelCase")]
    ModelPolys {
        item_id: String,
        asset: String,
        level: String,
        polys: u32,
        max: u32,
    },
    /// No geometry binds a bone: the garment will not follow the ped.
    #[serde(rename_all = "camelCase")]
    ModelNotSkinned { item_id: String, asset: String },
    /// Lower levels of detail with as many triangles as the high one, which lighten nothing.
    #[serde(rename_all = "camelCase")]
    ModelLodSamePoly {
        item_id: String,
        asset: String,
        levels: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    ModelNoSamplers { item_id: String, asset: String },
    /// A shader of the model binds no `DiffuseSampler`, `BumpSampler` or `SpecSampler`:
    /// `diffuse`, `normal` or `spec`.
    #[serde(rename_all = "camelCase")]
    ModelMissingSampler {
        item_id: String,
        asset: String,
        sampler: String,
    },
    /// A shader that is not one of the ped's, which does not draw on a ped.
    #[serde(rename_all = "camelCase")]
    ModelInvalidShader {
        item_id: String,
        asset: String,
        shader: String,
    },
    #[serde(rename_all = "camelCase")]
    EmbeddedInvalidName { item_id: String, asset: String },
    #[serde(rename_all = "camelCase")]
    EmbeddedIllegalSymbols {
        item_id: String,
        asset: String,
        texture: String,
    },
    /// A texture the model carries and no shader binds.
    #[serde(rename_all = "camelCase")]
    EmbeddedUnused {
        item_id: String,
        asset: String,
        texture: String,
    },
    #[serde(rename_all = "camelCase")]
    TextureNotPow2 {
        item_id: String,
        asset: String,
        texture: String,
        width: u32,
        height: u32,
    },
    #[serde(rename_all = "camelCase")]
    TextureDimensionsTooBig {
        item_id: String,
        asset: String,
        texture: String,
        width: u32,
        height: u32,
        max: u32,
    },
    #[serde(rename_all = "camelCase")]
    TextureUltraHd {
        item_id: String,
        asset: String,
        texture: String,
        width: u32,
        height: u32,
    },
    #[serde(rename_all = "camelCase")]
    TextureBiggerThanNeeded {
        item_id: String,
        asset: String,
        texture: String,
        width: u32,
        height: u32,
        recommended: u32,
    },
    #[serde(rename_all = "camelCase")]
    TextureZeroMipmaps {
        item_id: String,
        asset: String,
        texture: String,
    },
    #[serde(rename_all = "camelCase")]
    TextureBc2 {
        item_id: String,
        asset: String,
        texture: String,
    },
    #[serde(rename_all = "camelCase")]
    TextureUncompressed {
        item_id: String,
        asset: String,
        texture: String,
        format: String,
    },
    #[serde(rename_all = "camelCase")]
    YtdExtraTextures {
        item_id: String,
        asset: String,
        count: u16,
    },
    /// The garment's streamed files, model and textures, weigh more than the game likes to hold.
    #[serde(rename_all = "camelCase")]
    AssetMemoryHigh {
        item_id: String,
        size_mb: f32,
        max_mb: u16,
    },
    #[serde(rename_all = "camelCase")]
    AssetMemoryExcessive {
        item_id: String,
        size_mb: f32,
        max_mb: u16,
    },
    /// The project streams to FiveM for GTAV Enhanced and the garment has no Gen9 model.
    #[serde(rename_all = "camelCase")]
    EnhancedModelMissing { item_id: String },
    /// Every clothing project together streams more texture dictionaries than the settings allow.
    #[serde(rename_all = "camelCase")]
    TextureDictionariesOverBudget { count: u32, budget: u32 },
    /// Every clothing project together streams more megabytes than the settings allow.
    #[serde(rename_all = "camelCase")]
    StreamOverBudget { megabytes: u32, budget: u32 },
    /// Every clothing project together streams more texture dictionaries than the cfg's
    /// `increase_pool_size "TxdStore"` adds to the game's pool, which then gives clothing the room
    /// the game, the vehicles and the maps count on: past it, FiveM stops with `TxdStore Pool Full`.
    #[serde(rename_all = "camelCase")]
    TxdStorePool {
        dictionaries: u32,
        increase: u32,
        /// The increase to write: the dictionaries rounded up to a thousand, at most
        /// [`TXD_STORE_MAX_INCREASE`].
        suggested: u32,
    },
}

/// The game's `TxdStore` pool under FiveM for GTA V Legacy, before any increase: the
/// `gameconfig.xml` the FiveM client ships (`citizen/common/data/gameconfig.xml`, build `Any`,
/// platforms `Any`), read on 2026-12-08. Under FiveM for GTAV Enhanced it was not measured.
pub const TXD_STORE_POOL: u32 = 105_500;
/// The largest `increase_pool_size "TxdStore"` FiveM takes, from the limits Cfx.re serves at
/// `gss.cfx-services.net/v1/public/pool-size-limits/fivem` (2026-12-08): FXServer ignores a larger
/// one with a warning, and the increase written before it stays.
pub const TXD_STORE_MAX_INCREASE: u32 = 50_000;

/// The increase that makes room for `dictionaries`: rounded up to a thousand, at most what FiveM
/// takes.
pub fn txd_store_increase_for(dictionaries: u32) -> u32 {
    dictionaries
        .div_ceil(1_000)
        .saturating_mul(1_000)
        .min(TXD_STORE_MAX_INCREASE)
}

/// The game's pool of texture dictionaries as the server's cfg grows it, and what every clothing
/// project takes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TxdStore {
    /// The `.ytd` files every clothing project streams together.
    pub clothing: u32,
    /// What the cfg's last `increase_pool_size "TxdStore"` FiveM takes adds; 0 when none.
    pub increase: u32,
    /// The pool before the increase: FiveM Legacy's; none on Enhanced, where it was not measured.
    pub base: Option<u32>,
}

/// The YMT files a pack takes per gender: an addon pack one, and one more for its creature
/// metadata; a replacement none, as it takes the place of Rockstar's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PackYmtCost {
    pub pack_id: String,
    pub male: u16,
    pub female: u16,
}

/// The project's YMT files against the room the server's game build leaves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct YmtBudget {
    pub per_pack: Vec<PackYmtCost>,
    pub used_male: u16,
    pub used_female: u16,
    /// None when the game build is not one Vestium knows.
    pub free: Option<u16>,
    /// Vestium gives the room as an estimate for the recent game builds.
    pub approximate: bool,
}

/// The places a slot of a pack holds, against the game's limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct SlotUse {
    pub pack_id: String,
    pub gender: Gender,
    pub slot: Slot,
    pub garments: u16,
    pub dummies: u16,
    pub locked: u16,
    pub cap: u16,
}

/// A texture of a `.ytd`, as its header gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TextureFacts {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub mips: u32,
    /// `BC1`, `BC3`, `BC7`, `A8R8G8B8`…
    pub format: String,
}

/// A drawable of a `.ydd`: what Vestium's checks of a model read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
#[expect(clippy::struct_excessive_bools, reason = "one fact per check of Vestium's")]
pub struct DrawableFacts {
    /// The triangles of each level of detail, high, medium, low and very low; none for a level
    /// the drawable does not have.
    pub lods: Vec<Option<u32>>,
    /// The vertices of each level of detail, in the same order.
    #[serde(default)]
    pub vertices: Vec<Option<u32>>,
    /// A geometry binds bones, so the garment follows the ped.
    pub skinned: bool,
    /// The shaders' names, or their hashes, `0x…`, for a name outside the ped shaders.
    pub shaders: Vec<String>,
    pub any_sampler: bool,
    pub diffuse_sampler: bool,
    pub normal_sampler: bool,
    pub spec_sampler: bool,
    /// The textures the drawable carries.
    pub embedded: Vec<String>,
    /// The textures the shaders bind, by name; unknown for the embedded ones when
    /// `keyedAlike`.
    pub used: Vec<String>,
    /// Several embedded textures hold one code, as in many shipped models, and the file's
    /// pointers, which say which one a shader binds, did not read: which one is unknown. None for
    /// facts read before it was. Read by pointer, the bindings agree with CodeWalker on every
    /// drawable of Sensity.
    #[serde(default)]
    pub keyed_alike: Option<bool>,
}

/// What a file of a project is, read once when it comes in and kept beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum AssetFacts {
    #[serde(rename_all = "camelCase")]
    Model {
        size: u64,
        drawables: u16,
        enhanced: bool,
        /// Each drawable's levels of detail, shaders and embedded textures; none when the file
        /// was read before they were, or is laid out for Enhanced.
        #[serde(default)]
        details: Option<Vec<DrawableFacts>>,
    },
    #[serde(rename_all = "camelCase")]
    Textures {
        size: u64,
        textures: Vec<TextureFacts>,
        enhanced: bool,
    },
    /// Physics, or another file streamed as it is.
    #[serde(rename_all = "camelCase")]
    Other { size: u64 },
    /// `or-io` could not read it: a broken file, or one protected by FiveM's escrow.
    #[serde(rename_all = "camelCase")]
    Unreadable { size: u64, reason: String },
}

impl AssetFacts {
    pub fn size(&self) -> u64 {
        match self {
            Self::Model { size, .. }
            | Self::Textures { size, .. }
            | Self::Other { size }
            | Self::Unreadable { size, .. } => *size,
        }
    }
}

/// One change of a project, as the panel asks for it. Each makes a version of the project, which
/// Undo and Redo move between.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum Edit {
    /// Deleted, or left as dummies when the options say so.
    #[serde(rename_all = "camelCase")]
    RemoveItems { ids: Vec<String> },
    #[serde(rename_all = "camelCase")]
    ReplaceWithDummies { ids: Vec<String> },
    #[serde(rename_all = "camelCase")]
    RenameItem { id: String, label: String },
    /// Before or after another item of the same slot.
    #[serde(rename_all = "camelCase")]
    MoveItem {
        id: String,
        target_id: String,
        after: bool,
    },
    #[serde(rename_all = "camelCase")]
    ChangeSlot { ids: Vec<String>, slot: Slot },
    #[serde(rename_all = "camelCase")]
    ChangeGender { ids: Vec<String>, gender: Gender },
    #[serde(rename_all = "camelCase")]
    SetSkin { ids: Vec<String>, skin: Skin },
    #[serde(rename_all = "camelCase")]
    SetHighHeels { ids: Vec<String>, value: Option<f32> },
    #[serde(rename_all = "camelCase")]
    SetHairSwitch {
        ids: Vec<String>,
        value: Option<HairSwitch>,
    },
    #[serde(rename_all = "camelCase")]
    SetHairScale { ids: Vec<String>, value: Option<f32> },
    #[serde(rename_all = "camelCase")]
    SetPropRenderAlpha { ids: Vec<String>, value: bool },
    #[serde(rename_all = "camelCase")]
    SetAudioPreset { ids: Vec<String>, value: Option<String> },
    #[serde(rename_all = "camelCase")]
    SetBehaviourFlags { ids: Vec<String>, value: u32 },
    #[serde(rename_all = "camelCase")]
    SetShopHidden { ids: Vec<String>, value: bool },
    #[serde(rename_all = "camelCase")]
    SetTags { ids: Vec<String>, tags: Vec<String> },
    #[serde(rename_all = "camelCase")]
    SetCreator {
        ids: Vec<String>,
        creator: Option<String>,
        url: Option<String>,
    },
    /// Copies at the end of their slot, for the other gender when asked.
    #[serde(rename_all = "camelCase")]
    DuplicateItems { ids: Vec<String>, to_other_gender: bool },
    /// Places held at the end of a slot.
    #[serde(rename_all = "camelCase")]
    AddDummies {
        pack_id: String,
        gender: Gender,
        slot: Slot,
        count: u16,
    },
    #[serde(rename_all = "camelCase")]
    RemoveTexture { item_id: String, texture_id: String },
    /// To another letter of the same garment; the textures between move by one.
    #[serde(rename_all = "camelCase")]
    MoveTexture {
        item_id: String,
        texture_id: String,
        to: u16,
    },
    #[serde(rename_all = "camelCase")]
    AddDummyTexture { item_id: String },
    /// Copied or moved to the end of another garment; a texture moved away leaves a dummy, so
    /// the letters after it keep theirs.
    #[serde(rename_all = "camelCase")]
    TransferTexture {
        item_id: String,
        texture_id: String,
        target_id: String,
        copy: bool,
    },
    /// In the order of the letters the files were named with.
    #[serde(rename_all = "camelCase")]
    SortTextures { item_id: String },
    #[serde(rename_all = "camelCase")]
    AddPack {
        name: String,
        mode: PackMode,
        replace_target: Option<String>,
        auto_split: bool,
    },
    #[serde(rename_all = "camelCase")]
    UpdatePack {
        id: String,
        name: String,
        auto_split: bool,
    },
    /// Only an empty pack.
    #[serde(rename_all = "camelCase")]
    RemovePack { id: String },
    /// To the end of their slot in another pack; a garment set aside joins it.
    #[serde(rename_all = "camelCase")]
    MoveToPack { ids: Vec<String>, pack_id: String },
    #[serde(rename_all = "camelCase")]
    SetOptions { options: ProjectOptions },
    #[serde(rename_all = "camelCase")]
    SetDetails {
        resource: String,
        category: String,
        target: ClothingTarget,
        description: String,
    },
    #[serde(rename_all = "camelCase")]
    SetDuplicateExclusions { assets: Vec<String> },
    /// Adds a format, or replaces the one of the same name; its template must render.
    #[serde(rename_all = "camelCase")]
    SetFormat { format: OutputFormat },
    #[serde(rename_all = "camelCase")]
    RemoveFormat { name: String },
    /// Vestium's compaction of the packs: the places of garments move.
    #[serde(rename_all = "camelCase")]
    CompactPacks { options: CompactionOptions },
    /// The highest props of each YMT past 255 sent to packs with room.
    RebalanceProps,
    /// The addon packs made one, the first: every number of a garment of the others changes.
    MergeAddonPacks,
    /// Turns checks off for the whole project, by their codes.
    #[serde(rename_all = "camelCase")]
    SetDisabledRules { codes: Vec<String> },
    /// Lets a finding pass for some garments, or checks them again.
    #[serde(rename_all = "camelCase")]
    SetWaiver {
        code: String,
        ids: Vec<String>,
        waived: bool,
    },
    /// A copy of a texture at the end of the same garment.
    #[serde(rename_all = "camelCase")]
    DuplicateTexture { item_id: String, texture_id: String },
    /// Takes a garment's Gen9 files away; they come in through an import of their own.
    #[serde(rename_all = "camelCase")]
    ClearEnhanced { item_id: String },
    /// Takes a garment's first-person model or cloth physics away; a new one comes in through an
    /// upload of its own.
    #[serde(rename_all = "camelCase")]
    ClearLinked { item_id: String, file: LinkedFile },
}

/// A file that goes with a garment's model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum LinkedFile {
    /// `_1.ydd`, drawn in first-person view and under a mask.
    FirstPerson,
    /// `.yld`, the cloth physics.
    Physics,
}

/// What a compaction of the packs does, Vestium's « Réorganiser et compacter les packs ». It moves
/// places on purpose: whatever keys on a garment's number must be made again after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one switch per option of Vestium's dialog"
)]
pub struct CompactionOptions {
    /// The dummies between garments.
    pub remove_dummies: bool,
    /// The dummies after a slot's last garment, which make its YMT longer than it needs.
    pub remove_trailing_dummies: bool,
    /// Every garment dealt back into the addon packs, each filled before the next.
    pub consolidate_packs: bool,
    /// The garments set aside placed where room is left.
    pub place_set_aside: bool,
    /// The dummies of replacement packs swept too, whose places mirror Rockstar's collection.
    /// Garments never move into or out of one.
    pub include_replace_packs: bool,
}

impl Default for CompactionOptions {
    fn default() -> Self {
        Self {
            remove_dummies: true,
            remove_trailing_dummies: true,
            consolidate_packs: true,
            place_set_aside: true,
            include_replace_packs: false,
        }
    }
}

/// What a compaction would do, or did.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct CompactionSummary {
    pub removed_dummies: u32,
    /// Garments that change pack.
    pub moved_garments: u32,
    pub placed_set_aside: u32,
    pub still_set_aside: u32,
    /// Garments whose pack or number changes: what must be made again.
    pub shifted: u32,
    /// YMT entries the build stops writing.
    pub reclaimed_entries: u32,
    /// Dummies removed under a place Rockstar keeps, which the build writes back anyway.
    pub padded_back_entries: u32,
    /// Packs left without an item.
    pub emptied_packs: Vec<String>,
    /// Packs kept as they are because they hold places Rockstar keeps.
    pub skipped_locked_packs: Vec<String>,
    /// The packs were too full to deal again without passing a limit; only the dummies and the
    /// garments set aside were handled.
    pub consolidation_skipped: bool,
}

/// Props a pack's YMT of one gender has past 255 that no other pack can take.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PropsLeft {
    pub pack_id: String,
    pub gender: Gender,
    pub count: u32,
}

/// What a rebalancing of the props would do: the highest props of each YMT past 255 sent to packs
/// with room.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct RebalanceSummary {
    pub moved: u32,
    pub left: Vec<PropsLeft>,
}

/// A change of the packs to preview before it is made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum PacksPlanRequest {
    #[serde(rename_all = "camelCase")]
    Compact {
        options: CompactionOptions,
    },
    RebalanceProps,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum PacksPlan {
    #[serde(rename_all = "camelCase")]
    Compact { summary: CompactionSummary },
    #[serde(rename_all = "camelCase")]
    RebalanceProps { summary: RebalanceSummary },
}

/// Why an edit was refused; the project is left as it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "reason", rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum EditRefusal {
    /// An item, a texture or a pack the edit names is not in the project.
    NotFound,
    /// The project is frozen, and the edit would move places.
    Frozen,
    /// It changes nothing.
    NoChange,
    #[serde(rename_all = "camelCase")]
    TooManyTextures {
        item_id: String,
    },
    /// A slot of a pack would hold more than the game reads.
    #[serde(rename_all = "camelCase")]
    SlotFull {
        pack_id: String,
        gender: Gender,
        slot: Slot,
    },
    PackNotEmpty,
    #[serde(rename_all = "camelCase")]
    InvalidName {
        value: String,
    },
    /// Another pack already has this name or replaces this collection.
    #[serde(rename_all = "camelCase")]
    PackTaken {
        value: String,
    },
    /// A format whose template does not render, or whose output is not valid for its language.
    #[serde(rename_all = "camelCase")]
    FormatInvalid {
        line: u32,
        message: String,
    },
}

/// Why a version of a project was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum VersionCause {
    Created,
    /// Taken over from a resource of the server.
    #[serde(rename_all = "camelCase")]
    TakenOver {
        resource: String,
    },
    #[serde(rename_all = "camelCase")]
    Imported {
        garments: u32,
    },
    /// A batch of edits, by the kind of its first.
    #[serde(rename_all = "camelCase")]
    Edited {
        edit: String,
        count: u32,
    },
    /// An earlier version made the head again.
    #[serde(rename_all = "camelCase")]
    Restored {
        from: u32,
    },
    #[serde(rename_all = "camelCase")]
    TakenFromTrash {
        items: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct VersionInfo {
    pub number: u32,
    #[ts(as = "String")]
    pub at: Timestamp,
    /// The account that made it; none for Observer itself.
    pub by: Option<String>,
    pub cause: VersionCause,
    pub items: u32,
    /// The version the project stands at, which Undo and Redo move.
    pub head: bool,
    /// The version the server's resource was built from.
    pub deployed: bool,
    /// The items this version added, changed or took out against the version kept before it,
    /// in the project's order then the removed ones; every item for the first.
    #[serde(default)]
    pub touched: Vec<String>,
}

/// `GET /servers/default/clothing/{id}/versions/{version}`: the project as that version holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct VersionView {
    pub info: VersionInfo,
    pub project: Project,
    /// Each item's place, in the order of `project.items`; none for an item set aside.
    pub positions: Vec<Option<u16>>,
}

/// An item an edit took out of a project, kept until someone puts it back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TrashEntry {
    pub id: String,
    pub item: Item,
    /// The version it was last part of.
    pub removed_after: u32,
    #[ts(as = "String")]
    pub at: Timestamp,
    pub by: Option<String>,
}

/// What became of a deployment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum DeployOutcome {
    /// Put in place; FXServer has not said yet whether it started the resource.
    Placed,
    Started,
    /// FXServer did not start the resource: the previous one goes back at the next start.
    Failed,
    /// Someone asked for the previous resource: it goes back at the next start.
    RollBackAsked,
    /// The previous resource came back.
    RolledBack,
    /// FXServer started without starting the resource: its cfg does not ensure it.
    NotStarted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct Deployment {
    pub version: u32,
    #[ts(as = "String")]
    pub at: Timestamp,
    pub outcome: DeployOutcome,
    /// The start of FXServer it was put in place for.
    pub generation: Option<u32>,
}

/// What `server.clothing` sends: each project's head and where its resource stands, again at each
/// change, each step of a build and each deployment.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ClothingLive {
    pub projects: Vec<ClothingLiveProject>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ClothingLiveProject {
    pub id: String,
    /// The head's version: the panel reads the project again when it moves.
    pub revision: u32,
    pub state: ClothingState,
}

/// Where a project's resource stands, as the list and the page show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum ClothingState {
    /// Never built.
    New,
    #[serde(rename_all = "camelCase")]
    Building { version: u32, done: u32, total: u32 },
    /// Built and prepared: it goes in place at the next start of FXServer.
    #[serde(rename_all = "camelCase")]
    Ready {
        version: u32,
        #[ts(as = "String")]
        built_at: Timestamp,
    },
    /// The checks found errors in the head; the version ready before, if any, stays ready.
    #[serde(rename_all = "camelCase")]
    HeldByErrors {
        version: u32,
        errors: u32,
        ready: Option<u32>,
    },
    /// Writing the build failed; the log says why.
    #[serde(rename_all = "camelCase")]
    Failed {
        version: u32,
        #[ts(as = "String")]
        at: Timestamp,
    },
    #[serde(rename_all = "camelCase")]
    Deployed {
        version: u32,
        #[ts(as = "String")]
        at: Timestamp,
    },
    /// FXServer said it could not start the resource: the previous one goes back at the next
    /// start.
    #[serde(rename_all = "camelCase")]
    InError {
        version: u32,
        #[ts(as = "String")]
        since: Timestamp,
    },
    /// Someone asked for the resource before: it goes back at the next start.
    #[serde(rename_all = "camelCase")]
    RollingBack {
        version: u32,
        #[ts(as = "String")]
        since: Timestamp,
    },
}

/// A finding with the severity the server gives it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct Finding {
    pub severity: Severity,
    pub issue: Issue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct FindingCounts {
    pub errors: u32,
    pub warnings: u32,
    pub messages: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PackSummary {
    pub id: String,
    pub name: String,
    pub mode: PackMode,
    pub replace_target: Option<String>,
    pub male: u32,
    pub female: u32,
    /// The slot nearest its limit.
    pub fullest: Option<SlotUse>,
    pub locks: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ClothingProjectSummary {
    pub id: String,
    pub resource: String,
    pub category: String,
    pub target: ClothingTarget,
    pub frozen: bool,
    pub state: ClothingState,
    pub garments: u32,
    pub textures: u32,
    /// The garments' files, models and textures.
    pub bytes: u64,
    pub findings: FindingCounts,
    pub packs: Vec<PackSummary>,
    /// How many of its garments in a pack stream a Gen9 model, as `enhanced-model-missing`
    /// counts them.
    pub gen9: Gen9Coverage,
    /// The first texture's digest of up to eight garments, for `assets/{digest}/thumb.png`.
    pub thumbnails: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ClothingOverview {
    pub projects: Vec<ClothingProjectSummary>,
}

/// The labels of the edits Undo and Redo would take back or make again.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct History {
    pub undo: Option<VersionCause>,
    pub redo: Option<VersionCause>,
}

/// The heaviest `.ytd` of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct LargestFile {
    pub item_id: String,
    pub asset: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct Budgets {
    pub slots: Vec<SlotUse>,
    pub ymt: YmtBudget,
    /// The `.ytd` files the resource streams, which share the game's `TxdStore` pool with the
    /// vehicles and the maps.
    pub texture_dictionaries: u32,
    pub largest_texture_file: Option<LargestFile>,
    pub txd_store: TxdStore,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ClothingProjectView {
    pub project: Project,
    /// The version at the head; an edit names it, and is refused once the head moved.
    pub revision: u32,
    /// Each item's place, in the order of `project.items`; none for an item set aside.
    pub positions: Vec<Option<u16>>,
    /// What was read of each file, by digest.
    pub facts: std::collections::BTreeMap<String, AssetFacts>,
    pub budgets: Budgets,
    pub findings: Vec<Finding>,
    pub state: ClothingState,
    pub history: History,
    /// The items that changed since the deployed version, or that it does not hold.
    pub changed: Vec<String>,
}

/// What an edit, an Undo or a Redo changed of the view the panel held, with `?delta=1`: the panel
/// applies it to its view rather than reading the whole project again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ClothingProjectDelta {
    pub revision: u32,
    /// The project without its items: they are in `items`, `removed` and `order`.
    pub project: Project,
    /// The items new or changed, whole.
    pub items: Vec<Item>,
    /// The items gone, by id.
    pub removed: Vec<String>,
    /// Every item's id in the project's order, when the order is not the one before with the new
    /// items last and the removed ones out.
    pub order: Option<Vec<String>>,
    pub positions: Vec<Option<u16>>,
    /// The facts of the files the view did not name before.
    pub facts: std::collections::BTreeMap<String, AssetFacts>,
    /// The files the view no longer names, by digest: their facts go.
    pub forgotten: Vec<String>,
    pub budgets: Budgets,
    pub findings: Vec<Finding>,
    pub state: ClothingState,
    pub history: History,
    pub changed: Vec<String>,
}

/// Edits applied together over the version the panel showed: one version, one step of Undo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct EditBatch {
    pub base_revision: u32,
    pub edits: Vec<Edit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct NewProject {
    pub resource: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub target: ClothingTarget,
}

/// A resource of the server that streams clothing of the freemode peds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ResourceCandidate {
    /// Below `resources/`, `/` separated: `[clothes]/sensity_vestium`.
    pub path: String,
    pub models: u32,
    pub textures: u32,
    pub ymts: u32,
    /// A project already builds it.
    pub managed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TakeOver {
    pub path: String,
    /// The resource's addon collections made one pack: every number of a garment of the others
    /// changes.
    #[serde(default)]
    pub single_pack: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TakenOver {
    pub view: ClothingProjectView,
    pub unresolved: Vec<Unresolved>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct BehaviourFlag {
    pub key: String,
    pub bit: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum AudioFamily {
    Upper,
    Lower,
    Shoe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct AudioPreset {
    pub name: String,
    pub family: AudioFamily,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct RockstarCollection {
    /// The folder name, `mp2024_01`.
    pub name: String,
    /// The update's name, as Vestium gives it.
    pub title: Option<String>,
    pub gamebuild: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct Gamebuild {
    pub build: u32,
    /// The YMT files per gender left once every vanilla collection is loaded.
    pub free_ymt: u16,
    pub approximate: bool,
}

/// What the panel's pickers offer, from Vestium's tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ClothingCatalog {
    pub behaviour_flags: Vec<BehaviourFlag>,
    pub audio_presets: Vec<AudioPreset>,
    pub rockstar_collections: Vec<RockstarCollection>,
    pub gamebuilds: Vec<Gamebuild>,
}

/// Files sent for an import, before they go into a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct UploadView {
    pub id: String,
    pub files: u32,
    pub bytes: u64,
    /// The bytes of a zip received so far, not yet opened.
    pub archive: u64,
}

/// Where the garments of one slot would go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct Placement {
    pub pack_id: String,
    pub gender: Gender,
    pub slot: Slot,
    pub count: u32,
    /// Another pack than the one asked for, which was full.
    pub overflowed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ImportAnalysis {
    pub upload: String,
    pub garments: u32,
    pub textures: u32,
    /// Files that are neither models nor textures, left out.
    pub others: u32,
    /// Models the project already holds, or the upload carries twice, by content: left out.
    pub duplicates: u32,
    pub placed: Vec<Placement>,
    /// Garments no pack has room for.
    pub unplaced: u32,
    pub unresolved: Vec<Unresolved>,
}

/// The texture dictionaries of an upload given to a garment: added after its textures, or, with
/// `replace`, put in place of that texture's file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TexturesAttach {
    #[serde(default)]
    pub replace: Option<String>,
}

/// The garments of an upload's Vestium `.vestfile` and DurtyClothTool `.dctpackage` files added
/// to a project: to the pack asked for first, else to the first addon pack, each to the next pack
/// with room when its slot is full.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PackagesImport {
    #[serde(default)]
    pub pack_id: Option<String>,
}

/// What the packages held that did not come in.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PackageSkipped {
    /// DurtyClothTool's reserved places, which mean nothing once appended.
    pub dummies: u32,
    /// Garments whose slot, gender or model could not be read.
    pub invalid: u32,
    /// Tattoos, which projects do not hold.
    pub decorations: u32,
    pub facial_overlays: u32,
    /// Files a garment names that the package does not carry.
    pub unresolved_files: u32,
    /// Textures past the 26 letters, dropped.
    pub excess_textures: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PackagesImported {
    pub garments: u32,
    pub skipped: PackageSkipped,
    pub view: ClothingProjectView,
}

/// What a texture is compressed into when it is optimised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum TextureCompression {
    /// BC1 when every pixel is opaque, BC3 otherwise.
    #[default]
    Automatic,
    /// The texture's own format, when `or-io` encodes it; automatic otherwise.
    Keep,
    Bc1,
    Bc3,
}

/// Vestium's texture optimiser: sides halved, capped and rounded to a power of two, then the
/// texture compressed and given its mips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TextureOptimise {
    #[serde(default)]
    pub compression: TextureCompression,
    pub mipmaps: bool,
    pub power_of_two: bool,
    /// The longest a side may be.
    #[serde(default)]
    pub max_size: Option<u32>,
    #[serde(default)]
    pub halve: bool,
}

impl Default for TextureOptimise {
    fn default() -> Self {
        Self {
            compression: TextureCompression::Automatic,
            mipmaps: true,
            power_of_two: true,
            max_size: None,
            halve: false,
        }
    }
}

/// The textures of some garments optimised: every texture of each, or the ones named.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TexturesOptimise {
    pub item_ids: Vec<String>,
    /// Only these textures of the garments, by their ids; every one when empty.
    #[serde(default)]
    pub texture_ids: Vec<String>,
    #[serde(default)]
    pub options: TextureOptimise,
}

/// The models of some garments without the embedded textures no shader binds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ModelsClean {
    pub item_ids: Vec<String>,
}

/// A change of some garments' models Vestium makes without Blender.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ModelsChange {
    pub item_ids: Vec<String>,
    pub change: ModelChangeKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum ModelChangeKind {
    /// The distances each level of detail switches at, high to very low.
    #[serde(rename_all = "camelCase")]
    LodDistances { distances: [f32; 4] },
    /// An embedded texture taken out: the shaders binding it bind a `.ytd`'s by its name.
    #[serde(rename_all = "camelCase")]
    DeleteEmbedded { name: String },
    /// An embedded texture renamed, the shaders binding it again.
    #[serde(rename_all = "camelCase")]
    RenameEmbedded { from: String, to: String },
    /// Each level of detail a drawable lacks, or that copies its high level, made from the high
    /// level at 50, 25 and 10 percent of its triangles, as Vestium makes them; a copy of the level
    /// above it where that one draws no more than the decimator could leave.
    GenerateLods,
    /// One level made again from the high level: 1 medium, 2 low, 3 very low, keeping `ratio` of
    /// its triangles, above 0 and at most 1.
    #[serde(rename_all = "camelCase")]
    DecimateLod { level: u8, ratio: f32 },
}

/// What a level of detail of a garment's model would come to, before it is made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct LevelPreview {
    pub item_id: String,
    pub asset: String,
    /// The drawable of the model, from 0.
    pub drawable: u32,
    /// 1 medium, 2 low, 3 very low.
    pub level: u8,
    pub high_triangles: u32,
    pub triangles: u32,
    /// The furthest a surface moves, in metres.
    pub error: f32,
    /// Why the level is not made.
    pub skipped: Option<String>,
    /// The level it is a copy of, 1 medium or 2 low: one above it that draws no more triangles
    /// than the decimator could leave, so that a level never draws more than the one above it.
    pub copied_from: Option<u8>,
}

/// `POST /servers/default/clothing/{id}/models/levels`: what a `generateLods` or `decimateLod`
/// change would make of some garments, nothing changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct LevelsPreview {
    pub levels: Vec<LevelPreview>,
    /// The models left as they are, and why.
    pub failed: Vec<ModelNotCleaned>,
}

/// An embedded texture of some garments' models made again from an upload's one image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct EmbeddedReplace {
    pub item_ids: Vec<String>,
    pub name: String,
}

/// Why a model or a texture is left as it was, which the panel says in the reader's language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub enum UnchangedCause {
    /// OpenRage does not read the file.
    Unreadable,
    /// OpenRage does not write the model again.
    Unwritable,
    /// There is nothing to change.
    NothingToDo,
    /// The model carries no embedded texture of the name asked for.
    NoTexture,
    /// No level of detail is made.
    NoLevel,
    /// Several embedded textures hold one code, and which one a shader binds is not known.
    KeyedAlike,
    /// The dictionary holds no texture.
    Empty,
    /// The dictionary is laid out for Enhanced.
    Enhanced,
    /// The image could not be resized.
    Resize,
    /// Observer's store could not read or keep the file.
    Store,
}

/// A model left as it was, and why: `or-io` does not read it, or will not write it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ModelNotCleaned {
    pub item_id: String,
    pub asset: String,
    pub cause: UnchangedCause,
    /// OpenRage's or the store's own words, in English: a detail beside the cause.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ModelsCleaned {
    /// Models remade.
    pub models: u32,
    /// Embedded textures taken out.
    pub textures: u32,
    /// Levels of detail made.
    #[serde(default)]
    pub levels: u32,
    pub before: u64,
    pub after: u64,
    pub failed: Vec<ModelNotCleaned>,
    pub view: ClothingProjectView,
}

/// A texture the optimiser could not remake, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TextureNotOptimised {
    pub item_id: String,
    pub texture_id: String,
    pub cause: UnchangedCause,
    /// OpenRage's or the store's own words, in English: a detail beside the cause.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct TexturesOptimised {
    pub optimised: u32,
    /// Bytes of the textures before and after.
    pub before: u64,
    pub after: u64,
    pub failed: Vec<TextureNotOptimised>,
    pub view: ClothingProjectView,
}

/// A garment found by a search over every project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct SearchHit {
    pub project_id: String,
    pub resource: String,
    pub item_id: String,
    pub label: String,
    pub gender: Gender,
    pub slot: Slot,
    /// Its number in its slot; none when it waits outside every pack.
    pub position: Option<u16>,
    pub pack: Option<String>,
    /// The digest of its first texture, for its thumbnail.
    pub thumbnail: Option<String>,
}

/// `GET /servers/default/clothing/search`: the garments every word of the query matches, in
/// project and slot order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct SearchResults {
    pub hits: Vec<SearchHit>,
    /// More garments matched than the page holds.
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct Gen9Coverage {
    pub covered: u32,
    pub garments: u32,
}

/// The clothing feature's settings, each part of it switched on or off here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each switch turns one part of the feature on"
)]
pub struct ClothingSettings {
    /// The latest versions of each project kept besides its head, its deployed version and the
    /// ones Redo reaches; every one when none. From 5 to 10 000.
    #[serde(default)]
    pub keep_versions: Option<u32>,
    /// How long the trash and the deleted projects are kept, in days; forever when none. From 1
    /// to 3 650.
    #[serde(default)]
    pub keep_trash_days: Option<u16>,
    /// Whether a project's built resource can be downloaded as a zip.
    #[serde(default = "on")]
    pub exports: bool,
    /// Whether each build is written to the audit log, and so to the clothing channel of the
    /// logs: one follows every change.
    #[serde(default)]
    pub log_builds: bool,
    /// Warn when the projects together stream more texture dictionaries than this: the game's
    /// pool is shared with the vehicles and the maps. From 100 to the pool with FiveM's largest
    /// increase.
    #[serde(default)]
    pub texture_dictionary_budget: Option<u32>,
    /// Warn when the projects together stream more megabytes than this. From 10 to 100 000.
    #[serde(default)]
    pub stream_budget_mb: Option<u32>,
    /// A folder of the server watched for garments to import; none when off.
    #[serde(default)]
    pub drop_folder: Option<DropFolder>,
    /// The garments drawn on the freemode ped, from the files of the ped the owner sends once:
    /// Observer ships none.
    #[serde(default)]
    pub ped_preview: bool,
    /// The ped plays the clips of the `.ycd` files the owner sends, garments included; only with
    /// `pedPreview`.
    #[serde(default)]
    pub ped_animations: bool,
    /// The threads the builds, texture conversions, deployments and imports take at once, never
    /// more than the machine's processors; a quarter of them, at most eight, when none. From 1 to
    /// 64. They always run below FXServer.
    #[serde(default)]
    pub work_threads: Option<u32>,
}

pub const MAX_WORK_THREADS: u32 = 64;

const fn on() -> bool {
    true
}

/// A folder under the server's data folder, which SFTP can reach, whose files go into a project
/// once they stop changing: imported by their names, then moved to `imported/` or `refused/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct DropFolder {
    /// Below the server's data folder, with `/`, such as `clothing-drop`.
    pub path: String,
    pub project_id: String,
    /// The pack to fill first; the project's first addon pack when none.
    #[serde(default)]
    pub pack_id: Option<String>,
}

impl DropFolder {
    /// A relative path of plain names: no `..`, no root, no drive, no backslash, and outside the
    /// folders FXServer reads, `resources/` and `cache/`, whose files the watch would move away.
    pub fn is_valid(&self) -> bool {
        let plain = |part: &str| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part.chars().all(|character| {
                    character.is_alphanumeric() || matches!(character, '-' | '_' | ' ' | '[' | ']' | '.')
                })
        };
        let first = self.path.split('/').next().unwrap_or_default();
        !self.path.is_empty()
            && self.path.len() <= 200
            && self.path.split('/').all(plain)
            && !["resources", "cache"]
                .iter()
                .any(|kept| first.eq_ignore_ascii_case(kept))
            && !self.project_id.is_empty()
    }
}

impl Default for ClothingSettings {
    fn default() -> Self {
        Self {
            keep_versions: None,
            keep_trash_days: None,
            exports: true,
            log_builds: false,
            texture_dictionary_budget: None,
            stream_budget_mb: None,
            drop_folder: None,
            ped_preview: false,
            ped_animations: false,
            work_threads: None,
        }
    }
}

impl ClothingSettings {
    pub fn is_valid(&self) -> bool {
        self.keep_versions
            .is_none_or(|count| (5..=10_000).contains(&count))
            && self
                .keep_trash_days
                .is_none_or(|days| (1..=3_650).contains(&days))
            && self
                .texture_dictionary_budget
                .is_none_or(|count| (100..=TXD_STORE_POOL + TXD_STORE_MAX_INCREASE).contains(&count))
            && self
                .stream_budget_mb
                .is_none_or(|mb| (10..=100_000).contains(&mb))
            && self.drop_folder.as_ref().is_none_or(DropFolder::is_valid)
            && self
                .work_threads
                .is_none_or(|threads| (1..=MAX_WORK_THREADS).contains(&threads))
    }
}

/// A file garments name that the store does not hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct MissingFile {
    pub digest: String,
    /// The projects whose versions or trash name it, deleted ones included.
    pub project_ids: Vec<String>,
}

/// The clothing store checked: every file read again against its digest, every file garments
/// name looked for, and what came back from a copy when a repair was asked.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct StoreHealth {
    pub files: u32,
    pub bytes: u64,
    /// Files whose content no longer matches their digest.
    pub damaged: Vec<String>,
    pub missing: Vec<MissingFile>,
    /// Files put back from a build or the server's resource.
    pub repaired: Vec<String>,
}

/// `POST /servers/default/clothing/store/check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct StoreCheck {
    #[serde(default)]
    pub repair: bool,
}

/// A body part of the freemode ped the owner sent: `uppr` 0 is `uppr_000_r.ydd`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PedPart {
    pub slot: Slot,
    pub number: u16,
    /// Its diffuse texture was sent too.
    pub textured: bool,
}

/// `GET /servers/default/clothing/ped/{gender}`: what Observer holds of that ped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PedView {
    pub gender: Gender,
    /// The settings draw garments on the ped.
    pub enabled: bool,
    /// Its `.yft` was sent and its skeleton reads.
    pub skeleton: bool,
    pub parts: Vec<PedPart>,
    /// The clips the ped plays, once the settings play them and its skeleton reads.
    #[serde(default)]
    pub clips: Vec<PedClip>,
}

/// A clip of a `.ycd` the owner sent, as it binds on the ped's skeleton.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PedClip {
    /// The `.ycd` it comes from, as sent, lowercase.
    pub file: String,
    pub name: String,
    pub milliseconds: u32,
    /// The share of the bones it moves that the ped carries, from 0 to 100: a clip made for
    /// another skeleton moves few of them.
    pub bound_percent: u8,
}

/// What a sweep of the clothing store took away.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct PruneReport {
    pub versions: u32,
    pub trash: u32,
    pub projects: u32,
    /// Files no version, trash or upload named any more.
    pub files: u32,
    pub bytes: u64,
}

/// What the owner decided for a file the names did not resolve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct Resolution {
    pub file: String,
    pub gender: Gender,
    pub slot: Slot,
    pub skin: Option<Skin>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "clothing/")]
pub struct ImportApply {
    /// The pack to fill first; the next ones take what it has no room for.
    #[serde(default)]
    pub pack_id: Option<String>,
    /// Male only, or female only.
    #[serde(default)]
    pub forced_gender: Option<Gender>,
    #[serde(default)]
    pub resolutions: Vec<Resolution>,
    /// Files left out of the import.
    #[serde(default)]
    pub leave_out: Vec<String>,
}
