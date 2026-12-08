//! An import: the files of an upload read by their names, placed in the project's packs, and, once
//! the owner settled what the names did not, added as one version.

use std::collections::{BTreeMap, BTreeSet};

use observer_clothing::names::{self, Resolved};
use observer_clothing::places::{self, Incoming};
use observer_clothing::store::Store;
use observer_clothing::{edit, rules};
use observer_domain::audit::AuditAction;
use observer_domain::clothing::{
    ClothingProjectView, Gender, ImportAnalysis, ImportApply, Item, ItemKind, LinkedFile, Pack, PackMode,
    Placement, Project, Resolution, SetAsideReason, Skin, TextureKind, TextureRef, VersionCause,
};
use serde_json::json;

use super::uploads::{self, Upload};
use super::{Clothing, count, ids};
use crate::audit::Record;
use crate::{Caller, Error};

fn is_other(path: &str) -> bool {
    let extension = std::path::Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    !["ydd", "ytd", "yld"]
        .iter()
        .any(|known| extension.eq_ignore_ascii_case(known))
}

/// The upload's files as the names group them, the files left out set apart.
fn grouped(upload: &Upload, forced: Option<Gender>, leave_out: &BTreeSet<String>) -> names::Grouped {
    let paths: Vec<String> = upload
        .files
        .keys()
        .filter(|path| !is_other(path) && !leave_out.contains(*path))
        .cloned()
        .collect();
    names::group(&paths, forced)
}

fn incoming(resolved: &[Resolved]) -> Vec<Incoming> {
    resolved
        .iter()
        .map(|group| Incoming {
            gender: group.gender,
            slot: group.slot,
        })
        .collect()
}

/// The pack to fill first: the one asked for, else the first addon pack, else the first.
fn preferred(project: &Project, asked: Option<&str>) -> Option<String> {
    asked
        .filter(|id| project.packs.iter().any(|pack| pack.id == *id))
        .map(str::to_owned)
        .or_else(|| {
            project
                .packs
                .iter()
                .find(|pack| pack.mode == PackMode::Addon)
                .map(|pack| pack.id.clone())
        })
        .or_else(|| project.packs.first().map(|pack| pack.id.clone()))
}

fn placements(project: &Project, resolved: &[Resolved], preferred: Option<&str>) -> (Vec<Placement>, u32) {
    let cap = places::slot_cap(project.options.extended_slots);
    let assignment = places::assign(
        &project.items,
        &project.packs,
        &incoming(resolved),
        preferred.unwrap_or_default(),
        project.options.replace_dummies_on_add,
        cap,
    );
    let mut grouped: BTreeMap<(String, Gender, observer_domain::clothing::Slot, bool), u32> = BTreeMap::new();
    let mut unplaced = 0;
    for (index, (group, pack)) in resolved.iter().zip(&assignment.packs).enumerate() {
        match pack {
            Some(pack) => {
                let overflowed = assignment.overflowed.contains(&index);
                *grouped
                    .entry((pack.clone(), group.gender, group.slot, overflowed))
                    .or_default() += 1;
            }
            None => unplaced += 1,
        }
    }
    let placed = grouped
        .into_iter()
        .map(|((pack_id, gender, slot, overflowed), count)| Placement {
            pack_id,
            gender,
            slot,
            count,
            overflowed,
        })
        .collect();
    (placed, unplaced)
}

/// Leaves out the garments whose model the project already holds, or an earlier garment of the
/// upload carries, by content; gives how many.
fn drop_duplicates(project: &Project, upload: &Upload, grouped: &mut names::Grouped) -> u32 {
    let mut held: BTreeSet<String> = project
        .items
        .iter()
        .filter_map(|item| item.asset.clone())
        .collect();
    let before = grouped.resolved.len();
    grouped.resolved.retain(|group| {
        upload
            .files
            .get(&group.file)
            .is_none_or(|digest| held.insert(digest.clone()))
    });
    count(before - grouped.resolved.len())
}

/// A garment from its files, each named by its digest in the upload.
fn item(group: &Resolved, upload: &Upload, id: String, pack: Option<String>) -> Item {
    let digest = |path: &str| upload.files.get(path).cloned();
    let textures = group
        .textures
        .iter()
        .zip(&group.letters)
        .enumerate()
        .map(|(index, (path, letter))| TextureRef {
            id: format!("{id}-t{index}"),
            kind: TextureKind::File,
            asset: digest(path),
            source_letter: Some(letter.to_string()),
        })
        .collect();
    Item {
        kind: ItemKind::Drawable,
        gender: group.gender,
        slot: group.slot,
        skin: group.skin,
        label: group.label.clone(),
        asset: digest(&group.file),
        first_person: group.first_person.as_deref().and_then(digest),
        physics: group.physics.as_deref().and_then(digest),
        alternates: group.alternates.iter().filter_map(|path| digest(path)).collect(),
        textures,
        high_heels: None,
        hair_switch: None,
        hair_scale: None,
        behaviour_flags: 0,
        audio_preset: None,
        prop_render_alpha: false,
        shop_hidden: false,
        tags: Vec::new(),
        source_file_name: Some(group.source_file_name.clone()),
        creator: None,
        creator_url: None,
        set_aside: pack.is_none().then_some(SetAsideReason::SlotOverflow),
        enhanced: None,
        pack_id: pack,
        id,
    }
}

/// The garments the owner settled: each file with the gender and slot they gave, and the
/// textures found for it.
fn resolve(grouped: &mut names::Grouped, resolutions: &[Resolution]) {
    for resolution in resolutions {
        let Some(entry) = grouped
            .unresolved
            .iter()
            .find(|entry| entry.file == resolution.file)
        else {
            continue;
        };
        let textures: Vec<String> = entry
            .linked
            .iter()
            .filter(|path| names::parse_texture(path).is_some())
            .cloned()
            .collect();
        let letters = textures
            .iter()
            .filter_map(|path| names::parse_texture(path))
            .map(|texture| texture.letter)
            .collect();
        let name = names::file_name(&resolution.file).to_owned();
        grouped.resolved.push(Resolved {
            gender: resolution.gender,
            slot: resolution.slot,
            number: 0,
            skin: resolution
                .slot
                .is_component()
                .then(|| resolution.skin.unwrap_or(Skin::U)),
            skin_defaulted: false,
            label: name.clone(),
            file: resolution.file.clone(),
            first_person: None,
            alternates: Vec::new(),
            physics: None,
            textures,
            letters,
            source_file_name: name,
        });
    }
}

impl Clothing {
    fn upload(store: &Store, id: &str) -> Result<Upload, Error> {
        uploads::Uploads::of(store).load(id).map_err(uploads::to_error)
    }

    /// What an upload would add: the garments the names resolve, where each would go, and the
    /// files that need a decision. Nothing changes.
    pub async fn analyse_import(&self, id: &str, upload_id: &str) -> Result<ImportAnalysis, Error> {
        let (record, project) = self.head(id).await?;
        let _ = record;
        let upload_id = upload_id.to_owned();
        self.blocking(move |store| {
            let upload = Self::upload(store, &upload_id)?;
            let mut grouped = grouped(&upload, None, &BTreeSet::new());
            let duplicates = drop_duplicates(&project, &upload, &mut grouped);
            let preferred = preferred(&project, None);
            let (placed, unplaced) = placements(&project, &grouped.resolved, preferred.as_deref());
            Ok(ImportAnalysis {
                upload: upload_id,
                garments: count(grouped.resolved.len()),
                textures: count(
                    upload
                        .files
                        .keys()
                        .filter(|path| path.to_ascii_lowercase().ends_with(".ytd"))
                        .count(),
                ),
                others: count(upload.files.keys().filter(|path| is_other(path)).count()),
                duplicates,
                placed,
                unplaced,
                unresolved: grouped.unresolved,
            })
        })
        .await
    }

    /// Adds the upload's garments, and those the owner resolved, as one version.
    pub async fn apply_import(
        &self,
        caller: &Caller,
        id: &str,
        upload_id: &str,
        apply: ImportApply,
    ) -> Result<ClothingProjectView, Error> {
        self.import_upload(Some(caller), id, upload_id, apply).await
    }

    /// Adds an upload's garments as one version, for `caller`, or for Observer alone when none:
    /// the drop folder's imports.
    pub(super) async fn import_upload(
        &self,
        caller: Option<&Caller>,
        id: &str,
        upload_id: &str,
        apply: ImportApply,
    ) -> Result<ClothingProjectView, Error> {
        let _writer = self.inner.writer.lock().await;
        let (record, mut project) = self.head(id).await?;
        let upload_id = upload_id.to_owned();
        let (garments, project) = self
            .blocking(move |store| {
                let upload = Self::upload(store, &upload_id)?;
                let leave_out: BTreeSet<String> = apply.leave_out.iter().cloned().collect();
                let mut grouped = grouped(&upload, apply.forced_gender, &leave_out);
                resolve(&mut grouped, &apply.resolutions);
                drop_duplicates(&project, &upload, &mut grouped);
                if grouped.resolved.is_empty() {
                    return Err(super::refused(&observer_domain::clothing::EditRefusal::NoChange));
                }
                let mut next_id = ids();
                if project.packs.is_empty() {
                    project.packs.push(Pack {
                        id: next_id(),
                        name: project.resource.clone(),
                        mode: PackMode::Addon,
                        replace_target: None,
                        gen9_locks: Vec::new(),
                        auto_split: false,
                        kept_suites: Vec::new(),
                    });
                }
                let preferred = preferred(&project, apply.pack_id.as_deref());
                let cap = places::slot_cap(project.options.extended_slots);
                let assignment = places::assign(
                    &project.items,
                    &project.packs,
                    &incoming(&grouped.resolved),
                    preferred.as_deref().unwrap_or_default(),
                    project.options.replace_dummies_on_add,
                    cap,
                );
                let items: Vec<Item> = grouped
                    .resolved
                    .iter()
                    .zip(assignment.packs)
                    .map(|(group, pack)| item(group, &upload, next_id(), pack))
                    .collect();
                let garments = count(items.len());
                edit::add_items(&mut project, items);
                let _ = rules::valid_name(&project.resource);
                uploads::Uploads::of(store)
                    .remove(&upload_id)
                    .map_err(uploads::to_error)?;
                Ok((garments, project))
            })
            .await?;
        let resource = project.resource.clone();
        let record = self
            .commit_by(
                caller,
                project,
                VersionCause::Imported { garments },
                Vec::new(),
                record.head,
            )
            .await?;
        let entry = caller.map_or_else(
            || {
                Record::operator(
                    observer_domain::audit::ActorKind::System,
                    AuditAction::ClothingImported,
                )
            },
            |caller| Record::by(caller, AuditAction::ClothingImported),
        );
        self.audit(entry.target(resource).details(json!({
            "project": id,
            "version": record.head,
            "garments": garments,
            "from": if caller.is_some() { "upload" } else { "drop" },
        })))
        .await?;
        self.view(id).await
    }
}

impl Clothing {
    /// Gives a garment its Gen9 files from an upload: its model, first-person model, alternates and
    /// textures, by their names. Every file must be laid out for Enhanced.
    pub async fn attach_enhanced(
        &self,
        caller: &Caller,
        id: &str,
        item_id: &str,
        upload_id: &str,
    ) -> Result<ClothingProjectView, Error> {
        let _writer = self.inner.writer.lock().await;
        let (record, mut project) = self.head(id).await?;
        let index = project
            .items
            .iter()
            .position(|item| item.id == item_id && !item.is_dummy());
        let Some(index) = index else {
            return Err(Error::from(observer_domain::error::ErrorCode::NotFound));
        };
        let upload_id = upload_id.to_owned();
        let files = self
            .blocking(move |store| {
                let upload = Self::upload(store, &upload_id)?;
                let gen9 = |digest: &String| {
                    matches!(
                        store.facts(digest),
                        Some(
                            observer_domain::clothing::AssetFacts::Model { enhanced: true, .. }
                                | observer_domain::clothing::AssetFacts::Textures { enhanced: true, .. }
                        )
                    )
                };
                if !upload
                    .files
                    .values()
                    .filter(|digest| !is_other_digest(&upload, digest))
                    .all(gen9)
                {
                    return Err(uploads::to_error(uploads::UploadError::Refused(
                        uploads::UploadRefusal::NotEnhanced,
                    )));
                }
                let grouped = grouped(&upload, Some(Gender::Male), &BTreeSet::new());
                let Some(group) = grouped.resolved.first() else {
                    return Err(super::refused(&observer_domain::clothing::EditRefusal::NoChange));
                };
                let digest = |path: &str| upload.files.get(path).cloned();
                let mut textures: Vec<Option<String>> = Vec::new();
                for (path, letter) in group.textures.iter().zip(&group.letters) {
                    let at = usize::from((*letter as u8).saturating_sub(b'a'));
                    if textures.len() <= at {
                        textures.resize(at + 1, None);
                    }
                    textures[at] = digest(path);
                }
                uploads::Uploads::of(store)
                    .remove(&upload_id)
                    .map_err(uploads::to_error)?;
                Ok(observer_domain::clothing::EnhancedFiles {
                    asset: digest(&group.file),
                    first_person: group.first_person.as_deref().and_then(digest),
                    alternates: group.alternates.iter().filter_map(|path| digest(path)).collect(),
                    textures,
                })
            })
            .await?;
        project.items[index].enhanced = Some(files);
        let resource = project.resource.clone();
        let cause = VersionCause::Edited {
            edit: "attachEnhanced".to_owned(),
            count: 1,
        };
        let record = self
            .commit(caller, project, cause, Vec::new(), record.head)
            .await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingProjectEdited)
                .target(resource)
                .details(json!({ "project": id, "version": record.head, "attachEnhanced": item_id })),
        )
        .await?;
        self.view(id).await
    }
}

impl Clothing {
    /// Gives a garment the one file of an upload as its first-person model, a `.ydd` laid out for
    /// Legacy, or as its cloth physics, a `.yld`: in place of the one it had.
    pub async fn attach_linked(
        &self,
        caller: &Caller,
        id: &str,
        item_id: &str,
        upload_id: &str,
    ) -> Result<ClothingProjectView, Error> {
        let _writer = self.inner.writer.lock().await;
        let (record, project) = self.head(id).await?;
        let Some(index) = project
            .items
            .iter()
            .position(|item| item.id == item_id && !item.is_dummy() && item.asset.is_some())
        else {
            return Err(Error::from(observer_domain::error::ErrorCode::NotFound));
        };
        // The build streams a prop's model and textures only.
        if project.items[index].slot.is_prop() {
            return Err(uploads::to_error(uploads::UploadError::Refused(
                uploads::UploadRefusal::NotLinked,
            )));
        }
        let upload_id = upload_id.to_owned();
        let (file, digest) = self
            .blocking(move |store| {
                let upload = Self::upload(store, &upload_id)?;
                let refused =
                    || uploads::to_error(uploads::UploadError::Refused(uploads::UploadRefusal::NotLinked));
                let [(path, digest)] = upload.files.iter().collect::<Vec<_>>()[..] else {
                    return Err(refused());
                };
                let extension = path
                    .rsplit_once('.')
                    .map(|(_, extension)| extension.to_ascii_lowercase());
                let file = match extension.as_deref() {
                    Some("ydd")
                        if matches!(
                            store.facts(digest),
                            Some(observer_domain::clothing::AssetFacts::Model { enhanced: false, .. })
                        ) =>
                    {
                        LinkedFile::FirstPerson
                    }
                    Some("yld") if is_resource(&store.blob_path(digest).map_err(super::store_error)?) => {
                        LinkedFile::Physics
                    }
                    _ => return Err(refused()),
                };
                let digest = digest.clone();
                uploads::Uploads::of(store)
                    .remove(&upload_id)
                    .map_err(uploads::to_error)?;
                Ok((file, digest))
            })
            .await?;
        let mut after = project.clone();
        let item = &mut after.items[index];
        match file {
            LinkedFile::FirstPerson => item.first_person = Some(digest),
            LinkedFile::Physics => item.physics = Some(digest),
        }
        edit::check(&project, &after).map_err(|refusal| super::refused(&refusal))?;
        let project = after;
        let resource = project.resource.clone();
        let cause = VersionCause::Edited {
            edit: match file {
                LinkedFile::FirstPerson => "attachFirstPerson",
                LinkedFile::Physics => "attachPhysics",
            }
            .to_owned(),
            count: 1,
        };
        let record = self
            .commit(caller, project, cause, Vec::new(), record.head)
            .await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingProjectEdited)
                .target(resource)
                .details(
                    json!({ "project": id, "version": record.head, "attachLinked": item_id, "file": file }),
                ),
        )
        .await?;
        self.view(id).await
    }
}

/// Whether the file at `path` starts as every resource the game streams does, with `RSC7`.
fn is_resource(path: &std::path::Path) -> bool {
    use std::io::Read as _;
    let mut magic = [0_u8; 4];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut magic))
        .is_ok_and(|()| &magic == b"RSC7")
}

/// A file of the upload that is neither a model nor a texture nor physics.
fn is_other_digest(upload: &Upload, digest: &str) -> bool {
    upload
        .files
        .iter()
        .any(|(path, held)| held == digest && is_other(path))
}

impl Clothing {
    /// Gives a garment the textures of an upload, `.ytd` as they are and images (PNG, JPEG, TGA,
    /// BMP, TIFF, DDS, PSD) made into one: added after its textures, in the order of their letters,
    /// or, when `replace` names one of its textures, that one's file replaced by the upload's only
    /// texture.
    pub async fn attach_textures(
        &self,
        caller: &Caller,
        id: &str,
        item_id: &str,
        upload_id: &str,
        replace: Option<String>,
    ) -> Result<ClothingProjectView, Error> {
        let _writer = self.inner.writer.lock().await;
        let (record, project) = self.head(id).await?;
        let Some(index) = project
            .items
            .iter()
            .position(|item| item.id == item_id && !item.is_dummy())
        else {
            return Err(Error::from(observer_domain::error::ErrorCode::NotFound));
        };
        let replaced = match &replace {
            Some(texture_id) => Some(
                project.items[index]
                    .textures
                    .iter()
                    .position(|texture| texture.id == *texture_id)
                    .ok_or_else(|| super::refused(&observer_domain::clothing::EditRefusal::NotFound))?,
            ),
            None => None,
        };
        let upload_id = upload_id.to_owned();
        let one = replaced.is_some();
        let dictionaries = self
            .blocking(move |store| {
                let upload = Self::upload(store, &upload_id)?;
                let not_textures =
                    || uploads::to_error(uploads::UploadError::Refused(uploads::UploadRefusal::NotTextures));
                let mut dictionaries = upload_textures(store, &upload)?;
                if dictionaries.is_empty() || (one && dictionaries.len() != 1) {
                    return Err(not_textures());
                }
                dictionaries.sort();
                uploads::Uploads::of(store)
                    .remove(&upload_id)
                    .map_err(uploads::to_error)?;
                Ok(dictionaries)
            })
            .await?;
        let mut next_id = ids();
        let mut after = project.clone();
        let item = &mut after.items[index];
        let kind = if let Some(at) = replaced {
            let (letter, _, digest) = &dictionaries[0];
            let texture = &mut item.textures[at];
            texture.kind = TextureKind::File;
            texture.asset = Some(digest.clone());
            texture.source_letter = letter.map(|letter| letter.to_string());
            "replaceTexture"
        } else {
            for (letter, _, digest) in &dictionaries {
                item.textures.push(TextureRef {
                    id: next_id(),
                    kind: TextureKind::File,
                    asset: Some(digest.clone()),
                    source_letter: letter.map(|letter| letter.to_string()),
                });
            }
            "addTextures"
        };
        edit::check(&project, &after).map_err(|refusal| super::refused(&refusal))?;
        let resource = after.resource.clone();
        let cause = VersionCause::Edited {
            edit: kind.to_owned(),
            count: count(dictionaries.len()),
        };
        let record = self.commit(caller, after, cause, Vec::new(), record.head).await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingProjectEdited)
                .target(resource)
                .details(json!({ "project": id, "version": record.head, kind: item_id })),
        )
        .await?;
        self.view(id).await
    }
}

impl Clothing {
    /// A garment as Vestium's `.vestfile`, and the name Vestium would give it.
    pub async fn export_vestfile(&self, id: &str, item_id: &str) -> Result<(String, Vec<u8>), Error> {
        use observer_clothing::vestfile;
        let (_, project) = self.head(id).await?;
        let Some(item) = project
            .items
            .into_iter()
            .find(|item| item.id == item_id && !item.is_dummy())
        else {
            return Err(Error::from(observer_domain::error::ErrorCode::NotFound));
        };
        self.blocking(move |store| {
            let bytes = vestfile::encode(&item, &mut |digest| {
                store
                    .read_blob(digest)
                    .map_err(|error| std::io::Error::other(error.to_string()))
            })
            .map_err(|_| Error::from(observer_domain::error::ErrorCode::NotFound))?;
            let token: String = ids()().chars().take(6).collect();
            Ok((vestfile::file_name(&item.label, item.gender, &token), bytes))
        })
        .await
    }

    /// Adds the garments of an upload's Vestium `.vestfile` and DurtyClothTool `.dctpackage`
    /// files, as one version.
    pub async fn import_packages(
        &self,
        caller: &Caller,
        id: &str,
        upload_id: &str,
        request: observer_domain::clothing::PackagesImport,
    ) -> Result<observer_domain::clothing::PackagesImported, Error> {
        let _writer = self.inner.writer.lock().await;
        let (record, mut project) = self.head(id).await?;
        let upload_id = upload_id.to_owned();
        let (garments, skipped, project) = self
            .blocking(move |store| {
                let upload = Self::upload(store, &upload_id)?;
                let refused =
                    || uploads::to_error(uploads::UploadError::Refused(uploads::UploadRefusal::NotAPackage));
                let mut next_id = ids();
                let (mut items, skipped) = package_items(store, &upload, &mut next_id)?;
                if items.is_empty() {
                    return Err(refused());
                }
                if project.packs.is_empty() {
                    project.packs.push(Pack {
                        id: next_id(),
                        name: project.resource.clone(),
                        mode: PackMode::Addon,
                        replace_target: None,
                        gen9_locks: Vec::new(),
                        auto_split: false,
                        kept_suites: Vec::new(),
                    });
                }
                let preferred = preferred(&project, request.pack_id.as_deref());
                let cap = places::slot_cap(project.options.extended_slots);
                let wanted: Vec<Incoming> = items
                    .iter()
                    .map(|item| Incoming {
                        gender: item.gender,
                        slot: item.slot,
                    })
                    .collect();
                let assignment = places::assign(
                    &project.items,
                    &project.packs,
                    &wanted,
                    preferred.as_deref().unwrap_or_default(),
                    project.options.replace_dummies_on_add,
                    cap,
                );
                for (item, pack) in items.iter_mut().zip(assignment.packs) {
                    item.set_aside = pack.is_none().then_some(SetAsideReason::SlotOverflow);
                    item.pack_id = pack;
                }
                let garments = count(items.len());
                edit::add_items(&mut project, items);
                uploads::Uploads::of(store)
                    .remove(&upload_id)
                    .map_err(uploads::to_error)?;
                Ok((garments, skipped, project))
            })
            .await?;
        let resource = project.resource.clone();
        let record = self
            .commit(
                caller,
                project,
                VersionCause::Imported { garments },
                Vec::new(),
                record.head,
            )
            .await?;
        self.audit(
            Record::by(caller, AuditAction::ClothingImported)
                .target(resource)
                .details(json!({ "project": id, "version": record.head, "garments": garments, "from": "packages" })),
        )
        .await?;
        Ok(observer_domain::clothing::PackagesImported {
            garments,
            skipped,
            view: self.view(id).await?,
        })
    }
}

/// The garments of an upload's `.vestfile` and `.dctpackage` files, their files kept in the store,
/// and what the packages held that did not come in.
fn package_items(
    store: &Store,
    upload: &Upload,
    next_id: &mut dyn FnMut() -> String,
) -> Result<(Vec<Item>, observer_domain::clothing::PackageSkipped), Error> {
    use observer_clothing::facts::{self, FileKind};
    use observer_clothing::{dct, vestfile};
    let refused = || uploads::to_error(uploads::UploadError::Refused(uploads::UploadRefusal::NotAPackage));
    let mut items = Vec::new();
    let mut skipped = observer_domain::clothing::PackageSkipped::default();
    let mut keep = |name: &str, bytes: &[u8]| {
        let digest = store.add_bytes(bytes).ok()?;
        if store.facts(&digest).is_none() {
            let _ = store.put_facts(&digest, &facts::read(FileKind::of_name(name), bytes));
        }
        Some(digest)
    };
    for (path, digest) in &upload.files {
        let data = store.read_blob(digest).map_err(|_| refused())?;
        if !path
            .to_ascii_lowercase()
            .ends_with(&format!(".{}", dct::EXTENSION))
        {
            let (header, blobs) = vestfile::decode(&data).map_err(|_| refused())?;
            items.push(vestfile::item(&header, &blobs, next_id(), &mut keep).map_err(|_| refused())?);
            continue;
        }
        let package = dct::decode(&data).map_err(|_| refused())?;
        for garment in &package.garments {
            match dct::item(garment, &package.blobs, next_id(), &mut keep) {
                Some(item) => items.push(item),
                None => skipped.invalid += 1,
            }
        }
        let found = package.skipped;
        skipped.dummies += found.dummies;
        skipped.invalid += found.invalid;
        skipped.decorations += found.decorations;
        skipped.facial_overlays += found.facial_overlays;
        skipped.unresolved_files += found.unresolved_files;
        skipped.excess_textures += found.excess_textures;
    }
    Ok((items, skipped))
}

impl Clothing {
    /// Vestium's texture optimiser over some garments' textures, as one version: each file
    /// remade, the textures it could not remake left as they were and named.
    pub async fn optimise_textures(
        &self,
        caller: &Caller,
        id: &str,
        request: observer_domain::clothing::TexturesOptimise,
    ) -> Result<observer_domain::clothing::TexturesOptimised, Error> {
        use observer_clothing::facts::{self, FileKind};
        use observer_domain::clothing::{TextureNotOptimised, UnchangedCause};
        let _writer = self.inner.writer.lock().await;
        let (record, mut project) = self.head(id).await?;
        if request
            .item_ids
            .iter()
            .any(|wanted| !project.items.iter().any(|item| item.id == *wanted))
        {
            return Err(Error::from(observer_domain::error::ErrorCode::NotFound));
        }
        let (project, optimised, before, after, failed) = self
            .blocking(move |store| {
                let mut remade: BTreeMap<String, Result<String, (UnchangedCause, String)>> = BTreeMap::new();
                let (mut optimised, mut before, mut after) = (0, 0_u64, 0_u64);
                let mut failed = Vec::new();
                for item in project
                    .items
                    .iter_mut()
                    .filter(|item| request.item_ids.contains(&item.id))
                {
                    for texture in item.textures.iter_mut().filter(|texture| {
                        request.texture_ids.is_empty() || request.texture_ids.contains(&texture.id)
                    }) {
                        let Some(digest) = texture.asset.clone() else {
                            continue;
                        };
                        let outcome = remade
                            .entry(digest.clone())
                            .or_insert_with(|| {
                                let kept = |error: observer_clothing::store::StoreError| {
                                    (UnchangedCause::Store, error.to_string())
                                };
                                let bytes = store.read_blob(&digest).map_err(kept)?;
                                let (out, _) =
                                    observer_clothing::textures::optimise_ytd(&bytes, &request.options)
                                        .map_err(|error| (error.cause(), error.to_string()))?;
                                before += bytes.len() as u64;
                                after += out.len() as u64;
                                let made = store.add_bytes(&out).map_err(kept)?;
                                let _ = store.put_facts(&made, &facts::read(FileKind::Textures, &out));
                                Ok(made)
                            })
                            .clone();
                        match outcome {
                            Ok(made) => {
                                texture.asset = Some(made);
                                optimised += 1;
                            }
                            Err((cause, reason)) => failed.push(TextureNotOptimised {
                                item_id: item.id.clone(),
                                texture_id: texture.id.clone(),
                                cause,
                                reason,
                            }),
                        }
                    }
                }
                Ok((project, optimised, before, after, failed))
            })
            .await?;
        let resource = project.resource.clone();
        let cause = VersionCause::Edited {
            edit: "optimiseTextures".to_owned(),
            count: optimised,
        };
        let changed = optimised > 0;
        if changed {
            let record = self
                .commit(caller, project, cause, Vec::new(), record.head)
                .await?;
            self.audit(
                Record::by(caller, AuditAction::ClothingProjectEdited)
                    .target(resource)
                    .details(json!({ "project": id, "version": record.head, "optimiseTextures": optimised })),
            )
            .await?;
        }
        Ok(observer_domain::clothing::TexturesOptimised {
            optimised,
            before,
            after,
            failed,
            view: self.view(id).await?,
        })
    }
}

/// An upload's textures by their letters: each `.ytd` as it is, each image made into one.
fn upload_textures(store: &Store, upload: &Upload) -> Result<Vec<(Option<char>, String, String)>, Error> {
    let not_textures =
        || uploads::to_error(uploads::UploadError::Refused(uploads::UploadRefusal::NotTextures));
    let mut dictionaries: Vec<(Option<char>, String, String)> = Vec::new();
    for (path, digest) in &upload.files {
        if observer_clothing::textures::is_image(path) {
            let stem = std::path::Path::new(path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("texture")
                .to_owned();
            let bytes = store.read_blob(digest).map_err(|_| not_textures())?;
            let ytd =
                observer_clothing::textures::image_to_ytd(path, &bytes, &stem).map_err(|_| not_textures())?;
            let made = store.add_bytes(&ytd).map_err(super::store_error)?;
            let _ = store.put_facts(
                &made,
                &observer_clothing::facts::read(observer_clothing::facts::FileKind::Textures, &ytd),
            );
            let letter = names::parse_texture(&format!("{stem}.ytd")).map(|texture| texture.letter);
            dictionaries.push((letter, path.clone(), made));
            continue;
        }
        if !path.to_ascii_lowercase().ends_with(".ytd") {
            return Err(not_textures());
        }
        if matches!(
            store.facts(digest),
            Some(observer_domain::clothing::AssetFacts::Model { .. })
        ) {
            return Err(not_textures());
        }
        let letter = names::parse_texture(path).map(|texture| texture.letter);
        dictionaries.push((letter, path.clone(), digest.clone()));
    }
    Ok(dictionaries)
}

impl Clothing {
    /// Takes the embedded textures no shader binds out of some garments' models, as one version:
    /// a model `or-io` does not read or write again stays as it was and is named.
    pub async fn clean_models(
        &self,
        caller: &Caller,
        id: &str,
        request: observer_domain::clothing::ModelsClean,
    ) -> Result<observer_domain::clothing::ModelsCleaned, Error> {
        let remake = |bytes: &[u8]| observer_clothing::models::drop_unused_embedded(bytes);
        self.remake_models(
            caller,
            id,
            request.item_ids,
            "cleanModels",
            Counted::Textures,
            remake,
        )
        .await
    }

    /// Changes some garments' models as Vestium does without Blender, as one version.
    pub async fn change_models(
        &self,
        caller: &Caller,
        id: &str,
        request: observer_domain::clothing::ModelsChange,
    ) -> Result<observer_domain::clothing::ModelsCleaned, Error> {
        use observer_clothing::models::ModelChange;
        use observer_domain::clothing::ModelChangeKind;
        let wanted = match request.change {
            ModelChangeKind::LodDistances { distances } => {
                if distances
                    .iter()
                    .any(|distance| !distance.is_finite() || *distance < 0.0)
                {
                    return Err(super::refused(&observer_domain::clothing::EditRefusal::NoChange));
                }
                ModelChange::LodDistances(distances)
            }
            ModelChangeKind::DeleteEmbedded { name } => ModelChange::DeleteEmbedded(name),
            ModelChangeKind::RenameEmbedded { from, to } => ModelChange::RenameEmbedded { from, to },
            ModelChangeKind::GenerateLods | ModelChangeKind::DecimateLod { .. } => {
                let asked = levels_asked(&request.change)?;
                let remake = move |bytes: &[u8]| {
                    observer_clothing::levels::make(bytes, asked).map(|(out, made)| {
                        let count = made.iter().filter(|level| level.skipped.is_none()).count();
                        (out, u32::try_from(count).unwrap_or(u32::MAX))
                    })
                };
                return self
                    .remake_models(
                        caller,
                        id,
                        request.item_ids,
                        "generateLods",
                        Counted::Levels,
                        remake,
                    )
                    .await;
            }
        };
        let remake =
            move |bytes: &[u8]| observer_clothing::models::change(bytes, &wanted).map(|out| (out, 1));
        self.remake_models(
            caller,
            id,
            request.item_ids,
            "changeModels",
            Counted::Textures,
            remake,
        )
        .await
    }

    /// What a `generateLods` or `decimateLod` change would make of some garments' models, nothing
    /// changed: each level's triangles and how far a surface moves, or why it is not made.
    pub async fn preview_levels(
        &self,
        id: &str,
        request: observer_domain::clothing::ModelsChange,
    ) -> Result<observer_domain::clothing::LevelsPreview, Error> {
        use observer_domain::clothing::{LevelPreview, LevelsPreview, ModelNotCleaned};
        let asked = levels_asked(&request.change)?;
        let (_, project) = self.head(id).await?;
        let wanted: Vec<(String, String)> = project
            .items
            .iter()
            .filter(|item| request.item_ids.contains(&item.id))
            .flat_map(|item| {
                item.asset
                    .iter()
                    .chain(item.first_person.iter())
                    .chain(item.alternates.iter())
                    .map(|digest| (item.id.clone(), digest.clone()))
            })
            .collect();
        if wanted.is_empty() {
            return Err(Error::from(observer_domain::error::ErrorCode::NotFound));
        }
        self.blocking(move |store| {
            let outcomes = observer_clothing::work::each(&wanted, |(_, digest)| {
                let bytes = store
                    .read_blob(digest)
                    .map_err(|error| observer_clothing::models::ModelError::Unreadable(error.to_string()))?;
                observer_clothing::levels::make(&bytes, asked).map(|(_, made)| made)
            });
            let mut preview = LevelsPreview {
                levels: Vec::new(),
                failed: Vec::new(),
            };
            for ((item_id, asset), outcome) in wanted.into_iter().zip(outcomes) {
                match outcome {
                    Ok(made) => preview.levels.extend(made.into_iter().map(|level| LevelPreview {
                        item_id: item_id.clone(),
                        asset: asset.clone(),
                        drawable: u32::try_from(level.drawable).unwrap_or(u32::MAX),
                        level: u8::try_from(level.level).unwrap_or(u8::MAX),
                        high_triangles: u32::try_from(level.high_triangles).unwrap_or(u32::MAX),
                        triangles: u32::try_from(level.triangles).unwrap_or(u32::MAX),
                        error: level.error,
                        skipped: level.skipped,
                        copied_from: level.copied_from.and_then(|above| u8::try_from(above).ok()),
                    })),
                    Err(error) => preview.failed.push(ModelNotCleaned {
                        item_id,
                        asset,
                        cause: error.cause(),
                        reason: error.to_string(),
                    }),
                }
            }
            Ok(preview)
        })
        .await
    }

    /// Makes an embedded texture of some garments' models again from the one image an upload holds.
    pub async fn replace_embedded(
        &self,
        caller: &Caller,
        id: &str,
        upload_id: &str,
        request: observer_domain::clothing::EmbeddedReplace,
    ) -> Result<observer_domain::clothing::ModelsCleaned, Error> {
        use observer_clothing::models::ModelChange;
        let upload_id = upload_id.to_owned();
        let image = self
            .blocking(move |store| {
                let upload = Self::upload(store, &upload_id)?;
                let refused =
                    || uploads::to_error(uploads::UploadError::Refused(uploads::UploadRefusal::NotTextures));
                let [(path, digest)] = upload.files.iter().collect::<Vec<_>>()[..] else {
                    return Err(refused());
                };
                let bytes = store.read_blob(digest).map_err(|_| refused())?;
                let image = observer_clothing::textures::decode_image(path, &bytes).map_err(|_| refused())?;
                uploads::Uploads::of(store)
                    .remove(&upload_id)
                    .map_err(uploads::to_error)?;
                Ok(image)
            })
            .await?;
        let wanted = ModelChange::ReplaceEmbedded {
            name: request.name,
            image,
        };
        let remake =
            move |bytes: &[u8]| observer_clothing::models::change(bytes, &wanted).map(|out| (out, 1));
        self.remake_models(
            caller,
            id,
            request.item_ids,
            "replaceEmbedded",
            Counted::Textures,
            remake,
        )
        .await
    }

    /// Each model of some garments remade by `remake`, as one version: a model it leaves as it is
    /// is named with why, and a file several garments share is remade once.
    async fn remake_models<F>(
        &self,
        caller: &Caller,
        id: &str,
        item_ids: Vec<String>,
        edit: &'static str,
        counted: Counted,
        remake: F,
    ) -> Result<observer_domain::clothing::ModelsCleaned, Error>
    where
        F: Fn(&[u8]) -> Result<(Vec<u8>, u32), observer_clothing::models::ModelError> + Send + 'static,
    {
        use observer_clothing::facts::{self, FileKind};
        use observer_clothing::models::ModelError;
        use observer_domain::clothing::ModelNotCleaned;
        let _writer = self.inner.writer.lock().await;
        let (record, mut project) = self.head(id).await?;
        if item_ids
            .iter()
            .any(|wanted| !project.items.iter().any(|item| item.id == *wanted))
        {
            return Err(Error::from(observer_domain::error::ErrorCode::NotFound));
        }
        let (project, models, textures, before, after, failed) = self
            .blocking(move |store| {
                let mut done_with: BTreeMap<String, Option<String>> = BTreeMap::new();
                let (mut models, mut textures, mut before, mut after) = (0, 0, 0_u64, 0_u64);
                let mut failed = Vec::new();
                for item in project
                    .items
                    .iter_mut()
                    .filter(|item| item_ids.contains(&item.id))
                {
                    let files: Vec<&mut String> = item
                        .asset
                        .iter_mut()
                        .chain(item.first_person.iter_mut())
                        .chain(item.alternates.iter_mut())
                        .collect();
                    for digest in files {
                        if let Some(done) = done_with.get(digest.as_str()) {
                            if let Some(made) = done {
                                *digest = made.clone();
                            }
                            continue;
                        }
                        let outcome = store
                            .read_blob(digest)
                            .map_err(|error| ModelError::Unreadable(error.to_string()))
                            .and_then(|bytes| remake(&bytes).map(|made| (bytes.len(), made)));
                        match outcome {
                            Ok((size, (out, count))) => {
                                let made = store.add_bytes(&out).map_err(super::store_error)?;
                                let _ = store.put_facts(&made, &facts::read(FileKind::Model, &out));
                                models += 1;
                                textures += count;
                                before += size as u64;
                                after += out.len() as u64;
                                done_with.insert(digest.clone(), Some(made.clone()));
                                *digest = made;
                            }
                            Err(ModelError::NothingToDo) => {
                                done_with.insert(digest.clone(), None);
                            }
                            Err(error) => {
                                done_with.insert(digest.clone(), None);
                                failed.push(ModelNotCleaned {
                                    item_id: item.id.clone(),
                                    asset: digest.clone(),
                                    cause: error.cause(),
                                    reason: error.to_string(),
                                });
                            }
                        }
                    }
                }
                Ok((project, models, textures, before, after, failed))
            })
            .await?;
        if models > 0 {
            let resource = project.resource.clone();
            let cause = VersionCause::Edited {
                edit: edit.to_owned(),
                count: models,
            };
            let record = self
                .commit(caller, project, cause, Vec::new(), record.head)
                .await?;
            self.audit(
                Record::by(caller, AuditAction::ClothingProjectEdited)
                    .target(resource)
                    .details(
                        json!({ "project": id, "version": record.head, edit: models, "textures": textures }),
                    ),
            )
            .await?;
        }
        let (textures, levels) = match counted {
            Counted::Textures => (textures, 0),
            Counted::Levels => (0, textures),
        };
        Ok(observer_domain::clothing::ModelsCleaned {
            models,
            textures,
            levels,
            before,
            after,
            failed,
            view: self.view(id).await?,
        })
    }
}

/// What a remake's count counts: embedded textures taken out, or levels of detail made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Counted {
    Textures,
    Levels,
}

/// The levels a `generateLods` or `decimateLod` change asks for; refused when the level or the
/// ratio makes no sense.
fn levels_asked(
    change: &observer_domain::clothing::ModelChangeKind,
) -> Result<observer_clothing::levels::Levels, Error> {
    use observer_clothing::levels::Levels;
    use observer_domain::clothing::ModelChangeKind;
    match change {
        ModelChangeKind::GenerateLods => Ok(Levels::Missing),
        ModelChangeKind::DecimateLod { level, ratio }
            if (1..=3).contains(level) && *ratio > 0.0 && *ratio <= 1.0 =>
        {
            Ok(Levels::One {
                level: usize::from(*level),
                ratio: *ratio,
            })
        }
        _ => Err(super::refused(&observer_domain::clothing::EditRefusal::NoChange)),
    }
}
