//! Vestium's checks of a model on real garments: the shaders resolve to the ped's, and the levels
//! of detail, skins and samplers read as CodeWalker reads them. Skipped unless
//! `OBSERVER_CLOTHING_RESOURCE` names a resource's folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use observer_clothing::facts::{self, FileKind};
use observer_domain::clothing::AssetFacts;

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
fn real_models_name_ped_shaders_and_bind_their_samplers() {
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), &mut models, 300);
    let mut shaders: BTreeMap<String, usize> = BTreeMap::new();
    let (mut drawables, mut skinned, mut diffuse, mut with_lods) = (0, 0, 0, 0);
    let (mut no_normal, mut no_spec, mut same_poly, mut unused) = (0, 0, 0, 0);
    for model in &models {
        let bytes = std::fs::read(model).expect("it reads");
        let AssetFacts::Model {
            details: Some(details),
            ..
        } = facts::read(FileKind::Model, &bytes)
        else {
            continue;
        };
        for drawable in details {
            drawables += 1;
            skinned += usize::from(drawable.skinned);
            diffuse += usize::from(drawable.diffuse_sampler);
            with_lods += usize::from(drawable.lods.iter().skip(1).any(Option::is_some));
            assert_eq!(
                drawable.vertices.iter().map(Option::is_some).collect::<Vec<_>>(),
                drawable.lods.iter().map(Option::is_some).collect::<Vec<_>>(),
                "a level has vertices where it has triangles"
            );
            if drawables == 1 {
                eprintln!(
                    "first drawable: triangles {:?}, vertices {:?}",
                    drawable.lods, drawable.vertices
                );
            }
            no_normal += usize::from(!drawable.normal_sampler);
            no_spec += usize::from(!drawable.spec_sampler);
            same_poly += usize::from(
                drawable.lods[0]
                    .is_some_and(|high| drawable.lods.iter().skip(1).any(|level| *level == Some(high))),
            );
            unused += drawable
                .embedded
                .iter()
                .filter(|texture| {
                    !drawable
                        .used
                        .iter()
                        .any(|used| used.eq_ignore_ascii_case(texture))
                })
                .count();
            for shader in drawable.shaders {
                *shaders.entry(shader).or_default() += 1;
            }
        }
    }
    eprintln!(
        "{} models, {drawables} drawables: {skinned} skinned, {diffuse} with a diffuse sampler, {with_lods} with lower levels, {no_normal} without normal, {no_spec} without spec, {same_poly} with a level as heavy as the high, {unused} embedded unused; shaders {shaders:?}",
        models.len()
    );
    let ped: usize = shaders
        .iter()
        .filter(|(name, _)| name.starts_with("ped"))
        .map(|(_, count)| count)
        .sum();
    let all: usize = shaders.values().sum();
    assert!(drawables > 0);
    assert!(ped * 10 >= all * 9, "most shaders of real garments are the ped's");
    assert!(skinned * 10 >= drawables * 9, "most real garments are skinned");
    assert!(
        diffuse * 10 >= drawables * 9,
        "most real garments bind a diffuse sampler"
    );
}
