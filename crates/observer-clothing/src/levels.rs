//! Levels of detail made from a model's high level, as Vestium makes them with Blender: the medium,
//! low and very low levels at 50, 25 and 10 percent of its triangles. OpenRage's decimator moves no
//! vertex and keeps seams and borders, so a level draws with the high level's own materials; a
//! geometry it cannot cut as far is cut as far as it can, and a level that would cost nearly what
//! the high level does is not made.

use or_interchange::doctor::levels::{self, LevelReport, LevelRequest};

use crate::models::{self, ModelError};

/// The share of the high level's triangles each level keeps: medium, low, very low.
pub const RATIOS: [f32; 3] = [0.5, 0.25, 0.1];

/// The distance a ped component's levels carry when none is set.
const UNSET: f32 = 9998.0;

/// A level at least this share of the high level's vertices is a copy of it, which saves nothing.
const COPY: f32 = 0.9;

/// Which levels a model takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Levels {
    /// Each level a drawable lacks, and each that is a copy of its high level, at [`RATIOS`].
    Missing,
    /// One level, made again where the drawable has it: 1 medium, 2 low, 3 very low.
    One { level: usize, ratio: f32 },
}

/// What one level of one drawable came to.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelMade {
    pub drawable: usize,
    pub level: usize,
    pub high_triangles: usize,
    pub triangles: usize,
    /// The furthest, in metres, a surface moved.
    pub error: f32,
    /// Why the level was not made: the decimator could take out too little, or the drawable
    /// refused.
    pub skipped: Option<String>,
}

fn made(drawable: usize, report: &LevelReport) -> LevelMade {
    LevelMade {
        drawable,
        level: report.level,
        high_triangles: report.high_triangles,
        triangles: report.triangles,
        error: report.error,
        skipped: report.skipped.clone(),
    }
}

/// The model with the levels asked made, written again and read back, and what each came to;
/// refused, and left as it is, when no level was made.
pub fn make(bytes: &[u8], asked: Levels) -> Result<(Vec<u8>, Vec<LevelMade>), ModelError> {
    let mut dictionary = models::read(bytes)?;
    let mut reports = Vec::new();
    for (at, drawable) in dictionary.entries.iter_mut().flatten().enumerate() {
        let wanted: Vec<(usize, f32)> = match asked {
            Levels::Missing => {
                let mut wanted = levels::missing(&drawable.base);
                wanted.extend(levels::copies(&drawable.base, COPY));
                wanted.sort_unstable();
                wanted.dedup();
                wanted
                    .into_iter()
                    .map(|level| (level, RATIOS[level - 1]))
                    .collect()
            }
            Levels::One { level, ratio } => vec![(level, ratio)],
        };
        // A ped component's level is chosen by the ped, not by these distances: OpenRage makes a
        // level only where none is set, so they stand aside while it does and come back after.
        let distances = drawable.base.lod_group.lod_distances;
        drawable.base.lod_group.lod_distances = [UNSET; 4];
        for (level, ratio) in wanted {
            let request = LevelRequest {
                level,
                ratio,
                replace: true,
            };
            match levels::add_level(&drawable.base, &request) {
                Ok((base, report)) => {
                    if report.skipped.is_none() {
                        drawable.base = base;
                    }
                    reports.push(made(at, &report));
                }
                Err(error) => reports.push(LevelMade {
                    drawable: at,
                    level,
                    high_triangles: 0,
                    triangles: 0,
                    error: 0.0,
                    skipped: Some(error.to_string()),
                }),
            }
        }
        drawable.base.lod_group.lod_distances = distances;
    }
    if reports.is_empty() {
        return Err(ModelError::NoLevel(
            "every level is there, and none is a copy of the high one".to_owned(),
        ));
    }
    if reports.iter().all(|report| report.skipped.is_some()) {
        let why = reports
            .iter()
            .find_map(|report| report.skipped.as_deref())
            .unwrap_or_default();
        return Err(ModelError::NoLevel(why.to_owned()));
    }
    let out = models::write(&dictionary)?;
    models::keeps_bindings(bytes, &out)?;
    Ok((out, reports))
}
