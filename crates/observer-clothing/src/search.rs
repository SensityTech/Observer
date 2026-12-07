//! A search over the garments of every project: each word of the query, without case, must be in
//! the garment's label, its source file's name, its tags, its creator, its slot, its pack or its
//! project's resource, or be its number.

use observer_domain::clothing::{Item, Project, SearchHit};

use crate::places;

/// The words of a query, lowercased; at most eight.
pub fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).take(8).collect()
}

fn matches(
    project: &Project,
    item: &Item,
    pack: Option<&str>,
    position: Option<u16>,
    words: &[String],
) -> bool {
    let mut haystack = vec![
        item.label.to_lowercase(),
        item.slot.name().to_owned(),
        project.resource.to_lowercase(),
    ];
    haystack.extend(item.source_file_name.as_deref().map(str::to_lowercase));
    haystack.extend(item.creator.as_deref().map(str::to_lowercase));
    haystack.extend(item.tags.iter().map(|tag| tag.to_lowercase()));
    haystack.extend(pack.map(str::to_lowercase));
    words.iter().all(|word| {
        haystack.iter().any(|text| text.contains(word.as_str()))
            || position.is_some_and(|position| word.parse::<u16>() == Ok(position))
    })
}

/// The garments of `project` that `words` match, in its order.
pub fn hits(project: &Project, words: &[String]) -> Vec<SearchHit> {
    if words.is_empty() {
        return Vec::new();
    }
    let positions = places::positions(&project.items, &project.packs);
    project
        .items
        .iter()
        .filter(|item| !item.is_dummy())
        .filter_map(|item| {
            let pack = item
                .pack_id
                .as_ref()
                .and_then(|id| project.packs.iter().find(|pack| pack.id == *id))
                .map(|pack| pack.name.clone());
            let position = positions.get(item.id.as_str()).copied();
            matches(project, item, pack.as_deref(), position, words).then(|| SearchHit {
                project_id: project.id.clone(),
                resource: project.resource.clone(),
                item_id: item.id.clone(),
                label: item.label.clone(),
                gender: item.gender,
                slot: item.slot,
                position,
                pack,
                thumbnail: item.textures.iter().find_map(|texture| texture.asset.clone()),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use observer_domain::clothing::{
        ClothingTarget, ItemKind, Pack, PackMode, ProjectOptions, RuleSettings, Slot,
    };

    use super::*;
    use crate::edit::placeholder;

    fn garment(id: &str, label: &str, slot: Slot) -> Item {
        Item {
            id: id.to_owned(),
            kind: ItemKind::Drawable,
            label: label.to_owned(),
            slot,
            pack_id: Some("p".to_owned()),
            tags: vec!["Winter".to_owned()],
            ..placeholder()
        }
    }

    fn project() -> Project {
        Project {
            id: "x".to_owned(),
            resource: "sensity_clothes".to_owned(),
            category: String::new(),
            target: ClothingTarget::Legacy,
            description: String::new(),
            options: ProjectOptions::default(),
            packs: vec![Pack {
                id: "p".to_owned(),
                name: "c_rivtech".to_owned(),
                mode: PackMode::Addon,
                replace_target: None,
                gen9_locks: Vec::new(),
                auto_split: false,
                kept_suites: Vec::new(),
            }],
            items: vec![
                garment("a", "Red hoodie", Slot::Jbib),
                garment("b", "Blue jeans", Slot::Lowr),
                garment("c", "Red cap", Slot::PHead),
            ],
            duplicate_exclusions: Vec::new(),
            formats: None,
            rules: RuleSettings::default(),
        }
    }

    fn found(query: &str) -> Vec<String> {
        hits(&project(), &words(query))
            .into_iter()
            .map(|hit| hit.item_id)
            .collect()
    }

    #[test]
    fn every_word_must_match_somewhere() {
        assert_eq!(found("red"), ["a", "c"]);
        assert_eq!(found("RED jbib"), ["a"]);
        assert_eq!(found("winter rivtech jeans"), ["b"]);
        assert_eq!(found("red jeans"), Vec::<String>::new());
        assert_eq!(found(""), Vec::<String>::new());
    }

    #[test]
    fn a_number_finds_the_garment_at_that_place() {
        assert_eq!(found("jbib 0"), ["a"]);
        assert_eq!(found("lowr 1"), Vec::<String>::new());
    }
}
