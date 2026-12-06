//! What cfx-server, the server of FiveM for GTAV Enhanced, reads otherwise than FXServer, as far as
//! it is known: from Cfx.re's "What's Changed in FiveM for GTAV Enhanced", and from the log of a
//! cfx-server that ran a FiveM Legacy cfg on 2026-12-04. No source of cfx-server is public. The
//! setup's cfg check reports what a cfg sets of it, and the convar catalog lists it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::convars::{Convar, ConvarKind, ConvarRange};

/// Cfx.re's page of what changes with FiveM for GTAV Enhanced.
pub const SOURCE: &str = "https://docs.fivem.net/docs/developers/legacy-vs-enhanced/";

/// What became of a convar or a command of FXServer on cfx-server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EnhancedChange {
    /// It still reads, and does nothing.
    NoEffect,
    /// It is gone: Cfx.re says so, or cfx-server answers `Command not found`.
    Removed,
}

/// A convar or a command of FXServer that cfx-server reads otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct EnhancedConvar {
    /// As FXServer spells it.
    pub name: String,
    pub change: EnhancedChange,
    /// What to set instead, when Cfx.re says.
    pub instead: Option<String>,
}

/// The convars cfx-server has of its own, and those it reads otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct EnhancedConvars {
    /// [`SOURCE`].
    pub source: String,
    pub added: Vec<Convar>,
    pub changed: Vec<EnhancedConvar>,
}

/// `(name, change, instead)`. `sv_requestParanoia` and `sv_endpointprivacy` are the measured ones:
/// cfx-server answered `Command not found` to each on 2026-12-04. To `sv_protectServerEntities` it
/// answered `is not implemented. Use orphan mode instead.`, where Cfx.re's page names
/// `sv_entityLockdown`.
const CHANGED: [(&str, EnhancedChange, Option<&str>); 10] = [
    ("onesync_enableBeyond", EnhancedChange::NoEffect, None),
    ("sv_enhancedHostSupport", EnhancedChange::NoEffect, None),
    (
        "sv_protectServerEntities",
        EnhancedChange::NoEffect,
        Some("sv_entityLockdown"),
    ),
    ("sv_netHttp2", EnhancedChange::Removed, None),
    ("onesync_automaticResend", EnhancedChange::Removed, None),
    (
        "sv_useAccurateSends",
        EnhancedChange::Removed,
        Some("sv_syncTickRate"),
    ),
    ("moo", EnhancedChange::Removed, Some("sv_devMode")),
    ("svgui", EnhancedChange::Removed, None),
    ("sv_requestParanoia", EnhancedChange::Removed, None),
    ("sv_endpointprivacy", EnhancedChange::Removed, None),
];

/// The pools a cfg cannot grow with `increase_pool_size` on cfx-server, which answered
/// `Increasing size of pool "<name>" is not allowed.` for each on 2026-12-04. It grew eight others
/// that night (`TxdStore`, `AnimStore`, `FragmentStore`…); a pool of neither list was not tried.
pub const FIXED_POOLS: [&str; 16] = [
    "AttachmentExtension",
    "Building",
    "CDoorSyncData",
    "CMoveObject",
    "CNetObjDoor",
    "EntityDescPool",
    "LightEntity",
    "Object",
    "ObjectIntelligence",
    "OcclusionInteriorInfo",
    "OcclusionPathNode",
    "OcclusionPortalEntity",
    "OcclusionPortalInfo",
    "ScaleformStore",
    "fragInstGta",
    "netGameEvent",
];

/// What cfx-server does otherwise with the convar or command `name`, which it reads without
/// regard to case as FXServer does.
pub fn changed(name: &str) -> Option<EnhancedConvar> {
    CHANGED
        .iter()
        .find(|(known, ..)| known.eq_ignore_ascii_case(name))
        .map(|&(name, change, instead)| EnhancedConvar {
            name: name.to_owned(),
            change,
            instead: instead.map(str::to_owned),
        })
}

/// Whether cfx-server refused to grow the pool `name`.
pub fn fixed_pool(name: &str) -> bool {
    FIXED_POOLS.contains(&name)
}

/// What the convar catalog says of cfx-server: the three convars Cfx.re's page adds, with what it
/// says of them, and the changed ones.
pub fn convars() -> EnhancedConvars {
    let added = |name: &str, kind, default: Option<&str>, range, description: &str| Convar {
        name: name.to_owned(),
        kind: Some(kind),
        cpp_type: None,
        default: default.map(str::to_owned),
        default_expression: None,
        values: Vec::new(),
        open: false,
        range,
        flags: None,
        platform: None,
        declared: true,
        description: Some(description.to_owned()),
        sources: Vec::new(),
    };
    EnhancedConvars {
        source: SOURCE.to_owned(),
        added: vec![
            added(
                "sv_devMode",
                ConvarKind::Bool,
                None,
                None,
                "Lets clients turn on their developer mode, which `+set moo 31337` did before.",
            ),
            added(
                "sv_resourceFileDownloadTimeout",
                ConvarKind::Int,
                None,
                None,
                "How long a download of a resource's file over HTTP may take before it is cancelled, in \
                 milliseconds. Two minutes by default.",
            ),
            added(
                "sv_syncTickRate",
                ConvarKind::Int,
                Some("60"),
                Some(ConvarRange { min: 1, max: 120 }),
                "The tick rate of the sync thread. Higher values can reduce latency but cost CPU. It \
                 replaces sv_useAccurateSends.",
            ),
        ],
        changed: CHANGED.iter().filter_map(|(name, ..)| changed(name)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_found_whatever_its_case_with_what_to_set_instead() {
        assert_eq!(
            changed("SV_USEACCURATESENDS"),
            Some(EnhancedConvar {
                name: "sv_useAccurateSends".to_owned(),
                change: EnhancedChange::Removed,
                instead: Some("sv_syncTickRate".to_owned()),
            })
        );
        assert_eq!(
            changed("sv_requestparanoia").unwrap().change,
            EnhancedChange::Removed
        );
        assert_eq!(
            changed("onesync_enableBeyond").unwrap().change,
            EnhancedChange::NoEffect
        );
        assert_eq!(changed("sv_hostname"), None);
        assert!(fixed_pool("CMoveObject"));
        assert!(!fixed_pool("TxdStore"));
    }

    #[test]
    fn the_catalog_lists_every_change_and_the_three_new_convars_in_order() {
        let convars = convars();

        let added: Vec<_> = convars.added.iter().map(|convar| convar.name.as_str()).collect();
        assert_eq!(
            added,
            ["sv_devMode", "sv_resourceFileDownloadTimeout", "sv_syncTickRate"]
        );
        assert_eq!(convars.changed.len(), CHANGED.len());
        assert_eq!(convars.source, SOURCE);
    }
}
