---
date: 2026-12-16
branch: fix/installation-remove-relocate
type: fix
author: Marcos Ramos Jacome
agents: claude:orchestrator
pr: pending
version: unreleased
---

# Remove an installation, or change its folder

## What changes

**Remove an installation**

- `App::remove_installation` and `App::installation_removal_preview` (new
  `crates/app/src/manage_installation.rs`), Tauri commands `remove_installation` and
  `installation_removal_preview`.
- The store deletes it in one database transaction (`Database::delete_installation`):
  - first its history (`transactions`, which is `ON DELETE RESTRICT`, and their steps);
  - then the installation row, which cascades to scans, inventory, baseline, mods, entries,
    dependencies, confirmations and profiles;
  - and the selected-installation setting when it named this installation.
- No file is touched. Enabled mods stay in the game folder, no longer managed, as with
  "Stop managing". The vault copies stay. They show as unreferenced on the Vault page, and its
  existing clean-up frees them.
- Refused only while another operation runs, or while an interrupted operation that startup
  recovery can still resolve is pending and the folder exists. A `needs_attention` transaction
  does not block: removing is the way out for a folder that is gone.

**Change the folder of an installation**

- `App::relocate_installation` and the Tauri command `relocate_installation`, which return
  `RelocateResultDto` (the installation and the count of drifted mods).
- The new folder must be a complete installation of the **same edition**, and no other
  installation may use it.
- `Database::relocate_installation` updates the root path, root key, platform, status and
  version in one database transaction. It deletes the scans, inventory and baseline of the old
  folder (baseline trust back to `none`). Mods, profiles and history are kept.
- Then the disk is reconciled: enabled mods whose files are not in the new folder become
  drifted, and **Restore** on the Mods page puts them back from the vault.
- Refused while an operation on this installation is unresolved, because its journal names
  files of the old folder.
- A staged ZIP import that targets the installation is discarded on remove and on relocate.

**UI (Installations page)**

- Every card has **Change folder…** (folder picker) and **Remove…**.
- The remove dialog lists what is deleted, what stays in the game folder and what stays in the
  vault (count and size).
- After a folder change, the card says how many enabled mods are missing, with a link to the
  Mods page (or "set it active first").
- A card whose folder is missing explains both ways out.
- Remove and relocate refetch every query; the tray menu is rebuilt.

## Why

- After the owner formatted the SSD that held the games, three installations stayed registered
  with no folder. The app had no way to remove them or point them at the reinstalled game.
- The database and the vault were on the system drive and survived. Pointing the installation
  at the new folder brings the mods back from the vault instead of losing them.
- Product decisions with the owner (2026-12-16): removing **keeps the vault copies** (they are
  freed only by the explicit clean-up); changing the folder **keeps mods, profiles and
  history**, limited to the same edition.

## Files and areas

- `crates/store/src/repo/installations.rs`, `crates/store/src/lib.rs`: footprint, delete and
  relocate, plus `InstallationFootprint` and `Relocation`
- `crates/store/tests/remove_relocate.rs` (new)
- `crates/app/src/manage_installation.rs` (new); `installations.rs` (helpers `pub(crate)`);
  `import.rs` (`drop_staged_import_of`); `lib.rs`
- `crates/app/tests/manage_installation.rs` (new)
- `apps/desktop/src-tauri/src/{commands.rs, lib.rs, tray.rs}`
- UI `features/installations/`: `InstallationCard.tsx`, `ChangeFolderButton.tsx` (new),
  `RemoveInstallationDialog.tsx` (new), their tests, `useInstallations.ts`, `labels.ts`,
  `Installations.module.css`; `lib/ipc.ts`; `bindings/{RelocateResultDto,RemovalPreviewDto}.ts`
- `docs/data-model.md`, `docs/roadmap.md`, `docs/windows-validation.md`, `CHANGELOG.md`

## How to test

- `make check`.
- `crates/store/tests/remove_relocate.rs` (6 tests):
  - footprint counts, with a vault copy shared with another installation;
  - delete removes every row of the installation, keeps other installations and the vault rows,
    and clears only its own selection;
  - delete with an open transaction;
  - relocate keeps mods, profiles and history and drops scans, inventory and baseline;
  - relocate onto a registered folder is a conflict and changes nothing.
- `crates/app/tests/manage_installation.rs` (7 tests):
  - removing does not touch the game folder, keeps the vault copies, and the folder can be
    added again;
  - a removed folder can be removed;
  - relocate, then restore: the files come back byte for byte, and the old folder is untouched;
  - relocate after the folder was lost;
  - wrong edition, RDR2, an empty folder, a missing path or a registered folder is refused;
  - relocating to the same folder.
- UI: `RemoveInstallationDialog.test.tsx` (6) and `ChangeFolderButton.test.tsx` (5).
- On Windows: `docs/windows-validation.md` §9.

## Notes and follow-ups

- Restoring after a relocation is per mod (Mods page). A "restore every drifted mod" action
  would help when many mods were enabled.
- Relocating does not rescan. The card asks the user to scan on the Review page.
