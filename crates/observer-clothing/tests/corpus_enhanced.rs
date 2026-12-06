//! Whether `or-io` turns a real resource's Legacy files into Enhanced ones: each `.ydd` and `.ytd`
//! retargeted to Gen9 with no shader database (a server holds no game), and what each loses.
//! Skipped unless `OBSERVER_CLOTHING_RESOURCE` names the resource's folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use or_io::gta5::retarget::retarget_file;
use or_io::gta5::shaders::shader_defs::ParamRemap;

fn files(folder: &Path, extension: &str, found: &mut Vec<PathBuf>, most: usize) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if found.len() >= most {
            return;
        }
        let path = entry.path();
        if path.is_dir() {
            files(&path, extension, found, most);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        {
            found.push(path);
        }
    }
}

#[test]
fn legacy_files_retarget_to_enhanced_with_what_they_lose() {
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let stream = Path::new(&resource).join("stream");
    let remap = ParamRemap::default();
    for extension in ["ytd", "ydd"] {
        let mut found = Vec::new();
        files(&stream, extension, &mut found, 300);
        let (mut converted, mut lossless) = (0, 0);
        let mut refusals: BTreeMap<String, usize> = BTreeMap::new();
        let mut losses: BTreeMap<String, usize> = BTreeMap::new();
        for path in &found {
            let bytes = std::fs::read(path).expect("it reads");
            match retarget_file(&path.to_string_lossy(), &bytes, &remap) {
                Ok(retargeted) => {
                    converted += 1;
                    let report = retargeted.report.to_string();
                    if report.is_empty() {
                        lossless += 1;
                    }
                    for loss in report.split("; ").filter(|loss| !loss.is_empty()) {
                        let kind: String = loss.chars().take(70).collect();
                        *losses.entry(kind).or_default() += 1;
                    }
                }
                Err(error) => {
                    let kind: String = error.to_string().chars().take(90).collect();
                    *refusals.entry(kind).or_default() += 1;
                }
            }
        }
        println!(
            "{extension}: {} files, {converted} converted, {lossless} with nothing lost",
            found.len()
        );
        for (kind, count) in refusals.iter().take(6) {
            println!("  refused {count} × {kind}");
        }
        for (kind, count) in losses.iter().take(8) {
            println!("  lost {count} × {kind}");
        }
    }
}
