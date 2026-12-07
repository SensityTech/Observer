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
    let mut keyed_alike = 0;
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
            Err(ModelError::NothingToDo | ModelError::NoTexture(_) | ModelError::NoLevel(_)) => nothing += 1,
            Err(ModelError::KeyedAlike) => keyed_alike += 1,
            Err(ModelError::Unreadable(_)) => unreadable += 1,
            Err(ModelError::Unwritable(reason)) => {
                unwritable += 1;
                *reasons.entry(reason.chars().take(90).collect()).or_default() += 1;
            }
        }
    }
    eprintln!(
        "{} models: {cleaned} cleaned ({removed} textures, {saved} bytes less), {nothing} with nothing to take, {keyed_alike} keying embedded textures alike, {unreadable} unreadable, {unwritable} not written again: {reasons:?}",
        models.len()
    );
    assert!(cleaned + nothing + keyed_alike > 0);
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

/// Vestium's changes without Blender on real models: each read back as asked, the rest kept.
#[test]
fn real_models_take_lod_distances_and_their_embedded_textures_change() {
    use observer_clothing::models::{ModelChange, change};
    use or_io::decl::File as _;
    use or_io::gta5::{GtaDrawable, PgDictionary};
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut models, 200);
    let (mut lods, mut deleted, mut renamed, mut replaced) = (0, 0, 0, 0);
    let mut refused = std::collections::BTreeMap::<String, usize>::new();
    for path in &models {
        let bytes = std::fs::read(path).expect("it reads");
        let out = match change(&bytes, &ModelChange::LodDistances([5.0, 15.0, 40.0, 90.0])) {
            Ok(out) => out,
            Err(error) => {
                *refused
                    .entry(error.to_string().chars().take(90).collect())
                    .or_default() += 1;
                continue;
            }
        };
        let read = PgDictionary::<GtaDrawable>::from_bytes(&out).unwrap();
        for drawable in read.entries.iter().flatten() {
            assert_eq!(drawable.lod_group.lod_distances, [5.0, 15.0, 40.0, 90.0]);
        }
        assert_eq!(details(&bytes).len(), details(&out).len());
        lods += 1;

        let before = details(&bytes);
        let Some(name) = before
            .iter()
            .find_map(|drawable| drawable.embedded.first())
            .cloned()
        else {
            continue;
        };
        if let Ok(out) = change(&bytes, &ModelChange::DeleteEmbedded(name.clone())) {
            assert!(
                details(&out)
                    .iter()
                    .all(|drawable| !drawable.embedded.contains(&name))
            );
            deleted += 1;
        }
        if let Ok(out) = change(
            &bytes,
            &ModelChange::RenameEmbedded {
                from: name.clone(),
                to: "observer_renamed".to_owned(),
            },
        ) {
            let after = details(&out);
            assert!(
                after
                    .iter()
                    .any(|drawable| drawable.embedded.iter().any(|held| held == "observer_renamed"))
            );
            let bound_before = before
                .iter()
                .any(|drawable| drawable.used.iter().any(|used| used.eq_ignore_ascii_case(&name)));
            let bound_after = after
                .iter()
                .any(|drawable| drawable.used.iter().any(|used| used == "observer_renamed"));
            assert_eq!(
                bound_before,
                bound_after,
                "the shaders that bound it bind it again: {}",
                path.display()
            );
            renamed += 1;
        }
        let image = or_io::codec::texture::RgbaImage {
            width: 64,
            height: 64,
            data: vec![180; 64 * 64 * 4],
            is_srgb: true,
        };
        if change(&bytes, &ModelChange::ReplaceEmbedded { name, image }).is_ok() {
            replaced += 1;
        }
    }
    eprintln!(
        "{} models: lod distances on {lods}, an embedded texture deleted on {deleted}, renamed on {renamed}, replaced on {replaced}; refused {refused:#?}",
        models.len()
    );
    assert!(lods > 0);
}

/// The textures a model's shaders bind as `or-io` reads them, against what Vestium's CodeWalker
/// read of the same file, by its digest in Vestium's `cache/meta.json` (`VESTIUM_META`): a model
/// keying several embedded textures 0 binds one of them by pointer, which `or-io` reads as the
/// first.
#[test]
#[ignore = "reads every model of a resource: minutes"]
fn bindings_match_what_codewalker_read() {
    use observer_clothing::facts::{self, FileKind};
    use observer_domain::clothing::AssetFacts;
    let (Ok(resource), Ok(meta)) = (
        std::env::var("OBSERVER_CLOTHING_RESOURCE"),
        std::env::var("VESTIUM_META"),
    ) else {
        return;
    };
    let meta: serde_json::Value = serde_json::from_slice(&std::fs::read(meta).unwrap()).unwrap();
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut models, usize::MAX);
    let (mut compared, mut agree, mut keyed_alike, mut keyed_alike_agree) = (0, 0, 0, 0);
    let (mut by_pointer, mut by_pointer_alike) = (0, 0);
    let mut differ = Vec::new();
    for path in &models {
        let bytes = std::fs::read(path).unwrap();
        let digest = observer_clothing::store::digest_of(&bytes);
        let Some(theirs) = meta["entries"][&digest]["drawables"].as_array() else {
            continue;
        };
        let AssetFacts::Model {
            details: Some(ours), ..
        } = facts::read(FileKind::Model, &bytes)
        else {
            continue;
        };
        let alike = ours.iter().any(|drawable| drawable.keyed_alike == Some(true));
        let pointed = observer_clothing::bindings::of(&bytes).unwrap_or_default();
        for (at, (drawable, theirs)) in ours.iter().zip(theirs).enumerate() {
            let Some(names) = theirs["usedTextureNames"].as_array() else {
                continue;
            };
            let embedded: Vec<String> = drawable.embedded.iter().map(|name| name.to_lowercase()).collect();
            let theirs: std::collections::BTreeSet<String> = names
                .iter()
                .filter_map(|name| name.as_str())
                .map(str::to_lowercase)
                .filter(|name| embedded.contains(name))
                .collect();
            let ours: std::collections::BTreeSet<String> = drawable
                .used
                .iter()
                .map(|name| name.to_lowercase())
                .filter(|name| embedded.contains(name))
                .collect();
            let read: std::collections::BTreeSet<String> = pointed
                .get(at)
                .map(|bindings| bindings.bound().iter().map(|name| name.to_lowercase()).collect())
                .unwrap_or_default();
            if read == theirs {
                by_pointer += 1;
                by_pointer_alike += usize::from(alike);
            } else if differ.len() < 5 {
                differ.push(format!(
                    "{} by pointer: {read:?}, CodeWalker {theirs:?}",
                    path.display()
                ));
            }
            compared += 1;
            keyed_alike += usize::from(alike);
            if ours == theirs {
                agree += 1;
                keyed_alike_agree += usize::from(alike);
            } else if differ.len() < 5 {
                differ.push(format!(
                    "{}: or-io {ours:?}, CodeWalker {theirs:?}",
                    path.display()
                ));
            }
        }
    }
    eprintln!(
        "{compared} drawables compared: {agree} bind the same embedded textures by code, {by_pointer} by pointer; of {keyed_alike} keying several alike, {keyed_alike_agree} agree by code, {by_pointer_alike} by pointer; first differences: {differ:#?}"
    );
}

/// Every model keying several embedded textures alike written again through the file's pointers:
/// each shader binds, by pointer, the texture it bound before, and the codes are no longer alike.
#[test]
#[ignore = "reads every model of a resource: minutes"]
fn models_keying_textures_alike_are_written_binding_the_same() {
    use observer_clothing::models::{ModelChange, change};
    use or_io::decl::File as _;
    use or_io::gta5::{GtaDrawable, PgDictionary};
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut models, usize::MAX);
    let alike = |bytes: &[u8]| {
        PgDictionary::<GtaDrawable>::from_bytes(bytes).is_ok_and(|dictionary| {
            dictionary
                .entries
                .iter()
                .flatten()
                .any(|drawable| facts::keyed_alike(drawable))
        })
    };
    let (mut tried, mut written) = (0, 0);
    let mut reasons = std::collections::BTreeMap::<String, usize>::new();
    for path in &models {
        let bytes = std::fs::read(path).expect("it reads");
        if !alike(&bytes) {
            continue;
        }
        tried += 1;
        match change(&bytes, &ModelChange::LodDistances([10.0, 20.0, 40.0, 80.0])) {
            Ok(out) => {
                assert!(!alike(&out), "{}", path.display());
                let bound = |bytes: &[u8]| {
                    observer_clothing::bindings::of(bytes)
                        .expect("it reads in place")
                        .iter()
                        .map(|drawable| {
                            drawable
                                .bound()
                                .into_iter()
                                .map(str::to_owned)
                                .collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>()
                };
                assert_eq!(bound(&bytes), bound(&out), "{}", path.display());
                written += 1;
            }
            Err(error) => {
                let reason: String = error.to_string().chars().take(90).collect();
                *reasons.entry(reason).or_default() += 1;
            }
        }
    }
    eprintln!("{tried} models keying embedded textures alike: {written} written again; refused {reasons:#?}");
    assert!(tried == 0 || written > 0);
}

/// Why a model keying embedded textures alike is still refused: each condition the rekeying needs,
/// checked apart.
#[test]
#[ignore = "reads every model of a resource: minutes"]
fn models_keying_textures_alike_that_stay_refused_say_why() {
    use observer_clothing::models::{ModelChange, change};
    use or_io::decl::File as _;
    use or_io::gta5::gen8::EntryData;
    use or_io::gta5::{GtaDrawable, PgDictionary, TextureSlot};
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut models, usize::MAX);
    for path in &models {
        let bytes = std::fs::read(path).expect("it reads");
        let Ok(dictionary) = PgDictionary::<GtaDrawable>::from_bytes(&bytes) else {
            continue;
        };
        if !dictionary
            .entries
            .iter()
            .flatten()
            .any(|drawable| facts::keyed_alike(drawable))
        {
            continue;
        }
        if change(&bytes, &ModelChange::LodDistances([10.0, 20.0, 40.0, 80.0])).is_ok() {
            continue;
        }
        eprintln!("REFUSED {}", path.display());
        let Some(bindings) = observer_clothing::bindings::of(&bytes) else {
            eprintln!("  the pointers do not read in place");
            continue;
        };
        let drawables: Vec<_> = dictionary.entries.iter().flatten().collect();
        eprintln!(
            "  drawables: or-io {}, in place {}",
            drawables.len(),
            bindings.len()
        );
        for (at, (drawable, bound)) in drawables.iter().zip(&bindings).enumerate() {
            if !facts::keyed_alike(drawable) {
                continue;
            }
            let Some(group) = drawable.shader_group.as_deref() else {
                continue;
            };
            let names: Vec<Option<String>> = group
                .texture_dictionary
                .as_deref()
                .map(|textures| {
                    textures
                        .entries
                        .iter()
                        .map(|texture| texture.as_ref().map(|texture| texture.name.clone()))
                        .collect()
                })
                .unwrap_or_default();
            let mut lower: Vec<String> = names
                .iter()
                .flatten()
                .map(|name| name.to_ascii_lowercase())
                .collect();
            let count = lower.len();
            lower.sort();
            lower.dedup();
            eprintln!(
                "  drawable {at}: names agree {}, {} names of which {} distinct, codes {:x?}",
                names == bound.textures,
                count,
                lower.len(),
                group
                    .texture_dictionary
                    .as_deref()
                    .map(|textures| textures.codes.clone())
                    .unwrap_or_default()
            );
            eprintln!("    textures {names:?}");
            for (shader, places) in group.shaders.iter().zip(&bound.shaders) {
                let slots: Vec<String> = shader
                    .entries
                    .iter()
                    .filter_map(|entry| match &entry.data {
                        EntryData::Texture(TextureSlot::Embedded(key)) => {
                            Some(format!("embedded {:x?}", key.key))
                        }
                        EntryData::Texture(TextureSlot::Reference(reference)) => {
                            Some(format!("by name {}", reference.name))
                        }
                        EntryData::Texture(TextureSlot::Unbound) => Some("unbound".to_owned()),
                        EntryData::Float(_) => None,
                    })
                    .collect();
                eprintln!("    shader slots {slots:?}, pointers {places:?}");
            }
        }
    }
}

/// Where a take-over's time goes, on the first files of a resource's stream: the store's copy of
/// each, and the facts read of each.
#[test]
#[ignore = "copies files of a resource: minutes"]
fn a_take_over_s_time_splits_between_the_copy_and_the_facts() {
    fn all(folder: &Path, found: &mut Vec<PathBuf>, most: usize) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if found.len() >= most {
                return;
            }
            let path = entry.path();
            if path.is_dir() {
                all(&path, found, most);
            } else {
                found.push(path);
            }
        }
    }
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let mut found = Vec::new();
    all(&Path::new(&resource).join("stream"), &mut found, 3000);
    let dir = tempfile::tempdir().expect("a folder");
    let store = observer_clothing::store::Store::open(dir.path()).expect("a store");
    let started = std::time::Instant::now();
    let mut bytes_total = 0_u64;
    for path in &found {
        store.add_file(path).expect("it copies");
        bytes_total += std::fs::metadata(path).map_or(0, |meta| meta.len());
    }
    let copied = started.elapsed();
    let started = std::time::Instant::now();
    for path in &found {
        let bytes = std::fs::read(path).expect("it reads");
        let _ = facts::read(FileKind::of_name(&path.to_string_lossy()), &bytes);
    }
    let read = started.elapsed();
    eprintln!(
        "{} files, {} MB: copied with their digests in {copied:.1?}, facts read in {read:.1?}",
        found.len(),
        bytes_total / 1_000_000
    );
}

/// Levels of detail made for real models, as Vestium makes them: each level a drawable lacks, or
/// that copies its high level, at 50, 25 and 10 percent. What was made, how far a surface moved,
/// how long it took, and why the rest was refused. `OBSERVER_CLOTHING_LEVELS_MOST` caps the models.
#[test]
#[ignore = "decimates models of a resource: minutes"]
fn real_models_take_the_levels_of_detail_they_lack() {
    use observer_clothing::levels::{self, Levels};
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let most = std::env::var("OBSERVER_CLOTHING_LEVELS_MOST")
        .ok()
        .and_then(|most| most.parse().ok())
        .unwrap_or(usize::MAX);
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut models, most);
    let (mut changed, mut made, mut skipped, mut high, mut kept) = (0, 0, 0, 0_usize, 0_usize);
    let mut worst = (0.0_f32, String::new());
    let mut errors = Vec::new();
    let mut per_level = [0_usize; 4];
    let mut slowest = (std::time::Duration::ZERO, String::new());
    let mut refused = std::collections::BTreeMap::<String, usize>::new();
    let mut skips = std::collections::BTreeMap::<String, usize>::new();
    let started = std::time::Instant::now();
    for path in &models {
        let bytes = std::fs::read(path).expect("it reads");
        let begun = std::time::Instant::now();
        let outcome = levels::make(&bytes, Levels::Missing);
        let took = begun.elapsed();
        if took > slowest.0 {
            slowest = (took, path.display().to_string());
        }
        match outcome {
            Ok((out, reports)) => {
                changed += 1;
                if let Ok(folder) = std::env::var("OBSERVER_LEVELS_OUT")
                    && changed == 1
                {
                    let folder = Path::new(&folder);
                    let before = observer_clothing::preview::model_glb(&bytes, true).expect("it draws");
                    let after = observer_clothing::preview::model_glb(&out, true).expect("it draws");
                    std::fs::write(folder.join("before.glb"), before).expect("written");
                    std::fs::write(folder.join("after.glb"), after).expect("written");
                    eprintln!("drew {} before and after", path.display());
                }
                for report in &reports {
                    if let Some(why) = &report.skipped {
                        skipped += 1;
                        let key: String = why.chars().take(70).collect();
                        *skips.entry(key).or_default() += 1;
                    } else {
                        made += 1;
                        errors.push(report.error);
                        per_level[report.level.min(3)] += 1;
                        high += report.high_triangles;
                        kept += report.triangles;
                        if report.error > worst.0 {
                            worst = (report.error, path.display().to_string());
                        }
                    }
                }
                let lods: Vec<Vec<Option<u32>>> =
                    details(&out).into_iter().map(|drawable| drawable.lods).collect();
                assert!(
                    lods.iter()
                        .all(|levels| levels.first().copied().flatten().is_some()),
                    "{}",
                    path.display()
                );
            }
            Err(error) => {
                let key: String = error.to_string().chars().take(90).collect();
                *refused.entry(key).or_default() += 1;
            }
        }
    }
    errors.sort_by(f32::total_cmp);
    let at = |per_cent: usize| {
        errors
            .get((errors.len() * per_cent / 100).min(errors.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0.0)
    };
    eprintln!(
        "levels made: medium {}, low {}, very low {}; surface moved, median {:.4} m, 90th {:.4} m, 99th {:.4} m",
        per_level[1],
        per_level[2],
        per_level[3],
        at(50),
        at(90),
        at(99)
    );
    eprintln!(
        "{} models in {:.1?}: {changed} given levels ({made} levels made, {skipped} skipped: {skips:#?}); the levels made keep {kept} of {high} triangles; furthest a surface moved {:.4} m ({}); slowest {:.1?} ({}); refused {refused:#?}",
        models.len(),
        started.elapsed(),
        worst.0,
        worst.1,
        slowest.0,
        slowest.1
    );
}

/// A level of detail made for a real model never draws more triangles than the level above it,
/// even where the decimator cannot cut as far as asked: each model's levels before and after.
#[test]
#[ignore = "decimates models of a resource: minutes"]
fn real_models_levels_made_never_draw_more_than_the_level_above() {
    use observer_clothing::levels::{self, Levels};
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let most = std::env::var("OBSERVER_CLOTHING_LEVELS_MOST")
        .ok()
        .and_then(|most| most.parse().ok())
        .unwrap_or(usize::MAX);
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut models, most);
    let (mut made, mut copied) = (0, 0);
    for path in &models {
        let bytes = std::fs::read(path).expect("it reads");
        let Ok((out, reports)) = levels::make(&bytes, Levels::Missing) else {
            continue;
        };
        let before: Vec<Vec<Option<u32>>> = details(&bytes)
            .into_iter()
            .map(|drawable| drawable.lods)
            .collect();
        let after: Vec<Vec<Option<u32>>> = details(&out).into_iter().map(|drawable| drawable.lods).collect();
        eprintln!(
            "{}: {before:?} -> {after:?}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        for report in reports.iter().filter(|report| report.skipped.is_none()) {
            made += 1;
            copied += usize::from(report.copied_from.is_some());
            let levels = &after[report.drawable];
            let here = levels[report.level].expect("the level made is there");
            let above = (1..report.level).rev().find_map(|above| levels[above]);
            assert!(
                above.is_none_or(|above| here <= above),
                "{}: level {} draws {here} triangles, more than the {above:?} above it",
                path.display(),
                report.level
            );
        }
    }
    eprintln!(
        "{} models, {made} levels made, {copied} of them copies of a lighter level above",
        models.len()
    );
}
