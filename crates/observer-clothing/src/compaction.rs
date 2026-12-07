//! Vestium's compaction of the packs (`packCompaction.ts`) and its rebalancing of the props
//! (`planPropRebalance`): the dummies dropped, the garments dealt back so each addon pack fills
//! before the next, the garments set aside placed, and the props of a YMT past 255 sent to packs
//! with room. Both move places on purpose.
//!
//! A slot holding a place Rockstar keeps is never reordered: the build writes every such place back
//! at its number, so freeing one there moves numbers without shortening the YMT. A pack holding
//! such places takes no part in the dealing either.

use std::collections::{BTreeSet, HashMap};

use observer_domain::clothing::{
    CompactionOptions, CompactionSummary, Gender, Item, ItemKind, Pack, PackMode, PropsLeft,
    RebalanceSummary, Slot,
};

use crate::places::{self, Group, Incoming, MAX_PROPS_PER_YMT};

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn is_garment(item: &Item) -> bool {
    item.kind == ItemKind::Drawable
}

fn incoming(item: &Item) -> Incoming {
    Incoming {
        gender: item.gender,
        slot: item.slot,
    }
}

/// The dummies after the last garment of their slot.
fn trailing_dummies(items: &[Item]) -> BTreeSet<&str> {
    let mut last: HashMap<Group<'_>, usize> = HashMap::new();
    for (index, item) in items.iter().enumerate() {
        if is_garment(item) && item.set_aside.is_none() {
            last.insert(Group::of(item), index);
        }
    }
    items
        .iter()
        .enumerate()
        .filter(|(index, item)| {
            item.is_dummy()
                && item.set_aside.is_none()
                && last.get(&Group::of(item)).is_none_or(|last| index > last)
        })
        .map(|(_, item)| item.id.as_str())
        .collect()
}

/// A pack's gender holding places Rockstar keeps must keep an item, or the build stops writing the
/// collection it replaces: the last dummy of such a gender stays.
fn keep_locked_genders(items: &[Item], packs: &[Pack], dropped: &mut BTreeSet<String>) {
    for pack in packs.iter().filter(|pack| !pack.gen9_locks.is_empty()) {
        for gender in Gender::ALL {
            let members: Vec<&Item> = items
                .iter()
                .filter(|item| {
                    item.pack_id.as_deref() == Some(pack.id.as_str())
                        && item.gender == gender
                        && item.set_aside.is_none()
                })
                .collect();
            if members.is_empty() || members.iter().any(|item| !dropped.contains(&item.id)) {
                continue;
            }
            if let Some(last) = members.last() {
                dropped.remove(&last.id);
            }
        }
    }
}

/// The highest number each slot of each pack writes, places Rockstar keeps included.
fn spans<'a>(items: &'a [Item], packs: &'a [Pack]) -> HashMap<Group<'a>, i64> {
    let positions = places::positions(items, packs);
    let mut highest: HashMap<Group<'a>, i64> = HashMap::new();
    let mut bump = |group: Group<'a>, value: u16| {
        let entry = highest.entry(group).or_insert(-1);
        *entry = (*entry).max(i64::from(value));
    };
    for item in items {
        if let Some(&position) = positions.get(item.id.as_str()) {
            bump(Group::of(item), position);
        }
    }
    for pack in packs {
        for lock in &pack.gen9_locks {
            bump(
                Group {
                    pack: Some(&pack.id),
                    gender: lock.gender,
                    slot: lock.slot,
                },
                lock.position,
            );
        }
    }
    highest
}

fn reclaimed(before: &[Item], after: &[Item], packs: &[Pack]) -> i64 {
    let after_spans = spans(after, packs);
    spans(before, packs)
        .into_iter()
        .map(|(group, span)| span - after_spans.get(&group).copied().unwrap_or(-1))
        .sum()
}

fn shifted(before: &[Item], after: &[Item], packs: &[Pack]) -> usize {
    let before_positions = places::positions(before, packs);
    let after_positions = places::positions(after, packs);
    let before_packs: HashMap<&str, Option<&str>> = before
        .iter()
        .map(|item| (item.id.as_str(), item.pack_id.as_deref()))
        .collect();
    after
        .iter()
        .filter(|item| is_garment(item))
        .filter(|item| {
            before_packs.get(item.id.as_str()).is_some_and(|pack| {
                *pack != item.pack_id.as_deref()
                    || before_positions.get(item.id.as_str()) != after_positions.get(item.id.as_str())
            })
        })
        .count()
}

fn emptied(before: &[Item], after: &[Item], packs: &[Pack]) -> Vec<String> {
    let occupied = |items: &[Item]| -> BTreeSet<String> {
        items
            .iter()
            .filter(|item| item.set_aside.is_none())
            .filter_map(|item| item.pack_id.clone())
            .collect()
    };
    let was = occupied(before);
    let is = occupied(after);
    packs
        .iter()
        .filter(|pack| was.contains(&pack.id) && !is.contains(&pack.id))
        .map(|pack| pack.name.clone())
        .collect()
}

/// The dummies a compaction removes.
fn swept(
    items: &[Item],
    packs: &[Pack],
    options: CompactionOptions,
    sweep: &BTreeSet<&str>,
) -> BTreeSet<String> {
    let trailing = trailing_dummies(items);
    let mut dropped: BTreeSet<String> = BTreeSet::new();
    for item in items.iter().filter(|item| item.is_dummy()) {
        let removable = if trailing.contains(item.id.as_str()) {
            options.remove_trailing_dummies
        } else {
            options.remove_dummies
        };
        if !removable {
            continue;
        }
        if item.set_aside.is_none()
            && !packs.is_empty()
            && item.pack_id.as_deref().is_none_or(|pack| !sweep.contains(pack))
        {
            continue;
        }
        dropped.insert(item.id.clone());
    }
    keep_locked_genders(items, packs, &mut dropped);
    dropped
}

/// The garments dealt back into the packs.
struct Dealt {
    items: Vec<Item>,
    moved: usize,
    placed: usize,
    impossible: bool,
}

/// Deals the packs' garments, then the garments set aside, first fit in the packs' order. When a
/// garment of a pack would find no place, only the garments set aside are dealt: the packs as they
/// were are within every limit.
fn deal(survivors: &[Item], movable: &[&Item], parked: &[&Item], deal_packs: &[Pack], cap: u16) -> Dealt {
    let dealt: Vec<&Item> = movable.iter().chain(parked).copied().collect();
    let deal_round = |entries: &[&Item]| -> Vec<Option<String>> {
        let ids: BTreeSet<&str> = entries.iter().map(|item| item.id.as_str()).collect();
        let context: Vec<Item> = survivors
            .iter()
            .filter(|item| !ids.contains(item.id.as_str()))
            .cloned()
            .collect();
        let wanted: Vec<Incoming> = entries.iter().map(|item| incoming(item)).collect();
        places::assign(&context, deal_packs, &wanted, &deal_packs[0].id, false, cap).packs
    };
    let mut entries = dealt.clone();
    let mut hosts = deal_round(&entries);
    let impossible = hosts
        .iter()
        .zip(&entries)
        .any(|(host, item)| host.is_none() && item.set_aside.is_none());
    if impossible {
        entries = parked.to_vec();
        hosts = deal_round(&entries);
    }
    let placed_by: HashMap<&str, &String> = entries
        .iter()
        .zip(&hosts)
        .filter_map(|(item, host)| host.as_ref().map(|host| (item.id.as_str(), host)))
        .collect();

    let mut moved = 0;
    let mut placed_count = 0;
    let placed: Vec<Item> = dealt
        .iter()
        .map(|item| {
            let Some(&target) = placed_by.get(item.id.as_str()) else {
                return (*item).clone();
            };
            if item.set_aside.is_some() {
                placed_count += 1;
                return Item {
                    pack_id: Some(target.clone()),
                    set_aside: None,
                    ..(*item).clone()
                };
            }
            if item.pack_id.as_ref() == Some(target) {
                return (*item).clone();
            }
            moved += 1;
            Item {
                pack_id: Some(target.clone()),
                ..(*item).clone()
            }
        })
        .collect();

    let movable_ids: BTreeSet<&str> = movable.iter().map(|item| item.id.as_str()).collect();
    let mut result = survivors.to_vec();
    let member_slots = survivors
        .iter()
        .enumerate()
        .filter(|(_, item)| movable_ids.contains(item.id.as_str()))
        .map(|(index, _)| index);
    for (rank, index) in member_slots.enumerate() {
        result[index] = placed[rank].clone();
    }
    let arriving: Vec<Item> = placed[movable.len()..]
        .iter()
        .filter(|item| item.set_aside.is_none())
        .cloned()
        .collect();
    let arriving_ids: BTreeSet<&str> = arriving.iter().map(|item| item.id.as_str()).collect();
    let mut ordered: Vec<Item> = result
        .into_iter()
        .filter(|item| !arriving_ids.contains(item.id.as_str()))
        .collect();
    for item in arriving {
        places::insert_after_group(&mut ordered, item);
    }
    Dealt {
        items: ordered,
        moved,
        placed: placed_count,
        impossible,
    }
}

/// The items after a compaction, and what it did. The items keep their ids.
pub fn compact(
    items: &[Item],
    packs: &[Pack],
    options: CompactionOptions,
    cap: u16,
) -> (Vec<Item>, CompactionSummary) {
    let sweep: BTreeSet<&str> = packs
        .iter()
        .filter(|pack| options.include_replace_packs || pack.mode == PackMode::Addon)
        .map(|pack| pack.id.as_str())
        .collect();
    let deal_packs: Vec<Pack> = packs
        .iter()
        .filter(|pack| pack.mode == PackMode::Addon && pack.gen9_locks.is_empty())
        .cloned()
        .collect();
    let dealing: BTreeSet<&str> = deal_packs.iter().map(|pack| pack.id.as_str()).collect();

    let dropped = swept(items, packs, options, &sweep);
    let survivors: Vec<Item> = items
        .iter()
        .filter(|item| !dropped.contains(&item.id))
        .cloned()
        .collect();
    let padded_back = i64::try_from(dropped.len()).unwrap_or(i64::MAX) - reclaimed(items, &survivors, packs);

    let movable: Vec<&Item> = survivors
        .iter()
        .filter(|item| {
            options.consolidate_packs
                && is_garment(item)
                && item.set_aside.is_none()
                && item.pack_id.as_deref().is_some_and(|pack| dealing.contains(pack))
        })
        .collect();
    let parked: Vec<&Item> = survivors
        .iter()
        .filter(|item| options.place_set_aside && item.set_aside.is_some())
        .collect();
    let dealt = if deal_packs.is_empty() || (movable.is_empty() && parked.is_empty()) {
        Dealt {
            items: survivors.clone(),
            moved: 0,
            placed: 0,
            impossible: false,
        }
    } else {
        deal(&survivors, &movable, &parked, &deal_packs, cap)
    };

    let result = dealt.items;
    let summary = CompactionSummary {
        removed_dummies: count(dropped.len()),
        moved_garments: count(dealt.moved),
        placed_set_aside: count(dealt.placed),
        still_set_aside: count(result.iter().filter(|item| item.set_aside.is_some()).count()),
        shifted: count(shifted(items, &result, packs)),
        reclaimed_entries: u32::try_from(reclaimed(items, &result, packs).max(0)).unwrap_or(u32::MAX),
        padded_back_entries: u32::try_from(padded_back.max(0)).unwrap_or(u32::MAX),
        emptied_packs: emptied(items, &result, packs),
        skipped_locked_packs: packs
            .iter()
            .filter(|pack| sweep.contains(pack.id.as_str()) && !pack.gen9_locks.is_empty())
            .map(|pack| pack.name.clone())
            .collect(),
        consolidation_skipped: dealt.impossible && options.consolidate_packs,
    };
    (result, summary)
}

/// The items after the props of each YMT past 255 are sent, highest first, to packs with room;
/// the props below a place Rockstar keeps stay, since moving them frees nothing.
pub fn rebalance_props(items: &[Item], packs: &[Pack], cap: u16) -> (Vec<Item>, RebalanceSummary) {
    let mut working = items.to_vec();
    let mut summary = RebalanceSummary::default();
    for pack in packs {
        for gender in Gender::ALL {
            let emitted = places::props_emitted(&working, packs, pack, gender);
            let Some(excess) = emitted
                .checked_sub(MAX_PROPS_PER_YMT)
                .filter(|excess| *excess > 0)
            else {
                continue;
            };
            let positions = places::positions(&working, packs);
            let mut highest_lock: HashMap<Slot, i64> = HashMap::new();
            for lock in pack
                .gen9_locks
                .iter()
                .filter(|lock| lock.gender == gender && lock.slot.is_prop())
            {
                let entry = highest_lock.entry(lock.slot).or_insert(-1);
                *entry = (*entry).max(i64::from(lock.position));
            }
            let mut candidates: Vec<(u16, Item)> = working
                .iter()
                .filter(|item| {
                    item.pack_id.as_deref() == Some(pack.id.as_str())
                        && item.gender == gender
                        && item.slot.is_prop()
                })
                .filter_map(|item| {
                    let position = *positions.get(item.id.as_str())?;
                    (i64::from(position) > highest_lock.get(&item.slot).copied().unwrap_or(-1))
                        .then(|| (position, item.clone()))
                })
                .collect();
            candidates.sort_by_key(|(position, _)| std::cmp::Reverse(*position));
            candidates.truncate(usize::from(excess));

            let others: Vec<Pack> = packs
                .iter()
                .filter(|other| other.id != pack.id)
                .cloned()
                .collect();
            let ids: BTreeSet<&str> = candidates.iter().map(|(_, item)| item.id.as_str()).collect();
            let context: Vec<Item> = working
                .iter()
                .filter(|item| !ids.contains(item.id.as_str()))
                .cloned()
                .collect();
            let wanted: Vec<Incoming> = candidates.iter().map(|(_, item)| incoming(item)).collect();
            let preferred = others.first().map(|other| other.id.clone()).unwrap_or_default();
            let hosts = places::assign(&context, &others, &wanted, &preferred, false, cap).packs;

            let mut missed = usize::from(excess) - candidates.len();
            let mut moves: Vec<(String, String)> = Vec::new();
            for ((_, item), host) in candidates.iter().zip(hosts) {
                match host {
                    Some(host) => moves.push((item.id.clone(), host)),
                    None => missed += 1,
                }
            }
            if missed > 0 {
                summary.left.push(PropsLeft {
                    pack_id: pack.id.clone(),
                    gender,
                    count: count(missed),
                });
            }
            summary.moved += count(moves.len());
            for (id, host) in moves {
                let Some(index) = working.iter().position(|item| item.id == id) else {
                    continue;
                };
                let mut item = working.remove(index);
                item.pack_id = Some(host);
                places::insert_after_group(&mut working, item);
            }
        }
    }
    (working, summary)
}

#[cfg(test)]
mod tests;

/// The addon packs of a project made one, the first: its garments then the others', in the
/// packs' order, the dummies of the others dropped since their places meant nothing outside
/// their collection. Past a slot's limit the pack splits into further collections. Every number
/// of the garments that moved changes. The replacement packs stay as they are. How many packs
/// went.
pub fn merge_addon_packs(project: &mut observer_domain::clothing::Project) -> u32 {
    let addons: Vec<String> = project
        .packs
        .iter()
        .filter(|pack| pack.mode == PackMode::Addon)
        .map(|pack| pack.id.clone())
        .collect();
    let Some((kept, merged)) = addons.split_first() else {
        return 0;
    };
    if merged.is_empty() {
        return 0;
    }
    let (moving, staying): (Vec<Item>, Vec<Item>) = std::mem::take(&mut project.items)
        .into_iter()
        .partition(|item| item.pack_id.as_ref().is_some_and(|pack| merged.contains(pack)));
    project.items = staying;
    for pack in merged {
        for item in moving
            .iter()
            .filter(|item| item.pack_id.as_ref() == Some(pack) && is_garment(item))
        {
            places::insert_after_group(
                &mut project.items,
                Item {
                    pack_id: Some(kept.clone()),
                    ..item.clone()
                },
            );
        }
    }
    project.packs.retain(|pack| !merged.contains(&pack.id));
    if let Some(pack) = project.packs.iter_mut().find(|pack| pack.id == *kept) {
        let cap = places::slot_cap(project.options.extended_slots);
        let fuller = places::positions(&project.items, std::slice::from_ref(pack))
            .values()
            .any(|position| *position >= cap);
        pack.auto_split |= fuller;
    }
    u32::try_from(merged.len()).unwrap_or(u32::MAX)
}
