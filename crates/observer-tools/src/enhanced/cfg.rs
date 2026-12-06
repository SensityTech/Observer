//! What a cfg command does differently on cfx-server, from Cfx.re's « What's Changed in FiveM for
//! GTAV Enhanced » and from the log of a real cfx-server (2026-12-04).

use observer_domain::readiness::{ReadinessRule, ReadinessSeverity};

/// Settings cfx-server refused as « Command not found », measured with the bare form
/// (`sv_requestParanoia 2`) in its log of 2026-12-04.
pub const NOT_FOUND: [&str; 2] = ["sv_requestParanoia", "sv_endpointPrivacy"];

/// Pools whose `increase_pool_size` cfx-server refused with « Increasing size of pool "X" is not
/// allowed. » in its log of 2026-12-04. It raised `AnimStore`, `CWeaponComponentInfo`,
/// `FragmentStore`, `fwDynamicArchetypeComponent`, `InteriorProxy`, `PortalInst`, `StaticBounds`
/// and `TxdStore` the same day; pools in neither list were not measured.
pub const POOLS_NOT_ALLOWED: [&str; 16] = [
    "AttachmentExtension",
    "Building",
    "CDoorSyncData",
    "CMoveObject",
    "CNetObjDoor",
    "EntityDescPool",
    "fragInstGta",
    "LightEntity",
    "netGameEvent",
    "Object",
    "ObjectIntelligence",
    "OcclusionInteriorInfo",
    "OcclusionPathNode",
    "OcclusionPortalEntity",
    "OcclusionPortalInfo",
    "ScaleformStore",
];

/// Removed on Enhanced (« Removed Features »).
const REMOVED: [&str; 2] = ["sv_netHttp2", "onesync_automaticResend"];
/// Kept for compatibility, with no effect (« Deprecated & Compatibility Variables »).
const NO_EFFECT: [&str; 2] = ["onesync_enableBeyond", "sv_enhancedHostSupport"];
/// With a replacement: `sv_syncTickRate`, and `sv_entityLockdown` (the page) or orphan mode (the
/// log).
const REPLACED: [&str; 2] = ["sv_useAccurateSends", "sv_protectServerEntities"];

/// What one finding of the cfg says, before its place is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub rule: ReadinessRule,
    pub severity: ReadinessSeverity,
    pub subject: String,
}

impl Hit {
    fn new(rule: ReadinessRule, severity: ReadinessSeverity, subject: &str) -> Self {
        Self {
            rule,
            severity,
            subject: subject.to_owned(),
        }
    }
}

/// Reads the commands of a cfg chain in the order FXServer runs them.
#[derive(Debug, Default)]
pub struct Commands {
    tcp: u32,
    udp: u32,
}

impl Commands {
    /// What the command of `words` (as `observer_fxserver::command::words` cuts it) changes.
    pub fn command(&mut self, words: &[String]) -> Option<Hit> {
        let (name, args) = words.split_first()?;
        let command = name.to_ascii_lowercase();
        match command.as_str() {
            "endpoint_add_tcp" | "endpoint_add_udp" => {
                let (count, protocol) = if command.ends_with("tcp") {
                    (&mut self.tcp, "tcp")
                } else {
                    (&mut self.udp, "udp")
                };
                *count += 1;
                (*count > 1).then(|| Hit::new(ReadinessRule::Endpoints, ReadinessSeverity::Check, protocol))
            }
            "increase_pool_size" => {
                let pool = args.first()?;
                let known = POOLS_NOT_ALLOWED
                    .into_iter()
                    .find(|known| known.eq_ignore_ascii_case(pool))?;
                Some(Hit::new(
                    ReadinessRule::PoolNotAllowed,
                    ReadinessSeverity::Check,
                    known,
                ))
            }
            "set" | "sets" | "setr" | "seta" => {
                let (convar, rest) = args.split_first()?;
                convar_hit(convar, rest.first().map(String::as_str))
            }
            _ => convar_hit(name, args.first().map(String::as_str)),
        }
    }
}

/// What setting `convar` to `value` changes, by `set` or by its name alone. A name alone with no
/// value only prints the convar, except the commands cfx-server does not know, which fail either
/// way.
pub fn convar_hit(convar: &str, value: Option<&str>) -> Option<Hit> {
    let named = |known: &str| convar.eq_ignore_ascii_case(known);
    let pick = |list: &[&'static str]| list.iter().copied().find(|known| named(known));
    if let Some(known) = pick(&NOT_FOUND) {
        return Some(Hit::new(
            ReadinessRule::CommandNotFound,
            ReadinessSeverity::Check,
            known,
        ));
    }
    let value = value?.trim();
    if named("onesync") {
        let mode = value.to_ascii_lowercase();
        return matches!(mode.as_str(), "legacy" | "off" | "false" | "0")
            .then(|| Hit::new(ReadinessRule::OnesyncMode, ReadinessSeverity::Check, &mode));
    }
    if named("moo") {
        return (value == "31337")
            .then(|| Hit::new(ReadinessRule::DevMode, ReadinessSeverity::Convert, "moo"));
    }
    if named("sv_enforceGameBuild") {
        return (value != "1").then(|| Hit::new(ReadinessRule::GameBuild, ReadinessSeverity::Check, value));
    }
    if let Some(known) = pick(&REMOVED) {
        return Some(Hit::new(
            ReadinessRule::RemovedConvar,
            ReadinessSeverity::Check,
            known,
        ));
    }
    if let Some(known) = pick(&NO_EFFECT) {
        return Some(Hit::new(
            ReadinessRule::NoEffectConvar,
            ReadinessSeverity::Check,
            known,
        ));
    }
    pick(&REPLACED).map(|known| Hit::new(ReadinessRule::ReplacedConvar, ReadinessSeverity::Convert, known))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace()
            .map(|word| word.trim_matches('"').to_owned())
            .collect()
    }

    fn hit(line: &str) -> Option<(ReadinessRule, ReadinessSeverity, String)> {
        Commands::default()
            .command(&words(line))
            .map(|hit| (hit.rule, hit.severity, hit.subject))
    }

    #[test]
    fn settings_cfx_server_does_not_know_are_found_bare_or_set() {
        let found = Some((
            ReadinessRule::CommandNotFound,
            ReadinessSeverity::Check,
            "sv_requestParanoia".to_owned(),
        ));
        assert_eq!(hit("sv_requestParanoia 2"), found);
        assert_eq!(hit("set SV_REQUESTPARANOIA 2"), found);
        assert_eq!(
            hit("sv_endpointprivacy true").map(|(rule, ..)| rule),
            Some(ReadinessRule::CommandNotFound)
        );
    }

    #[test]
    fn only_the_pools_cfx_server_refused_are_found() {
        assert_eq!(
            hit("increase_pool_size \"cmoveobject\" 1000"),
            Some((
                ReadinessRule::PoolNotAllowed,
                ReadinessSeverity::Check,
                "CMoveObject".to_owned()
            ))
        );
        assert_eq!(hit("increase_pool_size \"TxdStore\" 50000"), None);
        assert_eq!(hit("increase_pool_size \"SomeOtherPool\" 10"), None);
    }

    #[test]
    fn the_second_endpoint_of_a_protocol_is_found_not_the_first() {
        let mut commands = Commands::default();
        assert_eq!(commands.command(&words("endpoint_add_tcp 0.0.0.0:30120")), None);
        assert_eq!(commands.command(&words("endpoint_add_udp 0.0.0.0:30120")), None);
        let second = commands.command(&words("endpoint_add_tcp [::]:30120"));
        assert_eq!(
            second.map(|hit| (hit.rule, hit.subject)),
            Some((ReadinessRule::Endpoints, "tcp".to_owned()))
        );
    }

    #[test]
    fn onesync_modes_other_than_big_are_found() {
        assert_eq!(
            hit("set onesync legacy").map(|(rule, _, subject)| (rule, subject)),
            Some((ReadinessRule::OnesyncMode, "legacy".to_owned()))
        );
        assert_eq!(
            hit("onesync off").map(|(rule, ..)| rule),
            Some(ReadinessRule::OnesyncMode)
        );
        assert_eq!(hit("set onesync on"), None);
    }

    #[test]
    fn developer_mode_through_moo_is_found_only_with_its_value() {
        assert_eq!(
            hit("set moo 31337").map(|(rule, severity, _)| (rule, severity)),
            Some((ReadinessRule::DevMode, ReadinessSeverity::Convert))
        );
        assert_eq!(hit("set moo 1"), None);
    }

    #[test]
    fn removed_no_effect_and_replaced_convars_are_told_apart() {
        assert_eq!(
            hit("set sv_netHttp2 true").map(|(rule, ..)| rule),
            Some(ReadinessRule::RemovedConvar)
        );
        assert_eq!(
            hit("set onesync_enableBeyond true").map(|(rule, ..)| rule),
            Some(ReadinessRule::NoEffectConvar)
        );
        assert_eq!(
            hit("sv_protectServerEntities true").map(|(rule, severity, _)| (rule, severity)),
            Some((ReadinessRule::ReplacedConvar, ReadinessSeverity::Convert))
        );
        assert_eq!(hit("set sv_hostname test"), None);
    }

    #[test]
    fn a_game_build_other_than_one_is_found() {
        assert_eq!(
            hit("sv_enforceGameBuild 3258").map(|(rule, _, subject)| (rule, subject)),
            Some((ReadinessRule::GameBuild, "3258".to_owned()))
        );
        assert_eq!(hit("set sv_enforceGameBuild 1"), None);
    }

    #[test]
    fn a_bare_name_without_a_value_sets_nothing() {
        assert_eq!(hit("sv_netHttp2"), None);
    }
}
