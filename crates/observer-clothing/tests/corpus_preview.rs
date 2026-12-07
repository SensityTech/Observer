//! What the panel draws of real garments: models as binary glTF and textures as PNG. Skipped unless
//! `OBSERVER_CLOTHING_RESOURCE` names a resource's folder.

use std::path::{Path, PathBuf};

use observer_clothing::preview;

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
fn real_models_and_textures_come_out_as_gltf_and_png() {
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let stream = Path::new(&resource).join("stream");
    let (mut models, mut textures) = (Vec::new(), Vec::new());
    files(&stream, "ydd", &mut models, 40);
    files(&stream, "ytd", &mut textures, 40);
    let mut drawn = 0;
    for model in &models {
        let bytes = std::fs::read(model).expect("it reads");
        if let Ok(glb) = preview::model_glb(&bytes, false) {
            assert_eq!(&glb[..4], b"glTF", "{}", model.display());
            drawn += 1;
        }
    }
    println!("{drawn} of {} models drawn", models.len());
    assert!(drawn * 2 > models.len(), "most models are drawn");
    for texture in &textures {
        let bytes = std::fs::read(texture).expect("it reads");
        let png = preview::texture_png(&bytes, preview::THUMBNAIL).expect("it decodes");
        assert_eq!(&png[1..4], b"PNG", "{}", texture.display());
    }
}

/// A real garment on a ped's skeleton: skinned, its diffuse texture on it. The skeleton is made up
/// here, since no ped ships with the project; each bone at the origin.
#[test]
fn a_real_garment_is_skinned_on_a_skeleton_with_its_texture() {
    let Ok(resource) = std::env::var("OBSERVER_CLOTHING_RESOURCE") else {
        return;
    };
    let mut models = Vec::new();
    files(&Path::new(&resource).join("stream"), "ydd", &mut models, 20);
    let bones: Vec<or_interchange::Bone> = (0_usize..256)
        .map(|index| or_interchange::Bone {
            name: format!("bone_{index}"),
            tag: u16::try_from(index).unwrap(),
            parent: index.checked_sub(1),
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        })
        .collect();
    let mut drawn = 0;
    for model in &models {
        let name = model.file_name().unwrap().to_string_lossy().into_owned();
        let Some(stem) = name
            .strip_suffix("_u.ydd")
            .or_else(|| name.strip_suffix("_r.ydd"))
        else {
            continue;
        };
        let Some((head, number)) = stem.rsplit_once('_') else {
            continue;
        };
        let texture = model.with_file_name(format!("{head}_diff_{number}_a_uni.ytd"));
        let Ok(diffuse) = std::fs::read(&texture) else {
            continue;
        };
        let bytes = std::fs::read(model).unwrap();
        let part = preview::Part {
            name: "garment",
            model: &bytes,
            diffuse: Some(&diffuse),
        };
        let Ok(glb) = preview::dressed_glb(&bones, &[part]) else {
            continue;
        };
        let json = String::from_utf8_lossy(
            &glb[20..20 + usize::try_from(u32::from_le_bytes(glb[12..16].try_into().unwrap())).unwrap()],
        )
        .into_owned();
        assert!(json.contains("\"skins\""), "{name} is skinned");
        assert!(json.contains("garment_diffuse"), "{name} carries its texture");
        drawn += 1;
    }
    eprintln!("{drawn} garments dressed on a skeleton");
    assert!(drawn > 0);
}
