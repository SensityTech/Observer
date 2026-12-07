//! A built clothing resource turned back into a project: one pack per collection, every garment at
//! the place its file name gives, dummies in the holes, and what the files do not say read from
//! the YMTs (textures declared, heels, flags, hair squash) and from `pedalternatevariations.meta`
//! (what each mask does to the hair). Ported from Vestium's `resourceReopen.ts` and its bundle
//! re-import. Vestium takes the places Rockstar keeps from a scan of the game; a server has no
//! game, so they come from the resource's own `gen9_reserved.json`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use observer_domain::clothing::{
    ClothingTarget, Gen9Lock, Gender, HairSwitch, Item, ItemKind, LockReason, Pack, PackMode, Project,
    ProjectOptions, SetAsideReason, Skin, Slot, TextureKind, TextureRef, Unresolved, UnresolvedReason,
};

use crate::dump::ReadReserved;
use crate::names::{self, Resolved};
use crate::naming;
use crate::places;
use crate::ymt::{self, ReadVariation};

#[derive(Debug, thiserror::Error)]
pub enum ReopenError {
    #[error("{0} has no stream folder")]
    NoStream(PathBuf),
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: std::io::Error },
    #[error("{0} streams no collection of the freemode peds")]
    NoCollection(PathBuf),
}

/// Where the files of a reopened resource are kept: each comes in once and is named by its digest.
pub trait Assets {
    fn add(&mut self, path: &Path) -> std::io::Result<String>;
}

/// The project, and what could not take a place in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Reopened {
    pub project: Project,
    pub unresolved: Vec<Unresolved>,
}

const LETTER_A: u8 = b'a';
const AUDIO_NONE: &str = "none";

fn letter(index: usize) -> String {
    char::from(LETTER_A + u8::try_from(index % 26).unwrap_or(0)).to_string()
}

fn walk(folder: &Path, root: &Path, found: &mut Vec<String>) -> Result<(), ReopenError> {
    let read = |source| ReopenError::Read {
        path: folder.to_path_buf(),
        source,
    };
    for entry in std::fs::read_dir(folder).map_err(read)? {
        let entry = entry.map_err(read)?;
        let path = entry.path();
        if crate::work::is_folder(&entry) {
            walk(&path, root, found)?;
        } else if let Ok(relative) = path.strip_prefix(root) {
            found.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// `mp_m_freemode_01_p_mp_m_2024_01^p_head_000.ydd` belongs to the male collection `2024_01`.
fn collection_of_file(path: &str) -> Option<(Gender, String)> {
    let name = names::file_name(path).to_lowercase();
    let prefix = name.split_once('^')?.0;
    let rest = prefix.strip_prefix("mp_")?;
    let (gender, rest) = match rest.split_once("_freemode_01_")? {
        ("m", rest) => (Gender::Male, rest),
        ("f", rest) => (Gender::Female, rest),
        _ => return None,
    };
    let dlc = rest.strip_prefix("p_").unwrap_or(rest);
    let collection = dlc.strip_prefix(&format!("mp_{}_", gender.letter()))?;
    Some((gender, collection.to_owned()))
}

/// `mp_f_freemode_01_mp_f_2025_01.ymt` is the female variation of `2025_01`.
fn collection_of_ymt(path: &str) -> Option<(Gender, String)> {
    let name = names::file_name(path).to_lowercase();
    let stem = name.strip_suffix(".ymt")?;
    let rest = stem.strip_prefix("mp_")?;
    let (gender, dlc) = match rest.split_once("_freemode_01_")? {
        ("m", dlc) => (Gender::Male, dlc),
        ("f", dlc) => (Gender::Female, dlc),
        _ => return None,
    };
    let collection = dlc.strip_prefix(&format!("mp_{}_", gender.letter()))?;
    Some((gender, collection.to_owned()))
}

#[derive(Default)]
struct Collection {
    files: Vec<String>,
    variations: BTreeMap<Gender, ReadVariation>,
}

/// The masks each gender's hair alternates name as sources, by what they do to the hair. A merged
/// resource lists every collection's sources in one file: only those of `dlc_names` count.
pub fn hair_switches(xml: &str, dlc_names: &BTreeSet<String>) -> BTreeMap<Gender, BTreeMap<u16, HairSwitch>> {
    let mut found: BTreeMap<Gender, BTreeMap<u16, HairSwitch>> = BTreeMap::new();
    let mut gender = None;
    let (mut in_sources, mut switch_component, mut switch_alt) = (false, None, None);
    let (mut source_component, mut source_dlc): (Option<u32>, Option<String>) = (None, None);
    let value = |line: &str, tag: &str| -> Option<u32> {
        line.strip_prefix(&format!("<{tag} value=\""))?
            .strip_suffix("\" />")?
            .parse()
            .ok()
    };
    for line in xml.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix("<name>")
            .and_then(|rest| rest.strip_suffix("</name>"))
        {
            gender = match name {
                "mp_m_freemode_01" => Some(Gender::Male),
                "mp_f_freemode_01" => Some(Gender::Female),
                _ => None,
            };
            continue;
        }
        if line == "<sourceAssets>" {
            (in_sources, source_component, source_dlc) = (true, None, None);
            continue;
        }
        if line == "</sourceAssets>" {
            in_sources = false;
            continue;
        }
        if !in_sources {
            if let Some(component) = value(line, "component") {
                switch_component = Some(component);
            }
            if let Some(alt) = value(line, "alt") {
                switch_alt = Some(alt);
            }
            continue;
        }
        if let Some(dlc) = line
            .strip_prefix("<dlcNameHash>")
            .and_then(|rest| rest.strip_suffix("</dlcNameHash>"))
        {
            source_dlc = Some(dlc.to_owned());
            continue;
        }
        if let Some(component) = value(line, "component") {
            source_component = Some(component);
            continue;
        }
        let (Some(index), Some(gender)) = (value(line, "index"), gender) else {
            continue;
        };
        if switch_component != Some(2) || source_component != Some(1) {
            continue;
        }
        if !source_dlc.as_ref().is_some_and(|dlc| dlc_names.contains(dlc)) {
            continue;
        }
        let Ok(position) = u16::try_from(index) else {
            continue;
        };
        let switch = match switch_alt {
            Some(1) => HairSwitch::Full,
            Some(2) => HairSwitch::Partial,
            _ => continue,
        };
        found.entry(gender).or_default().entry(position).or_insert(switch);
    }
    found
}

/// What a file-less place must give back once rebuilt.
#[derive(Debug, Clone, Copy, Default)]
struct Reservation {
    texture_count: u8,
    skin: Skin,
    heel_height: f32,
    behaviour_flags: u32,
    expression_mod: f32,
    render_alpha: bool,
}

struct Settings<'a> {
    variations: &'a BTreeMap<Gender, ReadVariation>,
    hair: &'a BTreeMap<Gender, BTreeMap<u16, HairSwitch>>,
}

impl Settings<'_> {
    fn reservation(&self, gender: Gender, slot: Slot, position: u16) -> Option<Reservation> {
        let variation = self.variations.get(&gender)?;
        if let Some(component_id) = slot.component_id() {
            let drawable = variation.drawable(component_id, position)?;
            return Some(Reservation {
                texture_count: drawable.texture_count,
                skin: drawable.skin,
                heel_height: drawable.heel_height,
                behaviour_flags: drawable.behaviour_flags,
                ..Reservation::default()
            });
        }
        let prop = variation.prop(slot.anchor_id()?, position)?;
        Some(Reservation {
            texture_count: prop.texture_count,
            behaviour_flags: prop.behaviour_flags,
            expression_mod: prop.expression_mod,
            render_alpha: prop.render_alpha,
            ..Reservation::default()
        })
    }

    /// The places a gender's YMT declares in a slot.
    fn declared(&self, gender: Gender, slot: Slot) -> u16 {
        let Some(variation) = self.variations.get(&gender) else {
            return 0;
        };
        if let Some(component_id) = slot.component_id() {
            return variation
                .components
                .iter()
                .find(|(id, _)| *id == component_id)
                .map_or(0, |(_, drawables)| {
                    u16::try_from(drawables.len()).unwrap_or(u16::MAX)
                });
        }
        let anchor = slot.anchor_id();
        variation
            .props
            .iter()
            .filter(|prop| Some(prop.anchor_id) == anchor)
            .map(|prop| prop.position + 1)
            .max()
            .unwrap_or(0)
    }

    fn audio(&self, gender: Gender, slot: Slot, position: u16) -> Option<String> {
        let variation = self.variations.get(&gender)?;
        let hash = match slot.component_id() {
            Some(component_id) => variation.drawable(component_id, position)?.audio_hash,
            None => variation.prop(slot.anchor_id()?, position)?.audio_hash,
        };
        let silent = if slot.is_component() {
            or_io::string_hash(AUDIO_NONE.as_bytes())
        } else {
            0
        };
        (hash != silent && hash != 0).then(|| format!("hash_{hash:08X}"))
    }

    /// The YMT's values on a garment: textures padded to the count declared, flags, heels, hair
    /// switch, hair squash, transparency.
    fn apply(&self, mut item: Item, position: u16) -> Item {
        if item.is_dummy() {
            return item;
        }
        if let Some(reservation) = self.reservation(item.gender, item.slot, position) {
            pad_textures(&mut item, usize::from(reservation.texture_count));
            if reservation.behaviour_flags != 0 {
                item.behaviour_flags = reservation.behaviour_flags;
            }
            if item.slot == Slot::Feet && reservation.heel_height != 0.0 {
                item.high_heels = Some(reservation.heel_height);
            }
            if item.slot == Slot::PHead && reservation.expression_mod != 0.0 {
                item.hair_scale = Some(reservation.expression_mod);
            }
            if item.slot.is_prop() && reservation.render_alpha {
                item.prop_render_alpha = true;
            }
        }
        if item.slot == Slot::Berd {
            item.hair_switch = self
                .hair
                .get(&item.gender)
                .and_then(|switches| switches.get(&position))
                .copied();
        }
        item.audio_preset = self.audio(item.gender, item.slot, position);
        item
    }
}

/// Dummy textures up to the count the YMT declares, so that the letters past the last file stay
/// held when the pack is built again.
fn pad_textures(item: &mut Item, declared: usize) {
    while item.textures.len() < declared {
        let index = item.textures.len();
        item.textures.push(TextureRef {
            id: format!("{}-t{index}", item.id),
            kind: TextureKind::Dummy,
            asset: None,
            source_letter: Some(letter(index)),
        });
    }
}

fn dummy(id: String, gender: Gender, slot: Slot, pack: &str, reservation: Option<Reservation>) -> Item {
    let mut item = Item {
        id,
        kind: ItemKind::Dummy,
        gender,
        slot,
        skin: None,
        label: "dummy".to_owned(),
        asset: None,
        first_person: None,
        physics: None,
        alternates: Vec::new(),
        textures: Vec::new(),
        high_heels: None,
        hair_switch: None,
        hair_scale: None,
        behaviour_flags: 0,
        audio_preset: None,
        prop_render_alpha: false,
        shop_hidden: false,
        tags: Vec::new(),
        source_file_name: None,
        creator: None,
        creator_url: None,
        pack_id: Some(pack.to_owned()),
        set_aside: None,
        enhanced: None,
    };
    let Some(reservation) = reservation else {
        return item;
    };
    if slot.is_component() {
        item.skin = Some(reservation.skin);
    }
    pad_textures(&mut item, usize::from(reservation.texture_count));
    if slot == Slot::Feet && reservation.heel_height != 0.0 {
        item.high_heels = Some(reservation.heel_height);
    }
    item.behaviour_flags = reservation.behaviour_flags;
    if slot == Slot::PHead && reservation.expression_mod != 0.0 {
        item.hair_scale = Some(reservation.expression_mod);
    }
    item.prop_render_alpha = reservation.render_alpha;
    item
}

/// Texture references in letter order: a hole between letters becomes a dummy, so that every
/// later letter keeps its place.
fn texture_refs(item_id: &str, assets: &[String], letters: &[char]) -> Vec<TextureRef> {
    let mut refs: Vec<TextureRef> = Vec::new();
    for (asset, source) in assets.iter().zip(letters) {
        let index = usize::from((*source as u8).saturating_sub(LETTER_A));
        while refs.len() < index {
            let hole = refs.len();
            refs.push(TextureRef {
                id: format!("{item_id}-t{hole}"),
                kind: TextureKind::Dummy,
                asset: None,
                source_letter: Some(letter(hole)),
            });
        }
        let place = refs.len();
        refs.push(TextureRef {
            id: format!("{item_id}-t{place}"),
            kind: TextureKind::File,
            asset: Some(asset.clone()),
            source_letter: Some(source.to_string()),
        });
    }
    refs
}

struct Entry {
    item: Item,
    number: u16,
}

fn slot_rank(gender: Gender, slot: Slot) -> (Gender, u8) {
    (gender, slot.index())
}

/// The garments of one pack at their places, dummies in the holes Rockstar does not keep, and
/// aside what cannot take its place: a place Rockstar keeps, past the limit, or held twice.
fn place_entries(
    mut entries: Vec<Entry>,
    settings: &Settings<'_>,
    locks: &[Gen9Lock],
    pack: &str,
    cap: u16,
    next_id: &mut dyn FnMut() -> String,
) -> (Vec<Item>, Vec<Item>) {
    entries.sort_by_key(|entry| (slot_rank(entry.item.gender, entry.item.slot), entry.number));
    let locked = |gender: Gender, slot: Slot| -> BTreeSet<u16> {
        locks
            .iter()
            .filter(|lock| lock.gender == gender && lock.slot == slot)
            .map(|lock| lock.position)
            .collect()
    };
    let mut placed = Vec::new();
    let mut aside = Vec::new();
    let mut reached: HashMap<(Gender, Slot), u16> = HashMap::new();
    for entry in entries {
        let (gender, slot) = (entry.item.gender, entry.item.slot);
        let held = locked(gender, slot);
        let next = reached.get(&(gender, slot)).copied().unwrap_or(0);
        let reason = if entry.number >= cap {
            Some(SetAsideReason::SlotOverflow)
        } else if held.contains(&entry.number) {
            Some(SetAsideReason::Gen9Locked)
        } else if entry.number < next {
            Some(SetAsideReason::DuplicatePosition)
        } else {
            None
        };
        let item = settings.apply(entry.item, entry.number);
        if let Some(reason) = reason {
            aside.push(Item {
                pack_id: None,
                set_aside: Some(reason),
                ..item
            });
            continue;
        }
        for position in (next..entry.number).filter(|position| !held.contains(position)) {
            placed.push(dummy(
                next_id(),
                gender,
                slot,
                pack,
                settings.reservation(gender, slot, position),
            ));
        }
        placed.push(item);
        reached.insert((gender, slot), entry.number + 1);
    }
    for gender in Gender::ALL {
        for slot in Slot::ALL {
            let count = settings.declared(gender, slot).min(cap);
            let held = locked(gender, slot);
            let from = reached.get(&(gender, slot)).copied().unwrap_or(0);
            for position in (from..count).filter(|position| !held.contains(position)) {
                placed.push(dummy(
                    next_id(),
                    gender,
                    slot,
                    pack,
                    settings.reservation(gender, slot, position),
                ));
            }
        }
    }
    (placed, aside)
}

/// A pack's places kept for Rockstar, from `gen9_reserved.json`, filled with the vanilla entries
/// the resource's YMT holds there.
fn read_locks(
    reserved: Option<&ReadReserved>,
    collection: &str,
    variations: &BTreeMap<Gender, ReadVariation>,
    files: &BTreeSet<(Gender, Slot, u16)>,
) -> Vec<Gen9Lock> {
    let Some(pack) = reserved.and_then(|file| file.packs.iter().find(|pack| pack.collection == collection))
    else {
        return Vec::new();
    };
    let mut locks = Vec::new();
    for (gender_name, branches) in &pack.reserved.0 {
        let gender = match gender_name.as_str() {
            "male" => Gender::Male,
            "female" => Gender::Female,
            _ => continue,
        };
        for (slot_name, positions) in branches.components.0.iter().chain(&branches.props.0) {
            let Some(slot) = Slot::from_name(slot_name) else {
                continue;
            };
            for position in positions {
                locks.push(vanilla_lock(
                    gender,
                    slot,
                    *position,
                    variations.get(&gender),
                    files,
                ));
            }
        }
    }
    locks
}

fn vanilla_lock(
    gender: Gender,
    slot: Slot,
    position: u16,
    variation: Option<&ReadVariation>,
    files: &BTreeSet<(Gender, Slot, u16)>,
) -> Gen9Lock {
    let reason = if files.contains(&(gender, slot, position)) {
        LockReason::Stub
    } else {
        LockReason::Missing
    };
    let mut lock = Gen9Lock {
        gender,
        slot,
        position,
        texture_count: 1,
        behaviour_flags: 0,
        heel_height: 0.0,
        skin: Skin::U,
        has_first_person: false,
        alternate_count: Some(0),
        expression_mod: None,
        render_alpha: false,
        reason,
    };
    if let Some(drawable) = slot
        .component_id()
        .and_then(|id| variation?.drawable(id, position))
    {
        lock.texture_count = drawable.texture_count.max(1);
        lock.behaviour_flags = drawable.behaviour_flags;
        lock.heel_height = drawable.heel_height;
        lock.skin = drawable.skin;
        lock.has_first_person = drawable.alternate_count > 0;
        lock.alternate_count = Some(drawable.alternate_count);
    }
    if let Some(prop) = slot
        .anchor_id()
        .and_then(|anchor| variation?.prop(anchor, position))
    {
        lock.texture_count = prop.texture_count.max(1);
        lock.behaviour_flags = prop.behaviour_flags;
        lock.expression_mod = (prop.expression_mod != 0.0).then_some(prop.expression_mod);
        lock.render_alpha = prop.render_alpha;
        lock.alternate_count = None;
    }
    lock
}

struct PackInfo {
    name: String,
    mode: PackMode,
    replace_target: Option<String>,
}

/// The packs `clothes_dump.json` lists, by collection, in its order.
fn dump_packs(dump: Option<&serde_json::Value>) -> Vec<(String, PackInfo)> {
    let Some(packs) = dump
        .and_then(|value| value.get("packs"))
        .and_then(serde_json::Value::as_array)
    else {
        return Vec::new();
    };
    packs
        .iter()
        .filter_map(|pack| {
            let text = |key: &str| {
                pack.get(key)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            };
            let collection = text("collection")?;
            let mode = match text("mode").as_deref() {
                Some("replace") => PackMode::Replace,
                _ => PackMode::Addon,
            };
            let info = PackInfo {
                name: text("pack").unwrap_or_else(|| collection.clone()),
                mode,
                replace_target: text("replaceTarget"),
            };
            Some((collection, info))
        })
        .collect()
}

fn resolved_item(
    resolved: Resolved,
    root: &Path,
    pack: &str,
    assets: &mut dyn Assets,
    next_id: &mut dyn FnMut() -> String,
) -> Result<Item, ReopenError> {
    let mut add = |path: &str| {
        let full = root.join(path);
        assets
            .add(&full)
            .map_err(|source| ReopenError::Read { path: full, source })
    };
    let id = next_id();
    let asset = add(&resolved.file)?;
    let first_person = resolved.first_person.as_deref().map(&mut add).transpose()?;
    let alternates = resolved
        .alternates
        .iter()
        .map(|path| add(path))
        .collect::<Result<Vec<_>, _>>()?;
    let physics = resolved.physics.as_deref().map(&mut add).transpose()?;
    let texture_assets = resolved
        .textures
        .iter()
        .map(|path| add(path))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Item {
        textures: texture_refs(&id, &texture_assets, &resolved.letters),
        id,
        kind: ItemKind::Drawable,
        gender: resolved.gender,
        slot: resolved.slot,
        skin: resolved.skin,
        label: resolved.label,
        asset: Some(asset),
        first_person,
        physics,
        alternates,
        high_heels: None,
        hair_switch: None,
        hair_scale: None,
        behaviour_flags: 0,
        audio_preset: None,
        prop_render_alpha: false,
        shop_hidden: false,
        tags: Vec::new(),
        source_file_name: Some(resolved.source_file_name),
        creator: None,
        creator_url: None,
        pack_id: Some(pack.to_owned()),
        set_aside: None,
        enhanced: None,
    })
}

/// The collections a resource's `stream/` holds: their files and each gender's YMT.
fn scan(dir: &Path) -> Result<(BTreeMap<String, Collection>, Vec<Unresolved>), ReopenError> {
    let stream = dir.join("stream");
    if !stream.is_dir() {
        return Err(ReopenError::NoStream(dir.to_path_buf()));
    }
    let mut files = Vec::new();
    walk(&stream, dir, &mut files)?;
    files.sort();
    let mut collections: BTreeMap<String, Collection> = BTreeMap::new();
    let mut unresolved = Vec::new();
    for path in files {
        if path.contains("/creaturemetadata/") {
            continue;
        }
        if path.to_lowercase().ends_with(".ymt") {
            let Some((gender, collection)) = collection_of_ymt(&path) else {
                continue;
            };
            let full = dir.join(&path);
            let bytes = std::fs::read(&full).map_err(|source| ReopenError::Read { path: full, source })?;
            if let Ok(variation) = ymt::read_variation(&bytes) {
                collections
                    .entry(collection)
                    .or_default()
                    .variations
                    .insert(gender, variation);
            }
            continue;
        }
        if let Some((_, collection)) = collection_of_file(&path) {
            collections.entry(collection).or_default().files.push(path);
        } else {
            unresolved.push(Unresolved {
                gender_hint: names::gender_of_path(&path),
                file: path,
                reason: UnresolvedReason::UnrecognizedName,
                suggestion: None,
                linked: Vec::new(),
            });
        }
    }
    if collections.is_empty() {
        return Err(ReopenError::NoCollection(dir.to_path_buf()));
    }
    Ok((collections, unresolved))
}

/// What the resource's root files say about every collection.
struct Root {
    listed: Vec<(String, PackInfo)>,
    reserved: Option<ReadReserved>,
    alternates: Option<String>,
}

impl Root {
    fn read(dir: &Path) -> Self {
        let dump: Option<serde_json::Value> = std::fs::read(dir.join(crate::output::DUMP))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            listed: dump_packs(dump.as_ref()),
            reserved: std::fs::read(dir.join(crate::output::GEN9_RESERVED))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok()),
            alternates: std::fs::read_to_string(dir.join(crate::metas::ALTERNATE_VARIATIONS)).ok(),
        }
    }

    /// The dump's pack, or one made from the collection's name: a Rockstar collection's name makes
    /// a replacement.
    fn pack_info(&self, collection: &str) -> PackInfo {
        if let Some((_, info)) = self.listed.iter().find(|(name, _)| name == collection) {
            return PackInfo {
                name: info.name.clone(),
                mode: info.mode,
                replace_target: info.replace_target.clone(),
            };
        }
        let target = naming::rockstar_collection(collection);
        PackInfo {
            name: collection.to_owned(),
            mode: if target.is_some() {
                PackMode::Replace
            } else {
                PackMode::Addon
            },
            replace_target: target.map(str::to_owned),
        }
    }
}

struct Context<'a> {
    dir: &'a Path,
    root: &'a Root,
    cap: u16,
    assets: &'a mut dyn Assets,
    next_id: &'a mut dyn FnMut() -> String,
}

/// One collection as a pack: its garments at their places, its dummies, and what was set aside.
fn reopen_collection(
    name: &str,
    collection: &Collection,
    context: &mut Context<'_>,
    unresolved: &mut Vec<Unresolved>,
) -> Result<(Pack, Vec<Item>), ReopenError> {
    let info = context.root.pack_info(name);
    let pack_id = (context.next_id)();
    let grouped = names::group(&collection.files, None);
    unresolved.extend(grouped.unresolved);
    let on_disk: BTreeSet<(Gender, Slot, u16)> = grouped
        .resolved
        .iter()
        .map(|resolved| (resolved.gender, resolved.slot, resolved.number))
        .collect();
    let locks = read_locks(
        context.root.reserved.as_ref(),
        name,
        &collection.variations,
        &on_disk,
    );
    let dlc_names: BTreeSet<String> = Gender::ALL
        .iter()
        .map(|gender| naming::gender_dlc_name(name, *gender))
        .collect();
    let hair = context
        .root
        .alternates
        .as_deref()
        .map(|xml| hair_switches(xml, &dlc_names))
        .unwrap_or_default();
    let settings = Settings {
        variations: &collection.variations,
        hair: &hair,
    };

    let mut entries = Vec::new();
    for resolved in grouped.resolved {
        // The empty drawable a build streams at a place Rockstar keeps is not a garment.
        let stub = resolved.textures.is_empty()
            && locks.iter().any(|lock| {
                lock.gender == resolved.gender
                    && lock.slot == resolved.slot
                    && lock.position == resolved.number
            });
        if stub {
            continue;
        }
        let number = resolved.number;
        let item = resolved_item(resolved, context.dir, &pack_id, context.assets, context.next_id)?;
        entries.push(Entry { item, number });
    }
    let (mut placed, aside) =
        place_entries(entries, &settings, &locks, &pack_id, context.cap, context.next_id);
    placed.extend(aside);
    let pack = Pack {
        id: pack_id,
        name: info.name,
        mode: info.mode,
        replace_target: info.replace_target,
        gen9_locks: locks,
        auto_split: false,
        kept_suites: Vec::new(),
    };
    Ok((pack, placed))
}

/// Reopens the resource in `dir` as a project named `resource`.
pub fn reopen(
    dir: &Path,
    resource: &str,
    options: ProjectOptions,
    assets: &mut dyn Assets,
    next_id: &mut dyn FnMut() -> String,
) -> Result<Reopened, ReopenError> {
    let (collections, mut unresolved) = scan(dir)?;
    let root = Root::read(dir);
    let mut order: Vec<&String> = root
        .listed
        .iter()
        .map(|(collection, _)| collection)
        .filter(|c| collections.contains_key(*c))
        .collect();
    order.extend(
        collections
            .keys()
            .filter(|collection| !order.contains(collection))
            .collect::<Vec<_>>(),
    );

    let mut context = Context {
        dir,
        root: &root,
        cap: places::slot_cap(options.extended_slots),
        assets,
        next_id,
    };
    let mut packs = Vec::new();
    let mut items = Vec::new();
    for name in order {
        let Some(collection) = collections.get(name) else {
            continue;
        };
        let (pack, pack_items) = reopen_collection(name, collection, &mut context, &mut unresolved)?;
        packs.push(pack);
        items.extend(pack_items);
    }
    let project = Project {
        id: (context.next_id)(),
        resource: resource.to_owned(),
        category: String::new(),
        target: ClothingTarget::default(),
        description: String::new(),
        options,
        packs,
        items,
        duplicate_exclusions: Vec::new(),
        formats: None,
        rules: observer_domain::clothing::RuleSettings::default(),
    };
    Ok(Reopened { project, unresolved })
}
