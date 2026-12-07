use anyhow::{Context, bail};
use observer_app::Servers;
use observer_store::{BackupKind, Database, servers};

use crate::config::{Config, DataPaths};
use crate::lock;

/// `observer db check`: integrity and schema of the database, without changing it.
pub async fn check(config: &Config) -> anyhow::Result<()> {
    let paths = config.paths();
    let _lock = lock::acquire(&paths.root).context("stop Observer before checking its database")?;

    let inspection = Database::inspect(&paths.database).await?;
    println!("integrity: ok");
    println!(
        "schema: {} (this build: {})",
        inspection.schema, inspection.latest
    );
    if inspection.schema < inspection.latest {
        println!("the schema will be migrated on the next start, after a backup");
    }
    Ok(())
}

/// `observer db backup`: a snapshot of the database next to the automatic ones.
pub async fn backup(config: &Config) -> anyhow::Result<()> {
    let paths = config.paths();
    let _lock = lock::acquire(&paths.root).context("stop Observer before backing up its database")?;

    let backup = Database::backup_file(&paths.database, &paths.backups, BackupKind::Manual).await?;
    println!("{}", backup.display());
    Ok(())
}

/// Refuses a server other than the first that the database does not have, or that a database not
/// made yet cannot.
pub async fn require_server(paths: &DataPaths, id: &str) -> anyhow::Result<()> {
    if id == Servers::DEFAULT {
        return Ok(());
    }
    if !paths.database.exists() {
        bail!(
            "Observer has no server with the id {id}: {} does not exist yet",
            paths.database.display()
        );
    }
    let db = Database::open_existing(&paths.database, &paths.backups)
        .await
        .with_context(|| format!("cannot open {}", paths.database.display()))?;
    let known = known_server(&db, id).await;
    db.close().await?;
    known
}

/// Refuses a server this Observer does not have, naming those it has.
pub async fn known_server(db: &Database, id: &str) -> anyhow::Result<()> {
    let rows = db.read(servers::list).await?;
    if rows.iter().any(|row| row.id == id) {
        return Ok(());
    }
    let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
    bail!(
        "Observer has no server with the id {id}; its servers are: {}",
        ids.join(", ")
    )
}
