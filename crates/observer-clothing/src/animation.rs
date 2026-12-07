//! A clip of the owner's `.ycd` played on the ped's skeleton, as a glTF animation of the `.glb`
//! the panel draws: OpenRage's `or-anim` evaluates the clip frame by frame, and each frame's local
//! transform of every bone it moves becomes a key of the joint nodes carrying that bone's tag.

use or_anim::{ClipPlayer, Skeleton};
use or_io::decl::File as _;
use or_io::gta5::{CrClipDictionary, CrSkeletonData};
use serde_json::{Value, json};

#[derive(Debug, thiserror::Error)]
pub enum AnimationError {
    #[error(transparent)]
    Read(#[from] or_io::Error),
    #[error("the fragment carries no skeleton")]
    NoSkeleton,
    #[error("the dictionary holds no clip named {0}")]
    NoClip(String),
    #[error("the clip moves none of the skeleton's bones")]
    Unbound,
    #[error("the model is not a binary glTF: {0}")]
    NotGlb(String),
}

/// Frames a second the clip is sampled at, and the longest a preview plays.
const RATE: f32 = 30.0;
const LONGEST: f32 = 60.0;

/// A clip of a dictionary: its name, its length in seconds, and the share of the bones it moves
/// that the skeleton carries.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipFacts {
    pub name: String,
    pub seconds: f32,
    pub bound: f32,
}

/// The skeleton of a `.yft`, as `or-anim` poses it.
pub fn skeleton(yft: &[u8]) -> Result<Skeleton, AnimationError> {
    let fragment = or_io::gta5::GtaFragType::<or_io::decl::Gen8>::from_bytes(yft)?;
    or_interchange::file::fragment_drawables(&fragment)
        .into_iter()
        .find_map(|drawable| drawable.skeleton.as_deref())
        .map(|data: &CrSkeletonData| Skeleton::build(data))
        .filter(|skeleton| !skeleton.is_empty())
        .ok_or(AnimationError::NoSkeleton)
}

fn name_of(clip: &or_io::gta5::CrClipAny) -> String {
    or_anim::clip::header(clip).name.data.clone()
}

/// The names of the clips of a `.ycd`; refused when it does not read.
pub fn clip_names(ycd: &[u8]) -> Result<Vec<String>, AnimationError> {
    let dictionary = CrClipDictionary::from_bytes(ycd)?;
    Ok(or_anim::clip::clips(&dictionary)
        .map(|(_, clip)| name_of(clip))
        .collect())
}

/// The clips of a `.ycd`, sorted by name, as they bind on `skeleton`.
pub fn clips(skeleton: &Skeleton, ycd: &[u8]) -> Result<Vec<ClipFacts>, AnimationError> {
    let dictionary = CrClipDictionary::from_bytes(ycd)?;
    let mut all: Vec<ClipFacts> = or_anim::clip::clips(&dictionary)
        .map(|(_, clip)| {
            let player = ClipPlayer::bind(skeleton, &dictionary, clip);
            ClipFacts {
                name: name_of(clip),
                seconds: player.duration(),
                bound: player.report().match_ratio(),
            }
        })
        .collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(all)
}

/// Each moved bone's keys: translations and rotations, one per frame.
struct Keys {
    tag: u16,
    translations: Vec<[f32; 3]>,
    rotations: Vec<[f32; 4]>,
}

fn sample(
    skeleton: &Skeleton,
    dictionary: &CrClipDictionary,
    name: &str,
) -> Result<(Vec<f32>, Vec<Keys>), AnimationError> {
    let (_, clip) = or_anim::clip::clips(dictionary)
        .find(|(_, clip)| name_of(clip).eq_ignore_ascii_case(name))
        .ok_or_else(|| AnimationError::NoClip(name.to_owned()))?;
    let mut player = ClipPlayer::bind(skeleton, dictionary, clip);
    let seconds = player.duration().clamp(0.0, LONGEST);
    let mut times = Vec::new();
    let mut time = 0.0;
    while time < seconds {
        times.push(time);
        time += 1.0 / RATE;
    }
    times.push(seconds);
    let frames = times.len();
    let mut keys: Vec<Keys> = skeleton
        .bones
        .iter()
        .map(|bone| Keys {
            tag: bone.tag,
            translations: Vec::with_capacity(frames),
            rotations: Vec::with_capacity(frames),
        })
        .collect();
    for time in &times {
        let pose = player.evaluate(skeleton, *time);
        for (bone, local) in pose.locals().iter().enumerate() {
            keys[bone].translations.push(local.translation.to_array());
            keys[bone].rotations.push(local.rotation.normalize().to_array());
        }
    }
    let moved: Vec<Keys> = keys
        .into_iter()
        .zip(&skeleton.bones)
        .filter(|(keys, bone)| {
            let rest = bone.bind_rotation;
            keys.rotations
                .iter()
                .any(|rotation| glam::Quat::from_array(*rotation).dot(rest).abs() < 0.999_99)
                || keys.translations.iter().any(|translation| {
                    glam::Vec3::from_array(*translation).distance(bone.bind_translation) > 1e-4
                })
        })
        .map(|(keys, _)| keys)
        .collect();
    if moved.is_empty() {
        return Err(AnimationError::Unbound);
    }
    Ok((times, moved))
}

/// `glb` with the clip `name` of `ycd` played on `skeleton` as its one animation.
pub fn animated_glb(
    glb: &[u8],
    skeleton: &Skeleton,
    ycd: &[u8],
    name: &str,
) -> Result<Vec<u8>, AnimationError> {
    let dictionary = CrClipDictionary::from_bytes(ycd)?;
    let (times, moved) = sample(skeleton, &dictionary, name)?;
    let (mut doc, mut bin) = split(glb)?;
    let mut joints: Vec<(u16, usize)> = Vec::new();
    let nodes = doc["nodes"].as_array().cloned().unwrap_or_default();
    for skin in doc["skins"].as_array().cloned().unwrap_or_default() {
        for joint in skin["joints"].as_array().into_iter().flatten() {
            let Some(at) = joint.as_u64().and_then(|at| usize::try_from(at).ok()) else {
                continue;
            };
            let tag = nodes
                .get(at)
                .and_then(|node| node["extras"]["rage"]["boneTag"].as_u64())
                .and_then(|tag| u16::try_from(tag).ok());
            if let Some(tag) = tag {
                joints.push((tag, at));
            }
        }
    }
    let input = push_accessor(&mut doc, &mut bin, &times, 1, "SCALAR");
    let mut samplers = Vec::new();
    let mut channels = Vec::new();
    for keys in &moved {
        let targets: Vec<usize> = joints
            .iter()
            .filter(|(tag, _)| *tag == keys.tag)
            .map(|(_, at)| *at)
            .collect();
        if targets.is_empty() {
            continue;
        }
        let translations: Vec<f32> = keys.translations.iter().flatten().copied().collect();
        let rotations: Vec<f32> = keys.rotations.iter().flatten().copied().collect();
        for (values, width, kind, path) in [
            (translations, 3, "VEC3", "translation"),
            (rotations, 4, "VEC4", "rotation"),
        ] {
            let output = push_accessor(&mut doc, &mut bin, &values, width, kind);
            let sampler = samplers.len();
            samplers.push(json!({ "input": input, "output": output, "interpolation": "LINEAR" }));
            for node in &targets {
                channels.push(json!({ "sampler": sampler, "target": { "node": node, "path": path } }));
            }
        }
    }
    if channels.is_empty() {
        return Err(AnimationError::Unbound);
    }
    doc["animations"] = json!([{ "name": name, "samplers": samplers, "channels": channels }]);
    doc["buffers"][0]["byteLength"] = json!(bin.len());
    Ok(join(&doc, &bin))
}

fn push_accessor(doc: &mut Value, bin: &mut Vec<u8>, values: &[f32], width: usize, kind: &str) -> usize {
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let offset = bin.len();
    for value in values {
        bin.extend_from_slice(&value.to_le_bytes());
    }
    let views = doc["bufferViews"]
        .as_array_mut()
        .expect("a glb carries buffer views");
    let view = views.len();
    views.push(json!({ "buffer": 0, "byteOffset": offset, "byteLength": values.len() * 4 }));
    let count = values.len() / width;
    let mut accessor = json!({ "bufferView": view, "componentType": 5126, "count": count, "type": kind });
    if width == 1 {
        let low = values.iter().copied().fold(f32::INFINITY, f32::min);
        let high = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        accessor["min"] = json!([low]);
        accessor["max"] = json!([high]);
    }
    let accessors = doc["accessors"].as_array_mut().expect("a glb carries accessors");
    accessors.push(accessor);
    accessors.len() - 1
}

fn chunk(bytes: &[u8], at: usize) -> Option<(u32, &[u8], usize)> {
    let length = u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize;
    let kind = u32::from_le_bytes(bytes.get(at + 4..at + 8)?.try_into().ok()?);
    let body = bytes.get(at + 8..at + 8 + length)?;
    Some((kind, body, at + 8 + length))
}

const JSON: u32 = 0x4E4F_534A;
const BIN: u32 = 0x004E_4942;

fn split(glb: &[u8]) -> Result<(Value, Vec<u8>), AnimationError> {
    let bad = |why: &str| AnimationError::NotGlb(why.to_owned());
    if glb.get(..4) != Some(b"glTF".as_slice()) {
        return Err(bad("no glTF magic"));
    }
    let (kind, json, next) = chunk(glb, 12).ok_or_else(|| bad("no first chunk"))?;
    if kind != JSON {
        return Err(bad("the first chunk is not JSON"));
    }
    let doc: Value = serde_json::from_slice(json).map_err(|error| bad(&error.to_string()))?;
    let bin = match chunk(glb, next) {
        Some((BIN, body, _)) => body.to_vec(),
        _ => Vec::new(),
    };
    Ok((doc, bin))
}

fn join(doc: &Value, bin: &[u8]) -> Vec<u8> {
    let mut json = serde_json::to_vec(doc).unwrap_or_default();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut body = bin.to_vec();
    while !body.len().is_multiple_of(4) {
        body.push(0);
    }
    let total = 12 + 8 + json.len() + 8 + body.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2_u32.to_le_bytes());
    out.extend_from_slice(&u32::try_from(total).unwrap_or(u32::MAX).to_le_bytes());
    for (kind, bytes) in [(JSON, json.as_slice()), (BIN, body.as_slice())] {
        out.extend_from_slice(&u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(bytes);
    }
    out
}
