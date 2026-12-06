//! Every YDD, YTD and YMT of a real clothing resource, read and written back by `or-io`. Skipped
//! unless `OBSERVER_CLOTHING_CORPUS` names the resource's folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use observer_clothing::roundtrip::{Kind, roundtrip};

fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else {
            found.push(path);
        }
    }
}

fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "ydd" => Some(Kind::Drawables),
        "ytd" => Some(Kind::Textures),
        "ymt" if name.starts_with("mp_creaturemetadata_") => Some(Kind::CreatureMetadata),
        "ymt" => Some(Kind::Variation),
        _ => None,
    }
}

#[derive(Default, Debug)]
struct Tally {
    files: usize,
    identical: usize,
    same_content: usize,
    stable: usize,
    failed: Vec<String>,
    reasons: BTreeMap<String, usize>,
}

#[test]
fn every_file_of_a_real_resource_reads_back_to_what_it_held() {
    let Ok(corpus) = std::env::var("OBSERVER_CLOTHING_CORPUS") else {
        return;
    };
    // `ydd,ymt` reads only those: the textures take half an hour.
    let only = std::env::var("OBSERVER_CLOTHING_CORPUS_ONLY").ok();
    let mut found = Vec::new();
    files(Path::new(&corpus), &mut found);
    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    for path in found {
        let Some(kind) = kind_of(&path) else { continue };
        let ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if only
            .as_deref()
            .is_some_and(|only| !only.split(',').any(|wanted| wanted == ext))
        {
            continue;
        }
        let tally = tallies.entry(format!("{kind:?}")).or_default();
        tally.files += 1;
        let bytes = std::fs::read(&path).expect("the corpus reads");
        match roundtrip(kind, &bytes) {
            Ok(outcome) => {
                tally.identical += usize::from(outcome.identical);
                tally.same_content += usize::from(outcome.same_content);
                tally.stable += usize::from(outcome.stable);
                if !outcome.same_content {
                    tally.failed.push(format!("{}: other content", path.display()));
                }
            }
            Err(error) => {
                let reason: String = error
                    .to_string()
                    .split(' ')
                    .map(|word| if word.contains("0x") { "0x…" } else { word })
                    .collect::<Vec<_>>()
                    .join(" ");
                *tally.reasons.entry(reason).or_default() += 1;
                tally.failed.push(format!("{}: {error}", path.display()));
            }
        }
    }
    for (kind, tally) in &tallies {
        println!(
            "{kind}: {} files, {} identical, {} same content, {} stable",
            tally.files, tally.identical, tally.same_content, tally.stable
        );
        println!("  {} not read back", tally.failed.len());
        for (reason, count) in &tally.reasons {
            println!("  {count} × {reason}");
        }
        for line in tally
            .failed
            .iter()
            .filter(|line| !line.ends_with("other content"))
            .take(20)
        {
            println!("  {line}");
        }
    }
    assert!(
        tallies.values().all(|t| t.failed.is_empty()),
        "some files did not read back"
    );
}
