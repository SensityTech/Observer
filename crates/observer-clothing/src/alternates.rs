//! `pedalternatevariations.meta`: the vanilla models that must change while a garment of the
//! project is worn, ported from Vestium's `gtaAlternateVariations.ts`. Vanilla duffel bags go flat
//! under the project's tops, vanilla hair goes under its masks (alt 1 takes it off, alt 2 keeps
//! it), and the project's own hair declares alt 3 when it ships a `_3` model. Vestium took the
//! vanilla tables from a real Durty Cloth Tool output and measured the alt 1 / alt 2 meaning on
//! Rockstar's own files.

use observer_domain::clothing::{Gender, HairSwitch};

use crate::plan::{EntryKind, GenderPlan, PlannedDrawable};

const HAND: u8 = 5;
const HAIR: u8 = 2;
const BERD: u8 = 1;
const JBIB: u8 = 11;
const HAIR_REMOVED: u8 = 1;
const HAIR_KEPT: u8 = 2;
const OWN_HAIR_ALT: u8 = 3;

struct Vanilla {
    bag_alt: u8,
    bags: &'static [(&'static str, u8)],
    hairs: &'static [(&'static str, u8)],
}

/// The collections and their count of drawables, `dlcNameHash` casing as found.
const MALE: Vanilla = Vanilla {
    bag_alt: 19,
    bags: &[("mp_m_heist4", 4), ("mp_m_Heist3", 4), ("male_heist", 8)],
    hairs: &[
        ("male_freemode_beach", 2),
        ("Male_freemode_business", 2),
        ("Male_freemode_hipster", 2),
        ("Male_freemode_independence", 1),
        ("male_heist", 1),
        ("mp_m_lowrider_01", 4),
        ("mp_m_lowrider_02", 3),
        ("mp_m_bikerdlc_01", 6),
        ("mp_m_gunrunning_hair_01", 37),
        ("mp_m_vinewood", 1),
        ("mp_m_sum2", 2),
        ("mp_m_tuner", 1),
        ("mp_m_security", 1),
        ("mp_m_2023_02", 1),
        ("mp_m_2024_02", 1),
    ],
};

const FEMALE: Vanilla = Vanilla {
    bag_alt: 8,
    bags: &[("mp_f_heist4", 4), ("mp_f_Heist3", 4), ("Female_heist", 8)],
    hairs: &[
        ("female_freemode_beach", 2),
        ("female_freemode_business", 2),
        ("mp_f_christmas3", 1),
        ("female_freemode_valentines", 1),
        ("Female_freemode_hipster", 2),
        ("Female_freemode_independence", 1),
        ("Female_heist", 1),
        ("mp_f_lowrider_02", 3),
        ("mp_f_lowrider_01", 4),
        ("mp_f_bikerdlc_01", 7),
        ("mp_f_gunrunning_hair_01", 39),
        ("mp_f_vinewood", 1),
        ("mp_f_sum2", 2),
        ("mp_f_tuner", 1),
        ("mp_f_security", 1),
        ("mp_f_2023_02", 1),
        ("mp_f_2024_02", 1),
    ],
};

/// A drawable of the project, by its collection and its index there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub dlc_name: String,
    pub component_id: u8,
    pub index: usize,
}

fn sources(
    plans: &[&GenderPlan],
    component_id: u8,
    accepts: impl Fn(&PlannedDrawable) -> bool,
) -> Vec<Source> {
    plans
        .iter()
        .flat_map(|plan| {
            plan.components
                .iter()
                .filter(|component| component.component_id == component_id)
                .flat_map(|component| component.drawables.iter().enumerate())
                .filter(|(_, drawable)| accepts(drawable))
                .map(|(index, _)| Source {
                    dlc_name: plan.dlc_name.clone(),
                    component_id,
                    index,
                })
        })
        .collect()
}

fn sources_xml(lines: &mut Vec<String>, sources: &[Source]) {
    lines.push("                    <sourceAssets>".to_owned());
    for source in sources {
        lines.extend([
            "                        <Item>".to_owned(),
            format!(
                "                            <dlcNameHash>{}</dlcNameHash>",
                source.dlc_name
            ),
            format!(
                "                            <component value=\"{}\" />",
                source.component_id
            ),
            format!("                            <index value=\"{}\" />", source.index),
            "                        </Item>".to_owned(),
        ]);
    }
    lines.push("                    </sourceAssets>".to_owned());
}

fn switch_xml(
    lines: &mut Vec<String>,
    dlc_name: &str,
    component_id: u8,
    index: usize,
    alt: u8,
    sources: &[Source],
) {
    lines.extend([
        "                <Item>".to_owned(),
        format!("                    <dlcNameHash>{dlc_name}</dlcNameHash>"),
        format!("                    <component value=\"{component_id}\" />"),
        format!("                    <index value=\"{index}\" />"),
        format!("                    <alt value=\"{alt}\" />"),
    ]);
    sources_xml(lines, sources);
    lines.push("                </Item>".to_owned());
}

fn real(drawable: &PlannedDrawable) -> bool {
    drawable.kind == EntryKind::Drawable
}

fn switches(gender: Gender, plans: &[&GenderPlan]) -> Vec<String> {
    let vanilla = match gender {
        Gender::Male => &MALE,
        Gender::Female => &FEMALE,
    };
    // Tops count every entry, placeholders and locks too, as Durty Cloth Tool's full ranges do.
    let tops = sources(plans, JBIB, |_| true);
    let removed = sources(plans, BERD, |d| {
        real(d) && d.hair_switch == Some(HairSwitch::Full)
    });
    let kept = sources(plans, BERD, |d| {
        real(d) && d.hair_switch == Some(HairSwitch::Partial)
    });
    // alternate_count counts `_1` and the others, so 3 or more means a `_3` model is streamed.
    let own_hairs = sources(plans, HAIR, |d| real(d) && d.alternate_count >= OWN_HAIR_ALT);

    let mut lines = Vec::new();
    if !tops.is_empty() {
        for (dlc_name, count) in vanilla.bags {
            for index in 0..usize::from(*count) {
                switch_xml(&mut lines, dlc_name, HAND, index, vanilla.bag_alt, &tops);
            }
        }
    }
    for (alt, masks) in [(HAIR_REMOVED, &removed), (HAIR_KEPT, &kept)] {
        if masks.is_empty() {
            continue;
        }
        for (dlc_name, count) in vanilla.hairs {
            for index in 0..usize::from(*count) {
                switch_xml(&mut lines, dlc_name, HAIR, index, alt, masks);
            }
        }
    }
    for hair in &own_hairs {
        switch_xml(&mut lines, &hair.dlc_name, HAIR, hair.index, OWN_HAIR_ALT, &[]);
    }
    lines
}

/// None when nothing of the project starts or owns an alternate.
pub fn alternate_variations(genders: &[GenderPlan]) -> Option<String> {
    let mut blocks = Vec::new();
    for gender in Gender::ALL {
        let plans: Vec<&GenderPlan> = genders.iter().filter(|plan| plan.gender == gender).collect();
        if plans.is_empty() {
            continue;
        }
        let switches = switches(gender, &plans);
        if switches.is_empty() {
            continue;
        }
        blocks.extend([
            "        <Item>".to_owned(),
            format!("            <name>{}</name>", crate::naming::ped_name(gender)),
            "            <switches>".to_owned(),
        ]);
        blocks.extend(switches);
        blocks.extend(["            </switches>".to_owned(), "        </Item>".to_owned()]);
    }
    if blocks.is_empty() {
        return None;
    }
    let mut lines = vec![
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_owned(),
        "<CAlternateVariations>".to_owned(),
        "    <peds>".to_owned(),
    ];
    lines.extend(blocks);
    lines.extend([
        "    </peds>".to_owned(),
        "</CAlternateVariations>".to_owned(),
        String::new(),
    ]);
    Some(lines.join("\n"))
}
