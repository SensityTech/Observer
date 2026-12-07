//! A project's build, planned: which file goes where under `stream/`, what each gender's YMT of
//! each collection declares, and the files around them. Ported from Vestium's `buildFivem.ts`;
//! nothing is written here.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use observer_domain::clothing::{
    BuildWarning, Gen9Lock, Gender, HairSwitch, Item, ItemKind, Pack, PackMode, Project, Skin, Slot,
    TextureKind,
};

use crate::naming;
use crate::places;

/// Where an entry of a YMT comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Drawable,
    /// A dummy: the place is held, no file is streamed.
    Dummy,
    /// A place Rockstar keeps, written as the vanilla entry was.
    Gen9,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedDrawable {
    pub kind: EntryKind,
    pub skin: Skin,
    pub texture_count: u8,
    /// `_1` (first person) and the other alternates streamed.
    pub alternate_count: u8,
    /// A real first-person model, which `first_person_alternates.meta` lists.
    pub first_person: bool,
    pub owns_cloth: bool,
    pub heel_height: f32,
    pub hair_switch: Option<HairSwitch>,
    pub behaviour_flags: u32,
    pub audio_preset: String,
    pub shop_hidden: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedComponent {
    pub component_id: u8,
    pub drawables: Vec<PlannedDrawable>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedProp {
    pub kind: EntryKind,
    pub anchor_id: u8,
    pub position: u16,
    pub texture_count: u8,
    pub behaviour_flags: u32,
    /// Hats: the hair squash, the YMT's `expressionMods[0]`.
    pub expression_mod: f32,
    pub audio_preset: String,
    pub render_alpha: bool,
    pub shop_hidden: bool,
}

/// A file of the project copied under `stream/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFile {
    pub item_id: String,
    /// The digest of the file in the project's files.
    pub asset: String,
    /// Under `stream/`.
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatureMeta {
    /// Under `stream/creaturemetadata/`.
    pub file: String,
    /// Every feet drawable, flat shoes too: the heel's height lives in the YMT.
    pub feet: Vec<u16>,
    pub head_props: Vec<u16>,
}

/// One gender of one collection.
#[derive(Debug, Clone, PartialEq)]
pub struct GenderPlan {
    pub gender: Gender,
    pub collection: String,
    /// `mp_m_<collection>`: the YMT's `dlcName` and the metas' name.
    pub dlc_name: String,
    pub components: Vec<PlannedComponent>,
    pub props: Vec<PlannedProp>,
    pub ymt_file: String,
    /// None for a replacement: the vanilla collection keeps its own, and a second one crashes the
    /// game when it loads.
    pub shop_meta: Option<(String, String)>,
    pub stream: Vec<StreamFile>,
    /// Empty drawables at the places Rockstar keeps, so the game does not number the next ones down.
    pub stubs: Vec<String>,
    pub creature: Option<CreatureMeta>,
    feet: Vec<u16>,
    head_props: Vec<u16>,
}

/// A pack as the dump lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedPack {
    pub name: String,
    pub collection: String,
    pub mode: PackMode,
    pub replace_target: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuildPlan {
    pub resource: String,
    pub packs: Vec<PlannedPack>,
    pub genders: Vec<GenderPlan>,
    pub warnings: Vec<BuildWarning>,
    /// The packs that hold places Rockstar keeps, for `gen9_reserved.json`.
    pub locked_packs: Vec<Pack>,
}

const FEET: u8 = 6;
const HEAD_ANCHOR: u8 = 0;

/// The collection a pack's files are named with: the addon's name, or the replaced collection's
/// short name.
pub fn pack_collection(pack: &Pack) -> String {
    match (pack.mode, pack.replace_target.as_deref()) {
        (PackMode::Replace, Some(target)) => naming::dlc_collection_short_name(target).to_owned(),
        _ => pack.name.clone(),
    }
}

fn texture_count(count: usize) -> u8 {
    u8::try_from(count.max(1)).unwrap_or(u8::MAX)
}

fn audio_preset(item: &Item, default: &str) -> String {
    item.audio_preset
        .as_deref()
        .map(str::trim)
        .filter(|preset| !preset.is_empty())
        .unwrap_or(default)
        .to_owned()
}

fn item_alternates(item: &Item) -> u8 {
    let count = usize::from(item.first_person.is_some()) + item.alternates.len();
    u8::try_from(count).unwrap_or(u8::MAX)
}

fn item_drawable(item: &Item) -> PlannedDrawable {
    let dummy = item.is_dummy();
    PlannedDrawable {
        kind: if dummy {
            EntryKind::Dummy
        } else {
            EntryKind::Drawable
        },
        skin: item.skin.unwrap_or_default(),
        // Never a drawable with no texture: the shop meta names texture 0 of every drawable, and
        // an empty texture array crashes the game when it loads.
        texture_count: texture_count(item.textures.len()),
        alternate_count: item_alternates(item),
        first_person: !dummy && item.first_person.is_some(),
        owns_cloth: item.physics.is_some(),
        heel_height: if item.slot == Slot::Feet {
            item.high_heels.unwrap_or(0.0)
        } else {
            0.0
        },
        hair_switch: if item.slot == Slot::Berd && !dummy {
            item.hair_switch
        } else {
            None
        },
        behaviour_flags: crate::flags::normalize(item.behaviour_flags),
        audio_preset: audio_preset(item, "none"),
        shop_hidden: item.shop_hidden,
    }
}

fn lock_drawable(lock: &Gen9Lock) -> PlannedDrawable {
    PlannedDrawable {
        kind: EntryKind::Gen9,
        skin: lock.skin,
        texture_count: lock.texture_count.max(1),
        alternate_count: lock.alternate_count.unwrap_or(u8::from(lock.has_first_person)),
        first_person: lock.has_first_person,
        owns_cloth: false,
        heel_height: lock.heel_height,
        hair_switch: None,
        behaviour_flags: crate::flags::normalize(lock.behaviour_flags),
        audio_preset: "none".to_owned(),
        shop_hidden: false,
    }
}

fn placeholder_drawable() -> PlannedDrawable {
    PlannedDrawable {
        kind: EntryKind::Dummy,
        skin: Skin::U,
        texture_count: 1,
        alternate_count: 0,
        first_person: false,
        owns_cloth: false,
        heel_height: 0.0,
        hair_switch: None,
        behaviour_flags: 0,
        audio_preset: "none".to_owned(),
        shop_hidden: false,
    }
}

fn placeholder_prop(anchor_id: u8, position: u16) -> PlannedProp {
    PlannedProp {
        kind: EntryKind::Dummy,
        anchor_id,
        position,
        texture_count: 1,
        behaviour_flags: 0,
        expression_mod: 0.0,
        audio_preset: String::new(),
        render_alpha: false,
        shop_hidden: false,
    }
}

/// The places of one slot in order, with an empty entry in any hole: the drawables' index must be
/// their place in the game, or every file after the hole is read as the wrong garment.
fn contiguous(
    mut entries: Vec<(u16, PlannedDrawable)>,
    gender: Gender,
    slot: Slot,
    warnings: &mut Vec<BuildWarning>,
) -> Vec<PlannedDrawable> {
    entries.sort_by_key(|(position, _)| *position);
    let mut drawables = Vec::with_capacity(entries.len());
    for (position, drawable) in entries {
        while drawables.len() < usize::from(position) {
            let hole = u16::try_from(drawables.len()).unwrap_or(u16::MAX);
            warnings.push(BuildWarning::PositionHole {
                gender,
                slot,
                position: hole,
            });
            drawables.push(placeholder_drawable());
        }
        drawables.push(drawable);
    }
    drawables
}

struct GenderBuild {
    components: Vec<PlannedComponent>,
    props: Vec<PlannedProp>,
    stream: Vec<StreamFile>,
    stubs: Vec<String>,
    warnings: Vec<BuildWarning>,
    feet: Vec<u16>,
    head_props: Vec<u16>,
}

fn item_prop(item: &Item, anchor_id: u8, position: u16) -> PlannedProp {
    PlannedProp {
        kind: if item.is_dummy() {
            EntryKind::Dummy
        } else {
            EntryKind::Drawable
        },
        anchor_id,
        position,
        texture_count: texture_count(item.textures.len()),
        behaviour_flags: crate::flags::normalize(item.behaviour_flags),
        expression_mod: if anchor_id == HEAD_ANCHOR {
            item.hair_scale.unwrap_or(0.0)
        } else {
            0.0
        },
        audio_preset: audio_preset(item, ""),
        render_alpha: item.prop_render_alpha,
        shop_hidden: item.shop_hidden,
    }
}

fn lock_prop(lock: &Gen9Lock, anchor_id: u8) -> PlannedProp {
    PlannedProp {
        kind: EntryKind::Gen9,
        anchor_id,
        position: lock.position,
        texture_count: lock.texture_count.max(1),
        behaviour_flags: crate::flags::normalize(lock.behaviour_flags),
        expression_mod: lock.expression_mod.unwrap_or(0.0),
        audio_preset: String::new(),
        render_alpha: lock.render_alpha,
        shop_hidden: false,
    }
}

/// The entries of a gender, by component and by anchor, before they are put in order.
#[derive(Default)]
struct Entries {
    components: BTreeMap<u8, Vec<(u16, PlannedDrawable)>>,
    anchors: BTreeMap<u8, Vec<PlannedProp>>,
    stubs: Vec<String>,
}

impl Entries {
    /// Every lock at its vanilla index, above the last item and on slots with no item too: a
    /// replaced collection that declares fewer drawables than vanilla breaks the outfits that name
    /// them.
    fn locks(&mut self, locks: &[Gen9Lock], collection: &str, gender: Gender) {
        for lock in locks.iter().filter(|lock| lock.gender == gender) {
            if let Some(component_id) = lock.slot.component_id() {
                self.components
                    .entry(component_id)
                    .or_default()
                    .push((lock.position, lock_drawable(lock)));
                let file = naming::component_ydd(collection, gender, lock.slot, lock.position, lock.skin);
                self.stubs.push(naming::stream_path(&file, lock.slot));
                continue;
            }
            let anchor_id = lock.slot.anchor_id().unwrap_or(0);
            self.anchors
                .entry(anchor_id)
                .or_default()
                .push(lock_prop(lock, anchor_id));
            let file = naming::prop_ydd(collection, gender, lock.slot, lock.position);
            self.stubs.push(naming::stream_path(&file, lock.slot));
        }
    }

    fn components(
        components: BTreeMap<u8, Vec<(u16, PlannedDrawable)>>,
        gender: Gender,
        warnings: &mut Vec<BuildWarning>,
    ) -> Vec<PlannedComponent> {
        components
            .into_iter()
            .map(|(component_id, entries)| {
                let slot = Slot::from_component_id(component_id).unwrap_or(Slot::Head);
                PlannedComponent {
                    component_id,
                    drawables: contiguous(entries, gender, slot, warnings),
                }
            })
            .collect()
    }

    /// Each anchor's props in order, an empty entry in any hole, as for the components.
    fn props(
        anchors: BTreeMap<u8, Vec<PlannedProp>>,
        gender: Gender,
        warnings: &mut Vec<BuildWarning>,
    ) -> Vec<PlannedProp> {
        let mut props = Vec::new();
        for (anchor_id, mut entries) in anchors {
            entries.sort_by_key(|prop| prop.position);
            let slot = Slot::from_anchor_id(anchor_id).unwrap_or(Slot::PHead);
            let mut padded: Vec<PlannedProp> = Vec::with_capacity(entries.len());
            for entry in entries {
                while padded.len() < usize::from(entry.position) {
                    let hole = u16::try_from(padded.len()).unwrap_or(u16::MAX);
                    warnings.push(BuildWarning::PositionHole {
                        gender,
                        slot,
                        position: hole,
                    });
                    padded.push(placeholder_prop(anchor_id, hole));
                }
                padded.push(entry);
            }
            props.extend(padded);
        }
        props
    }
}

fn build_gender(
    items: &[&Item],
    positions: &HashMap<&str, u16>,
    collection: &str,
    gender: Gender,
    locks: &[Gen9Lock],
    cap: u16,
) -> GenderBuild {
    let mut entries = Entries::default();
    let mut stream = Vec::new();
    let mut warnings = Vec::new();
    let mut has_items = false;

    for item in items.iter().filter(|item| item.gender == gender) {
        if item.kind == ItemKind::Drawable && item.asset.is_none() {
            continue;
        }
        has_items = true;
        let position = positions.get(item.id.as_str()).copied().unwrap_or(0);
        if let Some(anchor_id) = item.slot.anchor_id() {
            if !item.is_dummy() {
                prop_files(item, position, collection, &mut stream, &mut warnings);
            }
            entries
                .anchors
                .entry(anchor_id)
                .or_default()
                .push(item_prop(item, anchor_id, position));
            continue;
        }
        if !item.is_dummy() {
            component_files(item, position, collection, &mut stream, &mut warnings);
        }
        let component_id = item.slot.component_id().unwrap_or(0);
        entries
            .components
            .entry(component_id)
            .or_default()
            .push((position, item_drawable(item)));
    }
    // Not when the gender has no item at all, which would replace an intact vanilla YMT.
    if has_items {
        entries.locks(locks, collection, gender);
    }

    let components = Entries::components(entries.components, gender, &mut warnings);
    let props = Entries::props(entries.anchors, gender, &mut warnings);
    for component in &components {
        let count = u16::try_from(component.drawables.len()).unwrap_or(u16::MAX);
        if count > cap {
            let slot = Slot::from_component_id(component.component_id).unwrap_or(Slot::Head);
            warnings.push(BuildWarning::SlotOverflow {
                gender,
                slot,
                count,
                cap,
            });
        }
    }

    // As Durty Cloth Tool binds them: the heel to every feet index, placeholders and locks too,
    // and the hair squash to every head prop.
    let feet = components
        .iter()
        .find(|component| component.component_id == FEET)
        .map(|component| {
            (0..component.drawables.len())
                .filter_map(|index| u16::try_from(index).ok())
                .collect()
        })
        .unwrap_or_default();
    let mut head_props: Vec<u16> = props
        .iter()
        .filter(|prop| prop.anchor_id == HEAD_ANCHOR)
        .map(|prop| prop.position)
        .collect();
    head_props.sort_unstable();

    GenderBuild {
        components,
        props,
        stream,
        stubs: entries.stubs,
        warnings,
        feet,
        head_props,
    }
}

fn component_files(
    item: &Item,
    position: u16,
    collection: &str,
    stream: &mut Vec<StreamFile>,
    warnings: &mut Vec<BuildWarning>,
) {
    let (slot, gender) = (item.slot, item.gender);
    let skin = item.skin.unwrap_or_default();
    let mut push = |asset: &str, file: String| {
        stream.push(StreamFile {
            item_id: item.id.clone(),
            asset: asset.to_owned(),
            target: naming::stream_path(&file, slot),
        });
    };
    if let Some(asset) = &item.asset {
        push(
            asset,
            naming::component_ydd(collection, gender, slot, position, skin),
        );
    }
    if let Some(asset) = &item.first_person {
        push(
            asset,
            naming::component_alternate_ydd(collection, gender, slot, position, skin, 1),
        );
    }
    let first = usize::from(item.first_person.is_some());
    for (index, asset) in item.alternates.iter().enumerate() {
        push(
            asset,
            naming::component_alternate_ydd(collection, gender, slot, position, skin, first + index + 1),
        );
    }
    if let Some(asset) = &item.physics {
        let ydd = naming::component_ydd(collection, gender, slot, position, skin);
        push(asset, format!("{}.yld", ydd.trim_end_matches(".ydd")));
    }
    for (index, texture) in item.textures.iter().enumerate() {
        match (&texture.kind, &texture.asset) {
            (TextureKind::File, Some(asset)) => {
                push(
                    asset,
                    naming::component_ytd(collection, gender, slot, position, index, skin),
                );
            }
            _ => warnings.push(BuildWarning::DummyTextureSkipped {
                item_id: item.id.clone(),
            }),
        }
    }
}

fn prop_files(
    item: &Item,
    position: u16,
    collection: &str,
    stream: &mut Vec<StreamFile>,
    warnings: &mut Vec<BuildWarning>,
) {
    let (slot, gender) = (item.slot, item.gender);
    if let Some(asset) = &item.asset {
        let file = naming::prop_ydd(collection, gender, slot, position);
        stream.push(StreamFile {
            item_id: item.id.clone(),
            asset: asset.clone(),
            target: naming::stream_path(&file, slot),
        });
    }
    for (index, texture) in item.textures.iter().enumerate() {
        match (&texture.kind, &texture.asset) {
            (TextureKind::File, Some(asset)) => {
                let file = naming::prop_ytd(collection, gender, slot, position, index);
                stream.push(StreamFile {
                    item_id: item.id.clone(),
                    asset: asset.clone(),
                    target: naming::stream_path(&file, slot),
                });
            }
            _ => warnings.push(BuildWarning::DummyTextureSkipped {
                item_id: item.id.clone(),
            }),
        }
    }
}

/// A replacement: the game asks only for the vanilla creature metadata, named after the
/// collection's folder and shared by both genders. One file replaces it, with both genders' feet
/// and head props, as the replacement packs of Durty Cloth Tool that work ship it; without it the
/// heels are never bound and sink into the ground.
fn replacement_creature(genders: &mut [GenderPlan], target: &str) {
    let union = |pick: fn(&GenderPlan) -> &Vec<u16>| -> Vec<u16> {
        genders
            .iter()
            .flat_map(|plan| pick(plan).iter().copied())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    };
    let feet = union(|plan| &plan.feet);
    let head_props = union(|plan| &plan.head_props);
    if feet.is_empty() && head_props.is_empty() {
        return;
    }
    if let Some(first) = genders.first_mut() {
        first.creature = Some(CreatureMeta {
            file: format!("mp_creaturemetadata_{}.ymt", target.to_lowercase()),
            feet,
            head_props,
        });
    }
}

struct Chunk<'a> {
    collection: String,
    items: Vec<&'a Item>,
    positions: HashMap<&'a str, u16>,
}

/// Past the slot limit, the places go on in further collections, `<name>2`, `<name>3`, each
/// numbered from 0 again. Only collections with a garment to stream are emitted, and the first
/// emitted keeps the pack's name.
/// The name of a pack's further collection `number`: Vestium's `<name>2`, or `<name>_2` when the
/// name ends with a digit, where `c_pack_012` would read as a pack of its own. A suite `kept` from
/// before keeps Vestium's form, which players' saved outfits point to.
pub fn suite_name(collection: &str, number: usize, kept: &[String]) -> String {
    let bare = format!("{collection}{number}");
    let digit = collection
        .chars()
        .last()
        .is_some_and(|last| last.is_ascii_digit());
    if !digit || kept.iter().any(|name| name.eq_ignore_ascii_case(&bare)) {
        bare
    } else {
        format!("{collection}_{number}")
    }
}

fn split_chunks<'a>(
    items: &[&'a Item],
    positions: &HashMap<&'a str, u16>,
    collection: &str,
    gender: Gender,
    cap: u16,
    kept: &[String],
) -> Vec<Chunk<'a>> {
    let mut chunks: Vec<(Vec<&'a Item>, HashMap<&'a str, u16>)> = Vec::new();
    for item in items.iter().filter(|item| item.gender == gender) {
        let position = positions.get(item.id.as_str()).copied().unwrap_or(0);
        let index = usize::from(position / cap);
        while chunks.len() <= index {
            chunks.push((Vec::new(), HashMap::new()));
        }
        chunks[index].0.push(item);
        chunks[index].1.insert(item.id.as_str(), position % cap);
    }
    chunks
        .into_iter()
        .filter(|(items, _)| {
            items
                .iter()
                .any(|item| item.kind == ItemKind::Drawable && item.asset.is_some())
        })
        .enumerate()
        .map(|(index, (items, positions))| Chunk {
            collection: if index == 0 {
                collection.to_owned()
            } else {
                suite_name(collection, index + 1, kept)
            },
            items,
            positions,
        })
        .collect()
}

struct PackInput<'a> {
    items: Vec<&'a Item>,
    positions: &'a HashMap<&'a str, u16>,
    collection: String,
    /// Further collections kept under Vestium's name.
    kept: &'a [String],
    locks: &'a [Gen9Lock],
    auto_split: bool,
    cap: u16,
    emit_shop_meta: bool,
    replace_target: Option<&'a str>,
    skip_creature_meta: bool,
}

fn plan_pack_genders(input: &PackInput<'_>) -> (Vec<GenderPlan>, Vec<BuildWarning>) {
    let mut genders = Vec::new();
    let mut warnings = Vec::new();
    for gender in Gender::ALL {
        let chunks = if input.auto_split {
            split_chunks(
                &input.items,
                input.positions,
                &input.collection,
                gender,
                input.cap,
                input.kept,
            )
        } else {
            let items = input
                .items
                .iter()
                .copied()
                .filter(|item| item.gender == gender)
                .collect();
            vec![Chunk {
                collection: input.collection.clone(),
                items,
                positions: input.positions.clone(),
            }]
        };
        let mut emitted = Vec::new();
        for chunk in chunks {
            let locks = if input.auto_split { &[][..] } else { input.locks };
            let built = build_gender(
                &chunk.items,
                &chunk.positions,
                &chunk.collection,
                gender,
                locks,
                input.cap,
            );
            warnings.extend(built.warnings);
            if built.components.is_empty() && built.props.is_empty() {
                continue;
            }
            let needs_creature = !built.feet.is_empty() || !built.head_props.is_empty();
            let creature_file = naming::creature_meta(&chunk.collection, gender);
            let emit_creature = needs_creature && input.emit_shop_meta && !input.skip_creature_meta;
            let shop_meta = input.emit_shop_meta.then(|| {
                let creature = emit_creature.then(|| creature_file.trim_end_matches(".ymt").to_owned());
                let content = crate::metas::shop_meta(
                    &chunk.collection,
                    gender,
                    creature.as_deref(),
                    &built.components,
                    &built.props,
                );
                (naming::shop_meta(&chunk.collection, gender), content)
            });
            emitted.push(chunk.collection.clone());
            genders.push(GenderPlan {
                gender,
                dlc_name: naming::gender_dlc_name(&chunk.collection, gender),
                ymt_file: naming::component_ymt(&chunk.collection, gender),
                shop_meta,
                creature: emit_creature.then(|| CreatureMeta {
                    file: creature_file,
                    feet: built.feet.clone(),
                    head_props: built.head_props.clone(),
                }),
                collection: chunk.collection,
                components: built.components,
                props: built.props,
                stream: built.stream,
                stubs: built.stubs,
                feet: built.feet,
                head_props: built.head_props,
            });
        }
        if emitted.len() > 1 {
            warnings.push(BuildWarning::SlotSplit {
                gender,
                collections: emitted,
            });
        }
    }

    if let Some(target) = input
        .replace_target
        .filter(|_| !input.emit_shop_meta && !input.skip_creature_meta)
    {
        replacement_creature(&mut genders, target);
    }
    (genders, warnings)
}

/// Plans a project's build: every pack that holds something, in the project's order, into one
/// resource.
pub fn plan(project: &Project) -> BuildPlan {
    let positions = places::positions(&project.items, &project.packs);
    let cap = places::slot_cap(project.options.extended_slots);
    let mut packs = Vec::new();
    let mut genders = Vec::new();
    let mut warnings = Vec::new();
    let mut locked_packs = Vec::new();
    for pack in &project.packs {
        let addon = pack.mode == PackMode::Addon;
        let input = PackInput {
            items: project
                .items
                .iter()
                .filter(|item| item.pack_id.as_deref() == Some(pack.id.as_str()))
                .collect(),
            positions: &positions,
            collection: pack_collection(pack),
            kept: &pack.kept_suites,
            locks: &pack.gen9_locks,
            auto_split: addon && pack.auto_split,
            cap,
            emit_shop_meta: addon,
            replace_target: if addon {
                None
            } else {
                pack.replace_target.as_deref()
            },
            skip_creature_meta: project.options.skip_creature_meta,
        };
        let (planned, pack_warnings) = plan_pack_genders(&input);
        warnings.extend(pack_warnings);
        if planned.is_empty() {
            continue;
        }
        packs.push(PlannedPack {
            name: pack.name.clone(),
            collection: input.collection.clone(),
            mode: pack.mode,
            replace_target: pack.replace_target.clone(),
        });
        if !pack.gen9_locks.is_empty() {
            locked_packs.push(pack.clone());
        }
        genders.extend(planned);
    }
    BuildPlan {
        resource: project.resource.clone(),
        packs,
        genders,
        warnings,
        locked_packs,
    }
}

#[cfg(test)]
mod tests {
    use super::suite_name;

    #[test]
    fn a_further_collection_of_a_name_ending_with_a_digit_takes_an_underscore_unless_kept() {
        assert_eq!(suite_name("c_rivtech_pack_01", 2, &[]), "c_rivtech_pack_01_2");
        assert_eq!(suite_name("c_rivtech_pack_01", 3, &[]), "c_rivtech_pack_01_3");
        assert_eq!(suite_name("c_my_pack", 2, &[]), "c_my_pack2");
        let kept = ["c_rivtech_pack_012".to_owned()];
        assert_eq!(suite_name("c_rivtech_pack_01", 2, &kept), "c_rivtech_pack_012");
        assert_eq!(suite_name("c_rivtech_pack_01", 3, &kept), "c_rivtech_pack_01_3");
    }
}
