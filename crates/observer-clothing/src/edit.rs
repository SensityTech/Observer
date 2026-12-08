//! A project's edits, ported from Vestium's commands: each gives a new project or a refusal, and
//! the caller keeps the versions Undo and Redo move between. Vestium refuses an edit that leaves a
//! garment past 26 textures or a pack's slot past its limit; Observer refuses too, while the
//! project is frozen, every edit that would move a place.

use std::collections::{BTreeMap, BTreeSet};

use observer_domain::clothing::{
    Edit, EditRefusal, Gender, Item, ItemKind, LinkedFile, Pack, PackMode, Project, Skin, Slot, TextureKind,
    TextureRef,
};

use crate::places::{self, MAX_TEXTURES_PER_ITEM, insert_after_group, same_group};
use crate::rules;

/// A garment taking a new item's place, or the new item: what an import adds.
pub fn add_items(project: &mut Project, new: Vec<Item>) {
    for item in new {
        let consumes = project.options.replace_dummies_on_add && item.kind == ItemKind::Drawable;
        let taken = consumes
            .then(|| {
                project
                    .items
                    .iter()
                    .position(|existing| existing.is_dummy() && same_group(existing, &item))
            })
            .flatten();
        match taken {
            Some(index) => project.items[index] = item,
            None => project.items.push(item),
        }
    }
}

/// The dummy a deleted garment leaves.
pub fn dummy_from(item: &Item, id: String) -> Item {
    Item {
        id,
        kind: ItemKind::Dummy,
        gender: item.gender,
        slot: item.slot,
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
        pack_id: item.pack_id.clone(),
        set_aside: None,
        enhanced: None,
    }
}

fn dummy_texture(id: String) -> TextureRef {
    TextureRef {
        id,
        kind: TextureKind::Dummy,
        asset: None,
        source_letter: None,
    }
}

/// Edits that add, remove or move items.
fn items(after: &mut Project, edit: &Edit, next_id: &mut dyn FnMut() -> String) -> Result<(), EditRefusal> {
    let frozen = after.options.frozen;
    let refuse_frozen = |moves: bool| {
        if frozen && moves {
            Err(EditRefusal::Frozen)
        } else {
            Ok(())
        }
    };
    match edit {
        Edit::RemoveItems { ids } => {
            let with_dummy = after.options.replace_deleted_with_dummy || frozen;
            remove(after, ids, with_dummy, frozen, next_id)?;
        }
        Edit::ReplaceWithDummies { ids } => remove(after, ids, true, frozen, next_id)?,
        Edit::RenameItem { id, label } => {
            let label = label.trim();
            if label.is_empty() {
                return Err(EditRefusal::InvalidName {
                    value: label.to_owned(),
                });
            }
            label.clone_into(&mut item_mut(after, id)?.label);
        }
        Edit::MoveItem {
            id,
            target_id,
            after: place_after,
        } => {
            refuse_frozen(true)?;
            move_item(after, id, target_id, *place_after)?;
        }
        Edit::ChangeSlot { ids, slot } => {
            refuse_frozen(true)?;
            each(after, ids, |item| {
                if item.slot == *slot {
                    return;
                }
                item.skin = if slot.is_prop() {
                    None
                } else {
                    item.skin.or((item.kind == ItemKind::Drawable).then_some(Skin::U))
                };
                item.slot = *slot;
            })?;
        }
        Edit::ChangeGender { ids, gender } => {
            refuse_frozen(true)?;
            each(after, ids, |item| item.gender = *gender)?;
        }
        Edit::DuplicateItems { ids, to_other_gender } => duplicate(after, ids, *to_other_gender, next_id)?,
        Edit::AddDummies {
            pack_id,
            gender,
            slot,
            count,
        } => {
            let pack = after
                .packs
                .iter()
                .find(|pack| pack.id == *pack_id)
                .ok_or(EditRefusal::NotFound)?;
            let template = Item {
                pack_id: Some(pack.id.clone()),
                gender: *gender,
                slot: *slot,
                ..dummy_from(&placeholder(), String::new())
            };
            for _ in 0..*count {
                let dummy = dummy_from(&template, next_id());
                insert_after_group(&mut after.items, dummy);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Edits of the values garments carry into the build.
fn properties(after: &mut Project, edit: &Edit) -> Result<(), EditRefusal> {
    match edit {
        Edit::SetSkin { ids, skin } => each(after, ids, |item| {
            if item.slot.is_component() && !item.is_dummy() {
                item.skin = Some(*skin);
            }
        })?,
        Edit::SetHighHeels { ids, value } => each(after, ids, |item| {
            if item.slot == Slot::Feet && !item.is_dummy() {
                item.high_heels = *value;
            }
        })?,
        Edit::SetHairSwitch { ids, value } => each(after, ids, |item| {
            if item.slot == Slot::Berd && !item.is_dummy() {
                item.hair_switch = *value;
            }
        })?,
        Edit::SetHairScale { ids, value } => each(after, ids, |item| {
            if item.slot == Slot::PHead && !item.is_dummy() {
                item.hair_scale = *value;
            }
        })?,
        Edit::SetPropRenderAlpha { ids, value } => each(after, ids, |item| {
            if item.slot.is_prop() {
                item.prop_render_alpha = *value;
            }
        })?,
        Edit::SetAudioPreset { ids, value } => each(after, ids, |item| {
            item.audio_preset = value
                .as_deref()
                .map(str::trim)
                .filter(|preset| !preset.is_empty())
                .map(str::to_owned);
        })?,
        Edit::SetBehaviourFlags { ids, value } => {
            each(after, ids, |item| {
                item.behaviour_flags = crate::flags::normalize(*value);
            })?;
        }
        Edit::SetShopHidden { ids, value } => each(after, ids, |item| item.shop_hidden = *value)?,
        Edit::SetTags { ids, tags } => {
            let tags: Vec<String> = tags
                .iter()
                .map(|tag| tag.trim().to_owned())
                .filter(|tag| !tag.is_empty())
                .collect();
            each(after, ids, |item| item.tags.clone_from(&tags))?;
        }
        Edit::SetCreator { ids, creator, url } => each(after, ids, |item| {
            item.creator.clone_from(creator);
            item.creator_url.clone_from(url);
        })?,
        _ => {}
    }
    Ok(())
}

/// Edits of a garment's textures.
fn textures(
    after: &mut Project,
    edit: &Edit,
    next_id: &mut dyn FnMut() -> String,
) -> Result<(), EditRefusal> {
    let frozen = after.options.frozen;
    let refuse_frozen = |moves: bool| {
        if frozen && moves {
            Err(EditRefusal::Frozen)
        } else {
            Ok(())
        }
    };
    match edit {
        Edit::RemoveTexture { item_id, texture_id } => {
            let item = item_mut(after, item_id)?;
            let index = item
                .textures
                .iter()
                .position(|texture| texture.id == *texture_id)
                .ok_or(EditRefusal::NotFound)?;
            if frozen {
                item.textures[index] = dummy_texture(item.textures[index].id.clone());
            } else {
                item.textures.remove(index);
            }
        }
        Edit::MoveTexture {
            item_id,
            texture_id,
            to,
        } => {
            refuse_frozen(true)?;
            let item = item_mut(after, item_id)?;
            let index = item
                .textures
                .iter()
                .position(|texture| texture.id == *texture_id)
                .ok_or(EditRefusal::NotFound)?;
            let texture = item.textures.remove(index);
            let to = usize::from(*to).min(item.textures.len());
            item.textures.insert(to, texture);
        }
        Edit::AddDummyTexture { item_id } => {
            let id = next_id();
            item_mut(after, item_id)?.textures.push(dummy_texture(id));
        }
        Edit::TransferTexture {
            item_id,
            texture_id,
            target_id,
            copy,
        } => {
            transfer(after, item_id, texture_id, target_id, *copy, next_id)?;
        }
        Edit::DuplicateTexture { item_id, texture_id } => {
            let id = next_id();
            let item = item_mut(after, item_id)?;
            let texture = item
                .textures
                .iter()
                .find(|texture| texture.id == *texture_id)
                .ok_or(EditRefusal::NotFound)?
                .clone();
            item.textures.push(TextureRef { id, ..texture });
        }
        Edit::SortTextures { item_id } => {
            refuse_frozen(true)?;
            let item = item_mut(after, item_id)?;
            item.textures
                .sort_by_key(|texture| texture.source_letter.clone().unwrap_or_else(|| "~".to_owned()));
        }
        _ => {}
    }
    Ok(())
}

/// Edits of the packs and of the project itself.
fn project_edits(
    after: &mut Project,
    edit: &Edit,
    next_id: &mut dyn FnMut() -> String,
) -> Result<(), EditRefusal> {
    let frozen = after.options.frozen;
    let refuse_frozen = |moves: bool| {
        if frozen && moves {
            Err(EditRefusal::Frozen)
        } else {
            Ok(())
        }
    };
    match edit {
        Edit::AddPack {
            name,
            mode,
            replace_target,
            auto_split,
        } => {
            check_pack_name(after, name, None)?;
            if let Some(target) = replace_target
                && after
                    .packs
                    .iter()
                    .any(|pack| pack.replace_target.as_deref() == Some(target))
            {
                return Err(EditRefusal::PackTaken {
                    value: target.clone(),
                });
            }
            after.packs.push(Pack {
                id: next_id(),
                name: name.clone(),
                mode: *mode,
                replace_target: if *mode == PackMode::Replace {
                    replace_target.clone()
                } else {
                    None
                },
                gen9_locks: Vec::new(),
                auto_split: *auto_split && *mode == PackMode::Addon,
                kept_suites: Vec::new(),
            });
        }
        Edit::UpdatePack { id, name, auto_split } => {
            check_pack_name(after, name, Some(id))?;
            let pack = after
                .packs
                .iter_mut()
                .find(|pack| pack.id == *id)
                .ok_or(EditRefusal::NotFound)?;
            pack.name.clone_from(name);
            pack.auto_split = *auto_split && pack.mode == PackMode::Addon;
        }
        Edit::RemovePack { id } => {
            refuse_frozen(true)?;
            if after
                .items
                .iter()
                .any(|item| item.pack_id.as_deref() == Some(id.as_str()))
            {
                return Err(EditRefusal::PackNotEmpty);
            }
            let before = after.packs.len();
            after.packs.retain(|pack| pack.id != *id);
            if after.packs.len() == before {
                return Err(EditRefusal::NotFound);
            }
        }
        Edit::MoveToPack { ids, pack_id } => {
            refuse_frozen(true)?;
            move_to_pack(after, ids, pack_id)?;
        }
        Edit::SetOptions { options } => after.options = options.clone(),
        Edit::SetDetails {
            resource,
            category,
            target,
            description,
        } => {
            if !rules::valid_name(resource) {
                return Err(EditRefusal::InvalidName {
                    value: resource.clone(),
                });
            }
            let Some(category) = rules::clean_category(category.trim()) else {
                return Err(EditRefusal::InvalidName {
                    value: category.clone(),
                });
            };
            after.resource.clone_from(resource);
            after.category = category;
            after.target = *target;
            after.description.clone_from(description);
        }
        Edit::SetDuplicateExclusions { assets } => after.duplicate_exclusions.clone_from(assets),
        _ => {}
    }
    Ok(())
}

/// A format is kept only when its template renders against the project and its output is valid
/// for its language.
fn format_edits(after: &mut Project, edit: &Edit) -> Result<(), EditRefusal> {
    let mut formats = crate::formats::of(after.formats.as_ref());
    match edit {
        Edit::SetFormat { format } => {
            if format.name.trim().is_empty() {
                return Err(EditRefusal::InvalidName {
                    value: format.name.clone(),
                });
            }
            if !crate::formats::valid_file(&format.file)
                || formats
                    .iter()
                    .any(|other| other.name != format.name && other.file.eq_ignore_ascii_case(&format.file))
            {
                return Err(EditRefusal::InvalidName {
                    value: format.file.clone(),
                });
            }
            let context = crate::formats::context(&crate::plan::plan(after));
            crate::formats::render(format, &context).map_err(|error| EditRefusal::FormatInvalid {
                line: error.line().unwrap_or(0),
                message: error.to_string(),
            })?;
            match formats.iter_mut().find(|other| other.name == format.name) {
                Some(other) => *other = format.clone(),
                None => formats.push(format.clone()),
            }
        }
        Edit::RemoveFormat { name } => {
            let before = formats.len();
            formats.retain(|format| format.name != *name);
            if formats.len() == before {
                return Err(EditRefusal::NotFound);
            }
        }
        _ => return Ok(()),
    }
    after.formats = Some(formats);
    Ok(())
}

/// The name of an edit's kind, as the versions and the audit log name it.
pub fn kind(edit: &Edit) -> &'static str {
    match edit {
        Edit::RemoveItems { .. } => "removeItems",
        Edit::ReplaceWithDummies { .. } => "replaceWithDummies",
        Edit::RenameItem { .. } => "renameItem",
        Edit::MoveItem { .. } => "moveItem",
        Edit::ChangeSlot { .. } => "changeSlot",
        Edit::ChangeGender { .. } => "changeGender",
        Edit::SetSkin { .. } => "setSkin",
        Edit::SetHighHeels { .. } => "setHighHeels",
        Edit::SetHairSwitch { .. } => "setHairSwitch",
        Edit::SetHairScale { .. } => "setHairScale",
        Edit::SetPropRenderAlpha { .. } => "setPropRenderAlpha",
        Edit::SetAudioPreset { .. } => "setAudioPreset",
        Edit::SetBehaviourFlags { .. } => "setBehaviourFlags",
        Edit::SetShopHidden { .. } => "setShopHidden",
        Edit::SetTags { .. } => "setTags",
        Edit::SetCreator { .. } => "setCreator",
        Edit::DuplicateItems { .. } => "duplicateItems",
        Edit::AddDummies { .. } => "addDummies",
        Edit::RemoveTexture { .. } => "removeTexture",
        Edit::MoveTexture { .. } => "moveTexture",
        Edit::AddDummyTexture { .. } => "addDummyTexture",
        Edit::TransferTexture { .. } => "transferTexture",
        Edit::SortTextures { .. } => "sortTextures",
        Edit::DuplicateTexture { .. } => "duplicateTexture",
        Edit::CompactPacks { .. } => "compactPacks",
        Edit::RebalanceProps => "rebalanceProps",
        Edit::MergeAddonPacks => "mergeAddonPacks",
        Edit::SetDisabledRules { .. } => "setDisabledRules",
        Edit::SetWaiver { .. } => "setWaiver",
        Edit::AddPack { .. } => "addPack",
        Edit::UpdatePack { .. } => "updatePack",
        Edit::RemovePack { .. } => "removePack",
        Edit::MoveToPack { .. } => "moveToPack",
        Edit::SetOptions { .. } => "setOptions",
        Edit::SetDetails { .. } => "setDetails",
        Edit::SetDuplicateExclusions { .. } => "setDuplicateExclusions",
        Edit::SetFormat { .. } => "setFormat",
        Edit::RemoveFormat { .. } => "removeFormat",
        Edit::ClearEnhanced { .. } => "clearEnhanced",
        Edit::ClearLinked {
            file: LinkedFile::FirstPerson,
            ..
        } => "clearFirstPerson",
        Edit::ClearLinked {
            file: LinkedFile::Physics,
            ..
        } => "clearPhysics",
    }
}

/// Applies an edit; `next_id` names the dummies and copies it makes.
pub fn apply(
    project: &Project,
    edit: &Edit,
    next_id: &mut dyn FnMut() -> String,
) -> Result<Project, EditRefusal> {
    let mut after = project.clone();
    match edit {
        Edit::RemoveItems { .. }
        | Edit::ReplaceWithDummies { .. }
        | Edit::RenameItem { .. }
        | Edit::MoveItem { .. }
        | Edit::ChangeSlot { .. }
        | Edit::ChangeGender { .. }
        | Edit::DuplicateItems { .. }
        | Edit::AddDummies { .. } => items(&mut after, edit, next_id)?,
        Edit::RemoveTexture { .. }
        | Edit::MoveTexture { .. }
        | Edit::AddDummyTexture { .. }
        | Edit::TransferTexture { .. }
        | Edit::SortTextures { .. }
        | Edit::DuplicateTexture { .. } => textures(&mut after, edit, next_id)?,
        Edit::AddPack { .. }
        | Edit::UpdatePack { .. }
        | Edit::RemovePack { .. }
        | Edit::MoveToPack { .. }
        | Edit::SetOptions { .. }
        | Edit::SetDetails { .. }
        | Edit::SetDuplicateExclusions { .. } => project_edits(&mut after, edit, next_id)?,
        Edit::SetFormat { .. } | Edit::RemoveFormat { .. } => format_edits(&mut after, edit)?,
        Edit::ClearEnhanced { item_id } => item_mut(&mut after, item_id)?.enhanced = None,
        Edit::ClearLinked { item_id, file } => {
            let item = item_mut(&mut after, item_id)?;
            let held = match file {
                LinkedFile::FirstPerson => &mut item.first_person,
                LinkedFile::Physics => &mut item.physics,
            };
            if held.take().is_none() {
                return Err(EditRefusal::NoChange);
            }
        }
        Edit::SetDisabledRules { codes } => {
            let mut codes: Vec<String> = codes.iter().filter(|code| !code.is_empty()).cloned().collect();
            codes.sort();
            codes.dedup();
            after.rules.disabled = codes;
        }
        Edit::SetWaiver { code, ids, waived } => {
            for id in ids {
                if !after.items.iter().any(|item| item.id == *id) {
                    return Err(EditRefusal::NotFound);
                }
                after
                    .rules
                    .waivers
                    .retain(|waiver| !(waiver.code == *code && waiver.item_id == *id));
                if *waived && !code.is_empty() {
                    after.rules.waivers.push(observer_domain::clothing::RuleWaiver {
                        code: code.clone(),
                        item_id: id.clone(),
                    });
                }
            }
        }
        Edit::CompactPacks { options } => {
            if after.options.frozen {
                return Err(EditRefusal::Frozen);
            }
            let cap = places::slot_cap(after.options.extended_slots);
            after.items = crate::compaction::compact(&after.items, &after.packs, *options, cap).0;
        }
        Edit::MergeAddonPacks => {
            if after.options.frozen {
                return Err(EditRefusal::Frozen);
            }
            crate::compaction::merge_addon_packs(&mut after);
        }
        Edit::RebalanceProps => {
            if after.options.frozen {
                return Err(EditRefusal::Frozen);
            }
            let cap = places::slot_cap(after.options.extended_slots);
            after.items = crate::compaction::rebalance_props(&after.items, &after.packs, cap).0;
        }
        _ => properties(&mut after, edit)?,
    }
    check(project, &after)?;
    Ok(after)
}

/// What every change must leave: a project that differs, within Vestium's limits.
pub fn check(before: &Project, after: &Project) -> Result<(), EditRefusal> {
    if after == before {
        return Err(EditRefusal::NoChange);
    }
    check_limits(before, after)
}

pub(crate) fn placeholder() -> Item {
    Item {
        id: String::new(),
        kind: ItemKind::Dummy,
        gender: Gender::Male,
        slot: Slot::Head,
        skin: None,
        label: String::new(),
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
        pack_id: None,
        set_aside: None,
        enhanced: None,
    }
}

fn item_mut<'a>(project: &'a mut Project, id: &str) -> Result<&'a mut Item, EditRefusal> {
    project
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or(EditRefusal::NotFound)
}

fn each(project: &mut Project, ids: &[String], mut change: impl FnMut(&mut Item)) -> Result<(), EditRefusal> {
    let wanted: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    let mut found = 0;
    for item in project
        .items
        .iter_mut()
        .filter(|item| wanted.contains(item.id.as_str()))
    {
        change(item);
        found += 1;
    }
    if found == 0 {
        Err(EditRefusal::NotFound)
    } else {
        Ok(())
    }
}

/// A deleted garment leaves a dummy; a deleted dummy, or a garment set aside, goes. Frozen, a
/// dummy stays, since deleting it would move the places after it.
fn remove(
    project: &mut Project,
    ids: &[String],
    with_dummy: bool,
    frozen: bool,
    next_id: &mut dyn FnMut() -> String,
) -> Result<(), EditRefusal> {
    let wanted: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    if !project.items.iter().any(|item| wanted.contains(item.id.as_str())) {
        return Err(EditRefusal::NotFound);
    }
    if frozen
        && project
            .items
            .iter()
            .any(|item| wanted.contains(item.id.as_str()) && item.is_dummy())
    {
        return Err(EditRefusal::Frozen);
    }
    let items = std::mem::take(&mut project.items);
    for item in items {
        if !wanted.contains(item.id.as_str()) {
            project.items.push(item);
        } else if with_dummy && item.set_aside.is_none() && !item.is_dummy() {
            project.items.push(dummy_from(&item, next_id()));
        }
    }
    Ok(())
}

fn move_item(project: &mut Project, id: &str, target_id: &str, after: bool) -> Result<(), EditRefusal> {
    if id == target_id {
        return Err(EditRefusal::NoChange);
    }
    let source = project
        .items
        .iter()
        .find(|item| item.id == id)
        .ok_or(EditRefusal::NotFound)?
        .clone();
    let target = project
        .items
        .iter()
        .find(|item| item.id == target_id)
        .ok_or(EditRefusal::NotFound)?;
    if !same_group(&source, target) {
        return Err(EditRefusal::NotFound);
    }
    project.items.retain(|item| item.id != id);
    let anchor = project
        .items
        .iter()
        .position(|item| item.id == target_id)
        .ok_or(EditRefusal::NotFound)?;
    project
        .items
        .insert(if after { anchor + 1 } else { anchor }, source);
    Ok(())
}

fn duplicate(
    project: &mut Project,
    ids: &[String],
    other_gender: bool,
    next_id: &mut dyn FnMut() -> String,
) -> Result<(), EditRefusal> {
    let copies: Vec<Item> = project
        .items
        .iter()
        .filter(|item| ids.contains(&item.id))
        .map(|item| {
            let id = next_id();
            let textures = item
                .textures
                .iter()
                .map(|texture| TextureRef {
                    id: next_id(),
                    ..texture.clone()
                })
                .collect();
            Item {
                id,
                gender: if other_gender {
                    item.gender.other()
                } else {
                    item.gender
                },
                textures,
                ..item.clone()
            }
        })
        .collect();
    if copies.is_empty() {
        return Err(EditRefusal::NotFound);
    }
    for copy in copies {
        insert_after_group(&mut project.items, copy);
    }
    Ok(())
}

fn transfer(
    project: &mut Project,
    item_id: &str,
    texture_id: &str,
    target_id: &str,
    copy: bool,
    next_id: &mut dyn FnMut() -> String,
) -> Result<(), EditRefusal> {
    if item_id == target_id {
        return Err(EditRefusal::NoChange);
    }
    let source = project
        .items
        .iter_mut()
        .find(|item| item.id == item_id)
        .ok_or(EditRefusal::NotFound)?;
    let index = source
        .textures
        .iter()
        .position(|texture| texture.id == texture_id)
        .ok_or(EditRefusal::NotFound)?;
    let texture = source.textures[index].clone();
    if texture.kind != TextureKind::File {
        return Err(EditRefusal::NotFound);
    }
    if !copy {
        source.textures[index] = dummy_texture(next_id());
    }
    let target = item_mut(project, target_id)?;
    let letter = crate::naming::texture_letter(target.textures.len()).to_string();
    target.textures.push(TextureRef {
        id: next_id(),
        source_letter: Some(letter),
        ..texture
    });
    Ok(())
}

fn check_pack_name(project: &Project, name: &str, except: Option<&str>) -> Result<(), EditRefusal> {
    if !rules::valid_name(name) {
        return Err(EditRefusal::InvalidName {
            value: name.to_owned(),
        });
    }
    if project
        .packs
        .iter()
        .any(|pack| pack.name == name && Some(pack.id.as_str()) != except)
    {
        return Err(EditRefusal::PackTaken {
            value: name.to_owned(),
        });
    }
    Ok(())
}

fn move_to_pack(project: &mut Project, ids: &[String], pack_id: &str) -> Result<(), EditRefusal> {
    if !project.packs.iter().any(|pack| pack.id == pack_id) {
        return Err(EditRefusal::NotFound);
    }
    let moved: Vec<Item> = project
        .items
        .iter()
        .filter(|item| ids.contains(&item.id) && item.pack_id.as_deref() != Some(pack_id))
        .cloned()
        .collect();
    if moved.is_empty() {
        return Err(EditRefusal::NoChange);
    }
    project
        .items
        .retain(|item| !moved.iter().any(|m| m.id == item.id));
    for item in moved {
        insert_after_group(
            &mut project.items,
            Item {
                pack_id: Some(pack_id.to_owned()),
                set_aside: None,
                enhanced: None,
                ..item
            },
        );
    }
    Ok(())
}

/// Vestium's limits on an edit's result: 26 textures a garment, and no slot of a pack grown past
/// the game's limit, the places Rockstar keeps counted, unless the pack splits.
fn check_limits(before: &Project, after: &Project) -> Result<(), EditRefusal> {
    if let Some(item) = after
        .items
        .iter()
        .find(|item| item.textures.len() > MAX_TEXTURES_PER_ITEM)
    {
        let had = before
            .items
            .iter()
            .find(|old| old.id == item.id)
            .map_or(0, |old| old.textures.len());
        if item.textures.len() > had {
            return Err(EditRefusal::TooManyTextures {
                item_id: item.id.clone(),
            });
        }
    }
    let cap = places::slot_cap(after.options.extended_slots);
    let counts = |project: &Project| -> BTreeMap<(String, Gender, Slot), usize> {
        let mut counts = BTreeMap::new();
        for item in project.items.iter().filter(|item| item.set_aside.is_none()) {
            if let Some(pack) = &item.pack_id {
                *counts.entry((pack.clone(), item.gender, item.slot)).or_insert(0) += 1;
            }
        }
        counts
    };
    let old = counts(before);
    for ((pack_id, gender, slot), count) in counts(after) {
        let Some(pack) = after.packs.iter().find(|pack| pack.id == pack_id) else {
            continue;
        };
        if pack.mode == PackMode::Addon && pack.auto_split {
            continue;
        }
        let locked = pack
            .gen9_locks
            .iter()
            .filter(|lock| lock.gender == gender && lock.slot == slot)
            .count();
        let grew = count > old.get(&(pack_id.clone(), gender, slot)).copied().unwrap_or(0);
        if grew && count + locked > usize::from(cap) {
            return Err(EditRefusal::SlotFull {
                pack_id,
                gender,
                slot,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_domain::clothing::ProjectOptions;

    fn garment(id: &str, slot: Slot, pack: &str) -> Item {
        Item {
            id: id.to_owned(),
            kind: ItemKind::Drawable,
            skin: slot.is_component().then_some(Skin::U),
            asset: Some(format!("asset-{id}")),
            label: id.to_owned(),
            slot,
            pack_id: Some(pack.to_owned()),
            ..placeholder()
        }
    }

    fn project(items: Vec<Item>) -> Project {
        Project {
            id: "p".to_owned(),
            resource: "clothes".to_owned(),
            category: String::new(),
            target: observer_domain::clothing::ClothingTarget::Legacy,
            description: String::new(),
            options: ProjectOptions::default(),
            packs: vec![Pack {
                id: "pack".to_owned(),
                name: "c_pack".to_owned(),
                mode: PackMode::Addon,
                replace_target: None,
                gen9_locks: Vec::new(),
                auto_split: false,
                kept_suites: Vec::new(),
            }],
            items,
            duplicate_exclusions: Vec::new(),
            formats: None,
            rules: observer_domain::clothing::RuleSettings::default(),
        }
    }

    fn ids() -> impl FnMut() -> String {
        let mut next = 0;
        move || {
            next += 1;
            format!("new{next}")
        }
    }

    #[test]
    fn a_deleted_garment_leaves_a_dummy_so_the_next_ones_keep_their_places() {
        let before = project(vec![
            garment("a", Slot::Jbib, "pack"),
            garment("b", Slot::Jbib, "pack"),
        ]);
        let after = apply(
            &before,
            &Edit::RemoveItems {
                ids: vec!["a".to_owned()],
            },
            &mut ids(),
        )
        .expect("applied");
        let positions = places::positions(&after.items, &after.packs);
        assert_eq!(positions.get("b"), Some(&1));
        assert!(after.items[0].is_dummy());
    }

    #[test]
    fn a_category_never_leaves_resources() {
        let before = project(Vec::new());
        let details = |category: &str| Edit::SetDetails {
            resource: "clothes".to_owned(),
            category: category.to_owned(),
            target: observer_domain::clothing::ClothingTarget::Legacy,
            description: String::new(),
        };
        for category in ["../outside", "[clothes]/../../x", r"..\..\x", "C:/Windows", "a b"] {
            assert!(
                matches!(
                    apply(&before, &details(category), &mut ids()),
                    Err(EditRefusal::InvalidName { .. })
                ),
                "{category}"
            );
        }
        let after = apply(&before, &details(r" [clothes]\[mp] "), &mut ids()).unwrap();
        assert_eq!(after.category, "[clothes]/[mp]");
    }

    #[test]
    fn a_frozen_project_refuses_what_would_move_a_place() {
        let mut before = project(vec![
            garment("a", Slot::Jbib, "pack"),
            garment("b", Slot::Jbib, "pack"),
        ]);
        before.options.frozen = true;
        before.options.replace_deleted_with_dummy = false;
        let moved = Edit::MoveItem {
            id: "a".to_owned(),
            target_id: "b".to_owned(),
            after: true,
        };
        assert_eq!(apply(&before, &moved, &mut ids()), Err(EditRefusal::Frozen));
        let after = apply(
            &before,
            &Edit::RemoveItems {
                ids: vec!["a".to_owned()],
            },
            &mut ids(),
        )
        .expect("applied");
        assert!(
            after.items[0].is_dummy(),
            "frozen, a deletion still leaves a dummy"
        );
    }

    #[test]
    fn a_slot_cannot_grow_past_the_limit() {
        let mut before = project(
            (0..128)
                .map(|index| garment(&format!("g{index}"), Slot::Jbib, "pack"))
                .collect(),
        );
        before.options.extended_slots = false;
        let duplicated = Edit::DuplicateItems {
            ids: vec!["g0".to_owned()],
            to_other_gender: false,
        };
        assert!(matches!(
            apply(&before, &duplicated, &mut ids()),
            Err(EditRefusal::SlotFull { .. })
        ));
    }

    #[test]
    fn a_new_garment_takes_the_first_dummy_of_its_slot() {
        let mut before = project(vec![garment("a", Slot::Jbib, "pack")]);
        before
            .items
            .insert(0, dummy_from(&garment("x", Slot::Jbib, "pack"), "d".to_owned()));
        add_items(&mut before, vec![garment("n", Slot::Jbib, "pack")]);
        assert_eq!(
            before
                .items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["n", "a"]
        );
    }
}
