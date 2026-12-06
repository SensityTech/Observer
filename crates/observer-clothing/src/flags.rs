//! The ped behaviour flags Vestium exposes, the ten Durty Cloth Tool documents: bits of the mask a
//! drawable's `compInfos[].flags` and a prop's `propFlags` carry. Values from the community's
//! `ePedVarFlags` (docs.gta.clothing), as Vestium takes them.

pub const FLAGS: [(&str, u32); 10] = [
    ("bulky", 1),
    ("notInCar", 32),
    ("armoured", 512),
    ("lightlyArmoured", 1024),
    ("defaultHelmet", 4096),
    ("randomHelmet", 8192),
    ("flightHelmet", 32768),
    ("hideInFirstPerson", 65536),
    ("usePhysicsHat", 131_072),
    ("pilotHelmet", 262_144),
];

const KNOWN: u32 = {
    let mut mask = 0;
    let mut index = 0;
    while index < FLAGS.len() {
        mask |= FLAGS[index].1;
        index += 1;
    }
    mask
};

/// Keeps the flags above and drops any other bit.
pub fn normalize(mask: u32) -> u32 {
    mask & KNOWN
}
