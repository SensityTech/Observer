//! The names FiveM streams a pack's files under, as Durty Cloth Tool and Vestium write them:
//! `mp_m_freemode_01_<dlc>^jbib_000_u.ydd`, `…^jbib_diff_000_a_uni.ytd`, and the YMT and metas of
//! each collection.

use observer_domain::clothing::{Gender, Skin, Slot};

const LETTERS: &[u8; 26] = b"abcdefghijklmnopqrstuvwxyz";

pub fn ped_name(gender: Gender) -> String {
    format!("mp_{}_freemode_01", gender.letter())
}

pub fn prop_ped_name(gender: Gender) -> String {
    format!("{}_p", ped_name(gender))
}

/// `c_rivtech_pack_01` gives `mp_m_c_rivtech_pack_01`; a collection already prefixed keeps its name.
pub fn gender_dlc_name(collection: &str, gender: Gender) -> String {
    if collection.starts_with("mp_m_") || collection.starts_with("mp_f_") {
        return collection.to_owned();
    }
    format!("mp_{}_{collection}", gender.letter())
}

pub fn full_dlc_name(collection: &str, gender: Gender) -> String {
    format!("{}_{}", ped_name(gender), gender_dlc_name(collection, gender))
}

pub fn prop_full_dlc_name(collection: &str, gender: Gender) -> String {
    format!(
        "{}_{}",
        prop_ped_name(gender),
        gender_dlc_name(collection, gender)
    )
}

pub fn texture_letter(index: usize) -> char {
    char::from(LETTERS[index % LETTERS.len()])
}

/// `uni` for a universal drawable's textures, `whi` for one with skin tone data.
pub fn texture_skin_suffix(skin: Skin) -> &'static str {
    match skin {
        Skin::U => "uni",
        Skin::R => "whi",
    }
}

pub fn component_ydd(collection: &str, gender: Gender, slot: Slot, position: u16, skin: Skin) -> String {
    format!(
        "{}^{}_{position:03}_{}.ydd",
        full_dlc_name(collection, gender),
        slot.name(),
        skin.as_str()
    )
}

/// Variant 1 is the first-person model; 2, 3 and on are the other alternates.
pub fn component_alternate_ydd(
    collection: &str,
    gender: Gender,
    slot: Slot,
    position: u16,
    skin: Skin,
    variant: usize,
) -> String {
    format!(
        "{}^{}_{position:03}_{}_{variant}.ydd",
        full_dlc_name(collection, gender),
        slot.name(),
        skin.as_str()
    )
}

pub fn component_ytd(
    collection: &str,
    gender: Gender,
    slot: Slot,
    position: u16,
    texture: usize,
    skin: Skin,
) -> String {
    format!(
        "{}^{}_diff_{position:03}_{}_{}.ytd",
        full_dlc_name(collection, gender),
        slot.name(),
        texture_letter(texture),
        texture_skin_suffix(skin)
    )
}

pub fn prop_ydd(collection: &str, gender: Gender, slot: Slot, position: u16) -> String {
    format!(
        "{}^{}_{position:03}.ydd",
        prop_full_dlc_name(collection, gender),
        slot.name()
    )
}

pub fn prop_ytd(collection: &str, gender: Gender, slot: Slot, position: u16, texture: usize) -> String {
    format!(
        "{}^{}_diff_{position:03}_{}.ytd",
        prop_full_dlc_name(collection, gender),
        slot.name(),
        texture_letter(texture)
    )
}

pub fn component_ymt(collection: &str, gender: Gender) -> String {
    format!("{}.ymt", full_dlc_name(collection, gender))
}

pub fn shop_meta(collection: &str, gender: Gender) -> String {
    format!("{}.meta", full_dlc_name(collection, gender))
}

pub fn creature_meta(collection: &str, gender: Gender) -> String {
    format!(
        "mp_creaturemetadata_{}_{}.ymt",
        gender.letter(),
        gender_dlc_name(collection, gender)
    )
}

/// The ped prefix `first_person_alternates.meta` names its assets with, in the game's casing.
pub fn first_person_ped_prefix(gender: Gender) -> &'static str {
    match gender {
        Gender::Male => "MP_M_Freemode_01",
        Gender::Female => "MP_F_Freemode_01",
    }
}

/// Where a file goes under `stream/`: the collection's folder, then the slot's, as Durty Cloth Tool
/// lays them out. FiveM reads `stream/` through, so this only keeps it tidy.
pub fn stream_path(file: &str, slot: Slot) -> String {
    let collection = file.split('^').next().unwrap_or(file);
    format!("{collection}/{}/{file}", slot.name())
}

/// The name a Rockstar collection's files carry: its folder name without `mp` (`mp2023_01` gives
/// `2023_01`). A replacement must use it, or the game never picks its files up.
pub fn dlc_collection_short_name(folder: &str) -> &str {
    folder.strip_prefix("mp").unwrap_or(folder)
}

/// Rockstar's clothing collections a pack can replace, by folder name, newest first, as Vestium
/// lists them.
pub const ROCKSTAR_COLLECTIONS: [&str; 41] = [
    "mp2025_02",
    "mp2025_01",
    "mp2024_02",
    "mp2024_01",
    "mp2023_02",
    "mp2023_01",
    "mpchristmas3",
    "mp2022_01",
    "mpsum2",
    "mpg9ec",
    "mpsecurity",
    "mptuner",
    "mpheist4",
    "mpheist3",
    "mpvinewood",
    "mpchristmas2018",
    "mpassault",
    "mpbattle",
    "mpchristmas2017",
    "mpsmuggler",
    "mpgunrunning",
    "mpbiker",
    "mpimportexport",
    "mpapartment",
    "mpstunt",
    "mpexecutive",
    "mpjanuary2016",
    "mpvalentines2",
    "mplowrider2",
    "mphalloween",
    "mplowrider",
    "mpluxe2",
    "mpluxe",
    "mphipster",
    "mpindependence",
    "mppilot",
    "mpbeach",
    "mpchristmas",
    "mpvalentines",
    "mpbusiness2",
    "mpbusiness",
];

/// The Rockstar collection whose files carry this short name (`2024_01` gives `mp2024_01`).
pub fn rockstar_collection(short: &str) -> Option<&'static str> {
    ROCKSTAR_COLLECTIONS
        .into_iter()
        .find(|folder| dlc_collection_short_name(folder) == short)
}

/// A place, as `R000` shows it.
pub fn format_position(position: u16) -> String {
    format!("R{position:03}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_component_is_named_as_durty_cloth_tool_names_it() {
        assert_eq!(
            component_ydd("c_rivtech_pack_01", Gender::Male, Slot::Jbib, 7, Skin::U),
            "mp_m_freemode_01_mp_m_c_rivtech_pack_01^jbib_007_u.ydd"
        );
        assert_eq!(
            component_ytd("c_rivtech_pack_01", Gender::Female, Slot::Berd, 12, 1, Skin::R),
            "mp_f_freemode_01_mp_f_c_rivtech_pack_01^berd_diff_012_b_whi.ytd"
        );
        assert_eq!(
            component_alternate_ydd("2024_01", Gender::Male, Slot::Hair, 3, Skin::U, 1),
            "mp_m_freemode_01_mp_m_2024_01^hair_003_u_1.ydd"
        );
    }

    #[test]
    fn a_prop_carries_the_prop_ped_and_no_skin() {
        assert_eq!(
            prop_ydd("2024_01", Gender::Male, Slot::PHead, 0),
            "mp_m_freemode_01_p_mp_m_2024_01^p_head_000.ydd"
        );
        assert_eq!(
            prop_ytd("2024_01", Gender::Female, Slot::PEyes, 2, 25),
            "mp_f_freemode_01_p_mp_f_2024_01^p_eyes_diff_002_z.ytd"
        );
    }

    #[test]
    fn the_collection_files_and_their_folder() {
        assert_eq!(
            component_ymt("2025_01", Gender::Female),
            "mp_f_freemode_01_mp_f_2025_01.ymt"
        );
        assert_eq!(
            creature_meta("c_rivtech_pack_01", Gender::Male),
            "mp_creaturemetadata_m_mp_m_c_rivtech_pack_01.ymt"
        );
        assert_eq!(
            stream_path("mp_m_freemode_01_mp_m_2024_01^jbib_000_u.ydd", Slot::Jbib),
            "mp_m_freemode_01_mp_m_2024_01/jbib/mp_m_freemode_01_mp_m_2024_01^jbib_000_u.ydd"
        );
        assert_eq!(dlc_collection_short_name("mp2023_01"), "2023_01");
        assert_eq!(gender_dlc_name("mp_f_heist", Gender::Female), "mp_f_heist");
    }
}
