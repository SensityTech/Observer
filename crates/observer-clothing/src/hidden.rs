//! The places a clothing shop must not offer, ported from Vestium's `hiddenIndexes.ts`: the
//! project's dummies (a garment may take them later), the places Rockstar keeps for the consoles,
//! the garments kept out of the shops, and the vanilla drawables that show nothing. Nothing in the
//! files tells those last ones apart, so they are Vestium's list, reported from the game.

use std::collections::{BTreeMap, BTreeSet};

use observer_domain::clothing::{Gender, SlotKind};

use crate::plan::{EntryKind, GenderPlan};

/// The base game's collection, which carries no name.
pub const BASE_GAME: &str = "";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HiddenIndex {
    pub gender: Gender,
    /// The gender's collection name, `mp_m_2023_01`; empty for the base game.
    pub collection: String,
    pub kind: SlotKind,
    /// The component id, or the anchor.
    pub slot: u8,
    pub index: u16,
    /// A dummy a garment may still take; false for a place that stays empty.
    pub replaceable: bool,
}

type VanillaList = &'static [(
    &'static str,
    &'static [(u8, &'static [u16])],
    &'static [(u8, &'static [u16])],
)];

/// By collection: the components, then the props.
const VANILLA_MALE: VanillaList = &[
    (BASE_GAME, &[], &[(0, &[8, 11]), (1, &[0, 6, 11, 14]), (6, &[2])]),
    ("mp_m_christmas2017", &[(8, &[1])], &[(0, &[0])]),
    ("mp_m_2023_01", &[], &[(0, &[3, 4]), (1, &[2, 3])]),
    ("mp_m_2023_02", &[], &[(0, &[6, 7, 12, 13])]),
];

const VANILLA_FEMALE: VanillaList = &[
    (BASE_GAME, &[], &[(1, &[5, 12, 13, 15])]),
    ("mp_f_luxe_02", &[], &[(7, &[1])]),
    ("Female_Apt01", &[], &[(0, &[0])]),
    ("mp_f_christmas2017", &[(8, &[1])], &[(0, &[0])]),
    ("mp_f_2023_01", &[], &[(0, &[3, 4]), (1, &[2, 3])]),
    ("mp_f_2023_02", &[], &[(0, &[6, 7, 12, 13])]),
];

pub fn vanilla() -> Vec<HiddenIndex> {
    let mut out = Vec::new();
    for (gender, list) in [(Gender::Male, VANILLA_MALE), (Gender::Female, VANILLA_FEMALE)] {
        for (collection, components, props) in list {
            for (kind, slots) in [(SlotKind::Component, components), (SlotKind::Prop, props)] {
                for (slot, indices) in *slots {
                    for index in *indices {
                        out.push(HiddenIndex {
                            gender,
                            collection: (*collection).to_owned(),
                            kind,
                            slot: *slot,
                            index: *index,
                            replaceable: false,
                        });
                    }
                }
            }
        }
    }
    out
}

/// The build's own places, and Vestium's vanilla list less the collections the build replaces:
/// a replacement overwrites the vanilla collection whole, so what was empty there no longer is.
pub fn hidden_indexes(genders: &[GenderPlan]) -> Vec<HiddenIndex> {
    let emitted: BTreeSet<&str> = genders.iter().map(|plan| plan.dlc_name.as_str()).collect();
    let mut out: Vec<HiddenIndex> = vanilla()
        .into_iter()
        .filter(|entry| !emitted.contains(entry.collection.as_str()))
        .collect();
    for plan in genders {
        for component in &plan.components {
            for (index, drawable) in component.drawables.iter().enumerate() {
                if drawable.kind == EntryKind::Drawable && !drawable.shop_hidden {
                    continue;
                }
                out.push(HiddenIndex {
                    gender: plan.gender,
                    collection: plan.dlc_name.clone(),
                    kind: SlotKind::Component,
                    slot: component.component_id,
                    index: u16::try_from(index).unwrap_or(u16::MAX),
                    replaceable: drawable.kind == EntryKind::Dummy,
                });
            }
        }
        for prop in &plan.props {
            if prop.kind == EntryKind::Drawable && !prop.shop_hidden {
                continue;
            }
            out.push(HiddenIndex {
                gender: plan.gender,
                collection: plan.dlc_name.clone(),
                kind: SlotKind::Prop,
                slot: prop.anchor_id,
                index: prop.position,
                replaceable: prop.kind == EntryKind::Dummy,
            });
        }
    }
    out
}

/// Gender, collection, kind and slot, then each index once: when it is reported twice, the
/// stronger claim wins, a place that stays empty over a dummy.
pub type Table = BTreeMap<Gender, BTreeMap<String, BTreeMap<SlotKind, BTreeMap<u8, BTreeMap<u16, bool>>>>>;

pub fn table(entries: &[HiddenIndex]) -> Table {
    let mut table = Table::new();
    for gender in Gender::ALL {
        table.entry(gender).or_default();
    }
    for entry in entries {
        let indices = table
            .entry(entry.gender)
            .or_default()
            .entry(entry.collection.clone())
            .or_default()
            .entry(entry.kind)
            .or_default()
            .entry(entry.slot)
            .or_default();
        let replaceable = indices
            .get(&entry.index)
            .map_or(entry.replaceable, |known| *known && entry.replaceable);
        indices.insert(entry.index, replaceable);
    }
    table
}

/// The global the generated file merges its table into.
pub const GLOBAL: &str = "CLOTHES_HIDDEN_INDEX_COLLECTION";

const COMPONENT_NAMES: [&str; 12] = [
    "HEAD",
    "MASK",
    "HAIR",
    "UPPER",
    "LOWER",
    "HAND",
    "FEET",
    "TEETH",
    "ACCESSORIES",
    "ARMOR",
    "DECL",
    "JBIB",
];
const PROP_NAMES: [&str; 13] = [
    "P_HEAD", "P_EYES", "P_EARS", "P_MOUTH", "P_LHAND", "P_RHAND", "P_LWRIST", "P_RWRIST", "P_HIP",
    "P_LFOOT", "P_RFOOT", "P_UNK1", "P_UNK2",
];
const REPLACEABLE: &str = " -- REMOVE WHEN REPLACE FAKE DUMMY";

pub fn slot_comment(kind: SlotKind, slot: u8) -> String {
    let names: &[&str] = match kind {
        SlotKind::Component => &COMPONENT_NAMES,
        SlotKind::Prop => &PROP_NAMES,
    };
    names
        .get(usize::from(slot))
        .map_or_else(|| format!("SLOT {slot}"), |name| (*name).to_owned())
}

pub fn gender_enum(gender: Gender) -> &'static str {
    match gender {
        Gender::Male => "ENUM_SEX_MALE",
        Gender::Female => "ENUM_SEX_FEMALE",
    }
}

/// A single-quoted Lua key: a quote, a backslash or a control character is escaped, so a name
/// cannot cut the string short.
pub fn lua_key(collection: &str) -> String {
    let mut escaped = String::with_capacity(collection.len() + 4);
    escaped.push_str("['");
    for character in collection.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '\'' => escaped.push_str("\\'"),
            control if u32::from(control) < 32 => {
                escaped.push('\\');
                escaped.push_str(&u32::from(control).to_string());
            }
            other => escaped.push(other),
        }
    }
    escaped.push_str("']");
    escaped
}

/// The `generated` table's body as Vestium writes it, gender by gender.
pub fn render_table(table: &Table, lines: &mut Vec<String>) {
    for (gender, collections) in table {
        lines.push(format!("    [{}] = {{", gender_enum(*gender)));
        for (collection, kinds) in collections {
            lines.push(format!("        {} = {{", lua_key(collection)));
            for (kind, slots) in kinds {
                let branch = match kind {
                    SlotKind::Component => "components",
                    SlotKind::Prop => "props",
                };
                lines.push(format!("            {branch} = {{"));
                for (slot, indices) in slots {
                    lines.push(format!("                -- {}", slot_comment(*kind, *slot)));
                    lines.push(format!("                [{slot}] = {{"));
                    for (index, replaceable) in indices {
                        let marker = if *replaceable { REPLACEABLE } else { "" };
                        lines.push(format!("                    [{index}] = true,{marker}"));
                    }
                    lines.push("                },".to_owned());
                }
                lines.push("            },".to_owned());
            }
            lines.push("        },".to_owned());
        }
        lines.push("    },".to_owned());
    }
}

/// `clothes_hidden_indexes.lua` as Vestium writes it: the table, merged index by index into the
/// global, so that several resources and hand-kept entries live side by side.
pub fn render_lua(entries: &[HiddenIndex], project: &str) -> String {
    let mut lines = vec![
        format!("-- Generated by Observer — collection \"{project}\"."),
        "-- Drawable indices a clothing shop must not offer: project dummies,".to_owned(),
        "-- gen9 console reservations, and vanilla drawables that render nothing.".to_owned(),
        "-- Do NOT edit by hand: regenerated on every build.".to_owned(),
        "ENUM_SEX_MALE = ENUM_SEX_MALE or 1".to_owned(),
        "ENUM_SEX_FEMALE = ENUM_SEX_FEMALE or 2".to_owned(),
        String::new(),
        "local generated = {".to_owned(),
    ];
    render_table(&table(entries), &mut lines);
    lines.push("}".to_owned());
    lines.push(String::new());
    lines.extend([
        format!("{GLOBAL} = {GLOBAL} or {{}}"),
        "for sex, collections in pairs(generated) do".to_owned(),
        format!("    local bySex = {GLOBAL}[sex] or {{}}"),
        format!("    {GLOBAL}[sex] = bySex"),
        "    for collection, branches in pairs(collections) do".to_owned(),
        "        local byCollection = bySex[collection] or {}".to_owned(),
        "        bySex[collection] = byCollection".to_owned(),
        "        for branch, slots in pairs(branches) do".to_owned(),
        "            local byBranch = byCollection[branch] or {}".to_owned(),
        "            byCollection[branch] = byBranch".to_owned(),
        "            for slot, indices in pairs(slots) do".to_owned(),
        "                local bySlot = byBranch[slot] or {}".to_owned(),
        "                byBranch[slot] = bySlot".to_owned(),
        "                for index, hidden in pairs(indices) do".to_owned(),
        "                    bySlot[index] = hidden".to_owned(),
        "                end".to_owned(),
        "            end".to_owned(),
        "        end".to_owned(),
        "    end".to_owned(),
        "end".to_owned(),
        String::new(),
    ]);
    lines.join("\n")
}
