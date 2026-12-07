//! Taking unused embedded textures out of real models: how many `or-io` writes again. Skipped
//! unless `OBSERVER_CLOTHING_RESOURCE` names a resource's folder.

use std::path::{Path, PathBuf};

use observer_clothing::facts::{self, FileKind};
use observer_clothing::models::{ModelError, drop_unused_embedded};
use observer_domain::clothing::AssetFacts;

fn details(bytes: &[u8]) -> Vec<observer_domain::clothing::DrawableFacts> {
    match facts::read(FileKind::Model, bytes) {
        AssetFacts::Model {
            details: Some(details),
            ..
        } => details,
        other => panic!("{other:?}"),
    }
}

fn files(folder: &Path, found: &mut Vec<PathBuf>, most: usize) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if found.len() >= most {
            return;
        }
        let path = entry.path();
        if path.is_dir() {
            files(&path, found, most);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ydd"))
        {
            found.push(path);
        }
    }
}

#[test]
fn unused_embedded_textures_come_out_of_real_models() {
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut models, 300);
    let (mut cleaned, mut removed, mut nothing, mut unreadable, mut unwritable, mut saved) =
        (0, 0, 0, 0, 0, 0_i64);
    let mut reasons = std::collections::BTreeMap::<String, usize>::new();
    for path in &models {
        let bytes = std::fs::read(path).expect("it reads");
        match drop_unused_embedded(&bytes) {
            Ok((out, count)) => {
                let (before, after) = (details(&bytes), details(&out));
                assert_eq!(before.len(), after.len());
                for (old, new) in before.iter().zip(&after) {
                    assert_eq!(old.shaders, new.shaders, "{}", path.display());
                    assert_eq!(old.used, new.used, "the bindings stay: {}", path.display());
                    assert_eq!(old.lods, new.lods);
                    assert!(
                        new.embedded
                            .iter()
                            .all(|name| new.used.iter().any(|used| used.eq_ignore_ascii_case(name))),
                        "nothing unused is left: {}",
                        path.display()
                    );
                }
                cleaned += 1;
                removed += count;
                saved += i64::try_from(bytes.len()).unwrap() - i64::try_from(out.len()).unwrap();
            }
            Err(ModelError::NothingToDo) => nothing += 1,
            Err(ModelError::Unreadable(_)) => unreadable += 1,
            Err(ModelError::Unwritable(reason)) => {
                unwritable += 1;
                *reasons.entry(reason.chars().take(90).collect()).or_default() += 1;
            }
        }
    }
    eprintln!(
        "{} models: {cleaned} cleaned ({removed} textures, {saved} bytes less), {nothing} with nothing to take, {unreadable} unreadable, {unwritable} not written again: {reasons:?}",
        models.len()
    );
    assert!(cleaned > 0);
}

/// Every model of the resource: how many `or-io` writes again as they are, how many once the
/// unused embedded textures are out, and why the rest are refused.
#[test]
#[ignore = "reads every model of a resource: minutes"]
fn every_real_model_written_again() {
    use or_io::decl::File as _;
    use or_io::gta5::{GtaDrawable, PgDictionary};
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut models, usize::MAX);
    let (mut unreadable, mut as_they_are, mut once_cleaned) = (0, 0, 0);
    let mut refused = std::collections::BTreeMap::<String, usize>::new();
    for path in &models {
        let bytes = std::fs::read(path).expect("it reads");
        let Ok(dictionary) = PgDictionary::<GtaDrawable>::from_bytes(&bytes) else {
            unreadable += 1;
            continue;
        };
        match observer_clothing::models::write(&dictionary) {
            Ok(_) => as_they_are += 1,
            Err(error) => {
                if drop_unused_embedded(&bytes).is_ok() {
                    once_cleaned += 1;
                } else {
                    let reason: String = error.to_string().chars().take(80).collect();
                    *refused.entry(reason).or_default() += 1;
                }
            }
        }
    }
    eprintln!(
        "{} models: {unreadable} unreadable, {as_they_are} written again as they are, {once_cleaned} once their unused embedded textures are out, refused: {refused:#?}",
        models.len()
    );
}
