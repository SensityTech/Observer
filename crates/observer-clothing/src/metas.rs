//! The text files a build writes beside the streamed ones: each addon collection's shop meta, the
//! first-person alternates and the `fxmanifest.lua`, as Vestium writes them, line for line.

use observer_domain::clothing::{Gender, Slot};

use crate::naming;
use crate::plan::{EntryKind, GenderPlan, PlannedComponent, PlannedProp};

pub const ALTERNATE_VARIATIONS: &str = "pedalternatevariations.meta";
pub const FIRST_PERSON_ALTERNATES: &str = "first_person_alternates.meta";

/// Durty Cloth Tool's category of each component in `uniqueNameHash`, by component id: keeping
/// them keeps the outfits, shops and Tebex packages saved under its hashes working.
const SHOP_CATEGORIES: [&str; 12] = [
    "HEAD",
    "MASK",
    "HAIR",
    "BODY",
    "LEGS",
    "BAG",
    "SHOES",
    "ACCESSORIES",
    "UNDERSHIRT",
    "ARMOR",
    "DECAL",
    "TOP",
];

/// `eAnchorPoints`, by anchor.
pub const ANCHOR_NAMES: [&str; 13] = [
    "ANCHOR_HEAD",
    "ANCHOR_EYES",
    "ANCHOR_EARS",
    "ANCHOR_MOUTH",
    "ANCHOR_LEFT_HAND",
    "ANCHOR_RIGHT_HAND",
    "ANCHOR_LEFT_WRIST",
    "ANCHOR_RIGHT_WRIST",
    "ANCHOR_HIP",
    "ANCHOR_LEFT_FOOT",
    "ANCHOR_RIGHT_FOOT",
    "ANCHOR_PH_L_HAND",
    "ANCHOR_PH_R_HAND",
];

fn gender_tag(gender: Gender) -> &'static str {
    match gender {
        Gender::Male => "M",
        Gender::Female => "F",
    }
}

fn shop_component(lines: &mut Vec<String>, component_id: u8, drawable: usize, texture: u8, gender: Gender) {
    let slot = Slot::from_component_id(component_id)
        .map_or("HEAD", Slot::name)
        .to_uppercase();
    let category = SHOP_CATEGORIES
        .get(usize::from(component_id))
        .copied()
        .unwrap_or("HEAD");
    lines.extend([
        "    <Item>".to_owned(),
        "      <lockHash />".to_owned(),
        "      <cost value=\"0\" />".to_owned(),
        "      <textLabel />".to_owned(),
        format!(
            "      <uniqueNameHash>CLO_DCT_{category}_{drawable}_{texture}_{}</uniqueNameHash>",
            gender_tag(gender)
        ),
        "      <eShopEnum>CLO_SHOP_NONE</eShopEnum>".to_owned(),
        "      <locate value=\"-99\" />".to_owned(),
        "      <scriptSaveData value=\"0\" />".to_owned(),
        "      <restrictionTags />".to_owned(),
        "      <forcedComponents />".to_owned(),
        "      <variantComponents />".to_owned(),
        // Durty Cloth Tool always writes 0: the game finds the global index itself.
        "      <drawableIndex value=\"0\" />".to_owned(),
        format!("      <localDrawableIndex value=\"{drawable}\" />"),
        format!("      <eCompType>PV_COMP_{slot}</eCompType>"),
        format!("      <textureIndex value=\"{texture}\" />"),
        "      <isInOutfit value=\"false\" />".to_owned(),
        "    </Item>".to_owned(),
    ]);
}

fn shop_prop(lines: &mut Vec<String>, anchor_id: u8, position: u16, texture: u8, gender: Gender) {
    let slot = Slot::from_anchor_id(anchor_id).map_or("p_head", Slot::name);
    let slot = slot.strip_prefix("p_").unwrap_or(slot).to_uppercase();
    let anchor = ANCHOR_NAMES
        .get(usize::from(anchor_id))
        .copied()
        .unwrap_or("ANCHOR_HEAD");
    lines.extend([
        "    <Item>".to_owned(),
        "      <lockHash />".to_owned(),
        "      <cost value=\"0\" />".to_owned(),
        "      <textLabel />".to_owned(),
        format!(
            "      <uniqueNameHash>CLO_DCT_PROP{slot}_{position}_{texture}_{}</uniqueNameHash>",
            gender_tag(gender)
        ),
        "      <eShopEnum>CLO_SHOP_NONE</eShopEnum>".to_owned(),
        "      <locate value=\"-99\" />".to_owned(),
        "      <scriptSaveData value=\"0\" />".to_owned(),
        "      <restrictionTags />".to_owned(),
        "      <forcedComponents />".to_owned(),
        "      <forcedProps />".to_owned(),
        "      <variantComponents />".to_owned(),
        "      <variantProps />".to_owned(),
        "      <propIndex value=\"0\" />".to_owned(),
        format!("      <localPropIndex value=\"{position}\" />"),
        format!("      <eAnchorPoint>{anchor}</eAnchorPoint>"),
        format!("      <textureIndex value=\"{texture}\" />"),
        "      <isInOutfit value=\"false\" />".to_owned(),
        "    </Item>".to_owned(),
    ]);
}

pub fn shop_meta(
    collection: &str,
    gender: Gender,
    creature: Option<&str>,
    components: &[PlannedComponent],
    props: &[PlannedProp],
) -> String {
    let mut component_lines = Vec::new();
    for component in components {
        for (index, drawable) in component.drawables.iter().enumerate() {
            for texture in 0..drawable.texture_count.max(1) {
                shop_component(
                    &mut component_lines,
                    component.component_id,
                    index,
                    texture,
                    gender,
                );
            }
        }
    }
    let mut prop_lines = Vec::new();
    for prop in props {
        for texture in 0..prop.texture_count.max(1) {
            shop_prop(&mut prop_lines, prop.anchor_id, prop.position, texture, gender);
        }
    }
    let character = match gender {
        Gender::Male => "SCR_CHAR_MULTIPLAYER",
        Gender::Female => "SCR_CHAR_MULTIPLAYER_F",
    };
    let mut lines = vec![
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_owned(),
        "<ShopPedApparel>".to_owned(),
        format!("  <pedName>{}</pedName>", naming::ped_name(gender)),
        format!(
            "  <dlcName>{}</dlcName>",
            naming::gender_dlc_name(collection, gender)
        ),
        format!(
            "  <fullDlcName>{}</fullDlcName>",
            naming::full_dlc_name(collection, gender)
        ),
        format!("  <eCharacter>{character}</eCharacter>"),
        creature.map_or_else(
            || "  <creatureMetaData />".to_owned(),
            |name| format!("  <creatureMetaData>{name}</creatureMetaData>"),
        ),
        "  <pedOutfits />".to_owned(),
    ];
    block(&mut lines, "pedComponents", component_lines);
    block(&mut lines, "pedProps", prop_lines);
    lines.push("</ShopPedApparel>".to_owned());
    lines.push(String::new());
    lines.join("\n")
}

fn block(lines: &mut Vec<String>, tag: &str, inner: Vec<String>) {
    if inner.is_empty() {
        lines.push(format!("  <{tag} />"));
        return;
    }
    lines.push(format!("  <{tag}>"));
    lines.extend(inner);
    lines.push(format!("  </{tag}>"));
}

/// The garments to show by their `_1` model in first person. Hair and masks are left out: their
/// `_N` models belong to the hair alternates, as Durty Cloth Tool leaves them out.
pub fn first_person_alternates(genders: &[GenderPlan]) -> Option<String> {
    let mut entries = Vec::new();
    for plan in genders {
        for component in &plan.components {
            if matches!(
                Slot::from_component_id(component.component_id),
                Some(Slot::Hair | Slot::Berd)
            ) {
                continue;
            }
            let slot = Slot::from_component_id(component.component_id).map_or("head", Slot::name);
            for (index, drawable) in component.drawables.iter().enumerate() {
                if drawable.kind != EntryKind::Drawable || !drawable.first_person {
                    continue;
                }
                entries.extend([
                    "    <Item>".to_owned(),
                    format!(
                        "      <assetName>{}_{}/{slot}_{index:03}_{}</assetName>",
                        naming::first_person_ped_prefix(plan.gender),
                        plan.dlc_name,
                        drawable.skin.as_str()
                    ),
                    "      <alternate value=\"1\" />".to_owned(),
                    "    </Item>".to_owned(),
                ]);
            }
        }
    }
    if entries.is_empty() {
        return None;
    }
    let mut lines = vec![
        "<FirstPersonAlternateData>".to_owned(),
        "  <alternates>".to_owned(),
    ];
    lines.extend(entries);
    lines.extend([
        "  </alternates>".to_owned(),
        "</FirstPersonAlternateData>".to_owned(),
        String::new(),
    ]);
    Some(lines.join("\n"))
}

/// `fx_version 'adamant'` and both games, which is what loads a resource on FXServer and on
/// cfx-server alike, then each meta as a `data_file`.
pub fn fxmanifest(genders: &[GenderPlan], alternates: bool, first_person: bool, scripts: &[&str]) -> String {
    let shop_metas: Vec<&str> = genders
        .iter()
        .filter_map(|plan| plan.shop_meta.as_ref())
        .map(|(name, _)| name.as_str())
        .collect();
    let mut files: Vec<&str> = shop_metas.clone();
    if alternates {
        files.push(ALTERNATE_VARIATIONS);
    }
    if first_person {
        files.push(FIRST_PERSON_ALTERNATES);
    }
    let mut data_files: Vec<String> = shop_metas
        .iter()
        .map(|name| format!("data_file 'SHOP_PED_APPAREL_META_FILE' '{name}'"))
        .collect();
    if alternates {
        data_files.push(format!(
            "data_file 'ALTERNATE_VARIATIONS_FILE' '{ALTERNATE_VARIATIONS}'"
        ));
    }
    if first_person {
        data_files.push(format!(
            "data_file 'PED_FIRST_PERSON_ALTERNATE_DATA' '{FIRST_PERSON_ALTERNATES}'"
        ));
    }
    let mut lines = vec![
        "fx_version 'adamant'".to_owned(),
        "games { 'gta5', 'gta5enhanced' }".to_owned(),
        String::new(),
        "files {".to_owned(),
    ];
    lines.extend(files.iter().map(|name| format!("  '{name}',")));
    if files.is_empty() {
        lines.push(String::new());
    }
    lines.push("}".to_owned());
    lines.push(String::new());
    lines.push(data_files.join("\n"));
    lines.push(String::new());
    if !scripts.is_empty() {
        lines.extend(scripts.iter().map(|line| (*line).to_owned()));
        lines.push(String::new());
    }
    lines.join("\n")
}
