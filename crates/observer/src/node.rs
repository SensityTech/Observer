//! `observer node`: pairing with a hub from the host, as the panel's Settings do.

use std::io::{self, BufRead};

use anyhow::{Context, anyhow};
use observer_app::Clock;
use observer_app::nodes::{Node, NodeSetup};
use observer_domain::nodes::{NodeLink, NodePair};
use observer_store::Database;

use crate::BUILD;
use crate::config::Config;

async fn open(config: &Config) -> anyhow::Result<(Database, Node)> {
    let paths = config.paths();
    let db = Database::open_existing(&paths.database, &paths.backups)
        .await
        .with_context(|| format!("cannot open {}", paths.database.display()))?;
    let node = Node::load(NodeSetup {
        db: db.clone(),
        clock: Clock::system(),
        data_dir: paths.root.clone(),
        version: BUILD.version.to_owned(),
    })
    .await?;
    Ok((db, node))
}

/// `observer node pair`: the string from standard input, never from the command line.
pub async fn pair(config: &Config) -> anyhow::Result<()> {
    eprintln!("Paste the pairing string the hub showed, then press Enter:");
    let mut pairing = String::new();
    io::stdin()
        .lock()
        .read_line(&mut pairing)
        .context("cannot read the pairing string")?;
    let (db, node) = open(config).await?;
    let paired = node.pair(None, NodePair { pairing }).await;
    db.close().await?;
    let link = paired.map_err(|error| refusal(&error))?;
    let hub = hub_of(&link)?;
    println!(
        "Paired with {} as node `{}` (hub key {}). With the node feature on, a running Observer links \
         to the hub within half a minute; otherwise turn the feature on and restart Observer.",
        hub.0, hub.1, hub.2
    );
    Ok(())
}

/// `observer node unpair`.
pub async fn unpair(config: &Config) -> anyhow::Result<()> {
    let (db, node) = open(config).await?;
    let unpaired = node.unpair(None).await;
    db.close().await?;
    unpaired.map_err(|error| refusal(&error))?;
    println!("This Observer forgot its hub and its key.");
    Ok(())
}

fn hub_of(link: &NodeLink) -> anyhow::Result<(String, String, String)> {
    let hub = link
        .hub
        .as_ref()
        .ok_or_else(|| anyhow!("the pairing left no hub"))?;
    Ok((hub.url.clone(), hub.node.clone(), hub.hub_key.clone()))
}

fn refusal(error: &observer_app::Error) -> anyhow::Error {
    match error.code() {
        Some(code) => anyhow!(
            "refused: {}",
            serde_json::to_value(code)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default()
        ),
        None => anyhow!("{error}"),
    }
}
