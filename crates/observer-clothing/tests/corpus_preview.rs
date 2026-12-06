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
        if let Ok(glb) = preview::model_glb(&bytes) {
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
