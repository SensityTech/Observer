//! Clips of real `.ycd` files played on a real ped's skeleton, as glTF animations. Skipped unless
//! `OBSERVER_PED_YFT` names a ped's `.yft` and `OBSERVER_CLIPS` a folder of `.ycd`; the first clip
//! drawn goes to `OBSERVER_ANIMATION_OUT` when it is set.

use std::path::{Path, PathBuf};

use observer_clothing::animation;
use or_interchange::gltf::{self, Container};
use or_interchange::{ExtractOptions, LodSelection};

fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ycd"))
        {
            found.push(path);
        }
    }
}

#[test]
#[ignore = "reads every clip of a folder: minutes"]
fn real_clips_play_on_a_real_ped() {
    let (Ok(ped), Ok(clips)) = (std::env::var("OBSERVER_PED_YFT"), std::env::var("OBSERVER_CLIPS")) else {
        return;
    };
    let yft = std::fs::read(&ped).expect("the ped reads");
    let skeleton = animation::skeleton(&yft).expect("the ped carries a skeleton");
    let options = ExtractOptions {
        lods: LodSelection::Highest,
        textures: true,
    };
    let body = or_interchange::export_scene("ped.yft", &yft, "ped", None, &options).expect("the ped exports");
    let glb = gltf::write(&body.scene, "ped", Container::Glb).primary;
    let mut dictionaries = Vec::new();
    files(Path::new(&clips), &mut dictionaries);
    let (mut read, mut unreadable, mut clips_seen, mut drawn, mut most_bound) = (0, 0, 0, 0, 0);
    let mut longest: Option<(f32, Vec<u8>, String)> = None;
    let mut refused = std::collections::BTreeMap::<String, usize>::new();
    let mut shares = [0_usize; 5];
    let started = std::time::Instant::now();
    for path in &dictionaries {
        let Ok(ycd) = std::fs::read(path) else { continue };
        let Ok(found) = animation::clips(&skeleton, &ycd) else {
            unreadable += 1;
            continue;
        };
        read += 1;
        for clip in found {
            clips_seen += 1;
            let quarter = [0.25, 0.5, 0.75, 1.0]
                .iter()
                .filter(|step| clip.bound >= **step)
                .count();
            shares[quarter] += 1;
            most_bound += usize::from(clip.bound >= 0.9);
            match animation::animated_glb(&glb, &skeleton, &ycd, &clip.name) {
                Ok(out) => {
                    if longest
                        .as_ref()
                        .is_none_or(|(seconds, ..)| clip.seconds > *seconds)
                    {
                        longest = Some((clip.seconds, out, format!("{} ({})", clip.name, path.display())));
                    }
                    drawn += 1;
                }
                Err(error) => *refused.entry(error.to_string()).or_default() += 1,
            }
        }
    }
    if let (Some((seconds, out, name)), Ok(target)) = (longest, std::env::var("OBSERVER_ANIMATION_OUT")) {
        std::fs::write(&target, &out).expect("it writes");
        eprintln!("wrote {name}, {seconds:.1} s, to {target}");
    }
    eprintln!(
        "{} dictionaries: {read} read, {unreadable} unreadable; {clips_seen} clips, {drawn} drawn, {most_bound} with 90 % of their bones on the ped; bound shares by quarter {shares:?}; refused {refused:#?}; {:.1} s",
        dictionaries.len(),
        started.elapsed().as_secs_f32()
    );
    assert!(read == 0 || drawn > 0);
}
