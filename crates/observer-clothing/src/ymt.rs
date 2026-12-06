//! The YMT files of a build, written by `or-io`: each gender's `CPedVariationInfo` and the
//! creature metadata, with the values Vestium writes (taken by it from Durty Cloth Tool's packs,
//! which work in the game). Also the reading of a YMT back into what a reopened resource needs.

use observer_domain::clothing::Skin;
use or_io::decl::File;
use or_io::meta::instance::value::HashedString;
use or_io::meta::typed::{
    Anchor, CAnchorProps, CComponentInfo, CCreatureMetaData, CPVComponentData, CPVDrawblData, CPVTextureData,
    CPedCompExpressionData, CPedPropExpressionData, CPedPropMetaData, CPedPropTexData, CPedVariationInfo,
};

use crate::plan::{CreatureMeta, GenderPlan, PlannedDrawable, PlannedProp};

const NONE: u8 = 255;
const DISTRIBUTION: u8 = 255;
const HAIR: u8 = 2;
const TEEF: u8 = 7;
const ACCS: u8 = 8;
const DECL: u8 = 10;
/// `renderFlags` is a bitset of `ePropRenderFlags`, whose `PRF_ALPHA` is bit 0.
const PRF_ALPHA: u8 = 1;
const FEET: u32 = 6;
const HEELS_EXPRESSION: u32 = 4;
const HEELS_ID: u16 = 28462;
const HEAD_ANCHOR: u32 = 0;
const HAT_EXPRESSION: u32 = 0;
const HAT_ID: u16 = 13201;

#[derive(Debug, thiserror::Error)]
pub enum YmtError {
    #[error("{0} props in one YMT, where numAvailProps is a byte")]
    TooManyProps(usize),
    #[error("{count} drawables on component {component}, where the drawable index is a byte")]
    TooManyDrawables { component: u8, count: usize },
    #[error(transparent)]
    Write(#[from] or_io::Error),
}

/// Durty Cloth Tool's `propMask`: 17 for a drawable with skin tone data, and for the others 11 on
/// hair and teeth, 65 on accessories, 5 on decals and 1 elsewhere. Rockstar writes other values;
/// these are the ones of packs that work, as Vestium measured them.
fn prop_mask(component_id: u8, skin: Skin) -> u8 {
    if skin == Skin::R {
        return 17;
    }
    match component_id {
        HAIR | TEEF => 11,
        ACCS => 65,
        DECL => 5,
        _ => 1,
    }
}

fn audio(preset: &str) -> HashedString {
    if preset.is_empty() {
        HashedString::from_hash(0)
    } else {
        HashedString::from_xml_text(preset)
    }
}

fn drawable(component_id: u8, planned: &PlannedDrawable) -> CPVDrawblData {
    let tex_id = u8::from(planned.skin == Skin::R);
    let mut data = CPVDrawblData::default();
    data.prop_mask = prop_mask(component_id, planned.skin);
    data.num_alternatives = planned.alternate_count;
    data.a_tex_data = (0..planned.texture_count)
        .map(|_| {
            let mut texture = CPVTextureData::default();
            texture.tex_id = tex_id;
            texture.distribution = DISTRIBUTION;
            texture
        })
        .collect();
    data.cloth_data.owns_cloth = planned.owns_cloth;
    data
}

fn component_info(component_id: u8, index: usize, planned: &PlannedDrawable) -> CComponentInfo {
    let mut info = CComponentInfo::default();
    info.ped_xml_audio_id = audio(&planned.audio_preset);
    info.ped_xml_audio_id2 = HashedString::from_hash(0);
    info.ped_xml_expression_mods = vec![0.0, 0.0, 0.0, 0.0, planned.heel_height];
    info.flags = planned.behaviour_flags;
    info.inclusions = 0;
    info.exclusions = 0;
    info.ped_xml_vfx_comps = 0;
    info.ped_xml_flags = 0;
    info.ped_xml_comp_idx = component_id;
    info.ped_xml_drawbl_idx = u8::try_from(index).unwrap_or(NONE);
    info
}

fn prop_meta(prop: &PlannedProp) -> CPedPropMetaData {
    let mut meta = CPedPropMetaData::default();
    meta.audio_id = audio(&prop.audio_preset);
    meta.expression_mods = vec![prop.expression_mod, 0.0, 0.0, 0.0, 0.0];
    meta.tex_data = (0..prop.texture_count)
        .map(|texture| {
            let mut data = CPedPropTexData::default();
            data.tex_id = texture;
            data.distribution = DISTRIBUTION;
            data
        })
        .collect();
    meta.render_flags = if prop.render_alpha { PRF_ALPHA } else { 0 };
    meta.prop_flags = prop.behaviour_flags;
    meta.flags = 0;
    meta.anchor_id = prop.anchor_id;
    meta.prop_id = u8::try_from(prop.position).unwrap_or(NONE);
    meta.stickyness = 0;
    meta
}

/// A gender's `CPedVariationInfo`, as a record.
pub fn variation(plan: &GenderPlan) -> Result<CPedVariationInfo, YmtError> {
    if plan.props.len() > usize::from(NONE) {
        return Err(YmtError::TooManyProps(plan.props.len()));
    }
    if let Some(component) = plan
        .components
        .iter()
        .find(|component| component.drawables.len() > usize::from(NONE))
    {
        return Err(YmtError::TooManyDrawables {
            component: component.component_id,
            count: component.drawables.len(),
        });
    }
    let mut components: Vec<_> = plan.components.iter().collect();
    components.sort_by_key(|component| component.component_id);

    let mut info = CPedVariationInfo::default();
    info.b_has_tex_variations = components
        .iter()
        .any(|c| c.drawables.iter().any(|d| d.texture_count > 0));
    info.b_has_drawbl_variations = components.iter().any(|c| !c.drawables.is_empty());
    info.b_has_low_lods = false;
    info.b_is_super_lod = false;
    info.avail_comp = vec![NONE; 12];
    info.dlc_name = HashedString::new(plan.dlc_name.clone());
    for (index, component) in components.iter().enumerate() {
        if let Some(slot) = info.avail_comp.get_mut(usize::from(component.component_id)) {
            *slot = u8::try_from(index).unwrap_or(NONE);
        }
        let mut data = CPVComponentData::default();
        data.a_drawbl_data3 = component
            .drawables
            .iter()
            .map(|d| drawable(component.component_id, d))
            .collect();
        info.a_component_data3.push(data);
        info.comp_infos.extend(
            component
                .drawables
                .iter()
                .enumerate()
                .map(|(index, d)| component_info(component.component_id, index, d)),
        );
    }

    let mut props: Vec<&PlannedProp> = plan.props.iter().collect();
    props.sort_by_key(|prop| (prop.anchor_id, prop.position));
    info.prop_info.a_prop_meta_data = props.iter().map(|prop| prop_meta(prop)).collect();
    let mut anchors: Vec<CAnchorProps> = Vec::new();
    for prop in &props {
        if let Some(anchor) = anchors
            .last_mut()
            .filter(|anchor| anchor.anchor.0 == prop.anchor_id)
        {
            anchor.props.push(prop.texture_count);
        } else {
            let mut anchor = CAnchorProps::default();
            anchor.props = vec![prop.texture_count];
            anchor.anchor = Anchor(prop.anchor_id);
            anchors.push(anchor);
        }
    }
    info.prop_info.a_anchors = anchors;
    // numAvailTex wraps at 256, as the game and Durty Cloth Tool let it.
    info.restate_counts();
    Ok(info)
}

pub fn variation_bytes(plan: &GenderPlan) -> Result<Vec<u8>, YmtError> {
    Ok(variation(plan)?.to_bytes()?)
}

/// The creature metadata: the heel expression on every feet drawable, and the hair squash on every
/// head prop. Tracks 33, type 2 and component 1 everywhere, as Durty Cloth Tool writes them.
pub fn creature(meta: &CreatureMeta) -> CCreatureMetaData {
    let mut creature = CCreatureMetaData::default();
    creature.ped_comp_expressions = sorted(&meta.feet)
        .map(|place| {
            let mut expression = CPedCompExpressionData::default();
            expression.ped_comp_id = FEET;
            expression.ped_comp_var_index = i32::from(place);
            expression.ped_comp_expression_index = HEELS_EXPRESSION;
            expression.tracks = vec![33];
            expression.ids = vec![HEELS_ID];
            expression.types = vec![2];
            expression.components = vec![1];
            expression
        })
        .collect();
    creature.ped_prop_expressions = sorted(&meta.head_props)
        .map(|place| {
            let mut expression = CPedPropExpressionData::default();
            expression.ped_prop_id = HEAD_ANCHOR;
            expression.ped_prop_var_index = i32::from(place);
            expression.ped_prop_expression_index = HAT_EXPRESSION;
            expression.tracks = vec![33];
            expression.ids = vec![HAT_ID];
            expression.types = vec![2];
            expression.components = vec![1];
            expression
        })
        .collect();
    creature
}

fn sorted(places: &[u16]) -> impl Iterator<Item = u16> {
    let mut sorted = places.to_vec();
    sorted.sort_unstable();
    sorted.into_iter()
}

pub fn creature_bytes(meta: &CreatureMeta) -> Result<Vec<u8>, YmtError> {
    Ok(creature(meta).to_bytes()?)
}

/// One drawable of a YMT that was read.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadDrawable {
    pub skin: Skin,
    pub texture_count: u8,
    pub alternate_count: u8,
    pub owns_cloth: bool,
    pub behaviour_flags: u32,
    pub heel_height: f32,
    pub audio_hash: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReadProp {
    pub anchor_id: u8,
    pub position: u16,
    pub texture_count: u8,
    pub behaviour_flags: u32,
    pub expression_mod: f32,
    pub render_alpha: bool,
    pub audio_hash: u32,
}

/// What a YMT declares, by component id and by anchor: what a reopened resource rebuilds from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReadVariation {
    pub dlc_hash: u32,
    pub components: Vec<(u8, Vec<ReadDrawable>)>,
    pub props: Vec<ReadProp>,
}

impl ReadVariation {
    pub fn drawable(&self, component_id: u8, position: u16) -> Option<&ReadDrawable> {
        self.components
            .iter()
            .find(|(id, _)| *id == component_id)
            .and_then(|(_, drawables)| drawables.get(usize::from(position)))
    }

    pub fn prop(&self, anchor_id: u8, position: u16) -> Option<&ReadProp> {
        self.props
            .iter()
            .find(|prop| prop.anchor_id == anchor_id && prop.position == position)
    }
}

pub fn read_variation(bytes: &[u8]) -> Result<ReadVariation, or_io::Error> {
    let info = CPedVariationInfo::from_bytes(bytes)?;
    Ok(summarize(&info))
}

/// The values of a variation the build decides, whoever wrote it.
pub fn summarize(info: &CPedVariationInfo) -> ReadVariation {
    let mut components = Vec::new();
    for (index, component) in info.a_component_data3.iter().enumerate() {
        let Some(component_id) = info
            .avail_comp
            .iter()
            .position(|slot| usize::from(*slot) == index)
            .and_then(|id| u8::try_from(id).ok())
        else {
            continue;
        };
        let drawables = component
            .a_drawbl_data3
            .iter()
            .enumerate()
            .map(|(position, drawable)| {
                let info = info.comp_infos.iter().find(|candidate| {
                    candidate.ped_xml_comp_idx == component_id
                        && usize::from(candidate.ped_xml_drawbl_idx) == position
                });
                ReadDrawable {
                    skin: if drawable.prop_mask == 17 {
                        Skin::R
                    } else {
                        Skin::U
                    },
                    texture_count: u8::try_from(drawable.a_tex_data.len()).unwrap_or(NONE),
                    alternate_count: drawable.num_alternatives,
                    owns_cloth: drawable.cloth_data.owns_cloth,
                    behaviour_flags: info.map_or(0, |info| info.flags),
                    heel_height: info
                        .and_then(|info| info.ped_xml_expression_mods.get(4).copied())
                        .unwrap_or(0.0),
                    audio_hash: info.map_or(0, |info| info.ped_xml_audio_id.hash),
                }
            })
            .collect();
        components.push((component_id, drawables));
    }
    components.sort_by_key(|(id, _)| *id);
    let props = info
        .prop_info
        .a_prop_meta_data
        .iter()
        .map(|prop| ReadProp {
            anchor_id: prop.anchor_id,
            position: u16::from(prop.prop_id),
            texture_count: u8::try_from(prop.tex_data.len()).unwrap_or(NONE),
            behaviour_flags: prop.prop_flags,
            expression_mod: prop.expression_mods.first().copied().unwrap_or(0.0),
            render_alpha: prop.render_flags & PRF_ALPHA != 0,
            audio_hash: prop.audio_id.hash,
        })
        .collect();
    ReadVariation {
        dlc_hash: info.dlc_name.hash,
        components,
        props,
    }
}

/// The places a creature metadata binds: feet drawables and head props.
pub fn read_creature(bytes: &[u8]) -> Result<CreatureMeta, or_io::Error> {
    let meta = CCreatureMetaData::from_bytes(bytes)?;
    let places = |values: Vec<i32>| {
        values
            .into_iter()
            .filter_map(|value| u16::try_from(value).ok())
            .collect()
    };
    Ok(CreatureMeta {
        file: String::new(),
        feet: places(
            meta.ped_comp_expressions
                .iter()
                .filter(|e| e.ped_comp_id == FEET)
                .map(|e| e.ped_comp_var_index)
                .collect(),
        ),
        head_props: places(
            meta.ped_prop_expressions
                .iter()
                .filter(|e| e.ped_prop_id == HEAD_ANCHOR)
                .map(|e| e.ped_prop_var_index)
                .collect(),
        ),
    })
}
