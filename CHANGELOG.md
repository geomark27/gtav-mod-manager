# Changelog

Everything users of ModSwitch notice is recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versions follow
[Semantic Versioning](https://semver.org/): `MAJOR.MINOR.PATCH`.

Every branch that changes something visible adds its line under **[Unreleased]**, in *Added*,
*Changed*, *Fixed* or *Removed*. The technical detail of each task lives in the devlog
(`docs/devlog/`). To publish, `make bump` turns [Unreleased] into the version's section and
`make release` uses that section as the GitHub release notes (see `docs/release.md`).

## [Unreleased]

## [0.6.1] - 2026-12-16

### Added

- Remove an installation: **Remove…** on its card says what the app forgets (mods, profiles, history) and what stays (enabled mods in the game folder, stored copies in the vault, which you can free on the Vault page). No game file is changed. This also clears installations whose folder no longer exists.
- Change the folder of an installation: **Change folder…** points it at the game's new location, for example after reinstalling on another drive. Your mods, profiles and history are kept; enabled mods missing from the new folder can be put back with **Restore** on the Mods page.

## [0.6.0] - 2026-11-21

### Changed

- Windows now shows **ModSwitch** everywhere: Start menu, installed apps, install folder and the installer file (`ModSwitch-windows-x64-setup.exe`). Updating from GTA V Mod Manager removes the old entry and its shortcuts; your installations, mods and backups stay where they are. A taskbar pin of the old app has to be pinned again.

## [0.5.0] - 2026-11-21

### Added

- Delete a mod: in the mod's details, **Delete mod** removes its files from the game folder and the app forgets it; its stored copy is freed unless another mod uses the same files. Original game files are never touched. A mod that other mods require must wait until those are deleted.
- Tray icon next to the clock: right-click it to **Prepare for online** or **Restore my mods** for each installation without opening the window, with a notification of the result. Closing the window keeps ModSwitch in the tray; **Quit ModSwitch** ends it, and starting the app again brings the same window back.

## [0.4.0] - 2026-11-21

### Added

- Red Dead Redemption 2 installations can be registered next to GTA V: the app recognizes the `RDR2.exe` folder, scans it with its own list of original files and mod patterns (Script Hook RDR2, Lenny's Mod Loader, ASI loader, ReShade) and enables or disables its mods the same way. GTA V mod names are never suggested for RDR2.
- Detected mods for Red Dead Redemption 2: Script Hook RDR2, its .NET port, the ASI loader, the Native Trainer, Lenny's Mod Loader and ReShade are named, with their requirements. Each mod folder inside `lml` is proposed as one mod.
- "Before playing online" works for Red Dead Redemption 2 and names Red Dead Online.
- A running game only blocks changes to its own mods: with GTA V open you can still change Red Dead Redemption 2 mods, and the other way round. The Rockstar Games Launcher and its services block both.
- Installations are grouped by game on the Installations page and in the sidebar selector, and the sidebar names the game of the active installation.

### Changed

- The app is now called **ModSwitch** (window title, sidebar, messages and release notes). The installer, the Start menu entry and your data keep working as before.

## [0.3.0] - 2026-11-20

### Added

- Before playing online: the Dashboard's "Prepare for online" disables every mod, scans the game folder and lists anything left that could be a mod — unmanaged loaders and plugins, unrecognized files, modified original files, leftovers — with how to fix each one. "Check only" lists them without changing anything. It never claims that playing online is safe.

## [0.2.0] - 2026-11-19

### Added

- Vanilla mode: one button disables every managed mod after saving their states as a restore point, and "Restore my mods" brings them back in one step. The app says how many files it does not manage are still in the game folder, and never claims that playing online is safe.
- Detected mods: after a scan, the Review page names the mods it recognizes (Script Hook V, Script Hook V .NET, Rampage Trainer, Menyoo, ReShade, OpenIV and others), groups the remaining loose files, shows what each mod requires, and adopts the selected ones in one step with their dependencies linked.
- Mod source: every mod shows where it came from — recognized, grouped, adopted by hand or imported from a ZIP (with the archive name and hash).

## [0.1.0] - 2026-11-18

### Added

- Installations: finds GTA V Legacy and Enhanced installed through Steam, Epic or Rockstar — or takes a folder by hand — validates the structure and shows the edition, the game version and whether the folder can be written.
- Scan and review: walks an installation and classifies every file as original, managed or candidate, with the evidence behind it, so no game file is ever mistaken for a mod.
- Safe engine: every enable, disable and adopt is journaled with SHA-256 in two phases, and files taken out of the game go to a vault; if the app or the machine stops mid-operation, the next start detects it and finishes or rolls it back.
- Mods: adopt, enable and disable with verified switches; the screen only shows the state the engine committed to the database, never an optimistic guess.
- Group switches: enable or disable a whole category of mods in one transaction, or nothing at all.
- Conflicts and guards: mods that share paths are reported, collisions and protected or original files are refused, and switches are blocked while the game is running.
- Drift: detects files changed outside the app and lets you keep them, re-adopt them or restore the original.
- Profiles: save a named set of mods, preview the change and apply it all-or-nothing; a built-in Vanilla profile disables everything.
- History: a record of every operation with its result and the files it touched.
- Dashboard: installations, mods and vault usage at a glance.
- ZIP import: add a mod from a ZIP into a safe staging area, map it to the installation root and import it disabled.
- Dependencies: a mod can require other mods; they are enabled together in a single transaction.
- Vault maintenance: garbage collection removes the vault copies no mod points to any more.
- Windows installer and automatic updates: a per-user NSIS installer in English and Spanish that needs no administrator rights, and signed updates downloaded from GitHub releases. The installer has no code-signing certificate, so SmartScreen shows a warning the first time.

[Unreleased]: https://github.com/geomark27/gtav-mod-manager/compare/v0.6.1...HEAD
[0.6.1]: https://github.com/geomark27/gtav-mod-manager/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/geomark27/gtav-mod-manager/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/geomark27/gtav-mod-manager/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/geomark27/gtav-mod-manager/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/geomark27/gtav-mod-manager/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/geomark27/gtav-mod-manager/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/geomark27/gtav-mod-manager/releases/tag/v0.1.0
