//! The freemode ped the garments are drawn on, from the files of the owner's own game: its `.yft`,
//! whose skeleton every body part and garment skins against, and its body parts with their
//! diffuse textures. Observer ships none of them; they stay under the clothing store's `ped/`.

use std::path::{Path, PathBuf};

use observer_clothing::preview::{self, Part};
use observer_clothing::store::Store;
use observer_domain::audit::AuditAction;
use observer_domain::clothing::{Gender, PedPart, PedView, Slot};
use observer_domain::error::{ApiError, ErrorCode};
use serde_json::json;

use super::uploads::{self, UploadError, UploadRefusal};
use super::{Clothing, new_id};
use crate::audit::Record;
use crate::{Caller, Error};

/// The slots a body is drawn with when the panel names none.
const BODY: [Slot; 6] = [
    Slot::Head,
    Slot::Hair,
    Slot::Uppr,
    Slot::Lowr,
    Slot::Hand,
    Slot::Feet,
];
const SKELETON: &str = "skeleton.yft";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum File {
    Model,
    Diffuse,
}

fn folder(store: &Store, gender: Gender) -> PathBuf {
    store.root().join("ped").join(match gender {
        Gender::Male => "male",
        Gender::Female => "female",
    })
}

fn slot_named(name: &str) -> Option<Slot> {
    Slot::ALL.into_iter().find(|slot| slot.name() == name)
}

/// `uppr_000_r.ydd` and `uppr_diff_000_a_uni.ytd`, by their slot and number.
fn part_of(name: &str) -> Option<(Slot, u16, File)> {
    let name = name.to_ascii_lowercase();
    if let Some(stem) = name.strip_suffix(".ydd") {
        let (rest, skin) = stem.rsplit_once('_')?;
        let (slot, number) = rest.rsplit_once('_')?;
        return (matches!(skin, "u" | "r") && number.len() == 3)
            .then(|| Some((slot_named(slot)?, number.parse().ok()?, File::Model)))
            .flatten();
    }
    let stem = name.strip_suffix(".ytd")?;
    let (rest, kind) = stem.rsplit_once('_')?;
    let (rest, letter) = rest.rsplit_once('_')?;
    let (rest, number) = rest.rsplit_once('_')?;
    let slot = rest.strip_suffix("_diff")?;
    (matches!(kind, "uni" | "whi") && letter == "a" && number.len() == 3)
        .then(|| Some((slot_named(slot)?, number.parse().ok()?, File::Diffuse)))
        .flatten()
}

fn file_name(slot: Slot, number: u16, file: File) -> String {
    match file {
        File::Model => format!("{}_{number:03}.ydd", slot.name()),
        File::Diffuse => format!("{}_diff_{number:03}.ytd", slot.name()),
    }
}

fn unavailable(reason: &str) -> Error {
    ApiError::new(ErrorCode::ClothingPedUnavailable)
        .with("reason", reason)
        .into()
}

fn view(store: &Store, gender: Gender) -> PedView {
    let folder = folder(store, gender);
    let mut parts: Vec<PedPart> = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let (slot, number) = name.strip_suffix(".ydd")?.rsplit_once('_')?;
            let (slot, number) = (slot_named(slot)?, number.parse().ok()?);
            Some(PedPart {
                slot,
                number,
                textured: folder.join(file_name(slot, number, File::Diffuse)).is_file(),
            })
        })
        .collect();
    parts.sort_by_key(|part| (part.slot, part.number));
    PedView {
        gender,
        enabled: store.settings().ped_preview,
        skeleton: folder.join(SKELETON).is_file(),
        parts,
    }
}

/// The skeleton of the ped, once the settings draw on it and its files were sent.
fn skeleton(store: &Store, gender: Gender) -> Result<Vec<preview::Bone>, Error> {
    if !store.settings().ped_preview {
        return Err(unavailable("off"));
    }
    let bytes = std::fs::read(folder(store, gender).join(SKELETON)).map_err(|_| unavailable("missing"))?;
    preview::skeleton_of(&bytes).map_err(|_| unavailable("missing"))
}

fn glb_error(error: &preview::PreviewError) -> Error {
    tracing::warn!(%error, "a ped could not be drawn");
    ApiError::new(ErrorCode::ClothingResourceUnreadable)
        .with("reason", "unreadable")
        .into()
}

fn read(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

impl Clothing {
    pub async fn ped(&self, gender: Gender) -> Result<PedView, Error> {
        self.blocking(move |store| Ok(view(store, gender))).await
    }

    /// The files of an upload as the ped of `gender`: its one `.yft` and its body parts, named as
    /// the game names them; whatever else it holds is left out. They take the place of the ones
    /// sent before.
    pub async fn set_ped(&self, caller: &Caller, gender: Gender, upload_id: &str) -> Result<PedView, Error> {
        let upload_id = upload_id.to_owned();
        let sent = self
            .blocking(move |store| {
                if !store.settings().ped_preview {
                    return Err(unavailable("off"));
                }
                let upload = uploads::Uploads::of(store)
                    .load(&upload_id)
                    .map_err(uploads::to_error)?;
                let refused = || uploads::to_error(UploadError::Refused(UploadRefusal::NotAPed));
                let skeletons: Vec<&String> = upload
                    .files
                    .iter()
                    .filter(|(path, _)| path.to_ascii_lowercase().ends_with(".yft"))
                    .map(|(_, digest)| digest)
                    .collect();
                let [skeleton] = skeletons.as_slice() else {
                    return Err(refused());
                };
                let skeleton = store.read_blob(skeleton).map_err(|_| refused())?;
                preview::skeleton_of(&skeleton).map_err(|_| refused())?;
                let target = folder(store, gender);
                let fresh = target.with_extension(format!("new-{}", new_id()?));
                std::fs::create_dir_all(&fresh)?;
                std::fs::write(fresh.join(SKELETON), &skeleton)?;
                let mut parts = 0;
                for (path, digest) in &upload.files {
                    let name = Path::new(path)
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned());
                    let Some((slot, number, file)) = name.as_deref().and_then(part_of) else {
                        continue;
                    };
                    std::fs::write(
                        fresh.join(file_name(slot, number, file)),
                        store.read_blob(digest).map_err(|_| refused())?,
                    )?;
                    parts += usize::from(file == File::Model);
                }
                if target.exists() {
                    std::fs::remove_dir_all(&target)?;
                }
                std::fs::rename(&fresh, &target)?;
                uploads::Uploads::of(store)
                    .remove(&upload_id)
                    .map_err(uploads::to_error)?;
                Ok(parts)
            })
            .await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingPedSet)
                .details(json!({ "gender": gender, "parts": sent })),
        )
        .await?;
        self.ped(gender).await
    }

    /// The ped of `gender` as one `.glb`, wearing `parts`, or its first part of each slot of the
    /// body when none are named.
    pub async fn ped_glb(&self, gender: Gender, parts: Vec<(Slot, u16)>) -> Result<Vec<u8>, Error> {
        self.blocking(move |store| {
            let bones = skeleton(store, gender)?;
            let held = view(store, gender).parts;
            let wanted: Vec<(Slot, u16)> = if parts.is_empty() {
                BODY.iter()
                    .filter_map(|slot| held.iter().find(|part| part.slot == *slot))
                    .map(|part| (part.slot, part.number))
                    .collect()
            } else {
                parts
            };
            let folder = folder(store, gender);
            let files: Vec<(String, Vec<u8>, Option<Vec<u8>>)> = wanted
                .into_iter()
                .filter_map(|(slot, number)| {
                    let model = read(&folder.join(file_name(slot, number, File::Model)))?;
                    let diffuse = read(&folder.join(file_name(slot, number, File::Diffuse)));
                    Some((format!("{}_{number:03}", slot.name()), model, diffuse))
                })
                .collect();
            if files.is_empty() {
                return Err(unavailable("missing"));
            }
            let parts: Vec<Part<'_>> = files
                .iter()
                .map(|(name, model, diffuse)| Part {
                    name,
                    model,
                    diffuse: diffuse.as_deref(),
                })
                .collect();
            preview::dressed_glb(&bones, &parts).map_err(|error| glb_error(&error))
        })
        .await
    }

    /// A garment's model skinned on the ped of `gender`, to dress the body with.
    pub async fn model_on_ped(&self, id: &str, digest: &str, gender: Gender) -> Result<Vec<u8>, Error> {
        let bytes = self.asset_bytes(id, digest).await?;
        self.blocking(move |store| {
            let bones = skeleton(store, gender)?;
            let part = Part {
                name: "garment",
                model: &bytes,
                diffuse: None,
            };
            preview::dressed_glb(&bones, &[part]).map_err(|error| glb_error(&error))
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ped_files_are_known_by_the_names_the_game_gives_them() {
        assert_eq!(part_of("uppr_000_r.ydd"), Some((Slot::Uppr, 0, File::Model)));
        assert_eq!(part_of("HEAD_012_U.ydd"), Some((Slot::Head, 12, File::Model)));
        assert_eq!(
            part_of("lowr_diff_003_a_whi.ytd"),
            Some((Slot::Lowr, 3, File::Diffuse))
        );
        assert_eq!(part_of("lowr_diff_003_b_whi.ytd"), None, "only the first texture");
        assert_eq!(part_of("mp_m_freemode_01.yft"), None);
        assert_eq!(part_of("readme.txt"), None);
    }
}
