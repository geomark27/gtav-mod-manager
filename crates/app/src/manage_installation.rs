//! Removing a registered installation and pointing it at another folder.
//!
//! Both are database-only: no file in the game folder or in the vault is created, changed or
//! deleted here. Removing forgets the installation with its mods, profiles and history; the
//! vault copies of its mods stay and are freed only by the explicit clean-up on the Vault page.
//! Relocating keeps mods, profiles and history and discards what described the old folder
//! (scans, inventory, baseline); mods whose files are not in the new folder show as drifted
//! and can be restored from the vault.

use chrono::Utc;
use gmm_domain::{InstallationId, InstallationStatus, ModState, root_key};
use gmm_store::Relocation;
use serde::Serialize;
use ts_rs::TS;

use crate::app::App;
use crate::error::{AppError, ErrorCode};
use crate::installations::{
    InstallationDto, infer_platform, is_registrable, not_found, parse_id, problems,
};
use crate::operation::{NullSink, OperationKind};

/// What removing an installation deletes, shown before the user confirms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemovalPreviewDto {
    /// Managed mods the app forgets.
    #[ts(type = "number")]
    pub mods: u64,
    /// Of those, mods enabled now: their files stay in the game folder, no longer managed.
    #[ts(type = "number")]
    pub enabled_mods: u64,
    /// Profiles deleted.
    #[ts(type = "number")]
    pub profiles: u64,
    /// History entries deleted.
    #[ts(type = "number")]
    pub history_entries: u64,
    /// Stored copies used only by this installation; they stay in the vault until cleaned up.
    #[ts(type = "number")]
    pub vault_files_kept: u64,
    /// Size of those copies in bytes.
    #[ts(type = "number")]
    pub vault_bytes_kept: u64,
    /// Whether the installation folder still exists.
    pub folder_found: bool,
}

/// Outcome of [`App::relocate_installation`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RelocateResultDto {
    /// The installation at its new folder.
    pub installation: InstallationDto,
    /// Enabled mods whose files are not (or not exactly) in the new folder: they are marked
    /// drifted and can be restored from their stored copies on the Mods page.
    pub drifted_mods: u32,
}

fn interrupted_operation() -> AppError {
    AppError::new(
        ErrorCode::RecoveryRequired,
        "An interrupted operation on this installation has not been resolved yet.",
    )
    .with_hint(
        "Restart the app so it can finish or undo the interrupted operation, then try again.",
    )
}

impl App {
    /// Counts what [`App::remove_installation`] would delete.
    pub fn installation_removal_preview(&self, id: &str) -> Result<RemovalPreviewDto, AppError> {
        let id = parse_id(id)?;
        let root = self
            .lock_db()?
            .get_installation(id)?
            .ok_or_else(not_found)?
            .root_path;
        let folder_found = self.validate_root(&root).status != InstallationStatus::Missing;
        let f = self.lock_db()?.installation_footprint(id)?;
        Ok(RemovalPreviewDto {
            mods: f.mods,
            enabled_mods: f.enabled_mods,
            profiles: f.profiles,
            history_entries: f.transactions,
            vault_files_kept: f.vault_objects_only_here,
            vault_bytes_kept: f.vault_bytes_only_here,
            folder_found,
        })
    }

    /// Forgets an installation: its mods, profiles, scans, baseline and history are deleted
    /// from the database. Files are never touched: enabled mods stay in the game folder, and
    /// the vault copies stay until the user cleans them up.
    ///
    /// Refused while another operation runs, and while an interrupted operation that startup
    /// recovery can still resolve (the folder exists) is pending. A transaction that needs
    /// attention does not block: removing is the way out for a folder that is gone.
    pub fn remove_installation(&self, id: &str) -> Result<(), AppError> {
        let id = parse_id(id)?;
        self.run_operation(OperationKind::Transaction, &NullSink, |_op| {
            let root = self
                .lock_db()?
                .get_installation(id)?
                .ok_or_else(not_found)?
                .root_path;
            let folder_found = self.validate_root(&root).status != InstallationStatus::Missing;
            let pending = self
                .lock_db()?
                .transactions_needing_recovery()?
                .iter()
                .any(|t| t.installation_id == id);
            if pending && folder_found {
                return Err(interrupted_operation());
            }
            self.drop_staged_import_of(id);
            self.lock_db()?.delete_installation(id)?;
            tracing::info!(installation = %id, "installation removed");
            Ok(())
        })
    }

    /// Points an installation at another folder of the same edition (for example after the
    /// game was reinstalled on another drive). Mods, profiles and history are kept; the
    /// previous scans, inventory and baseline are discarded. Enabled mods whose files are not
    /// in the new folder become drifted, so they can be restored from the vault.
    ///
    /// Refused while another operation runs or an operation on this installation is unresolved
    /// (its journal names files of the old folder), when the folder is not a complete
    /// installation of the same edition, or when another installation already uses it.
    pub fn relocate_installation(
        &self,
        id: &str,
        root_path: &str,
    ) -> Result<RelocateResultDto, AppError> {
        let id = parse_id(id)?;
        self.run_operation(OperationKind::Transaction, &NullSink, |_op| {
            self.relocate_inner(id, root_path)
        })
    }

    fn relocate_inner(
        &self,
        id: InstallationId,
        root_path: &str,
    ) -> Result<RelocateResultDto, AppError> {
        let inst = self
            .lock_db()?
            .get_installation(id)?
            .ok_or_else(not_found)?;
        {
            let db = self.lock_db()?;
            if self.has_unresolved_transactions(&db, id)? {
                return Err(AppError::new(
                    ErrorCode::RecoveryRequired,
                    "An earlier operation on this installation was not resolved, so its folder cannot be changed.",
                )
                .with_hint("Restart the app to resolve it. If it still needs attention, remove the installation and add the new folder."));
            }
        }
        let root = dunce::canonicalize(root_path).map_err(|e| {
            AppError::new(ErrorCode::InvalidInput, "The folder does not exist.")
                .with_details(format!("{root_path}: {e}"))
        })?;
        let report = self.validate_root(&root);
        let Some(edition) = report.edition.filter(|_| is_registrable(&report)) else {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "This folder is not a complete GTA V or Red Dead Redemption 2 installation.",
            )
            .with_hint(
                "Select the game folder that contains GTA5.exe, GTA5_Enhanced.exe or RDR2.exe.",
            )
            .with_details(problems(&report).join(" ")));
        };
        if edition != inst.edition {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                format!(
                    "This folder holds {}, but this installation is {}.",
                    edition.display_name(),
                    inst.edition.display_name()
                ),
            )
            .with_hint(
                "Mods are tied to their edition. Add the folder as a new installation instead.",
            ));
        }
        let key = root_key(&root);
        if let Some(other) = self.lock_db()?.find_installation_by_root_key(&key)?
            && other.id != id
        {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                format!(
                    "This folder is already registered as “{}”.",
                    other.display_name
                ),
            ));
        }
        let platform = match infer_platform(&root) {
            gmm_domain::DistributionPlatform::Unknown => inst.platform,
            p => p,
        };
        self.drop_staged_import_of(id);
        self.lock_db()?.relocate_installation(
            id,
            &Relocation {
                root_path: root,
                root_key: key,
                platform,
                status: report.status,
                exe_version: report.exe_version,
                updated_at: Utc::now(),
            },
        )?;
        let moved = self
            .lock_db()?
            .get_installation(id)?
            .ok_or_else(not_found)?;
        tracing::info!(
            installation = %id,
            from = %inst.root_path.display(),
            to = %moved.root_path.display(),
            "installation relocated"
        );
        self.reconcile_disk(&moved)?;
        let drifted_mods = self
            .lock_db()?
            .list_mods(id)?
            .iter()
            .filter(|m| m.state == ModState::Drifted)
            .count();
        Ok(RelocateResultDto {
            installation: InstallationDto::from(&moved),
            drifted_mods: u32::try_from(drifted_mods).unwrap_or(u32::MAX),
        })
    }
}
