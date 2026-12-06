//! `observer tools readiness`: the report on moving the server to FiveM for GTAV Enhanced, which
//! reads the server folder and writes nothing, whether Observer runs or not.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, bail};
use clap::Args;
use observer_domain::edition::Edition;
use observer_domain::readiness::{ReadinessReport, ReadinessSeverity};
use observer_fxserver::layout::{Flavour, Layout};
use observer_tools::enhanced::{self, Input};

use super::{GROUPS_LEFT, readable, stored};
use crate::config::Config;

#[derive(Debug, Args)]
pub struct ReadinessArgs {
    /// Print the report as JSON.
    #[arg(long)]
    json: bool,
    /// The server folder; the launch settings' by default.
    #[arg(long, value_name = "DIR")]
    data: Option<PathBuf>,
    /// The cfg FXServer runs, relative to the server folder; the launch settings' by default, or
    /// server.cfg with --data.
    #[arg(long, value_name = "FILE")]
    cfg: Option<String>,
}

/// Exits with 2 while something blocks, 1 on an error.
pub async fn readiness(config: &Config, args: &ReadinessArgs) -> anyhow::Result<ExitCode> {
    let paths = config.paths();
    let db = if paths.database.exists() {
        readable(&paths).await?
    } else {
        None
    };
    let stored = match &db {
        Some(db) => stored(db).await?,
        None => None,
    };
    if let Some(db) = db {
        db.close().await?;
    }
    let settings = stored.as_ref().map(|(launch, _)| &launch.settings);
    let folder = match (&args.data, settings) {
        (Some(data), _) => {
            std::path::absolute(data).with_context(|| format!("cannot resolve {}", data.display()))?
        }
        (None, Some(settings)) => PathBuf::from(&settings.data_path),
        (None, None) => {
            bail!("no server folder: pass --data, or save the launch settings in the panel first")
        }
    };
    let cfg_file = match (&args.cfg, &args.data, settings) {
        (Some(cfg), _, _) => cfg.clone(),
        (None, None, Some(settings)) => settings.cfg_file.clone(),
        _ => "server.cfg".to_owned(),
    };
    let edition = settings.map_or(Edition::FivemLegacy, |settings| settings.edition);
    if edition == Edition::Redm {
        bail!("this report is for FiveM servers: the launch settings run RedM");
    }
    let onesync = settings.map(|settings| settings.onesync);
    let extra: Vec<(String, String)> = settings
        .map(|settings| {
            settings
                .extra_arguments
                .iter()
                .map(|argument| (argument.name.clone(), argument.value.clone()))
                .collect()
        })
        .unwrap_or_default();
    let system_resources = stored
        .as_ref()
        .and_then(|(_, selected)| *selected)
        .map(|build| Layout::new(paths.artifacts.join(build.to_string()), Flavour::HOST).system_resources());
    let report = tokio::task::spawn_blocking(move || {
        let scan = observer_tools::resources::scan_cfg(&folder, &cfg_file, system_resources.clone());
        if let Err(error) = &scan {
            eprintln!("{cfg_file} is not read: {error}. Every resource counts as started.");
        }
        let scan = scan.ok();
        let input = Input {
            folder: &folder,
            edition,
            cfg: scan.as_ref(),
            system_resources: system_resources.as_deref(),
            onesync,
            extra_arguments: &extra,
        };
        enhanced::report(&input, &AtomicBool::new(false))
    })
    .await?
    .context("cannot read the server folder")?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print!("{}", describe(&report));
    }
    Ok(if report.counts.blocking > 0 {
        ExitCode::from(GROUPS_LEFT)
    } else {
        ExitCode::SUCCESS
    })
}

fn describe(report: &ReadinessReport) -> String {
    let mut text = String::new();
    let counts = report.counts;
    let _ = writeln!(
        text,
        "{} blocking, {} to convert, {} to check, in {} of {} resources ({} files read in {} ms)",
        counts.blocking,
        counts.convert,
        counts.check,
        counts.resources,
        report.resources.len(),
        report.files_read,
        report.elapsed_ms,
    );
    for finding in &report.findings {
        let severity = match finding.severity {
            ReadinessSeverity::Blocking => "blocking",
            ReadinessSeverity::Convert => "convert",
            ReadinessSeverity::Check => "check",
        };
        let place = match (&finding.file, finding.line) {
            (Some(file), Some(line)) => format!("{file}:{line}"),
            (Some(file), None) => file.clone(),
            (None, _) => "launch settings".to_owned(),
        };
        let rule = serde_json::to_value(finding.rule)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default();
        let _ = write!(text, "{severity:<9} {rule:<17} {place}");
        if let Some(subject) = &finding.subject {
            let _ = write!(text, "  {subject}");
        }
        if finding.count > 1 {
            let _ = write!(text, "  ×{}", finding.count);
        }
        text.push('\n');
    }
    if report.total as usize > report.findings.len() {
        let _ = writeln!(
            text,
            "… and {} more",
            report.total as usize - report.findings.len()
        );
    }
    if report.notes_total > 0 {
        let _ = writeln!(text, "{} notes: run with --json to read them", report.notes_total);
    }
    text
}
