//! The data files of a build for server scripts, as Vestium writes them: `clothes_dump.json`,
//! `clothes.lua` and `gen9_reserved.json`.

use serde::de::{self, Deserializer};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

use observer_domain::clothing::{PackMode, Slot};

use crate::naming;
use crate::plan::{BuildPlan, EntryKind, GenderPlan, pack_collection};

fn mode_name(mode: PackMode) -> &'static str {
    match mode {
        PackMode::Addon => "addon",
        PackMode::Replace => "replace",
    }
}

fn kind_name(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Drawable => "drawable",
        EntryKind::Dummy => "dummy",
        EntryKind::Gen9 => "gen9",
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DumpPack<'a> {
    pack: &'a str,
    collection: &'a str,
    mode: &'static str,
    replace_target: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DumpDrawable {
    index: usize,
    kind: &'static str,
    textures: u8,
    skin: &'static str,
    game_name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DumpComponent {
    slot: &'static str,
    component_id: u8,
    drawables: Vec<DumpDrawable>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DumpProp {
    anchor_id: u8,
    slot: &'static str,
    index: u16,
    kind: &'static str,
    textures: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DumpGender<'a> {
    gender: &'static str,
    collection: &'a str,
    dlc_name: &'a str,
    components: Vec<DumpComponent>,
    props: Vec<DumpProp>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Dump<'a> {
    dlc_name: &'a str,
    packs: Vec<DumpPack<'a>>,
    genders: Vec<DumpGender<'a>>,
}

fn dump_gender(plan: &GenderPlan) -> DumpGender<'_> {
    DumpGender {
        gender: plan.gender.as_str(),
        collection: &plan.collection,
        dlc_name: &plan.dlc_name,
        components: plan
            .components
            .iter()
            .map(|component| {
                let slot = Slot::from_component_id(component.component_id).unwrap_or(Slot::Head);
                DumpComponent {
                    slot: slot.name(),
                    component_id: component.component_id,
                    drawables: component
                        .drawables
                        .iter()
                        .enumerate()
                        .map(|(index, drawable)| DumpDrawable {
                            index,
                            kind: kind_name(drawable.kind),
                            textures: drawable.texture_count,
                            skin: drawable.skin.as_str(),
                            game_name: (drawable.kind == EntryKind::Drawable).then(|| {
                                let position = u16::try_from(index).unwrap_or(u16::MAX);
                                let file = naming::component_ydd(
                                    &plan.collection,
                                    plan.gender,
                                    slot,
                                    position,
                                    drawable.skin,
                                );
                                file.trim_end_matches(".ydd").to_owned()
                            }),
                        })
                        .collect(),
                }
            })
            .collect(),
        props: plan
            .props
            .iter()
            .map(|prop| DumpProp {
                anchor_id: prop.anchor_id,
                slot: Slot::from_anchor_id(prop.anchor_id).map_or("p_head", Slot::name),
                index: prop.position,
                kind: kind_name(prop.kind),
                textures: prop.texture_count,
            })
            .collect(),
    }
}

/// Two spaces of indent and a final newline, as `JSON.stringify(value, null, 2)` writes it.
fn pretty(value: &impl Serialize) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

/// Every collection's places and the name each garment is streamed under; the dummies and the
/// places Rockstar keeps say what they are and carry no name.
pub fn clothes_dump(plan: &BuildPlan) -> String {
    pretty(&Dump {
        dlc_name: &plan.resource,
        packs: plan
            .packs
            .iter()
            .map(|pack| DumpPack {
                pack: &pack.name,
                collection: &pack.collection,
                mode: mode_name(pack.mode),
                replace_target: pack.replace_target.as_deref(),
            })
            .collect(),
        genders: plan.genders.iter().map(dump_gender).collect(),
    })
}

/// A Lua table of the garments for frameworks that read one, chunk by chunk.
pub fn clothes_lua(plan: &BuildPlan) -> String {
    let mut collections: Vec<(&str, Vec<&GenderPlan>)> = Vec::new();
    for gender in &plan.genders {
        match collections
            .iter_mut()
            .find(|(name, _)| *name == gender.collection)
        {
            Some((_, plans)) => plans.push(gender),
            None => collections.push((&gender.collection, vec![gender])),
        }
    }
    let mut lines = vec![
        "-- Generated by Observer — clothing index for server scripts.".to_owned(),
        "-- component = GTA component id ; drawable/texture are 0-based indices.".to_owned(),
        format!("-- base collection: {}", plan.resource),
        "Vestium = Vestium or {}".to_owned(),
    ];
    for (collection, plans) in collections {
        lines.push(format!("Vestium['{collection}'] = {{"));
        for gender in plans {
            lines.push(format!("  ['{}'] = {{", gender.gender.as_str()));
            lines.push("    components = {".to_owned());
            for component in &gender.components {
                let slot = Slot::from_component_id(component.component_id).map_or("head", Slot::name);
                for (index, drawable) in component.drawables.iter().enumerate() {
                    if drawable.kind != EntryKind::Drawable {
                        continue;
                    }
                    lines.push(format!(
                        "      {{ slot = '{slot}', component = {}, drawable = {index}, textures = {} }},",
                        component.component_id,
                        drawable.texture_count.max(1)
                    ));
                }
            }
            lines.push("    },".to_owned());
            lines.push("    props = {".to_owned());
            for prop in gender
                .props
                .iter()
                .filter(|prop| prop.kind == EntryKind::Drawable)
            {
                lines.push(format!(
                    "      {{ slot = '{}', anchor = {}, prop = {}, textures = {} }},",
                    Slot::from_anchor_id(prop.anchor_id).map_or("p_head", Slot::name),
                    prop.anchor_id,
                    prop.position,
                    prop.texture_count.max(1)
                ));
            }
            lines.push("    },".to_owned());
            lines.push("  },".to_owned());
        }
        lines.push("}".to_owned());
    }
    lines.push(String::new());
    lines.join("\n")
}

/// A map kept in the order its entries were found, as a JavaScript object keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ordered<V>(pub(crate) Vec<(String, V)>);

impl<V> Default for Ordered<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Ordered<V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor<V>(std::marker::PhantomData<V>);

        impl<'de, V: Deserialize<'de>> de::Visitor<'de> for Visitor<V> {
            type Value = Ordered<V>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("an object")
            }

            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    entries.push(entry);
                }
                Ok(Ordered(entries))
            }
        }

        deserializer.deserialize_map(Visitor(std::marker::PhantomData))
    }
}

impl<V> Ordered<V> {
    fn entry(&mut self, key: &str, make: impl FnOnce() -> V) -> &mut V {
        if let Some(index) = self.0.iter().position(|(known, _)| known == key) {
            return &mut self.0[index].1;
        }
        self.0.push((key.to_owned(), make()));
        let last = self.0.len() - 1;
        &mut self.0[last].1
    }
}

impl<V: Serialize> Serialize for Ordered<V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

#[derive(Serialize, Deserialize, Default)]
pub(crate) struct Reserved {
    #[serde(default)]
    pub(crate) components: Ordered<Vec<u16>>,
    #[serde(default)]
    pub(crate) props: Ordered<Vec<u16>>,
}

/// A pack of `gen9_reserved.json`, as a reopened resource reads it.
#[derive(Deserialize)]
pub(crate) struct ReadReservedPack {
    pub(crate) collection: String,
    pub(crate) reserved: Ordered<Reserved>,
}

#[derive(Deserialize)]
pub(crate) struct ReadReserved {
    pub(crate) packs: Vec<ReadReservedPack>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReservedPack<'a> {
    pack: &'a str,
    collection: String,
    mode: &'static str,
    replace_target: Option<&'a str>,
    reserved: Ordered<Reserved>,
}

#[derive(Serialize)]
struct ReservedFile<'a> {
    packs: Vec<ReservedPack<'a>>,
}

/// Every place each pack keeps for Rockstar, those above the last entry of its YMT too: all are
/// places a script must treat as empty. None when no pack keeps any.
pub fn gen9_reserved(plan: &BuildPlan) -> Option<String> {
    if plan.locked_packs.is_empty() {
        return None;
    }
    let packs = plan
        .locked_packs
        .iter()
        .map(|pack| {
            let mut genders: Ordered<Reserved> = Ordered(Vec::new());
            for lock in &pack.gen9_locks {
                let reserved = genders.entry(lock.gender.as_str(), || Reserved {
                    components: Ordered(Vec::new()),
                    props: Ordered(Vec::new()),
                });
                let bucket = if lock.slot.is_component() {
                    &mut reserved.components
                } else {
                    &mut reserved.props
                };
                bucket.entry(lock.slot.name(), Vec::new).push(lock.position);
            }
            for (_, reserved) in &mut genders.0 {
                for (_, list) in reserved
                    .components
                    .0
                    .iter_mut()
                    .chain(reserved.props.0.iter_mut())
                {
                    list.sort_unstable();
                }
            }
            ReservedPack {
                pack: &pack.name,
                collection: pack_collection(pack),
                mode: mode_name(pack.mode),
                replace_target: pack.replace_target.as_deref(),
                reserved: genders,
            }
        })
        .collect();
    Some(pretty(&ReservedFile { packs }))
}
