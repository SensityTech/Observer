//! The place of each item in its slot, and how many places a slot of a pack still has: ported from
//! Vestium's `computePositions`, `packGroupFreeCapacity` and `assignItemsToPacks`. An item's place
//! is its rank among the items of the same pack, gender and slot, in the project's order; the
//! places a replaced collection keeps for the consoles are skipped, so nothing ever lands there.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use observer_domain::clothing::{Gender, Item, Pack, Slot};

/// Drawables a slot holds in one collection, dummies counted: the game reads 0 to 127.
pub const MAX_ITEMS_PER_SLOT: u16 = 128;
/// With a recent FiveM server: the drawable index is a byte, and 255 is the game's "none".
pub const MAX_ITEMS_PER_SLOT_EXTENDED: u16 = 255;
/// Letters `a` to `z`.
pub const MAX_TEXTURES_PER_ITEM: usize = 26;
/// `numAvailProps` is a byte: every prop of a gender's YMT, all anchors together.
pub const MAX_PROPS_PER_YMT: u16 = 255;

pub fn slot_cap(extended: bool) -> u16 {
    if extended {
        MAX_ITEMS_PER_SLOT_EXTENDED
    } else {
        MAX_ITEMS_PER_SLOT
    }
}

/// A slot of one pack and one gender: the items numbered together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Group<'a> {
    pub pack: Option<&'a str>,
    pub gender: Gender,
    pub slot: Slot,
}

impl<'a> Group<'a> {
    pub fn of(item: &'a Item) -> Self {
        Self {
            pack: item.pack_id.as_deref(),
            gender: item.gender,
            slot: item.slot,
        }
    }
}

fn locked_by_group(packs: &[Pack]) -> HashMap<Group<'_>, BTreeSet<u16>> {
    let mut locked: HashMap<Group<'_>, BTreeSet<u16>> = HashMap::new();
    for pack in packs {
        for lock in &pack.gen9_locks {
            locked
                .entry(Group {
                    pack: Some(&pack.id),
                    gender: lock.gender,
                    slot: lock.slot,
                })
                .or_default()
                .insert(lock.position);
        }
    }
    locked
}

/// Each item's place, by its id. An item waiting outside every pack has none.
pub fn positions<'a>(items: &'a [Item], packs: &[Pack]) -> HashMap<&'a str, u16> {
    let locked = locked_by_group(packs);
    let mut next: HashMap<Group<'_>, u16> = HashMap::new();
    let mut positions = HashMap::new();
    for item in items {
        if item.set_aside.is_some() {
            continue;
        }
        let group = Group::of(item);
        let mut position = next.get(&group).copied().unwrap_or(0);
        if let Some(locks) = locked.get(&group) {
            while locks.contains(&position) {
                position += 1;
            }
        }
        positions.insert(item.id.as_str(), position);
        next.insert(group, position + 1);
    }
    positions
}

fn group_locks(pack: &Pack, gender: Gender, slot: Slot) -> usize {
    pack.gen9_locks
        .iter()
        .filter(|lock| lock.gender == gender && lock.slot == slot)
        .count()
}

/// Places a new garment can still take in a slot of a pack: the limit, less its items and the
/// places Rockstar keeps. When new garments take the dummies' places, the dummies do not count.
pub fn free_places(
    items: &[Item],
    pack: &Pack,
    gender: Gender,
    slot: Slot,
    dummies_taken: bool,
    cap: u16,
) -> u16 {
    let held = items
        .iter()
        .filter(|item| {
            item.pack_id.as_deref() == Some(pack.id.as_str())
                && item.gender == gender
                && item.slot == slot
                && !(dummies_taken && item.is_dummy())
        })
        .count();
    let used = held + group_locks(pack, gender, slot);
    cap.saturating_sub(u16::try_from(used).unwrap_or(u16::MAX))
}

/// The props an anchor of a pack declares: up to its highest place, holes included, since the
/// build pads every hole with an entry.
#[derive(Debug, Clone, Copy, Default)]
struct PropSpan {
    highest: Option<u16>,
    items: u16,
    dummies: u16,
    locks: u16,
}

impl PropSpan {
    fn emitted(self) -> u16 {
        self.highest.map_or(0, |highest| highest + 1)
    }

    fn holes(self) -> u16 {
        self.emitted().saturating_sub(self.items + self.locks)
    }
}

fn prop_spans(items: &[Item], packs: &[Pack], pack: &Pack, gender: Gender) -> BTreeMap<Slot, PropSpan> {
    let positions = positions(items, packs);
    let mut spans: BTreeMap<Slot, PropSpan> = BTreeMap::new();
    for item in items {
        if item.pack_id.as_deref() != Some(pack.id.as_str()) || item.gender != gender || !item.slot.is_prop()
        {
            continue;
        }
        let Some(&position) = positions.get(item.id.as_str()) else {
            continue;
        };
        let span = spans.entry(item.slot).or_default();
        span.items += 1;
        span.dummies += u16::from(item.is_dummy());
        span.highest = Some(span.highest.map_or(position, |highest| highest.max(position)));
    }
    for lock in pack
        .gen9_locks
        .iter()
        .filter(|lock| lock.gender == gender && lock.slot.is_prop())
    {
        let span = spans.entry(lock.slot).or_default();
        span.locks += 1;
        span.highest = Some(
            span.highest
                .map_or(lock.position, |highest| highest.max(lock.position)),
        );
    }
    spans
}

/// The props a gender's YMT of a pack declares, all anchors together.
pub fn props_emitted(items: &[Item], packs: &[Pack], pack: &Pack, gender: Gender) -> u16 {
    prop_spans(items, packs, pack, gender)
        .values()
        .map(|span| span.emitted())
        .sum()
}

/// Props past the limit of 255 a YMT, over every pack and gender.
pub fn excess_props(items: &[Item], packs: &[Pack]) -> u16 {
    packs
        .iter()
        .flat_map(|pack| Gender::ALL.map(|gender| props_emitted(items, packs, pack, gender)))
        .map(|emitted| emitted.saturating_sub(MAX_PROPS_PER_YMT))
        .sum()
}

/// The slot an incoming garment needs a place in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Incoming {
    pub gender: Gender,
    pub slot: Slot,
}

/// The pack each incoming garment goes to, in order, and which of them left the preferred pack.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Assignment {
    pub packs: Vec<Option<String>>,
    pub overflowed: Vec<usize>,
}

/// Sends each incoming garment to the preferred pack, or, when its slot is full there, to the next
/// pack in the project's order that has a place, the props' budget of 255 a YMT counted too.
/// A garment no pack can take gets none.
pub fn assign(
    items: &[Item],
    packs: &[Pack],
    incoming: &[Incoming],
    preferred: &str,
    dummies_taken: bool,
    cap: u16,
) -> Assignment {
    let mut free: HashMap<(usize, Gender, Slot), u16> = HashMap::new();
    for (index, pack) in packs.iter().enumerate() {
        for entry in incoming {
            free.entry((index, entry.gender, entry.slot))
                .or_insert_with(|| free_places(items, pack, entry.gender, entry.slot, dummies_taken, cap));
        }
    }

    // A prop grows its YMT only when it neither takes a dummy of its slot nor fills a hole below a
    // place Rockstar keeps.
    let mut budget: HashMap<(usize, Gender), u16> = HashMap::new();
    let mut holes: HashMap<(usize, Gender, Slot), u16> = HashMap::new();
    let mut dummies: HashMap<(usize, Gender, Slot), u16> = HashMap::new();
    for (index, pack) in packs.iter().enumerate() {
        for gender in Gender::ALL {
            let mut emitted = 0;
            for (slot, span) in prop_spans(items, packs, pack, gender) {
                emitted += span.emitted();
                holes.insert((index, gender, slot), span.holes());
                if dummies_taken {
                    dummies.insert((index, gender, slot), span.dummies);
                }
            }
            budget.insert((index, gender), MAX_PROPS_PER_YMT.saturating_sub(emitted));
        }
    }

    let preferred_index = packs.iter().position(|pack| pack.id == preferred);
    let order: Vec<usize> = preferred_index
        .into_iter()
        .chain((0..packs.len()).filter(|index| Some(*index) != preferred_index))
        .collect();

    let mut assignment = Assignment::default();
    for (position, entry) in incoming.iter().enumerate() {
        let host = order.iter().copied().find(|&index| {
            let key = (index, entry.gender, entry.slot);
            if free.get(&key).copied().unwrap_or(0) == 0 {
                return false;
            }
            let grows =
                dummies.get(&key).copied().unwrap_or(0) == 0 && holes.get(&key).copied().unwrap_or(0) == 0;
            !(entry.slot.is_prop() && grows && budget.get(&(index, entry.gender)).copied().unwrap_or(0) == 0)
        });
        let Some(index) = host else {
            assignment.packs.push(None);
            continue;
        };
        let key = (index, entry.gender, entry.slot);
        if let Some(left) = free.get_mut(&key) {
            *left -= 1;
        }
        if entry.slot.is_prop() {
            if let Some(count) = dummies.get_mut(&key).filter(|count| **count > 0) {
                *count -= 1;
            } else if let Some(count) = holes.get_mut(&key).filter(|count| **count > 0) {
                *count -= 1;
            } else if let Some(left) = budget.get_mut(&(index, entry.gender)) {
                *left = left.saturating_sub(1);
            }
        }
        assignment.packs.push(Some(packs[index].id.clone()));
        if Some(index) != preferred_index {
            assignment.overflowed.push(position);
        }
    }
    assignment
}

/// Packs that can take every one of these items as they are, each pack alone.
pub fn packs_able_to_host<'a>(items: &[Item], packs: &'a [Pack], moved: &[&Item], cap: u16) -> Vec<&'a Pack> {
    let moved_ids: BTreeSet<&str> = moved.iter().map(|item| item.id.as_str()).collect();
    packs
        .iter()
        .filter(|pack| {
            let coming: Vec<Incoming> = moved
                .iter()
                .filter(|item| item.pack_id.as_deref() != Some(pack.id.as_str()))
                .map(|item| Incoming {
                    gender: item.gender,
                    slot: item.slot,
                })
                .collect();
            if coming.is_empty() {
                return false;
            }
            let context: Vec<Item> = items
                .iter()
                .filter(|item| {
                    !moved_ids.contains(item.id.as_str()) || item.pack_id.as_deref() == Some(pack.id.as_str())
                })
                .cloned()
                .collect();
            let assignment = assign(
                &context,
                std::slice::from_ref(pack),
                &coming,
                &pack.id,
                false,
                cap,
            );
            assignment
                .packs
                .iter()
                .all(|host| host.as_deref() == Some(pack.id.as_str()))
        })
        .collect()
}

/// Two items numbered together: same pack, gender and slot, neither set aside.
pub fn same_group(a: &Item, b: &Item) -> bool {
    a.pack_id == b.pack_id
        && a.gender == b.gender
        && a.slot == b.slot
        && a.set_aside.is_none()
        && b.set_aside.is_none()
}

/// After the last item of its slot, so that every place before keeps its number.
pub fn insert_after_group(items: &mut Vec<Item>, item: Item) {
    match items.iter().rposition(|existing| same_group(existing, &item)) {
        Some(last) => items.insert(last + 1, item),
        None => items.push(item),
    }
}
