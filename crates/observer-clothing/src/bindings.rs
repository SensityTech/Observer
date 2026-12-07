//! Which embedded texture each shader of a model binds, read from the file's own pointers.
//!
//! A shader binds an embedded texture by pointing at it; `or-io` turns that pointer into the
//! code the dictionary holds for the texture. Many shipped models give several embedded textures
//! one code (often 0), and the code no longer says which one is bound: `or-io` takes the first.
//! The file still says it, by address: read in place, each texture entry of a shader points at
//! one of the dictionary's textures. Measured on Sensity against CodeWalker, which follows the
//! pointers too.

use or_io::decl::{Resource, View};
use or_io::gta5::{GtaDrawable, PgDictionary};

/// One drawable's embedded textures and what its shaders bind among them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrawableBindings {
    /// The drawable's dictionary, in place order: each texture's name, none for an empty place.
    pub textures: Vec<Option<String>>,
    /// Per shader, in order, per texture entry: the place in `textures` it binds, none for a
    /// texture the drawable does not carry.
    pub shaders: Vec<Vec<Option<usize>>>,
}

impl DrawableBindings {
    /// The names of the embedded textures some shader binds.
    pub fn bound(&self) -> std::collections::BTreeSet<&str> {
        self.shaders
            .iter()
            .flatten()
            .flatten()
            .filter_map(|place| self.textures.get(*place)?.as_deref())
            .collect()
    }
}

/// What the shaders of each drawable of a Legacy `.ydd` bind, in drawable order; none when the
/// file does not read in place.
pub fn of(bytes: &[u8]) -> Option<Vec<DrawableBindings>> {
    let peek = <PgDictionary<GtaDrawable> as Resource>::peek(bytes).ok()?;
    let image = peek.image();
    let root = peek.root().ok()?;
    let drawables = root.entries().ok()?;
    let mut all = Vec::new();
    for index in 0..drawables.as_slice().len() {
        let Some(drawable) = drawables.follow(index).ok()? else {
            continue;
        };
        let mut found = DrawableBindings::default();
        let base = drawable.base();
        let Some(group) = base.shader_group().ok()? else {
            all.push(found);
            continue;
        };
        let mut addresses = Vec::new();
        if let Some(dictionary) = group.texture_dictionary().ok()? {
            let textures = dictionary.entries().ok()?;
            for at in 0..textures.as_slice().len() {
                addresses.push(textures.as_slice()[at].raw());
                let name = textures.follow(at).ok()?.and_then(|texture| {
                    texture
                        .name()
                        .ok()
                        .flatten()
                        .map(|name| name.to_string_lossy().into_owned())
                });
                found.textures.push(name);
            }
        }
        let shaders = group.shaders().ok()?;
        for at in 0..shaders.as_slice().len() {
            let Some(shader) = shaders.follow(at).ok()? else {
                found.shaders.push(Vec::new());
                continue;
            };
            let mut textures = Vec::new();
            for entry in shader.entries().ok()?.views() {
                // A texture entry holds no rows; its pointer is the word after its four bytes and
                // their padding.
                if entry.count != 0 {
                    continue;
                }
                let pointer = image.pointer_at(View::offset(&entry) + 8).ok()?;
                textures.push(
                    addresses
                        .iter()
                        .position(|address| pointer != 0 && *address == pointer),
                );
            }
            found.shaders.push(textures);
        }
        all.push(found);
    }
    Some(all)
}
