//! Vestium's cases for `planPackCompaction` and `planPropRebalance`, on the same layouts.

use observer_domain::clothing::{Gen9Lock, LockReason, SetAsideReason, Skin};

use super::*;
use crate::edit::placeholder;

fn garment(id: &str, pack: Option<&str>) -> Item {
    Item {
        id: id.to_owned(),
        kind: ItemKind::Drawable,
        slot: Slot::Jbib,
        skin: Some(Skin::U),
        asset: Some(format!("asset-{id}")),
        pack_id: pack.map(str::to_owned),
        ..placeholder()
    }
}

fn dummy(id: &str, pack: &str) -> Item {
    Item {
        kind: ItemKind::Dummy,
        asset: None,
        ..garment(id, Some(pack))
    }
}

fn parked(id: &str) -> Item {
    Item {
        set_aside: Some(SetAsideReason::SlotOverflow),
        ..garment(id, None)
    }
}

fn prop(id: &str, pack: &str, slot: Slot, gender: Gender) -> Item {
    Item {
        slot,
        gender,
        skin: None,
        ..garment(id, Some(pack))
    }
}

fn props(count: usize, pack: &str, slot: Slot, gender: Gender) -> Vec<Item> {
    (0..count)
        .map(|index| {
            prop(
                &format!("{pack}-{}-{gender:?}-{index}", slot.name()),
                pack,
                slot,
                gender,
            )
        })
        .collect()
}

fn pack(id: &str, name: &str) -> Pack {
    Pack {
        id: id.to_owned(),
        name: name.to_owned(),
        mode: PackMode::Addon,
        replace_target: None,
        gen9_locks: Vec::new(),
        auto_split: false,
        kept_suites: Vec::new(),
    }
}

fn lock(position: u16, slot: Slot) -> Gen9Lock {
    Gen9Lock {
        gender: Gender::Male,
        slot,
        position,
        texture_count: 2,
        behaviour_flags: 0,
        heel_height: 0.0,
        skin: Skin::U,
        has_first_person: false,
        alternate_count: None,
        expression_mod: None,
        render_alpha: false,
        reason: LockReason::Stub,
    }
}

fn two_packs() -> Vec<Pack> {
    vec![pack("p1", "pack_one"), pack("p2", "pack_two")]
}

fn ids(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.id.as_str()).collect()
}

fn packs_of(items: &[Item]) -> Vec<Option<&str>> {
    items.iter().map(|item| item.pack_id.as_deref()).collect()
}

#[test]
fn the_first_pack_fills_before_the_next() {
    let items = [
        garment("a", Some("p1")),
        garment("b", Some("p1")),
        garment("c", Some("p2")),
        garment("d", Some("p2")),
    ];
    let (after, summary) = compact(&items, &two_packs(), CompactionOptions::default(), 3);
    assert_eq!(packs_of(&after), [Some("p1"), Some("p1"), Some("p1"), Some("p2")]);
    assert_eq!(summary.moved_garments, 1);
    assert_eq!(summary.emptied_packs, Vec::<String>::new());
}

#[test]
fn a_pack_left_empty_is_named() {
    let items = [garment("a", Some("p1")), garment("b", Some("p2"))];
    let (after, summary) = compact(&items, &two_packs(), CompactionOptions::default(), 10);
    assert!(after.iter().all(|item| item.pack_id.as_deref() == Some("p1")));
    assert_eq!(summary.emptied_packs, ["pack_two"]);
}

#[test]
fn a_pack_holding_rockstars_places_gives_and_takes_no_garment() {
    let mut locked = pack("p1", "pack_one");
    locked.mode = PackMode::Replace;
    locked.replace_target = Some("mp2023_01".to_owned());
    locked.gen9_locks = vec![lock(0, Slot::Jbib), lock(1, Slot::Jbib)];
    let packs = [locked, pack("p2", "pack_two")];
    let items = [
        garment("a", Some("p1")),
        dummy("hole", "p1"),
        garment("b", Some("p1")),
        garment("c", Some("p2")),
    ];
    let options = CompactionOptions {
        include_replace_packs: true,
        ..CompactionOptions::default()
    };
    let (after, summary) = compact(&items, &packs, options, 10);
    assert_eq!(summary.skipped_locked_packs, ["pack_one"]);
    assert_eq!(summary.removed_dummies, 1);
    assert_eq!(summary.moved_garments, 0);
    assert_eq!(ids(&after), ["a", "b", "c"]);
    assert_eq!(packs_of(&after), [Some("p1"), Some("p1"), Some("p2")]);
}

#[test]
fn a_locked_gender_keeps_its_last_item() {
    let mut locked = pack("p1", "pack_one");
    locked.mode = PackMode::Replace;
    locked.gen9_locks = vec![lock(4, Slot::Jbib)];
    let items = [dummy("d1", "p1"), dummy("d2", "p1")];
    let options = CompactionOptions {
        include_replace_packs: true,
        ..CompactionOptions::default()
    };
    let (after, summary) = compact(&items, &[locked], options, 10);
    assert_eq!(summary.removed_dummies, 1);
    assert_eq!(ids(&after), ["d2"]);
}

#[test]
fn garments_set_aside_take_the_room_left_and_the_rest_wait() {
    let items = [garment("a", Some("p1")), parked("x"), parked("y"), parked("z")];
    let (after, summary) = compact(&items, &two_packs(), CompactionOptions::default(), 2);
    assert_eq!((summary.placed_set_aside, summary.still_set_aside), (3, 0));
    assert!(after.iter().all(|item| item.set_aside.is_none()));

    let (_, tight) = compact(&items, &two_packs(), CompactionOptions::default(), 1);
    assert_eq!((tight.placed_set_aside, tight.still_set_aside), (1, 2));
}

#[test]
fn a_garment_set_aside_comes_after_its_slot_and_takes_no_ones_number() {
    let items = [parked("parked"), garment("seated", Some("p1"))];
    let options = CompactionOptions {
        consolidate_packs: false,
        remove_dummies: false,
        ..CompactionOptions::default()
    };
    let packs = two_packs();
    let (after, summary) = compact(&items, &packs, options, 10);
    let positions = places::positions(&after, &packs);
    assert_eq!(summary.placed_set_aside, 1);
    assert_eq!(positions.get("seated"), Some(&0));
    assert_eq!(positions.get("parked"), Some(&1));
    assert_eq!(summary.shifted, 1);
}

#[test]
fn packs_too_full_to_deal_again_keep_their_garments() {
    let mut items = Vec::new();
    for pack in ["p1", "p2"] {
        items.extend(props(127, pack, Slot::PEyes, Gender::Male));
    }
    for pack in ["p1", "p2"] {
        items.extend(props(128, pack, Slot::PHead, Gender::Male));
    }
    let packs = two_packs();
    let (after, summary) = compact(&items, &packs, CompactionOptions::default(), 128);
    assert!(summary.consolidation_skipped);
    assert_eq!(summary.moved_garments, 0);
    assert_eq!(places::excess_props(&after, &packs), 0);
}

#[test]
fn a_slot_past_its_limit_is_left_alone() {
    let items = [
        garment("b1", Some("p2")),
        garment("b2", Some("p2")),
        garment("b3", Some("p2")),
        garment("b4", Some("p2")),
        garment("a1", Some("p1")),
    ];
    let (after, summary) = compact(&items, &two_packs(), CompactionOptions::default(), 2);
    assert_eq!(summary.moved_garments, 0);
    assert_eq!(
        packs_of(&after),
        [Some("p2"), Some("p2"), Some("p2"), Some("p2"), Some("p1")]
    );
}

#[test]
fn a_second_compaction_changes_nothing() {
    let items = [
        garment("a", Some("p1")),
        dummy("hole", "p1"),
        garment("b", Some("p2")),
        parked("parked"),
    ];
    let packs = two_packs();
    let (first, _) = compact(&items, &packs, CompactionOptions::default(), 4);
    let (second, summary) = compact(&first, &packs, CompactionOptions::default(), 4);
    assert_eq!(ids(&second), ids(&first));
    assert_eq!(
        (
            summary.removed_dummies,
            summary.moved_garments,
            summary.placed_set_aside,
            summary.shifted
        ),
        (0, 0, 0, 0)
    );
}

#[test]
fn only_garments_count_as_shifted() {
    let packs = [pack("p1", "pack_one")];
    let items = [
        garment("a", Some("p1")),
        dummy("hole", "p1"),
        garment("b", Some("p1")),
        dummy("tail", "p1"),
    ];
    let options = CompactionOptions {
        remove_trailing_dummies: false,
        consolidate_packs: false,
        ..CompactionOptions::default()
    };
    let (after, summary) = compact(&items, &packs, options, 10);
    assert_eq!(summary.removed_dummies, 1);
    assert_eq!(ids(&after), ["a", "b", "tail"]);
    assert_eq!(summary.shifted, 1);
}

#[test]
fn the_excess_props_leave_from_the_top_of_their_slots() {
    let packs = two_packs();
    let heads = props(130, "p1", Slot::PHead, Gender::Male);
    let eyes = props(130, "p1", Slot::PEyes, Gender::Male);
    let tails: BTreeSet<String> = heads[125..]
        .iter()
        .chain(&eyes[125..])
        .map(|item| item.id.clone())
        .collect();
    let items: Vec<Item> = heads.into_iter().chain(eyes).collect();
    let (after, summary) = rebalance_props(&items, &packs, 256);
    assert_eq!(summary.moved, 5);
    assert_eq!(summary.left, []);
    let moved: Vec<&Item> = after
        .iter()
        .filter(|item| item.pack_id.as_deref() == Some("p2"))
        .collect();
    assert_eq!(moved.len(), 5);
    assert!(moved.iter().all(|item| tails.contains(&item.id)));
}

#[test]
fn the_props_go_on_to_the_next_pack_with_room() {
    let packs = [
        pack("p1", "pack_one"),
        pack("p2", "pack_two"),
        pack("p3", "pack_three"),
    ];
    let mut items = props(260, "p1", Slot::PHead, Gender::Male);
    items.extend(props(253, "p2", Slot::PEyes, Gender::Male));
    let (after, summary) = rebalance_props(&items, &packs, 256);
    assert_eq!(summary.moved, 5);
    let into = |pack: &str| {
        after
            .iter()
            .filter(|item| item.slot == Slot::PHead && item.pack_id.as_deref() == Some(pack))
            .count()
    };
    assert_eq!((into("p2"), into("p3")), (2, 3));
}

#[test]
fn props_no_pack_can_take_are_reported() {
    let items = props(260, "p1", Slot::PHead, Gender::Male);
    let (_, summary) = rebalance_props(&items, &[pack("p1", "pack_one")], 256);
    assert_eq!(summary.moved, 0);
    assert_eq!(
        summary.left,
        [PropsLeft {
            pack_id: "p1".to_owned(),
            gender: Gender::Male,
            count: 5
        }]
    );
}

#[test]
fn props_below_rockstars_place_do_not_move() {
    let mut locked = pack("p1", "pack_one");
    locked.gen9_locks = vec![lock(259, Slot::PHead)];
    let packs = [locked, pack("p2", "pack_two")];
    let items = props(10, "p1", Slot::PHead, Gender::Male);
    let (_, summary) = rebalance_props(&items, &packs, 256);
    assert_eq!(summary.moved, 0);
    assert_eq!(summary.left.len(), 1);
    assert_eq!(summary.left[0].count, 5);
}

#[test]
fn each_gender_is_rebalanced_on_its_own() {
    let mut items = props(260, "p1", Slot::PHead, Gender::Male);
    items.extend(props(284, "p1", Slot::PEyes, Gender::Female));
    let (_, summary) = rebalance_props(&items, &two_packs(), 256);
    assert_eq!(summary.moved, 5 + 29);
    assert_eq!(summary.left, []);
}

#[test]
fn the_addon_packs_merge_into_the_first_and_a_replacement_stays() {
    let mut replaced = pack("r", "mp_m_replaced");
    replaced.mode = PackMode::Replace;
    let mut project = observer_domain::clothing::Project {
        id: "x".to_owned(),
        resource: "clothes".to_owned(),
        category: String::new(),
        target: observer_domain::clothing::ClothingTarget::Legacy,
        description: String::new(),
        options: observer_domain::clothing::ProjectOptions::default(),
        packs: vec![
            pack("p1", "one"),
            replaced,
            pack("p2", "two"),
            pack("p3", "three"),
        ],
        items: vec![
            garment("a", Some("p1")),
            garment("b", Some("p2")),
            dummy("hole", "p2"),
            garment("c", Some("p3")),
            garment("r1", Some("r")),
        ],
        duplicate_exclusions: Vec::new(),
        formats: None,
        rules: observer_domain::clothing::RuleSettings::default(),
    };
    assert_eq!(merge_addon_packs(&mut project), 2);
    assert_eq!(ids(&project.items), ["a", "b", "c", "r1"]);
    assert_eq!(
        packs_of(&project.items),
        [Some("p1"), Some("p1"), Some("p1"), Some("r")]
    );
    let positions = places::positions(&project.items, &project.packs);
    assert_eq!((positions["a"], positions["b"], positions["c"]), (0, 1, 2));
    assert_eq!(project.packs.len(), 2);
    assert!(!project.packs[0].auto_split);
    assert_eq!(merge_addon_packs(&mut project), 0, "one addon pack is left");
}
