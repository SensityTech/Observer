//! The checks of a project, ported from Vestium's validation and asset rules: what stops a build
//! (an error), and what a build goes on with (a warning, a message), each with the values to show.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use observer_domain::clothing::{
    AssetFacts, ClothingTarget, DrawableFacts, Gender, Issue, Item, ItemKind, Pack, PackMode, PackYmtCost,
    Project, Severity, Slot, SlotUse, TextureKind, YmtBudget,
};

use crate::places::{self, MAX_PROPS_PER_YMT, MAX_TEXTURES_PER_ITEM};

/// The most a streamed file holds, in MB.
pub const FILE_MAX_MB: u16 = 16;
const TEXTURE_DIMENSION_MAX: u32 = 4000;
const TEXTURE_ULTRA_HD: u32 = 4096;
const TEXTURE_RECOMMENDED_MAX: u32 = 2048;
const MEMORY_WARN_MB: u16 = 48;
const MEMORY_MAX_MB: u16 = 64;
const MB: f64 = 1024.0 * 1024.0;

/// A collection's or a resource's name: lowercase letters, digits and `_`, 3 to 50 of them. An
/// apostrophe breaks FiveM.
pub fn valid_name(name: &str) -> bool {
    (3..=50).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// The folders under `resources/` a project's resource goes in, `/` separated, each a bracketed
/// category as FiveM names them (`[clothes]`) or a plain folder; none goes up or out.
pub fn clean_category(category: &str) -> Option<String> {
    let parts: Vec<&str> = category
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    let fine = parts.len() <= 8
        && parts.iter().all(|part| {
            part.len() <= 64
                && *part != "."
                && *part != ".."
                && part.bytes().all(|byte| {
                    byte.is_ascii_alphanumeric() || matches!(byte, b'[' | b']' | b'_' | b'-' | b'.')
                })
        });
    fine.then(|| parts.join("/"))
}

pub fn severity(issue: &Issue) -> Severity {
    match issue {
        Issue::TextureOrderMismatch { .. }
        | Issue::NoTextures { .. }
        | Issue::YmtBudgetExceeded { .. }
        | Issue::DuplicateModel { .. }
        | Issue::AssetUnreadable { .. }
        | Issue::TextureNotPow2 { .. }
        | Issue::TextureDimensionsTooBig { .. }
        | Issue::TextureUltraHd { .. }
        | Issue::TextureZeroMipmaps { .. }
        | Issue::AssetMemoryExcessive { .. }
        | Issue::ModelPolys { .. }
        | Issue::ModelNotSkinned { .. }
        | Issue::ModelLodSamePoly { .. }
        | Issue::ModelNoSamplers { .. }
        | Issue::ModelMissingSampler { .. }
        | Issue::ModelInvalidShader { .. }
        | Issue::EmbeddedInvalidName { .. }
        | Issue::EmbeddedIllegalSymbols { .. }
        | Issue::TextureDictionariesOverBudget { .. }
        | Issue::StreamOverBudget { .. }
        | Issue::TxdStorePool { .. } => Severity::Warning,
        Issue::TextureBiggerThanNeeded { .. }
        | Issue::TextureBc2 { .. }
        | Issue::TextureUncompressed { .. }
        | Issue::YtdExtraTextures { .. }
        | Issue::AssetMemoryHigh { .. }
        | Issue::ModelNoLod { .. }
        | Issue::EmbeddedUnused { .. } => Severity::Message,
        _ => Severity::Error,
    }
}

fn count(length: usize) -> u16 {
    u16::try_from(length).unwrap_or(u16::MAX)
}

fn check_item(item: &Item, issues: &mut Vec<Issue>) {
    let id = || item.id.clone();
    if item.slot.is_prop() && item.skin.is_some() {
        issues.push(Issue::UnexpectedSkinType { item_id: id() });
    }
    if item.slot.is_component() && item.kind == ItemKind::Drawable && item.skin.is_none() {
        issues.push(Issue::MissingSkinType { item_id: id() });
    }
    match (item.kind, &item.asset) {
        (ItemKind::Drawable, None) => issues.push(Issue::MissingAsset { item_id: id() }),
        (ItemKind::Dummy, Some(_)) => issues.push(Issue::UnexpectedAsset { item_id: id() }),
        _ => {}
    }
    for texture in &item.textures {
        match (texture.kind, &texture.asset) {
            (TextureKind::File, None) => {
                issues.push(Issue::TextureMissingAsset {
                    item_id: id(),
                    texture_id: texture.id.clone(),
                });
            }
            (TextureKind::Dummy, Some(_)) => {
                issues.push(Issue::TextureUnexpectedAsset {
                    item_id: id(),
                    texture_id: texture.id.clone(),
                });
            }
            _ => {}
        }
    }
    if item.textures.len() > MAX_TEXTURES_PER_ITEM {
        issues.push(Issue::TooManyTextures {
            item_id: id(),
            count: count(item.textures.len()),
            max: count(MAX_TEXTURES_PER_ITEM),
        });
    }
    if item.kind == ItemKind::Drawable && item.textures.is_empty() {
        issues.push(Issue::NoTextures { item_id: id() });
    }
    // The build gives the letters by place: the files' own letters should agree.
    for (index, texture) in item.textures.iter().enumerate() {
        let Some(found) = texture.source_letter.as_deref().map(str::to_lowercase) else {
            continue;
        };
        let expected = crate::naming::texture_letter(index).to_string();
        if found != expected {
            issues.push(Issue::TextureOrderMismatch {
                item_id: id(),
                expected,
                found,
            });
        }
    }
}

fn check_packs(project: &Project, issues: &mut Vec<Issue>) {
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut targets = BTreeSet::new();
    for pack in &project.packs {
        let pack_id = || pack.id.clone();
        if !ids.insert(pack.id.as_str()) {
            issues.push(Issue::DuplicatePackId { pack_id: pack_id() });
        }
        if !valid_name(&pack.name) {
            issues.push(Issue::InvalidPackName {
                pack_id: pack_id(),
                value: pack.name.clone(),
            });
        }
        if !names.insert(pack.name.as_str()) {
            issues.push(Issue::DuplicatePackName {
                pack_id: pack_id(),
                value: pack.name.clone(),
            });
        }
        match (pack.mode, &pack.replace_target) {
            (PackMode::Replace, None) => issues.push(Issue::MissingReplaceTarget { pack_id: pack_id() }),
            (PackMode::Addon, Some(_)) => issues.push(Issue::UnexpectedReplaceTarget { pack_id: pack_id() }),
            _ => {}
        }
        if let Some(target) = &pack.replace_target
            && !targets.insert(target.as_str())
        {
            issues.push(Issue::DuplicateReplaceTarget {
                pack_id: pack_id(),
                value: target.clone(),
            });
        }
    }
    for item in project.items.iter().filter(|item| item.set_aside.is_none()) {
        match &item.pack_id {
            None => issues.push(Issue::ItemWithoutPack {
                item_id: item.id.clone(),
            }),
            Some(pack) if !ids.contains(pack.as_str()) => {
                issues.push(Issue::UnknownPack {
                    item_id: item.id.clone(),
                    pack_id: pack.clone(),
                });
            }
            Some(_) => {}
        }
    }
    let cap = places::slot_cap(project.options.extended_slots);
    for usage in slot_uses(project) {
        let pack = project.packs.iter().find(|pack| pack.id == usage.pack_id);
        let splits = pack.is_some_and(|pack| pack.mode == PackMode::Addon && pack.auto_split);
        let count = usage.garments + usage.dummies + usage.locked;
        if count > cap && !splits {
            issues.push(Issue::PackSlotOverflow {
                pack_id: usage.pack_id,
                gender: usage.gender,
                slot: usage.slot,
                count,
                max: cap,
            });
        }
    }
    for pack in &project.packs {
        for gender in Gender::ALL {
            let total = places::props_emitted(&project.items, &project.packs, pack, gender);
            if total > MAX_PROPS_PER_YMT {
                issues.push(Issue::PackPropsOverflow {
                    pack_id: pack.id.clone(),
                    gender,
                    count: total,
                    max: MAX_PROPS_PER_YMT,
                });
            }
        }
    }
}

fn slot_use<'a>(
    uses: &'a mut BTreeMap<(usize, Gender, Slot), SlotUse>,
    (index, pack): (usize, &Pack),
    gender: Gender,
    slot: Slot,
    cap: u16,
) -> &'a mut SlotUse {
    uses.entry((index, gender, slot)).or_insert_with(|| SlotUse {
        pack_id: pack.id.clone(),
        gender,
        slot,
        garments: 0,
        dummies: 0,
        locked: 0,
        cap,
    })
}

/// The places each slot of each pack holds, garments, dummies and Rockstar's apart.
pub fn slot_uses(project: &Project) -> Vec<SlotUse> {
    let cap = places::slot_cap(project.options.extended_slots);
    let mut uses: BTreeMap<(usize, Gender, Slot), SlotUse> = BTreeMap::new();
    let pack_index: HashMap<&str, usize> = project
        .packs
        .iter()
        .enumerate()
        .map(|(index, pack)| (pack.id.as_str(), index))
        .collect();
    for item in project.items.iter().filter(|item| item.set_aside.is_none()) {
        let Some(&index) = item.pack_id.as_deref().and_then(|id| pack_index.get(id)) else {
            continue;
        };
        let usage = slot_use(
            &mut uses,
            (index, &project.packs[index]),
            item.gender,
            item.slot,
            cap,
        );
        if item.is_dummy() {
            usage.dummies += 1;
        } else {
            usage.garments += 1;
        }
    }
    for (index, pack) in project.packs.iter().enumerate() {
        for lock in &pack.gen9_locks {
            slot_use(&mut uses, (index, pack), lock.gender, lock.slot, cap).locked += 1;
        }
    }
    uses.into_values().collect()
}

/// The room each game build leaves for YMT files per gender, once every vanilla collection is
/// loaded, as Vestium gives it: an estimate past 2545.
pub const GAMEBUILDS: [(u32, u16, bool); 16] = [
    (3717, 4, true),
    (3570, 5, true),
    (3407, 6, true),
    (3258, 8, true),
    (3095, 10, true),
    (2944, 12, true),
    (2802, 14, true),
    (2699, 16, true),
    (2612, 20, true),
    (2545, 2, false),
    (2372, 4, false),
    (2189, 6, false),
    (2060, 8, false),
    (1868, 10, false),
    (1737, 12, false),
    (1604, 14, false),
];

fn pack_cost(project: &Project, pack: &Pack, gender: Gender) -> u16 {
    if pack.mode == PackMode::Replace {
        return 0;
    }
    let mut items = project.items.iter().filter(|item| {
        item.pack_id.as_deref() == Some(pack.id.as_str()) && item.gender == gender && item.set_aside.is_none()
    });
    let mut any = false;
    let mut creature = false;
    for item in items.by_ref() {
        any = true;
        creature |=
            (item.slot == Slot::Feet && item.high_heels.unwrap_or(0.0) > 0.0) || item.slot == Slot::PHead;
    }
    if !any {
        return 0;
    }
    1 + u16::from(creature && !project.options.skip_creature_meta)
}

pub fn ymt_budget(project: &Project) -> YmtBudget {
    let per_pack: Vec<PackYmtCost> = project
        .packs
        .iter()
        .map(|pack| PackYmtCost {
            pack_id: pack.id.clone(),
            male: pack_cost(project, pack, Gender::Male),
            female: pack_cost(project, pack, Gender::Female),
        })
        .collect();
    let build = project
        .options
        .gamebuild
        .and_then(|build| GAMEBUILDS.iter().find(|(id, _, _)| *id == build));
    YmtBudget {
        used_male: per_pack.iter().map(|cost| cost.male).sum(),
        used_female: per_pack.iter().map(|cost| cost.female).sum(),
        per_pack,
        free: build.map(|(_, free, _)| *free),
        approximate: build.is_some_and(|(_, _, approximate)| *approximate),
    }
}

fn round_mb(bytes: u64) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "a size shown to a tenth of a MB"
    )]
    let mb = ((bytes as f64 / MB) * 10.0).round() as f32 / 10.0;
    mb
}

fn compressed(format: &str) -> bool {
    let format = format.to_uppercase();
    format.starts_with("DXT") || format.starts_with("BC") || format == "DXN"
}

fn check_textures(item_id: &str, asset: &str, facts: &AssetFacts, issues: &mut Vec<Issue>) {
    let AssetFacts::Textures { textures, .. } = facts else {
        return;
    };
    let ids = || (item_id.to_owned(), asset.to_owned());
    if textures.len() > 1 {
        issues.push(Issue::YtdExtraTextures {
            item_id: ids().0,
            asset: ids().1,
            count: count(textures.len()),
        });
    }
    for texture in textures {
        let (width, height, name) = (texture.width, texture.height, texture.name.clone());
        let largest = width.max(height);
        if !width.is_power_of_two() || !height.is_power_of_two() {
            issues.push(Issue::TextureNotPow2 {
                item_id: ids().0,
                asset: ids().1,
                texture: name.clone(),
                width,
                height,
            });
        }
        if largest > TEXTURE_DIMENSION_MAX {
            issues.push(Issue::TextureDimensionsTooBig {
                item_id: ids().0,
                asset: ids().1,
                texture: name.clone(),
                width,
                height,
                max: TEXTURE_DIMENSION_MAX,
            });
        }
        if largest >= TEXTURE_ULTRA_HD {
            issues.push(Issue::TextureUltraHd {
                item_id: ids().0,
                asset: ids().1,
                texture: name.clone(),
                width,
                height,
            });
        } else if largest > TEXTURE_RECOMMENDED_MAX {
            issues.push(Issue::TextureBiggerThanNeeded {
                item_id: ids().0,
                asset: ids().1,
                texture: name.clone(),
                width,
                height,
                recommended: TEXTURE_RECOMMENDED_MAX,
            });
        }
        if texture.mips <= 1 {
            issues.push(Issue::TextureZeroMipmaps {
                item_id: ids().0,
                asset: ids().1,
                texture: name.clone(),
            });
        }
        if texture.format.eq_ignore_ascii_case("DXT3") {
            issues.push(Issue::TextureBc2 {
                item_id: ids().0,
                asset: ids().1,
                texture: name.clone(),
            });
        }
        if !compressed(&texture.format) {
            issues.push(Issue::TextureUncompressed {
                item_id: ids().0,
                asset: ids().1,
                texture: name,
                format: texture.format.clone(),
            });
        }
    }
}

/// Vestium's most triangles for the high, medium and low levels of detail.
const POLYS_MAX: [(&str, u32); 3] = [("high", 60_000), ("med", 40_000), ("low", 20_000)];
const LOD_NAMES: [&str; 4] = ["high", "med", "low", "vlow"];

/// Vestium's checks of a model's drawable: its levels of detail, its skin, its shaders and the
/// textures it carries.
fn check_model(item_id: &str, asset: &str, drawable: &DrawableFacts, issues: &mut Vec<Issue>) {
    let ids = || (item_id.to_owned(), asset.to_owned());
    let level = |index: usize| drawable.lods.get(index).copied().flatten();
    if (1..4).all(|index| level(index).is_none()) {
        issues.push(Issue::ModelNoLod {
            item_id: ids().0,
            asset: ids().1,
        });
    }
    for (index, (name, max)) in POLYS_MAX.iter().enumerate() {
        if let Some(polys) = level(index).filter(|polys| polys > max) {
            issues.push(Issue::ModelPolys {
                item_id: ids().0,
                asset: ids().1,
                level: (*name).to_owned(),
                polys,
                max: *max,
            });
        }
    }
    if !drawable.skinned {
        issues.push(Issue::ModelNotSkinned {
            item_id: ids().0,
            asset: ids().1,
        });
    }
    if let Some(high) = level(0).filter(|high| *high > 0) {
        let levels: Vec<String> = (1..4)
            .filter(|index| level(*index) == Some(high))
            .map(|index| LOD_NAMES[index].to_owned())
            .collect();
        if !levels.is_empty() {
            issues.push(Issue::ModelLodSamePoly {
                item_id: ids().0,
                asset: ids().1,
                levels,
            });
        }
    }
    if drawable.any_sampler {
        for (bound, sampler) in [
            (drawable.diffuse_sampler, "diffuse"),
            (drawable.normal_sampler, "normal"),
            (drawable.spec_sampler, "spec"),
        ] {
            if !bound {
                issues.push(Issue::ModelMissingSampler {
                    item_id: ids().0,
                    asset: ids().1,
                    sampler: sampler.to_owned(),
                });
            }
        }
    } else {
        issues.push(Issue::ModelNoSamplers {
            item_id: ids().0,
            asset: ids().1,
        });
    }
    for shader in drawable
        .shaders
        .iter()
        .filter(|shader| !shader.to_ascii_lowercase().starts_with("ped"))
    {
        issues.push(Issue::ModelInvalidShader {
            item_id: ids().0,
            asset: ids().1,
            shader: shader.clone(),
        });
    }
    for embedded in &drawable.embedded {
        if embedded.trim().is_empty() {
            issues.push(Issue::EmbeddedInvalidName {
                item_id: ids().0,
                asset: ids().1,
            });
            continue;
        }
        if !embedded
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            issues.push(Issue::EmbeddedIllegalSymbols {
                item_id: ids().0,
                asset: ids().1,
                texture: embedded.clone(),
            });
        }
        // Which of the textures holding one code a shader binds is unknown: none is called unused.
        if drawable.keyed_alike != Some(true)
            && !drawable
                .used
                .iter()
                .any(|used| used.eq_ignore_ascii_case(embedded))
        {
            issues.push(Issue::EmbeddedUnused {
                item_id: ids().0,
                asset: ids().1,
                texture: embedded.clone(),
            });
        }
    }
}

/// The checks of the files themselves, from what was read of them when they came in.
fn check_assets(project: &Project, facts: &dyn Fn(&str) -> Option<AssetFacts>, issues: &mut Vec<Issue>) {
    for item in project.items.iter().filter(|item| !item.is_dummy()) {
        let mut total = 0;
        let files = item
            .asset
            .iter()
            .chain(item.first_person.iter())
            .chain(item.alternates.iter())
            .chain(item.physics.iter())
            .chain(item.textures.iter().filter_map(|texture| texture.asset.as_ref()));
        for asset in files {
            let Some(found) = facts(asset) else { continue };
            total += found.size();
            if found.size() > u64::from(FILE_MAX_MB) * 1024 * 1024 {
                issues.push(Issue::FileTooLarge {
                    item_id: item.id.clone(),
                    asset: asset.clone(),
                    size_mb: round_mb(found.size()),
                    max_mb: FILE_MAX_MB,
                });
            }
            match &found {
                AssetFacts::Unreadable { .. } => {
                    issues.push(Issue::AssetUnreadable {
                        item_id: item.id.clone(),
                        asset: asset.clone(),
                    });
                }
                AssetFacts::Model { drawables: 0, .. } => {
                    issues.push(Issue::ModelNoDrawables {
                        item_id: item.id.clone(),
                        asset: asset.clone(),
                    });
                }
                AssetFacts::Model {
                    details: Some(drawables),
                    ..
                } => {
                    for drawable in drawables {
                        check_model(&item.id, asset, drawable, issues);
                    }
                }
                _ => check_textures(&item.id, asset, &found, issues),
            }
        }
        let size_mb = round_mb(total);
        if total > u64::from(MEMORY_MAX_MB) * 1024 * 1024 {
            issues.push(Issue::AssetMemoryExcessive {
                item_id: item.id.clone(),
                size_mb,
                max_mb: MEMORY_MAX_MB,
            });
        } else if total > u64::from(MEMORY_WARN_MB) * 1024 * 1024 {
            issues.push(Issue::AssetMemoryHigh {
                item_id: item.id.clone(),
                size_mb,
                max_mb: MEMORY_WARN_MB,
            });
        }
    }
}

/// The same model, by its digest, in more than one garment, less the ones judged legitimate.
fn check_duplicates(project: &Project, issues: &mut Vec<Issue>) {
    let mut by_model: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for item in project.items.iter().filter(|item| !item.is_dummy()) {
        if let Some(asset) = &item.asset {
            by_model.entry(asset).or_default().push(item.id.clone());
        }
    }
    for (asset, item_ids) in by_model {
        if item_ids.len() > 1
            && !project
                .duplicate_exclusions
                .iter()
                .any(|excluded| excluded == asset)
        {
            issues.push(Issue::DuplicateModel {
                asset: asset.to_owned(),
                item_ids,
            });
        }
    }
}

/// A project for FiveM for GTAV Enhanced needs a Gen9 model for each garment: its own, or the one
/// it carries beside the Legacy one.
/// Whether a garment streams a Gen9 model: one it carries beside its Legacy one, or its own.
pub fn has_gen9_model(item: &Item, facts: &dyn Fn(&str) -> Option<AssetFacts>) -> bool {
    let carried = item.enhanced.as_ref().is_some_and(|files| files.asset.is_some());
    carried
        || item
            .asset
            .as_deref()
            .and_then(facts)
            .is_some_and(|found| matches!(found, AssetFacts::Model { enhanced: true, .. }))
}

/// The garments in a pack, dummies left out, and how many of them stream a Gen9 model.
pub fn gen9_coverage(project: &Project, facts: &dyn Fn(&str) -> Option<AssetFacts>) -> (u32, u32) {
    let garments: Vec<&Item> = project
        .items
        .iter()
        .filter(|item| !item.is_dummy() && item.set_aside.is_none())
        .collect();
    let covered = garments.iter().filter(|item| has_gen9_model(item, facts)).count();
    (
        u32::try_from(covered).unwrap_or(u32::MAX),
        u32::try_from(garments.len()).unwrap_or(u32::MAX),
    )
}

fn check_enhanced(project: &Project, facts: &dyn Fn(&str) -> Option<AssetFacts>, issues: &mut Vec<Issue>) {
    if project.target == ClothingTarget::Legacy {
        return;
    }
    for item in project
        .items
        .iter()
        .filter(|item| !item.is_dummy() && item.set_aside.is_none())
    {
        if !has_gen9_model(item, facts) {
            issues.push(Issue::EnhancedModelMissing {
                item_id: item.id.clone(),
            });
        }
    }
}

/// Every check of a project; `facts` gives what was read of a file, by its digest.
pub fn check(project: &Project, facts: &dyn Fn(&str) -> Option<AssetFacts>) -> Vec<Issue> {
    let mut issues = Vec::new();
    if !valid_name(&project.resource) {
        issues.push(Issue::InvalidResourceName {
            value: project.resource.clone(),
        });
    }
    check_packs(project, &mut issues);
    let mut ids = BTreeSet::new();
    for item in &project.items {
        if !ids.insert(item.id.as_str()) {
            issues.push(Issue::DuplicateItemId {
                item_id: item.id.clone(),
            });
        }
        check_item(item, &mut issues);
    }
    let budget = ymt_budget(project);
    if let Some(free) = budget.free {
        for (gender, used) in [
            (Gender::Male, budget.used_male),
            (Gender::Female, budget.used_female),
        ] {
            if used > free {
                issues.push(Issue::YmtBudgetExceeded { gender, used, free });
            }
        }
    }
    check_duplicates(project, &mut issues);
    check_assets(project, facts, &mut issues);
    check_enhanced(project, facts, &mut issues);
    issues.retain(|issue| !left_out(project, issue));
    issues
}

/// A finding the project turned off, or let pass for its garment; never an error.
/// Whether the project turned the issue's check off, or waived it for its garment: never an error.
pub fn left_out(project: &Project, issue: &Issue) -> bool {
    let settings = &project.rules;
    if severity(issue) == Severity::Error || (settings.disabled.is_empty() && settings.waivers.is_empty()) {
        return false;
    }
    let Ok(value) = serde_json::to_value(issue) else {
        return false;
    };
    let Some(code) = value["code"].as_str() else {
        return false;
    };
    settings.disabled.iter().any(|disabled| disabled == code)
        || value["itemId"].as_str().is_some_and(|item| {
            settings
                .waivers
                .iter()
                .any(|waiver| waiver.code == code && waiver.item_id == item)
        })
}

/// True when nothing stops the build.
pub fn buildable(issues: &[Issue]) -> bool {
    issues.iter().all(|issue| severity(issue) != Severity::Error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound() -> DrawableFacts {
        DrawableFacts {
            lods: vec![Some(3_000), Some(1_500), Some(400), None],
            vertices: vec![Some(2_000), Some(1_000), Some(300), None],
            skinned: true,
            shaders: vec!["ped".to_owned()],
            any_sampler: true,
            diffuse_sampler: true,
            normal_sampler: true,
            spec_sampler: true,
            embedded: vec!["jbib_normal".to_owned()],
            used: vec!["JBIB_NORMAL".to_owned()],
            keyed_alike: Some(false),
        }
    }

    fn codes(drawable: &DrawableFacts) -> Vec<String> {
        let mut issues = Vec::new();
        check_model("item", "asset", drawable, &mut issues);
        issues
            .iter()
            .map(|issue| {
                serde_json::to_value(issue).unwrap()["code"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn a_check_turned_off_or_waived_leaves_its_findings_out_but_never_an_error() {
        let mut project = Project {
            id: "p".to_owned(),
            resource: "clothes".to_owned(),
            category: String::new(),
            target: ClothingTarget::Legacy,
            description: String::new(),
            options: observer_domain::clothing::ProjectOptions::default(),
            packs: Vec::new(),
            items: Vec::new(),
            duplicate_exclusions: Vec::new(),
            formats: None,
            rules: observer_domain::clothing::RuleSettings {
                disabled: vec!["model-no-lod".to_owned(), "invalid-resource-name".to_owned()],
                waivers: vec![observer_domain::clothing::RuleWaiver {
                    code: "model-not-skinned".to_owned(),
                    item_id: "a".to_owned(),
                }],
            },
        };
        let no_lod = Issue::ModelNoLod {
            item_id: "a".to_owned(),
            asset: "x".to_owned(),
        };
        let not_skinned = |item: &str| Issue::ModelNotSkinned {
            item_id: item.to_owned(),
            asset: "x".to_owned(),
        };
        let error = Issue::InvalidResourceName {
            value: "Bad Name".to_owned(),
        };
        assert!(left_out(&project, &no_lod));
        assert!(left_out(&project, &not_skinned("a")));
        assert!(!left_out(&project, &not_skinned("b")));
        assert!(!left_out(&project, &error), "an error is never left out");
        project.rules = observer_domain::clothing::RuleSettings::default();
        assert!(!left_out(&project, &no_lod));
    }

    #[test]
    fn a_sound_model_raises_nothing() {
        assert_eq!(codes(&sound()), Vec::<String>::new());
    }

    #[test]
    fn a_model_is_checked_as_vestium_checks_it() {
        let drawable = DrawableFacts {
            lods: vec![Some(70_000), None, None, None],
            skinned: false,
            shaders: vec!["0x1234abcd".to_owned()],
            spec_sampler: false,
            embedded: vec!["bad name".to_owned(), "spare".to_owned()],
            ..sound()
        };
        assert_eq!(
            codes(&drawable),
            [
                "model-no-lod",
                "model-polys",
                "model-not-skinned",
                "model-missing-sampler",
                "model-invalid-shader",
                "embedded-illegal-symbols",
                "embedded-unused",
                "embedded-unused",
            ]
        );
        let flat = DrawableFacts {
            lods: vec![Some(3_000), Some(3_000), Some(400), None],
            ..sound()
        };
        assert_eq!(codes(&flat), ["model-lod-same-poly"]);
    }
}
