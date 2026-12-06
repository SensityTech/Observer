//! What an incoming file is, read from its name alone, ported from Vestium's `clothNames.ts`:
//! `<slot>_<num>[_u|_r][_N].ydd` for a drawable (`_1` first person, `_2` and on the alternates),
//! `<slot>_diff_<num>_<a-z>[_uni|_whi|_whole].ytd` for a texture, `<base>.yld` for its physics. A
//! FiveM name's prefix up to `^` is a hint of the gender; so are the folders above it. What cannot
//! be read waits for the user with a reason.

use std::collections::{BTreeMap, BTreeSet};

use observer_domain::clothing::{Gender, ImportSuggestion, Skin, Slot, Unresolved, UnresolvedReason};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawableExt {
    Ydd,
    Yld,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawableName {
    pub slot: Slot,
    /// The number in the name; the place is given again when the garment comes in.
    pub number: u16,
    pub skin: Option<Skin>,
    /// 0 for the model, 1 for first person, 2 and on for the alternates.
    pub variant: u16,
    pub gender_hint: Option<Gender>,
    pub ext: DrawableExt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureName {
    pub slot: Slot,
    pub number: u16,
    pub letter: char,
    pub gender_hint: Option<Gender>,
}

pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn split_extension(name: &str) -> (&str, String) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => (&name[..dot], name[dot + 1..].to_ascii_lowercase()),
        _ => (name, String::new()),
    }
}

fn strip_prefix(stem: &str) -> &str {
    stem.rfind('^').map_or(stem, |caret| &stem[caret + 1..])
}

fn gender_of_segment(segment: &str) -> Option<Gender> {
    if segment.contains("mp_f_") || segment.contains("_f_freemode") {
        return Some(Gender::Female);
    }
    if segment.contains("mp_m_") || segment.contains("_m_freemode") {
        return Some(Gender::Male);
    }
    let tokens: Vec<&str> = segment.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    if tokens.iter().any(|token| matches!(*token, "female" | "femme")) {
        return Some(Gender::Female);
    }
    if tokens.iter().any(|token| matches!(*token, "male" | "homme")) {
        return Some(Gender::Male);
    }
    // Durty Cloth Tool's short markers: `jacket_f_01.ydd`, `f_pack/`.
    if tokens.contains(&"f") {
        return Some(Gender::Female);
    }
    tokens.contains(&"m").then_some(Gender::Male)
}

/// The file's name first, its prefix included, then its folders from the nearest.
pub fn gender_of_path(path: &str) -> Option<Gender> {
    path.to_lowercase()
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty())
        .rev()
        .find_map(gender_of_segment)
}

fn digits(text: &str, most: usize) -> Option<(u16, &str)> {
    let length = text.bytes().take_while(u8::is_ascii_digit).count();
    if length == 0 || length > most {
        return None;
    }
    Some((text[..length].parse().ok()?, &text[length..]))
}

/// The slot a stem starts with, and what follows its `_`.
fn slot_prefix(stem: &str) -> Option<(Slot, &str)> {
    let props = Slot::ALL.into_iter().filter(|slot| slot.is_prop());
    let components = Slot::ALL.into_iter().filter(|slot| slot.is_component());
    props.chain(components).find_map(|slot| {
        let rest = stem.strip_prefix(slot.name())?.strip_prefix('_')?;
        Some((slot, rest))
    })
}

pub fn parse_drawable(path: &str) -> Option<DrawableName> {
    let raw = file_name(path).to_lowercase();
    let (stem, ext) = split_extension(&raw);
    let ext = match ext.as_str() {
        "ydd" => DrawableExt::Ydd,
        "yld" => DrawableExt::Yld,
        _ => return None,
    };
    let (slot, rest) = slot_prefix(strip_prefix(stem))?;
    let (number, mut rest) = digits(rest, 3)?;
    let mut skin = None;
    for (suffix, value) in [("_u", Skin::U), ("_r", Skin::R)] {
        if let Some(after) = rest
            .strip_prefix(suffix)
            .filter(|after| after.is_empty() || after.starts_with('_'))
        {
            skin = Some(value);
            rest = after;
            break;
        }
    }
    let mut variant = 0;
    if let Some(after) = rest.strip_prefix('_') {
        if after.is_empty() || !after.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        variant = after.parse().ok()?;
        rest = "";
    }
    if !rest.is_empty() {
        return None;
    }
    Some(DrawableName {
        slot,
        number,
        skin,
        variant,
        gender_hint: gender_of_segment(&raw),
        ext,
    })
}

pub fn parse_texture(path: &str) -> Option<TextureName> {
    let raw = file_name(path).to_lowercase();
    let (stem, ext) = split_extension(&raw);
    if ext != "ytd" {
        return None;
    }
    let (slot, rest) = slot_prefix(strip_prefix(stem))?;
    let (number, rest) = digits(rest.strip_prefix("diff_")?, 3)?;
    let rest = rest.strip_prefix('_')?;
    let letter = rest.chars().next().filter(char::is_ascii_lowercase)?;
    let rest = &rest[1..];
    if !(rest.is_empty() || matches!(rest, "_uni" | "_whole" | "_whi")) {
        return None;
    }
    Some(TextureName {
        slot,
        number,
        letter,
        gender_hint: gender_of_segment(&raw),
    })
}

/// A garment the names were enough for: its model and the files that go with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub gender: Gender,
    pub slot: Slot,
    pub number: u16,
    /// None for a prop; `u` for a component whose name did not say.
    pub skin: Option<Skin>,
    pub skin_defaulted: bool,
    pub label: String,
    pub file: String,
    pub first_person: Option<String>,
    pub alternates: Vec<String>,
    pub physics: Option<String>,
    /// By letter, `a` first.
    pub textures: Vec<String>,
    pub letters: Vec<char>,
    pub source_file_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Grouped {
    pub resolved: Vec<Resolved>,
    pub unresolved: Vec<Unresolved>,
}

struct Pending {
    slot: Slot,
    number: u16,
    skin: Option<Skin>,
    skin_defaulted: bool,
    link: String,
    base: Option<String>,
    order: usize,
    first_person: Option<String>,
    alternates: Vec<(u16, String)>,
    physics: Option<String>,
    conflicts: Vec<String>,
}

struct PendingTexture {
    file: String,
    letter: char,
    slot: Slot,
    number: u16,
}

fn unresolved(file: &str, reason: UnresolvedReason, suggestion: Option<ImportSuggestion>) -> Unresolved {
    Unresolved {
        file: file.to_owned(),
        reason,
        gender_hint: gender_of_path(file),
        suggestion,
        linked: Vec::new(),
    }
}

fn suggestion(slot: Slot, skin: Option<Skin>, number: u16) -> ImportSuggestion {
    ImportSuggestion {
        slot,
        skin,
        number: Some(number),
    }
}

/// The files read so far, by model and by the model their textures go with, in the order met.
#[derive(Default)]
struct Collector {
    groups: BTreeMap<String, Pending>,
    group_order: Vec<String>,
    textures: BTreeMap<String, Vec<PendingTexture>>,
    texture_order: Vec<String>,
    unresolved: Vec<Unresolved>,
}

impl Collector {
    fn drawable(&mut self, index: usize, path: &str, folder: &str, parsed: &DrawableName) {
        let skin_key = parsed.skin.map_or("", Skin::as_str);
        let key = format!("{folder}|{}|{}|{skin_key}", parsed.slot.name(), parsed.number);
        let component = parsed.slot.is_component();
        let order = &mut self.group_order;
        let pending = self.groups.entry(key.clone()).or_insert_with(|| {
            order.push(key);
            Pending {
                slot: parsed.slot,
                number: parsed.number,
                skin: component.then(|| parsed.skin.unwrap_or_default()),
                skin_defaulted: component && parsed.skin.is_none(),
                link: format!("{folder}|{}|{}", parsed.slot.name(), parsed.number),
                base: None,
                order: usize::MAX,
                first_person: None,
                alternates: Vec::new(),
                physics: None,
                conflicts: Vec::new(),
            }
        });
        let path = path.to_owned();
        match (parsed.ext, parsed.variant) {
            (DrawableExt::Yld, 0) if pending.physics.is_none() => pending.physics = Some(path),
            (DrawableExt::Ydd, 0) if pending.base.is_none() => {
                pending.base = Some(path);
                pending.order = index;
            }
            (DrawableExt::Ydd, 1) if pending.first_person.is_none() => pending.first_person = Some(path),
            (DrawableExt::Ydd, variant) if variant > 1 => pending.alternates.push((variant, path)),
            _ => pending.conflicts.push(path),
        }
    }

    fn texture(&mut self, path: &str, folder: &str, parsed: &TextureName) {
        let link = format!("{folder}|{}|{}", parsed.slot.name(), parsed.number);
        if !self.textures.contains_key(&link) {
            self.texture_order.push(link.clone());
        }
        self.textures.entry(link).or_default().push(PendingTexture {
            file: path.to_owned(),
            letter: parsed.letter,
            slot: parsed.slot,
            number: parsed.number,
        });
    }

    /// One garment, or why it waits: no model, or no gender.
    fn resolve(
        &mut self,
        pending: Pending,
        forced: Option<Gender>,
        consumed: &mut BTreeSet<String>,
    ) -> Option<(usize, Resolved)> {
        let mut alternates = pending.alternates;
        alternates.sort_by_key(|(variant, _)| *variant);
        let alternates: Vec<String> = alternates.into_iter().map(|(_, file)| file).collect();
        let linked: Vec<String> = pending
            .first_person
            .iter()
            .chain(alternates.iter())
            .chain(pending.physics.iter())
            .cloned()
            .collect();
        let hint = suggestion(pending.slot, pending.skin, pending.number);
        let Some(base) = pending.base else {
            for file in linked.iter().chain(pending.conflicts.iter()) {
                self.unresolved.push(unresolved(
                    file,
                    UnresolvedReason::OrphanLinked,
                    Some(hint.clone()),
                ));
            }
            return None;
        };
        for file in &pending.conflicts {
            self.unresolved.push(unresolved(
                file,
                UnresolvedReason::ConflictingFile,
                Some(hint.clone()),
            ));
        }
        let mut found: Vec<&PendingTexture> = self
            .textures
            .get(&pending.link)
            .map(|list| list.iter().collect())
            .unwrap_or_default();
        if !found.is_empty() {
            consumed.insert(pending.link.clone());
        }
        found.sort_by(|a, b| a.letter.cmp(&b.letter).then_with(|| a.file.cmp(&b.file)));
        let textures: Vec<String> = found.iter().map(|texture| texture.file.clone()).collect();
        let letters = found.iter().map(|texture| texture.letter).collect();
        let gender = forced.or_else(|| gender_of_path(&base)).or_else(|| {
            linked
                .iter()
                .chain(textures.iter())
                .find_map(|file| gender_of_path(file))
        });
        let Some(gender) = gender else {
            let mut all = linked;
            all.extend(textures);
            self.unresolved.push(Unresolved {
                file: base,
                reason: UnresolvedReason::MissingGender,
                gender_hint: None,
                suggestion: Some(hint),
                linked: all,
            });
            return None;
        };
        Some((
            pending.order,
            Resolved {
                gender,
                slot: pending.slot,
                number: pending.number,
                skin: pending.skin,
                skin_defaulted: pending.skin_defaulted,
                label: format!("{}_{:03}", pending.slot.name(), pending.number),
                source_file_name: file_name(&base).to_owned(),
                file: base,
                first_person: pending.first_person,
                alternates,
                physics: pending.physics,
                textures,
                letters,
            },
        ))
    }

    fn finish(mut self, forced: Option<Gender>) -> Grouped {
        let mut resolved = Vec::new();
        let mut consumed = BTreeSet::new();
        for key in std::mem::take(&mut self.group_order) {
            let Some(pending) = self.groups.remove(&key) else {
                continue;
            };
            resolved.extend(self.resolve(pending, forced, &mut consumed));
        }
        for link in std::mem::take(&mut self.texture_order) {
            if consumed.contains(&link) {
                continue;
            }
            for texture in self.textures.remove(&link).unwrap_or_default() {
                let hint = suggestion(texture.slot, None, texture.number);
                self.unresolved.push(unresolved(
                    &texture.file,
                    UnresolvedReason::OrphanTexture,
                    Some(hint),
                ));
            }
        }
        resolved.sort_by_key(|(order, _)| *order);
        Grouped {
            resolved: resolved.into_iter().map(|(_, group)| group).collect(),
            unresolved: self.unresolved,
        }
    }
}

/// Groups files into garments: one per model, with the textures, first-person model, alternates
/// and physics found in the same folder. A forced gender stands for "Male only" and "Female only".
pub fn group(paths: &[String], forced: Option<Gender>) -> Grouped {
    let mut collector = Collector::default();
    let mut seen = BTreeSet::new();
    for (index, path) in paths.iter().enumerate() {
        let canonical = path.replace('\\', "/").to_lowercase();
        if !seen.insert(canonical.clone()) {
            continue;
        }
        let name = file_name(path);
        let folder = &canonical[..canonical.len() - name.len()];
        let (_, ext) = split_extension(name);
        let read = match ext.as_str() {
            "ydd" | "yld" => {
                parse_drawable(name).map(|parsed| collector.drawable(index, path, folder, &parsed))
            }
            "ytd" => parse_texture(name).map(|parsed| collector.texture(path, folder, &parsed)),
            _ => {
                collector
                    .unresolved
                    .push(unresolved(path, UnresolvedReason::UnsupportedExtension, None));
                continue;
            }
        };
        if read.is_none() {
            collector
                .unresolved
                .push(unresolved(path, UnresolvedReason::UnrecognizedName, None));
        }
    }
    collector.finish(forced)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_streamed_name_reads_after_its_caret() {
        let name =
            parse_drawable("stream/x/mp_m_freemode_01_mp_m_c_pack^jbib_012_r_1.ydd").expect("a drawable");
        assert_eq!(
            (name.slot, name.number, name.skin, name.variant),
            (Slot::Jbib, 12, Some(Skin::R), 1)
        );
        assert_eq!(name.gender_hint, Some(Gender::Male));
        let prop = parse_drawable("mp_f_freemode_01_p_mp_f_c_pack^p_head_003.ydd").expect("a prop");
        assert_eq!(
            (prop.slot, prop.skin, prop.gender_hint),
            (Slot::PHead, None, Some(Gender::Female))
        );
        let texture = parse_texture("mp_m_freemode_01_mp_m_c^berd_diff_007_c_whi.ytd").expect("a texture");
        assert_eq!(
            (texture.slot, texture.number, texture.letter),
            (Slot::Berd, 7, 'c')
        );
        assert_eq!(parse_drawable("jbib_1234_u.ydd"), None);
        assert_eq!(
            parse_texture("jbib_diff_001_A_uni.ytd").map(|t| t.letter),
            Some('a')
        );
    }

    #[test]
    fn a_folder_of_files_groups_into_garments_with_their_textures_and_alternates() {
        let paths: Vec<String> = [
            "male/jbib_000_u.ydd",
            "male/jbib_000_u_1.ydd",
            "male/jbib_000_u.yld",
            "male/jbib_diff_000_b_uni.ytd",
            "male/jbib_diff_000_a_uni.ytd",
            "male/jbib_diff_004_a_uni.ytd",
            "lowr_000_u.ydd",
            "readme.txt",
        ]
        .map(str::to_owned)
        .to_vec();
        let grouped = group(&paths, None);
        assert_eq!(grouped.resolved.len(), 1);
        let jbib = &grouped.resolved[0];
        assert_eq!(
            jbib.textures,
            ["male/jbib_diff_000_a_uni.ytd", "male/jbib_diff_000_b_uni.ytd"]
        );
        assert_eq!(jbib.first_person.as_deref(), Some("male/jbib_000_u_1.ydd"));
        assert_eq!(jbib.physics.as_deref(), Some("male/jbib_000_u.yld"));
        let reasons: Vec<_> = grouped
            .unresolved
            .iter()
            .map(|entry| (entry.file.as_str(), entry.reason))
            .collect();
        assert!(reasons.contains(&("lowr_000_u.ydd", UnresolvedReason::MissingGender)));
        assert!(reasons.contains(&("readme.txt", UnresolvedReason::UnsupportedExtension)));
        assert!(reasons.contains(&("male/jbib_diff_004_a_uni.ytd", UnresolvedReason::OrphanTexture)));
    }
}
