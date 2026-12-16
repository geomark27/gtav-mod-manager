//! Installation repository.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use gmm_domain::{
    BaselineTrust, DistributionPlatform, Edition, Installation, InstallationId, InstallationStatus,
};
use rusqlite::{OptionalExtension, Row, params};

use super::to_u64;
use crate::database::Database;
use crate::error::{Error, Result};
use crate::time::{from_db, to_db};

const COLUMNS: &str = "id, edition, platform, display_name, root_path, root_key, exe_version, \
                       status, baseline, created_at, updated_at";

const TABLE: &str = "installations";

/// What removing an installation deletes, and what it leaves in the vault.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InstallationFootprint {
    /// Managed mods.
    pub mods: u64,
    /// Managed mods currently enabled (their files are in the game folder).
    pub enabled_mods: u64,
    /// User profiles (the vanilla restore point is not counted).
    pub profiles: u64,
    /// History entries (journaled transactions).
    pub transactions: u64,
    /// Vault copies used only by this installation's mods: they stay in the vault, unused.
    pub vault_objects_only_here: u64,
    /// Total size in bytes of those copies.
    pub vault_bytes_only_here: u64,
}

/// New location of an installation, already validated by the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relocation {
    /// Canonical root folder.
    pub root_path: PathBuf,
    /// Normalized root key of `root_path`.
    pub root_key: String,
    /// Distribution platform of the new folder.
    pub platform: DistributionPlatform,
    /// Validation status of the new folder.
    pub status: InstallationStatus,
    /// Executable version found in the new folder.
    pub exe_version: Option<String>,
    /// Time of the change.
    pub updated_at: DateTime<Utc>,
}

fn parse<T: std::str::FromStr>(column: &'static str, value: &str) -> Result<T> {
    value.parse().map_err(|_| Error::Corrupt {
        table: TABLE,
        column,
        value: value.to_owned(),
    })
}

/// Reads the raw text columns, then decodes them (so decoding errors are store errors).
fn from_row(row: &Row<'_>) -> Result<Installation> {
    let id: String = row.get(0)?;
    let edition: String = row.get(1)?;
    let platform: String = row.get(2)?;
    let root_path: String = row.get(4)?;
    let status: String = row.get(7)?;
    let baseline: String = row.get(8)?;
    let created: String = row.get(9)?;
    let updated: String = row.get(10)?;
    Ok(Installation {
        id: parse::<InstallationId>("id", &id)?,
        edition: parse::<Edition>("edition", &edition)?,
        platform: parse::<DistributionPlatform>("platform", &platform)?,
        display_name: row.get(3)?,
        root_path: PathBuf::from(root_path),
        root_key: row.get(5)?,
        exe_version: row.get(6)?,
        status: parse::<InstallationStatus>("status", &status)?,
        baseline: parse::<BaselineTrust>("baseline", &baseline)?,
        created_at: from_db(TABLE, "created_at", &created)?,
        updated_at: from_db(TABLE, "updated_at", &updated)?,
    })
}

fn is_unique_violation(e: &rusqlite::Error) -> bool {
    matches!(
        e,
        rusqlite::Error::SqliteFailure(f, _)
            if f.code == rusqlite::ErrorCode::ConstraintViolation
                && f.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
    )
}

impl Database {
    /// Inserts an installation; `Conflict` when its root key is already registered.
    pub fn insert_installation(&self, i: &Installation) -> Result<()> {
        let result = self.conn().execute(
            &format!(
                "INSERT INTO installations ({COLUMNS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)"
            ),
            params![
                i.id.to_string(),
                i.edition.as_str(),
                i.platform.as_str(),
                i.display_name,
                i.root_path.to_string_lossy(),
                i.root_key,
                i.exe_version,
                i.status.as_str(),
                i.baseline.as_str(),
                to_db(i.created_at),
                to_db(i.updated_at),
            ],
        );
        match result {
            Ok(_) => Ok(()),
            Err(e) if is_unique_violation(&e) => Err(Error::Conflict {
                what: "installation root",
            }),
            Err(e) => Err(e.into()),
        }
    }

    /// Returns one installation by id.
    pub fn get_installation(&self, id: InstallationId) -> Result<Option<Installation>> {
        self.query_one_installation("id = ?1", &id.to_string())
    }

    /// Returns one installation by normalized root key.
    pub fn find_installation_by_root_key(&self, root_key: &str) -> Result<Option<Installation>> {
        self.query_one_installation("root_key = ?1", root_key)
    }

    fn query_one_installation(&self, filter: &str, arg: &str) -> Result<Option<Installation>> {
        self.conn()
            .query_row(
                &format!("SELECT {COLUMNS} FROM installations WHERE {filter}"),
                [arg],
                |r| Ok(from_row(r)),
            )
            .optional()?
            .transpose()
    }

    /// Lists all installations ordered by creation time, then id.
    pub fn list_installations(&self) -> Result<Vec<Installation>> {
        let mut stmt = self.conn().prepare(&format!(
            "SELECT {COLUMNS} FROM installations ORDER BY created_at, id"
        ))?;
        let rows = stmt.query_map([], |r| Ok(from_row(r)))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row??);
        }
        Ok(out)
    }

    /// Updates the validation result of an installation; `NotFound` when it does not exist.
    pub fn update_installation_validation(
        &self,
        id: InstallationId,
        status: InstallationStatus,
        exe_version: Option<&str>,
        updated_at: DateTime<Utc>,
    ) -> Result<()> {
        let n = self.conn().execute(
            "UPDATE installations SET status = ?2, exe_version = ?3, updated_at = ?4 WHERE id = ?1",
            params![
                id.to_string(),
                status.as_str(),
                exe_version,
                to_db(updated_at)
            ],
        )?;
        found(n)
    }

    /// Renames an installation; `NotFound` when it does not exist.
    pub fn rename_installation(
        &self,
        id: InstallationId,
        display_name: &str,
        updated_at: DateTime<Utc>,
    ) -> Result<()> {
        let n = self.conn().execute(
            "UPDATE installations SET display_name = ?2, updated_at = ?3 WHERE id = ?1",
            params![id.to_string(), display_name, to_db(updated_at)],
        )?;
        found(n)
    }
}

impl Database {
    /// Counts what [`Database::delete_installation`] would delete; `NotFound` when the
    /// installation does not exist.
    pub fn installation_footprint(&self, id: InstallationId) -> Result<InstallationFootprint> {
        let inst = id.to_string();
        if self.get_installation(id)?.is_none() {
            return Err(Error::NotFound {
                what: "installation",
            });
        }
        let count = |sql: &str| -> Result<u64> {
            let n: i64 = self.conn().query_row(sql, [&inst], |r| r.get(0))?;
            to_u64(TABLE, "count", n)
        };
        let (objects, bytes): (i64, i64) = self.conn().query_row(
            "SELECT COUNT(*), COALESCE(SUM(v.size), 0) FROM vault_objects v \
             WHERE v.sha256 IN (SELECT e.sha256 FROM mod_entries e \
                                JOIN mods m ON m.id = e.mod_id WHERE m.installation_id = ?1) \
               AND v.sha256 NOT IN (SELECT e.sha256 FROM mod_entries e \
                                    JOIN mods m ON m.id = e.mod_id WHERE m.installation_id <> ?1)",
            [&inst],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(InstallationFootprint {
            mods: count("SELECT COUNT(*) FROM mods WHERE installation_id = ?1")?,
            enabled_mods: count(
                "SELECT COUNT(*) FROM mods WHERE installation_id = ?1 AND state = 'enabled'",
            )?,
            profiles: count(
                "SELECT COUNT(*) FROM profiles WHERE installation_id = ?1 AND kind = 'user'",
            )?,
            transactions: count("SELECT COUNT(*) FROM transactions WHERE installation_id = ?1")?,
            vault_objects_only_here: to_u64("vault_objects", "count", objects)?,
            vault_bytes_only_here: to_u64("vault_objects", "size", bytes)?,
        })
    }

    /// Deletes an installation and everything that belongs to it, in one database transaction:
    /// its history (transactions and their steps), then the installation row, which cascades to
    /// scans, inventory, baseline, mods (entries, dependencies, confirmations) and profiles.
    /// The selected-installation setting is cleared when it names this installation.
    ///
    /// Vault object rows are kept: copies nothing references any more are listed by
    /// [`Database::unreferenced_vault_objects`] and freed only by an explicit clean-up.
    /// `NotFound` when the installation does not exist. Files are never touched here.
    pub fn delete_installation(&self, id: InstallationId) -> Result<()> {
        let inst = id.to_string();
        let tx = self.conn().unchecked_transaction()?;
        tx.execute(
            "DELETE FROM transactions WHERE installation_id = ?1",
            [&inst],
        )?;
        let n = tx.execute("DELETE FROM installations WHERE id = ?1", [&inst])?;
        found(n)?;
        tx.execute(
            "DELETE FROM settings WHERE key = ?1 AND value = ?2",
            params![crate::repo::settings::SETTING_SELECTED_INSTALLATION, inst],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Points an installation at another folder, in one database transaction. Mods, profiles
    /// and history are kept; what described the old folder is discarded: scans, inventory and
    /// baseline (trust back to `none`).
    ///
    /// `Conflict` when another installation already uses the root key, `NotFound` when the
    /// installation does not exist.
    pub fn relocate_installation(&self, id: InstallationId, to: &Relocation) -> Result<()> {
        let inst = id.to_string();
        let tx = self.conn().unchecked_transaction()?;
        let updated = tx.execute(
            "UPDATE installations SET root_path = ?2, root_key = ?3, platform = ?4, status = ?5, \
             exe_version = ?6, baseline = 'none', updated_at = ?7 WHERE id = ?1",
            params![
                inst,
                to.root_path.to_string_lossy(),
                to.root_key,
                to.platform.as_str(),
                to.status.as_str(),
                to.exe_version,
                to_db(to.updated_at),
            ],
        );
        match updated {
            Ok(n) => found(n)?,
            Err(e) if is_unique_violation(&e) => {
                return Err(Error::Conflict {
                    what: "installation root",
                });
            }
            Err(e) => return Err(e.into()),
        }
        tx.execute(
            "DELETE FROM inventory_items WHERE installation_id = ?1",
            [&inst],
        )?;
        tx.execute(
            "DELETE FROM baseline_entries WHERE installation_id = ?1",
            [&inst],
        )?;
        tx.execute("DELETE FROM scans WHERE installation_id = ?1", [&inst])?;
        tx.commit()?;
        Ok(())
    }
}

fn found(changed: usize) -> Result<()> {
    if changed == 0 {
        Err(Error::NotFound {
            what: "installation",
        })
    } else {
        Ok(())
    }
}
