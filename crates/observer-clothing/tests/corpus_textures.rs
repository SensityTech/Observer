//! Vestium's optimiser and image import on real textures: every `.ytd` comes out readable, its
//! sides powers of two with mips. Skipped unless `OBSERVER_CLOTHING_RESOURCE` names a resource's
//! folder.

use std::path::{Path, PathBuf};

use observer_clothing::preview;
use observer_clothing::textures::{image_to_ytd, optimise_ytd};
use observer_domain::clothing::TextureOptimise;
use or_io::gta5::texture_listing::Listing;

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
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ytd"))
        {
            found.push(path);
        }
    }
}

#[test]
fn real_textures_are_optimised_and_imported_back() {
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let mut textures = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut textures, 50);
    let (mut optimised, mut imported, mut before, mut after) = (0, 0, 0_u64, 0_u64);
    let mut refused = Vec::new();
    for path in &textures {
        let bytes = std::fs::read(path).expect("it reads");
        match optimise_ytd(&bytes, &TextureOptimise::default()) {
            Ok((out, made)) => {
                let listing = Listing::from_bytes(&out).expect("the optimised .ytd reads");
                assert_eq!(listing.textures().len(), made.len());
                for texture in &made {
                    assert!(texture.width.is_power_of_two() && texture.height.is_power_of_two());
                    assert!(texture.mips > 1 || texture.width.min(texture.height) < 8);
                }
                before += bytes.len() as u64;
                after += out.len() as u64;
                optimised += 1;
            }
            Err(error) => refused.push(format!("{}: {error}", path.display())),
        }
        if let Ok(png) = preview::texture_png(&bytes, 4096)
            && image_to_ytd("t.png", &png, "t").is_ok()
        {
            imported += 1;
        }
    }
    eprintln!(
        "{} textures: {optimised} optimised ({before} → {after} bytes), {imported} imported back from PNG; refused {refused:?}",
        textures.len()
    );
    assert!(optimised * 10 >= textures.len() * 9);
    assert!(imported * 10 >= textures.len() * 9);
}
