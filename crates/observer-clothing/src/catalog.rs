//! What the panel's pickers offer, from Vestium's tables: the behaviour flags, the cloth sounds it
//! measured in the vanilla YMTs, the collections a pack can replace, and the room each game build
//! leaves for YMT files.

use observer_domain::clothing::{
    AudioFamily, AudioPreset, BehaviourFlag, ClothingCatalog, Gamebuild, RockstarCollection,
};

/// The collections a pack can replace, by folder name, newest first, with the update's name and the game build as Vestium labels them.
pub const COLLECTIONS: [(&str, Option<&str>, Option<u32>); 41] = [
    ("mp2025_02", Some("Money Fronts"), Some(3717)),
    ("mp2025_01", None, Some(3570)),
    ("mp2024_02", None, Some(3407)),
    ("mp2024_01", Some("Bottom Dollar Bounties"), Some(3258)),
    ("mp2023_02", Some("The Chop Shop"), Some(3095)),
    ("mp2023_01", Some("San Andreas Mercenaries"), Some(2944)),
    ("mpchristmas3", Some("The Contract"), Some(2545)),
    ("mp2022_01", Some("The Criminal Enterprises"), Some(2699)),
    ("mpsum2", Some("Los Santos Drug Wars"), Some(2802)),
    ("mpg9ec", Some("Enhanced launch"), Some(2612)),
    ("mpsecurity", Some("The Contract"), None),
    ("mptuner", Some("Los Santos Tuners"), None),
    ("mpheist4", Some("The Cayo Perico Heist"), None),
    ("mpheist3", Some("The Diamond Casino Heist"), None),
    ("mpvinewood", Some("The Diamond Casino & Resort"), None),
    ("mpchristmas2018", Some("Arena War"), None),
    ("mpassault", Some("The Doomsday Heist"), None),
    ("mpbattle", Some("After Hours"), None),
    ("mpchristmas2017", Some("The Doomsday Heist"), None),
    ("mpsmuggler", Some("Smuggler’s Run"), None),
    ("mpgunrunning", Some("Gunrunning"), None),
    ("mpbiker", Some("Bikers"), None),
    ("mpimportexport", Some("Import/Export"), None),
    ("mpapartment", Some("Executives and Other Criminals"), None),
    ("mpstunt", Some("Cunning Stunts"), None),
    ("mpexecutive", Some("Executives and Other Criminals"), None),
    ("mpjanuary2016", Some("January 2016"), None),
    ("mpvalentines2", Some("Be My Valentine"), None),
    ("mplowrider2", Some("Lowriders: Custom Classics"), None),
    ("mphalloween", Some("Halloween Surprise"), None),
    ("mplowrider", Some("Lowriders"), None),
    ("mpluxe2", Some("Ill-Gotten Gains Part 2"), None),
    ("mpluxe", Some("Ill-Gotten Gains Part 1"), None),
    ("mphipster", Some("I’m Not a Hipster"), None),
    ("mpindependence", Some("Independence Day Special"), None),
    ("mppilot", Some("Heists"), None),
    ("mpbeach", Some("Beach Bum"), None),
    ("mpchristmas", Some("Festive Surprise"), None),
    ("mpvalentines", Some("Valentine’s Day Massacre"), None),
    ("mpbusiness2", Some("Business Update Part 2"), None),
    ("mpbusiness", Some("Business Update"), None),
];

/// The 16 sounds Vestium found named in the vanilla freemode YMTs, by how often they are used. The
/// field stays free text: the others live in the game's audio data, not in the YMT.
const AUDIO: [(&str, AudioFamily); 16] = [
    ("cloth_upper_cotton", AudioFamily::Upper),
    ("cloth_upper_leather", AudioFamily::Upper),
    ("cloth_upper_waterproof", AudioFamily::Upper),
    ("cloth_upper_bare", AudioFamily::Upper),
    ("cloth_lower_cotton", AudioFamily::Lower),
    ("cloth_lower_leather", AudioFamily::Lower),
    ("cloth_lower_waterproof", AudioFamily::Lower),
    ("cloth_lower_bare", AudioFamily::Lower),
    ("shoe_trainers", AudioFamily::Shoe),
    ("shoe_rubber_boots", AudioFamily::Shoe),
    ("shoe_rubber", AudioFamily::Shoe),
    ("shoe_barefoot", AudioFamily::Shoe),
    ("shoe_flip_flops", AudioFamily::Shoe),
    ("shoe_dress_shoes", AudioFamily::Shoe),
    ("shoe_heels", AudioFamily::Shoe),
    ("shoe_high_heels", AudioFamily::Shoe),
];

pub fn catalog() -> ClothingCatalog {
    ClothingCatalog {
        behaviour_flags: crate::flags::FLAGS
            .iter()
            .map(|(key, bit)| BehaviourFlag {
                key: (*key).to_owned(),
                bit: *bit,
            })
            .collect(),
        audio_presets: AUDIO
            .iter()
            .map(|(name, family)| AudioPreset {
                name: (*name).to_owned(),
                family: *family,
            })
            .collect(),
        rockstar_collections: COLLECTIONS
            .iter()
            .map(|(name, title, gamebuild)| RockstarCollection {
                name: (*name).to_owned(),
                title: title.map(str::to_owned),
                gamebuild: *gamebuild,
            })
            .collect(),
        gamebuilds: crate::rules::GAMEBUILDS
            .iter()
            .map(|(build, free_ymt, approximate)| Gamebuild {
                build: *build,
                free_ymt: *free_ymt,
                approximate: *approximate,
            })
            .collect(),
    }
}
