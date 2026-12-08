//! The Clothing page: the projects, their edits, versions and trash, the resources of the server a
//! project can take over, and the files sent for an import. Reading takes Clothing view; anything
//! that changes a project takes Clothing manage; going back to the previous resource takes Clothing
//! deploy.

use axum::body::Body;
use axum::response::IntoResponse;
use axum::{Extension, Json};
use observer_app::Caller;
use observer_domain::clothing::{
    ClothingCatalog, ClothingOverview, ClothingProjectView, Deployment, EditBatch, ImportAnalysis,
    ImportApply, NewProject, ResourceCandidate, TakeOver, TakenOver, TrashEntry, UploadView, VersionInfo,
};
use observer_domain::error::ErrorCode;
use serde::Deserialize;

use crate::Scope;
use crate::error::Failure;
use crate::extract::{JsonBody, Name, Params, QueryParams, Server};

/// A body past the uploads' cap is refused as too large, like a file the service refuses.
async fn received(body: Body) -> Result<Vec<u8>, Failure> {
    // Read whole here: axum's own extractor stops at 2 MB, and `limit_body` already caps the body.
    axum::body::to_bytes(body, crate::MAX_UPLOAD_BYTES)
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|_| {
            Failure::from(observer_app::Error::from(
                observer_domain::error::ApiError::new(ErrorCode::ClothingUploadRefused)
                    .with("reason", "tooLarge"),
            ))
        })
}

pub(crate) async fn overview(Server(state): Server) -> Result<Json<ClothingOverview>, Failure> {
    Ok(Json(state.clothing()?.overview().await?))
}

pub(crate) async fn catalog(Server(state): Server) -> Result<Json<ClothingCatalog>, Failure> {
    state.clothing()?;
    Ok(Json(observer_clothing::catalog::catalog()))
}

pub(crate) async fn create(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<NewProject>,
) -> Result<Json<ClothingProjectView>, Failure> {
    Ok(Json(state.clothing()?.create(&caller, request).await?))
}

/// The resources of the server folder that stream clothing of the freemode peds.
pub(crate) async fn candidates(Server(state): Server) -> Result<Json<Vec<ResourceCandidate>>, Failure> {
    Ok(Json(state.clothing()?.candidates().await?))
}

pub(crate) async fn take_over(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(request): JsonBody<TakeOver>,
) -> Result<Json<TakenOver>, Failure> {
    Ok(Json(state.clothing()?.take_over(&caller, request).await?))
}

pub(crate) async fn project(
    Server(state): Server,
    Name(id): Name,
) -> Result<Json<ClothingProjectView>, Failure> {
    Ok(Json(state.clothing()?.view(&id).await?))
}

pub(crate) async fn delete(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
) -> Result<Json<()>, Failure> {
    state.clothing()?.delete(&caller, &id).await?;
    Ok(Json(()))
}

#[derive(Deserialize, Default)]
pub(crate) struct DeltaQuery {
    /// `1`: the answer is what changed of the view, a `ClothingProjectDelta`, not the whole view.
    #[serde(default)]
    delta: Option<String>,
    /// The head the panel shows: an Undo or a Redo is refused once someone else moved it.
    #[serde(default)]
    base: Option<u32>,
}

impl DeltaQuery {
    fn wanted(&self) -> bool {
        matches!(self.delta.as_deref(), Some("1" | "true"))
    }
}

pub(crate) async fn edits(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
    QueryParams(query): QueryParams<DeltaQuery>,
    JsonBody(batch): JsonBody<EditBatch>,
) -> Result<axum::response::Response, Failure> {
    let clothing = state.clothing()?;
    Ok(if query.wanted() {
        Json(clothing.edit_delta(&caller, &id, batch).await?).into_response()
    } else {
        Json(clothing.edit(&caller, &id, batch).await?).into_response()
    })
}

async fn step(
    state: &Scope,
    caller: &Caller,
    id: &str,
    back: bool,
    query: &DeltaQuery,
) -> Result<axum::response::Response, Failure> {
    let clothing = state.clothing()?;
    Ok(if query.wanted() {
        Json(clothing.step_delta(caller, id, back, query.base).await?).into_response()
    } else if back {
        Json(clothing.undo(caller, id, query.base).await?).into_response()
    } else {
        Json(clothing.redo(caller, id, query.base).await?).into_response()
    })
}

pub(crate) async fn undo(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
    QueryParams(query): QueryParams<DeltaQuery>,
) -> Result<axum::response::Response, Failure> {
    step(&state, &caller, &id, true, &query).await
}

pub(crate) async fn redo(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
    QueryParams(query): QueryParams<DeltaQuery>,
) -> Result<axum::response::Response, Failure> {
    step(&state, &caller, &id, false, &query).await
}

pub(crate) async fn versions(
    Server(state): Server,
    Name(id): Name,
) -> Result<Json<Vec<VersionInfo>>, Failure> {
    Ok(Json(state.clothing()?.versions(&id).await?))
}

pub(crate) async fn restore_version(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((id, version)): Params<(String, u32)>,
) -> Result<Json<ClothingProjectView>, Failure> {
    Ok(Json(
        state.clothing()?.restore_version(&caller, &id, version).await?,
    ))
}

pub(crate) async fn trash(Server(state): Server, Name(id): Name) -> Result<Json<Vec<TrashEntry>>, Failure> {
    Ok(Json(state.clothing()?.trash(&id).await?))
}

pub(crate) async fn restore_from_trash(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((id, entry)): Params<(String, String)>,
) -> Result<Json<ClothingProjectView>, Failure> {
    Ok(Json(
        state
            .clothing()?
            .restore_from_trash(&caller, &id, vec![entry])
            .await?,
    ))
}

pub(crate) async fn deployments(
    Server(state): Server,
    Name(id): Name,
) -> Result<Json<Vec<Deployment>>, Failure> {
    Ok(Json(state.clothing()?.deployments(&id).await?))
}

/// Puts the resource before the latest deployment back, at the next start of FXServer.
pub(crate) async fn rollback(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
) -> Result<Json<ClothingProjectView>, Failure> {
    Ok(Json(state.clothing()?.roll_back(&caller, &id).await?))
}

pub(crate) async fn new_upload(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<Json<UploadView>, Failure> {
    Ok(Json(state.clothing()?.new_upload(&caller).await?))
}

#[derive(Deserialize)]
pub(crate) struct FileQuery {
    path: String,
}

/// One file of an upload, its bytes the body, its path in the query.
pub(crate) async fn upload_file(
    Server(state): Server,
    Name(upload): Name,
    QueryParams(query): QueryParams<FileQuery>,
    body: Body,
) -> Result<Json<UploadView>, Failure> {
    let body = received(body).await?;
    Ok(Json(
        state.clothing()?.upload_file(&upload, &query.path, body).await?,
    ))
}

#[derive(Deserialize)]
pub(crate) struct PartQuery {
    offset: u64,
}

/// A part of a zip, appended where the parts so far end.
pub(crate) async fn upload_part(
    Server(state): Server,
    Name(upload): Name,
    QueryParams(query): QueryParams<PartQuery>,
    body: Body,
) -> Result<Json<UploadView>, Failure> {
    let body = received(body).await?;
    Ok(Json(
        state.clothing()?.upload_part(&upload, query.offset, body).await?,
    ))
}

pub(crate) async fn open_archive(
    Server(state): Server,
    Name(upload): Name,
) -> Result<Json<UploadView>, Failure> {
    Ok(Json(state.clothing()?.open_archive(&upload).await?))
}

/// What an upload would add to a project: the garments the names resolve, where they would go,
/// and the files that need a decision.
pub(crate) async fn analyse_import(
    Server(state): Server,
    Params((id, upload)): Params<(String, String)>,
) -> Result<Json<ImportAnalysis>, Failure> {
    Ok(Json(state.clothing()?.analyse_import(&id, &upload).await?))
}

pub(crate) async fn apply_import(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((id, upload)): Params<(String, String)>,
    JsonBody(apply): JsonBody<ImportApply>,
) -> Result<Json<ClothingProjectView>, Failure> {
    Ok(Json(
        state
            .clothing()?
            .apply_import(&caller, &id, &upload, apply)
            .await?,
    ))
}

pub(crate) async fn formats(
    Server(state): Server,
    Name(id): Name,
) -> Result<Json<Vec<observer_domain::clothing::OutputFormat>>, Failure> {
    Ok(Json(state.clothing()?.formats(&id).await?))
}

/// Renders a format against the project as it stands, without saving it.
pub(crate) async fn preview_format(
    Server(state): Server,
    Name(id): Name,
    JsonBody(format): JsonBody<observer_domain::clothing::OutputFormat>,
) -> Result<Json<observer_domain::clothing::FormatPreview>, Failure> {
    Ok(Json(state.clothing()?.preview_format(&id, format).await?))
}

fn file(bytes: Vec<u8>, kind: &'static str) -> axum::response::Response {
    ([(axum::http::header::CONTENT_TYPE, kind)], bytes).into_response()
}

#[derive(Deserialize)]
pub(crate) struct ModelQuery {
    /// `male` or `female`: the model skinned on that ped, when the settings draw on it.
    #[serde(default)]
    ped: Option<String>,
    /// `all`: every level of detail, each mesh named after its level; the high levels when none.
    #[serde(default)]
    lods: Option<String>,
    /// With `clipFile`, the clip of the ped's `.ycd` it plays, when the settings play clips.
    #[serde(default)]
    clip: Option<String>,
    #[serde(default, rename = "clipFile")]
    clip_file: Option<String>,
}

fn clip_of(file: Option<String>, name: Option<String>) -> Option<observer_app::clothing::ClipRef> {
    Some(observer_app::clothing::ClipRef {
        file: file?,
        name: name?,
    })
}

pub(crate) async fn model(
    Server(state): Server,
    Params((id, digest)): Params<(String, String)>,
    QueryParams(query): QueryParams<ModelQuery>,
) -> Result<axum::response::Response, Failure> {
    let clothing = state.clothing()?;
    let glb = match query.ped.as_deref() {
        Some(gender) => {
            clothing
                .model_on_ped(
                    &id,
                    &digest,
                    gender_of(gender)?,
                    clip_of(query.clip_file.clone(), query.clip.clone()),
                )
                .await?
        }
        None => {
            clothing
                .model_glb(&id, &digest, query.lods.as_deref() == Some("all"))
                .await?
        }
    };
    Ok(file(glb, "model/gltf-binary"))
}

#[derive(Deserialize)]
pub(crate) struct SizeQuery {
    #[serde(default)]
    size: Option<u32>,
}

/// A texture as PNG; `size` caps its sides, 2048 when not given.
pub(crate) async fn texture(
    Server(state): Server,
    Params((id, digest)): Params<(String, String)>,
    QueryParams(query): QueryParams<SizeQuery>,
) -> Result<axum::response::Response, Failure> {
    let most = query.size.unwrap_or(2048).clamp(16, 4096);
    Ok(file(
        state.clothing()?.texture_png(&id, &digest, most).await?,
        "image/png",
    ))
}

/// A texture's thumbnail, made once and kept.
pub(crate) async fn thumbnail(
    Server(state): Server,
    Params((id, digest)): Params<(String, String)>,
) -> Result<axum::response::Response, Failure> {
    let most = observer_clothing::preview::THUMBNAIL;
    Ok(file(
        state.clothing()?.texture_png(&id, &digest, most).await?,
        "image/png",
    ))
}

/// Gives a garment its Gen9 files, sent as an upload of their own.
pub(crate) async fn attach_enhanced(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((id, item, upload)): Params<(String, String, String)>,
) -> Result<Json<ClothingProjectView>, Failure> {
    Ok(Json(
        state
            .clothing()?
            .attach_enhanced(&caller, &id, &item, &upload)
            .await?,
    ))
}

/// Gives a garment the first-person model or the cloth physics an upload holds.
pub(crate) async fn attach_linked(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((id, item, upload)): Params<(String, String, String)>,
) -> Result<Json<ClothingProjectView>, Failure> {
    Ok(Json(
        state
            .clothing()?
            .attach_linked(&caller, &id, &item, &upload)
            .await?,
    ))
}

/// Gives a garment the texture dictionaries of an upload, or replaces one of its textures.
pub(crate) async fn attach_textures(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((id, item, upload)): Params<(String, String, String)>,
    JsonBody(attach): JsonBody<observer_domain::clothing::TexturesAttach>,
) -> Result<Json<ClothingProjectView>, Failure> {
    Ok(Json(
        state
            .clothing()?
            .attach_textures(&caller, &id, &item, &upload, attach.replace)
            .await?,
    ))
}

/// A file of the project as it is stored, to save it.
pub(crate) async fn asset_file(
    Server(state): Server,
    Params((id, digest)): Params<(String, String)>,
) -> Result<axum::response::Response, Failure> {
    let bytes = state.clothing()?.asset_file(&id, &digest).await?;
    Ok((
        [
            (
                axum::http::header::CONTENT_TYPE,
                "application/octet-stream".to_owned(),
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{digest}\""),
            ),
        ],
        bytes,
    )
        .into_response())
}

/// What a compaction or a rebalancing of the props would do, without doing it.
pub(crate) async fn plan_packs(
    Server(state): Server,
    Name(id): Name,
    JsonBody(request): JsonBody<observer_domain::clothing::PacksPlanRequest>,
) -> Result<Json<observer_domain::clothing::PacksPlan>, Failure> {
    Ok(Json(state.clothing()?.plan_packs(&id, request).await?))
}

/// A garment as Vestium's `.vestfile`.
pub(crate) async fn export_vestfile(
    Server(state): Server,
    Params((id, item)): Params<(String, String)>,
) -> Result<axum::response::Response, Failure> {
    let (name, bytes) = state.clothing()?.export_vestfile(&id, &item).await?;
    Ok((
        [
            (
                axum::http::header::CONTENT_TYPE,
                "application/octet-stream".to_owned(),
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        bytes,
    )
        .into_response())
}

/// Adds the garments of an upload's `.vestfile` and `.dctpackage` files.
pub(crate) async fn import_packages(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((id, upload)): Params<(String, String)>,
    JsonBody(request): JsonBody<observer_domain::clothing::PackagesImport>,
) -> Result<Json<observer_domain::clothing::PackagesImported>, Failure> {
    Ok(Json(
        state
            .clothing()?
            .import_packages(&caller, &id, &upload, request)
            .await?,
    ))
}

/// Vestium's texture optimiser over some garments' textures.
pub(crate) async fn optimise_textures(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
    JsonBody(request): JsonBody<observer_domain::clothing::TexturesOptimise>,
) -> Result<Json<observer_domain::clothing::TexturesOptimised>, Failure> {
    Ok(Json(
        state.clothing()?.optimise_textures(&caller, &id, request).await?,
    ))
}

pub(crate) async fn settings(
    Server(state): Server,
) -> Result<Json<observer_domain::clothing::ClothingSettings>, Failure> {
    Ok(Json(state.clothing()?.settings().await?))
}

pub(crate) async fn change_settings(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(settings): JsonBody<observer_domain::clothing::ClothingSettings>,
) -> Result<Json<observer_domain::clothing::ClothingSettings>, Failure> {
    Ok(Json(state.clothing()?.change_settings(&caller, settings).await?))
}

/// Sweeps the clothing store now, as the settings say.
pub(crate) async fn prune(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
) -> Result<Json<observer_domain::clothing::PruneReport>, Failure> {
    Ok(Json(state.clothing()?.prune(Some(&caller)).await?))
}

#[derive(Deserialize)]
pub(crate) struct SearchQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    limit: Option<usize>,
}

/// The garments of every project a query matches; `limit` from 1 to 500, 100 when not given.
pub(crate) async fn search(
    Server(state): Server,
    QueryParams(query): QueryParams<SearchQuery>,
) -> Result<Json<observer_domain::clothing::SearchResults>, Failure> {
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    Ok(Json(state.clothing()?.search(&query.q, limit).await?))
}

/// The project's latest build as a zip, streamed.
pub(crate) async fn export_zip(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
) -> Result<axum::response::Response, Failure> {
    let (name, file, length) = state.clothing()?.export_zip(&caller, &id).await?;
    let headers = [
        (axum::http::header::CONTENT_TYPE, "application/zip".to_owned()),
        (axum::http::header::CONTENT_LENGTH, length.to_string()),
        (
            axum::http::header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", name.replace(['"', '\\'], "_")),
        ),
    ];
    Ok((
        headers,
        Body::from_stream(tokio_util::io::ReaderStream::new(file)),
    )
        .into_response())
}

/// Takes the embedded textures no shader binds out of some garments' models.
pub(crate) async fn clean_models(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
    JsonBody(request): JsonBody<observer_domain::clothing::ModelsClean>,
) -> Result<Json<observer_domain::clothing::ModelsCleaned>, Failure> {
    Ok(Json(state.clothing()?.clean_models(&caller, &id, request).await?))
}

/// The project as one of its versions holds it.
pub(crate) async fn version(
    Server(state): Server,
    Params((id, version)): Params<(String, u32)>,
) -> Result<Json<observer_domain::clothing::VersionView>, Failure> {
    Ok(Json(state.clothing()?.version(&id, version).await?))
}

/// Checks the clothing store, and repairs it when asked.
pub(crate) async fn check_store(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    JsonBody(check): JsonBody<observer_domain::clothing::StoreCheck>,
) -> Result<Json<observer_domain::clothing::StoreHealth>, Failure> {
    Ok(Json(state.clothing()?.check_store(&caller, check.repair).await?))
}

fn gender_of(name: &str) -> Result<observer_domain::clothing::Gender, Failure> {
    match name {
        "male" => Ok(observer_domain::clothing::Gender::Male),
        "female" => Ok(observer_domain::clothing::Gender::Female),
        _ => Err(ErrorCode::NotFound.into()),
    }
}

/// What Observer holds of the freemode ped of a gender.
pub(crate) async fn ped(
    Server(state): Server,
    Name(gender): Name,
) -> Result<Json<observer_domain::clothing::PedView>, Failure> {
    Ok(Json(state.clothing()?.ped(gender_of(&gender)?).await?))
}

/// The files of an upload as the freemode ped of a gender.
pub(crate) async fn set_ped(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((gender, upload)): Params<(String, String)>,
) -> Result<Json<observer_domain::clothing::PedView>, Failure> {
    Ok(Json(
        state
            .clothing()?
            .set_ped(&caller, gender_of(&gender)?, &upload)
            .await?,
    ))
}

/// The `.ycd` files of an upload as the clips the ped plays.
pub(crate) async fn set_ped_clips(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(upload): Name,
) -> Result<Json<Vec<String>>, Failure> {
    Ok(Json(state.clothing()?.set_ped_clips(&caller, &upload).await?))
}

#[derive(Deserialize)]
pub(crate) struct BodyQuery {
    /// `head_000,uppr_002`: the parts the body wears; its first part of each slot when none.
    #[serde(default)]
    parts: String,
    #[serde(default)]
    clip: Option<String>,
    #[serde(default, rename = "clipFile")]
    clip_file: Option<String>,
}

/// The freemode ped of a gender as a binary glTF, wearing the parts asked for.
pub(crate) async fn ped_body(
    Server(state): Server,
    Name(gender): Name,
    QueryParams(query): QueryParams<BodyQuery>,
) -> Result<axum::response::Response, Failure> {
    let parts = query
        .parts
        .split(',')
        .filter(|part| !part.is_empty())
        .take(16)
        .map(|part| {
            let (slot, number) = part.rsplit_once('_').ok_or(ErrorCode::NotFound)?;
            let slot = observer_domain::clothing::Slot::ALL
                .into_iter()
                .find(|known| known.name() == slot)
                .ok_or(ErrorCode::NotFound)?;
            Ok((slot, number.parse::<u16>().map_err(|_| ErrorCode::NotFound)?))
        })
        .collect::<Result<Vec<_>, ErrorCode>>()?;
    Ok(file(
        state
            .clothing()?
            .ped_glb(gender_of(&gender)?, parts, clip_of(query.clip_file, query.clip))
            .await?,
        "model/gltf-binary",
    ))
}

/// Changes some garments' models: their levels of detail's distances, an embedded texture.
pub(crate) async fn change_models(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Name(id): Name,
    JsonBody(request): JsonBody<observer_domain::clothing::ModelsChange>,
) -> Result<Json<observer_domain::clothing::ModelsCleaned>, Failure> {
    Ok(Json(
        state.clothing()?.change_models(&caller, &id, request).await?,
    ))
}

/// What making levels of detail would come to for some garments, nothing changed.
pub(crate) async fn preview_levels(
    Server(state): Server,
    Name(id): Name,
    JsonBody(request): JsonBody<observer_domain::clothing::ModelsChange>,
) -> Result<Json<observer_domain::clothing::LevelsPreview>, Failure> {
    Ok(Json(state.clothing()?.preview_levels(&id, request).await?))
}

/// Makes an embedded texture of some garments' models again from an upload's image.
pub(crate) async fn replace_embedded(
    Server(state): Server,
    Extension(caller): Extension<Caller>,
    Params((id, upload)): Params<(String, String)>,
    JsonBody(request): JsonBody<observer_domain::clothing::EmbeddedReplace>,
) -> Result<Json<observer_domain::clothing::ModelsCleaned>, Failure> {
    Ok(Json(
        state
            .clothing()?
            .replace_embedded(&caller, &id, &upload, request)
            .await?,
    ))
}
