//! A resource Vestium built, reopened and planned again: every file the plan writes must be the
//! one Vestium wrote. Skipped unless `OBSERVER_CLOTHING_RESOURCE` names the resource's folder.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use observer_clothing::output::{self, Options};
use observer_clothing::reopen::{Assets, reopen};
use observer_clothing::{formats, plan, rules, ymt};
use observer_domain::clothing::{ProjectOptions, Severity};

/// Names each file by its path in the resource, so that a planned copy can be traced to its source.
struct ByPath(PathBuf);

impl Assets for ByPath {
    fn add(&mut self, path: &Path) -> std::io::Result<String> {
        let relative = path.strip_prefix(&self.0).map_err(std::io::Error::other)?;
        Ok(relative.to_string_lossy().replace('\\', "/"))
    }
}

fn files(folder: &Path, root: &Path, found: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(folder).expect("the folder reads").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, root, found);
        } else {
            found.insert(
                path.strip_prefix(root)
                    .expect("inside")
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
}

#[test]
fn a_resource_vestium_built_plans_again_to_the_same_files() {
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let root = PathBuf::from(&resource);
    let name = root
        .file_name()
        .expect("a folder name")
        .to_string_lossy()
        .into_owned();
    let mut counter = 0_u64;
    let mut next_id = || {
        counter += 1;
        format!("id{counter}")
    };
    let reopened = reopen(
        &root,
        &name,
        ProjectOptions::default(),
        &mut ByPath(root.clone()),
        &mut next_id,
    )
    .expect("it reopens");
    assert!(
        reopened.unresolved.is_empty(),
        "unresolved: {:?}",
        &reopened.unresolved[..reopened.unresolved.len().min(5)]
    );
    let aside = reopened
        .project
        .items
        .iter()
        .filter(|item| item.set_aside.is_some())
        .count();
    assert_eq!(aside, 0, "garments set aside");

    let issues = rules::check(&reopened.project, &|_| None);
    assert!(
        rules::buildable(&issues),
        "{:?}",
        issues
            .iter()
            .filter(|i| rules::severity(i) == Severity::Error)
            .take(5)
            .collect::<Vec<_>>()
    );

    let plan = plan::plan(&reopened.project);
    let mut differing = Vec::new();
    for (file, content) in output::text_files(&plan, Options::default(), &[]) {
        let original = std::fs::read_to_string(root.join(&file)).unwrap_or_default();
        if original != content {
            let line = original.lines().zip(content.lines()).position(|(a, b)| a != b);
            differing.push(format!("{file} (first different line: {line:?})"));
            std::fs::write(std::env::temp_dir().join(format!("parity-{file}")), &content).expect("written");
        }
    }
    assert!(differing.is_empty(), "files that differ: {differing:#?}");

    formats_render_what_vestium_wrote(&root, &plan);

    let mut planned = BTreeSet::new();
    for gender in &plan.genders {
        for copy in &gender.stream {
            assert_eq!(copy.asset, format!("stream/{}", copy.target), "a garment moved");
            planned.insert(format!("stream/{}", copy.target));
        }
        planned.extend(gender.stubs.iter().map(|stub| format!("stream/{stub}")));
        planned.insert(format!("stream/{}", gender.ymt_file));
        if let Some(creature) = &gender.creature {
            planned.insert(format!("stream/creaturemetadata/{}", creature.file));
        }
    }
    let mut streamed = BTreeSet::new();
    files(&root.join("stream"), &root, &mut streamed);
    let missing: Vec<_> = streamed.difference(&planned).take(10).collect();
    let extra: Vec<_> = planned.difference(&streamed).take(10).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "streamed but not planned: {missing:?}; planned but not streamed: {extra:?}"
    );

    ymts_hold_what_vestium_wrote(&root, &plan);
}

/// The two formats every project starts with render what Vestium wrote, and the hidden places'
/// table is the one Sensity keeps in `Default.lua` when `OBSERVER_CLOTHING_DEFAULT_LUA` names it.
fn formats_render_what_vestium_wrote(root: &Path, plan: &plan::BuildPlan) {
    // The two formats every project starts with render what Vestium wrote.
    let context = formats::context(plan);
    for format in formats::defaults() {
        let rendered = formats::render(&format, &context).expect("it renders");
        let original = std::fs::read_to_string(root.join(&format.file)).expect("Vestium wrote it");
        if rendered != original {
            std::fs::write(
                std::env::temp_dir().join(format!("format-{}", format.file)),
                &rendered,
            )
            .expect("written");
        }
        assert!(
            rendered == original,
            "the {} format differs from Vestium's",
            format.file
        );
    }
    // And the hidden places' table is the one Sensity keeps in Default.lua.
    if let Ok(default_lua) = std::env::var("OBSERVER_CLOTHING_DEFAULT_LUA") {
        let kept = std::fs::read_to_string(default_lua)
            .expect("it reads")
            .replace("\r\n", "\n");
        let start = kept
            .find("CLOTHES_DUMMY_INDEX_COLLECTION = {")
            .expect("the table");
        let table = &kept[start..];
        let table = &table[..=table.find("\n}\n").expect("its end") + 1];
        let rendered = formats::render(&formats::defaults()[0], &context).expect("it renders");
        let generated = &rendered[rendered.find("local generated = {").expect("the table")..];
        let generated = &generated[..=generated.find("\n}\n").expect("its end") + 1];
        assert_eq!(
            generated.trim_start_matches("local generated = "),
            table.trim_start_matches("CLOTHES_DUMMY_INDEX_COLLECTION = "),
        );
    }
}

/// Each YMT the plan writes holds, once read back, what Vestium's held.
fn ymts_hold_what_vestium_wrote(root: &Path, plan: &plan::BuildPlan) {
    for gender in &plan.genders {
        let bytes = std::fs::read(root.join("stream").join(&gender.ymt_file)).expect("the YMT reads");
        let original = ymt::read_variation(&bytes).expect("it parses");
        let built = ymt::summarize(&ymt::variation(gender).expect("it builds"));
        assert_eq!(built, original, "{}", gender.ymt_file);
        let written = ymt::variation_bytes(gender).expect("it writes");
        assert_eq!(
            ymt::read_variation(&written).expect("it reads back"),
            original,
            "{} as written",
            gender.ymt_file
        );
        if let Some(creature) = &gender.creature {
            let path = root.join("stream/creaturemetadata").join(&creature.file);
            let original = ymt::read_creature(&std::fs::read(path).expect("it reads")).expect("it parses");
            let written = ymt::read_creature(&ymt::creature_bytes(creature).expect("it writes"))
                .expect("it reads back");
            assert_eq!(
                (&written.feet, &written.head_props),
                (&original.feet, &original.head_props),
                "{}",
                creature.file
            );
        }
    }
}
