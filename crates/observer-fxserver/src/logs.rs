//! What the bridge reports of the lines the server's resources write to their log channels. Each
//! line is read on its own: one odd line never loses the others. Observer's service checks them
//! again against the channels' limits.

use serde_json::Value;

use crate::bridge::REPORT_TYPE;
use crate::trace::TraceKind;

/// The bridge sends at most 100 lines a report.
const MAX_LINES: usize = 200;
const MAX_FIELDS: usize = 64;
/// Past the longest text the bridge lets through, in bytes.
const MAX_TEXT_BYTES: usize = 16 * 1024;

/// A report of the bridge's lines, and when Observer received it.
#[derive(Debug, Clone, PartialEq)]
pub struct LogReport {
    pub generation: u32,
    /// Unix milliseconds.
    pub at_ms: i64,
    pub lines: Vec<ReportedLine>,
    /// The lines the bridge refused since its last report for going past a resource's rate, by
    /// resource.
    pub dropped: Vec<(String, u64)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportedLine {
    pub channel: String,
    pub text: String,
    pub fields: Vec<(String, String)>,
    /// `info`, `success`, `warning` or `error`, as the resource gave it.
    pub level: Option<String>,
    pub player: Option<ReportedPlayer>,
    pub target: Option<ReportedPlayer>,
    /// The resource that called the export, as FXServer named it to the bridge.
    pub resource: Option<String>,
    pub private: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportedPlayer {
    pub server_id: Option<u32>,
    pub license: Option<String>,
    pub name: Option<String>,
    pub label: Option<String>,
}

/// The lines and the drops of a report.
pub type LogReportKind = (Vec<ReportedLine>, Vec<(String, u64)>);

/// The bridge's log report in a trace, if the trace is one. Like the other reports, only the
/// bridge of this start, named `bridge`, may send it.
pub fn from_trace(trace: &TraceKind, bridge: &str) -> Option<LogReportKind> {
    let TraceKind::Script { resource, payload } = trace else {
        return None;
    };
    if resource != bridge
        || payload.get("type").and_then(Value::as_str) != Some(REPORT_TYPE)
        || payload.get("kind").and_then(Value::as_str) != Some("logs")
    {
        return None;
    }
    let lines = payload
        .get("lines")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(line)
        .take(MAX_LINES)
        .collect();
    let dropped = payload
        .get("dropped")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(resource, count)| Some((resource.clone(), count.as_u64()?)))
        .take(MAX_LINES)
        .collect();
    Some((lines, dropped))
}

fn line(entry: &Value) -> Option<ReportedLine> {
    Some(ReportedLine {
        channel: text(entry.get("channel"))?,
        text: text(entry.get("text")).unwrap_or_default(),
        fields: entry
            .get("fields")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|pair| {
                let pair = pair.as_array()?;
                Some((text(pair.first())?, text(pair.get(1))?))
            })
            .take(MAX_FIELDS)
            .collect(),
        level: text(entry.get("level")),
        player: entry.get("player").and_then(player),
        target: entry.get("target").and_then(player),
        resource: text(entry.get("resource")),
        private: entry.get("private").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn player(player: &Value) -> Option<ReportedPlayer> {
    player.is_object().then(|| ReportedPlayer {
        server_id: player
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|id| u32::try_from(id).ok())
            .filter(|&id| id > 0),
        license: text(player.get("license")),
        name: text(player.get("name")),
        label: text(player.get("label")),
    })
}

fn text(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?;
    let mut end = text.len().min(MAX_TEXT_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    Some(text[..end].to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const BRIDGE: &str = "a1b2c3";

    fn trace(resource: &str, payload: Value) -> TraceKind {
        TraceKind::Script {
            resource: resource.to_owned(),
            payload,
        }
    }

    #[test]
    fn a_report_carries_each_line_with_its_fields_in_order_and_its_player() {
        let payload = json!({
            "type": "observer", "kind": "logs",
            "lines": [
                {
                    "channel": "bank", "text": "Deposit", "resource": "sensity", "private": true,
                    "fields": [["amount", "500"], ["account", "main"]], "level": "warning",
                    "player": { "id": 12, "license": "license:abc", "name": "Ada", "label": "Staff" },
                    "target": { "license": "license:def", "label": "Suspect" },
                },
                { "text": "no channel" },
                { "channel": "garage", "fields": [["odd"], 4, ["key", 5]] },
            ],
            "dropped": { "spam": 40 },
        });

        let (lines, dropped) = from_trace(&trace(BRIDGE, payload), BRIDGE).unwrap();

        assert_eq!(
            lines,
            [
                ReportedLine {
                    channel: "bank".to_owned(),
                    text: "Deposit".to_owned(),
                    fields: vec![
                        ("amount".to_owned(), "500".to_owned()),
                        ("account".to_owned(), "main".to_owned())
                    ],
                    level: Some("warning".to_owned()),
                    player: Some(ReportedPlayer {
                        server_id: Some(12),
                        license: Some("license:abc".to_owned()),
                        name: Some("Ada".to_owned()),
                        label: Some("Staff".to_owned()),
                    }),
                    target: Some(ReportedPlayer {
                        license: Some("license:def".to_owned()),
                        label: Some("Suspect".to_owned()),
                        ..ReportedPlayer::default()
                    }),
                    resource: Some("sensity".to_owned()),
                    private: true,
                },
                ReportedLine {
                    channel: "garage".to_owned(),
                    ..ReportedLine::default()
                },
            ]
        );
        assert_eq!(dropped, [("spam".to_owned(), 40)]);
    }

    #[test]
    fn only_this_starts_bridge_reports_lines() {
        let payload = json!({ "type": "observer", "kind": "logs", "lines": [{ "channel": "bank" }] });

        assert!(from_trace(&trace("other", payload.clone()), BRIDGE).is_none());
        assert!(
            from_trace(
                &trace(BRIDGE, json!({ "type": "observer", "kind": "labels" })),
                BRIDGE
            )
            .is_none()
        );
        assert_eq!(from_trace(&trace(BRIDGE, payload), BRIDGE).unwrap().0.len(), 1);
    }

    #[test]
    fn a_text_past_its_bound_is_cut_on_a_character() {
        let long = "é".repeat(MAX_TEXT_BYTES);
        let payload =
            json!({ "type": "observer", "kind": "logs", "lines": [{ "channel": "bank", "text": long }] });

        let (lines, _) = from_trace(&trace(BRIDGE, payload), BRIDGE).unwrap();

        assert_eq!(lines[0].text.len(), MAX_TEXT_BYTES);
    }
}
