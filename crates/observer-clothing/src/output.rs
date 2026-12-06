//! The files of a built resource, from its plan: the text files at its root, as Vestium writes
//! them, and the YMTs and empty drawables under `stream/`.

use crate::plan::BuildPlan;
use crate::ymt::{self, YmtError};
use crate::{alternates, dump, hidden, metas};

pub const MANIFEST: &str = "fxmanifest.lua";
pub const DUMP: &str = "clothes_dump.json";
pub const LUA: &str = "clothes.lua";
pub const GEN9_RESERVED: &str = "gen9_reserved.json";
pub const HIDDEN_INDEXES: &str = "clothes_hidden_indexes.lua";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    pub skip_alternate_variations: bool,
}

/// The text files at the resource's root, by name, in the order Vestium writes them. `scripts`
/// are the lines the manifest ends with.
pub fn text_files(plan: &BuildPlan, options: Options, scripts: &[&str]) -> Vec<(String, String)> {
    let alternates = if options.skip_alternate_variations {
        None
    } else {
        alternates::alternate_variations(&plan.genders)
    };
    let first_person = metas::first_person_alternates(&plan.genders);
    let mut files = vec![
        (
            MANIFEST.to_owned(),
            metas::fxmanifest(
                &plan.genders,
                alternates.is_some(),
                first_person.is_some(),
                scripts,
            ),
        ),
        (DUMP.to_owned(), dump::clothes_dump(plan)),
        (LUA.to_owned(), dump::clothes_lua(plan)),
    ];
    if let Some(text) = alternates {
        files.push((metas::ALTERNATE_VARIATIONS.to_owned(), text));
    }
    if let Some(text) = first_person {
        files.push((metas::FIRST_PERSON_ALTERNATES.to_owned(), text));
    }
    if let Some(text) = dump::gen9_reserved(plan) {
        files.push((GEN9_RESERVED.to_owned(), text));
    }
    files.push((
        HIDDEN_INDEXES.to_owned(),
        hidden::render_lua(&hidden::hidden_indexes(&plan.genders), &plan.resource),
    ));
    for gender in &plan.genders {
        if let Some((name, content)) = &gender.shop_meta {
            files.push((name.clone(), content.clone()));
        }
    }
    files
}

/// The YMTs under `stream/`, by their path there.
pub fn ymt_files(plan: &BuildPlan) -> Result<Vec<(String, Vec<u8>)>, YmtError> {
    let mut files = Vec::new();
    for gender in &plan.genders {
        files.push((gender.ymt_file.clone(), ymt::variation_bytes(gender)?));
        if let Some(creature) = &gender.creature {
            files.push((
                format!("creaturemetadata/{}", creature.file),
                ymt::creature_bytes(creature)?,
            ));
        }
    }
    Ok(files)
}
