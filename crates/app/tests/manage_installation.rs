//! Removing an installation and pointing it at another folder, against a real SQLite file and
//! fake installations.
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use common::*;
use gmm_app::{ErrorCode, NullSink, RegisterInstallationRequest};
use gmm_domain::{Edition, ModState};
use gmm_testkit::FakeInstall;

fn fresh(edition: Edition) -> FakeInstall {
    FakeInstall::builder(edition)
        .with_base_files()
        .build()
        .expect("install")
}

fn path_of(install: &FakeInstall) -> String {
    install.root().to_string_lossy().into_owned()
}

#[test]
fn preview_counts_what_removal_deletes() {
    let e = env();
    adopt(&e, &TRAINER, "Trainer");
    let beta = adopt(&e, &BETA, "Beta");
    set(&e, &beta.id, false);

    let p = e.app.installation_removal_preview(&e.id).expect("preview");
    assert_eq!(p.mods, 2);
    assert_eq!(p.enabled_mods, 1);
    assert_eq!(p.profiles, 0);
    assert_eq!(p.history_entries, tx_count(&e));
    assert_eq!(p.vault_files_kept, 4);
    assert!(p.vault_bytes_kept > 0);
    assert!(p.folder_found);
}

#[test]
fn removing_forgets_everything_and_touches_no_file() {
    let e = env();
    adopt(&e, &TRAINER, "Trainer");
    e.app.select_installation(&e.id).expect("select");
    let before = snapshot(&e);

    e.app.remove_installation(&e.id).expect("remove");

    assert!(e.app.list_installations().expect("list").is_empty());
    assert_eq!(e.app.get_selected_installation().expect("selected"), None);
    assert!(before.diff(&snapshot(&e)).is_empty(), "game folder changed");
    for f in TRAINER {
        assert!(e.install.exists(f), "{f} must stay in the game folder");
    }
    // The stored copies stay in the vault, unused, for the explicit clean-up.
    let vault = e.app.vault_report().expect("vault");
    assert_eq!(vault.unreferenced.len(), 2);
    assert_eq!(
        err(e.app.remove_installation(&e.id)).code,
        ErrorCode::NotFound
    );

    // The same folder can be registered again from scratch.
    let again = e
        .app
        .register_installation(RegisterInstallationRequest {
            root_path: path_of(&e.install),
            display_name: None,
            platform: None,
        })
        .expect("register again");
    assert!(e.app.list_mods(&again.id).expect("mods").is_empty());
}

#[test]
fn an_installation_whose_folder_is_gone_can_be_removed() {
    let e = env();
    adopt(&e, &TRAINER, "Trainer");
    let gone = e.install.root().with_extension("formatted");
    std::fs::rename(e.install.root(), &gone).expect("move away");

    let p = e.app.installation_removal_preview(&e.id).expect("preview");
    assert!(!p.folder_found);
    e.app.remove_installation(&e.id).expect("remove");
    assert!(e.app.list_installations().expect("list").is_empty());

    std::fs::rename(&gone, e.install.root()).expect("move back");
}

#[test]
fn relocating_keeps_mods_and_they_can_be_restored_from_the_vault() {
    let e = env();
    let trainer = adopt(&e, &TRAINER, "Trainer");
    let alpha = adopt(&e, &ALPHA, "Alpha");
    set(&e, &alpha.id, false);
    let target = fresh(Edition::Legacy);

    let r = e
        .app
        .relocate_installation(&e.id, &path_of(&target))
        .expect("relocate");

    assert_eq!(r.installation.id, e.id);
    assert_eq!(
        r.installation.root_path,
        dunce::canonicalize(target.root())
            .expect("canonical")
            .to_string_lossy()
    );
    assert_eq!(r.drifted_mods, 1, "the enabled trainer is missing");
    assert_eq!(state_of(&e, &trainer.id), ModState::Drifted);
    assert_eq!(state_of(&e, &alpha.id), ModState::Disabled);
    assert!(tx_count(&e) > 0, "history is kept");

    e.app.restore_mod(&trainer.id, &NullSink).expect("restore");
    assert_eq!(state_of(&e, &trainer.id), ModState::Enabled);
    for f in TRAINER {
        assert_eq!(
            target.read(f).expect("restored"),
            e.install.read(f).expect("original"),
            "{f} restored byte for byte"
        );
    }
    // The old folder was not touched.
    for f in TRAINER {
        assert!(e.install.exists(f));
    }
}

#[test]
fn relocating_after_the_folder_was_lost() {
    let e = env();
    adopt(&e, &TRAINER, "Trainer");
    let gone = e.install.root().with_extension("formatted");
    std::fs::rename(e.install.root(), &gone).expect("move away");
    let target = fresh(Edition::Legacy);

    let r = e
        .app
        .relocate_installation(&e.id, &path_of(&target))
        .expect("relocate");
    assert_eq!(r.drifted_mods, 1);

    std::fs::rename(&gone, e.install.root()).expect("move back");
}

#[test]
fn relocating_is_refused_for_a_wrong_folder() {
    let e = env();
    let enhanced = fresh(Edition::Enhanced);
    let rdr2 = fresh(Edition::Rdr2);
    let empty = tempfile::TempDir::new().expect("tempdir");

    for path in [path_of(&enhanced), path_of(&rdr2)] {
        let x = err(e.app.relocate_installation(&e.id, &path));
        assert_eq!(x.code, ErrorCode::InvalidInput);
        assert!(
            x.message.contains("but this installation is"),
            "{}",
            x.message
        );
    }
    let x = err(e
        .app
        .relocate_installation(&e.id, &empty.path().to_string_lossy()));
    assert_eq!(x.code, ErrorCode::InvalidInput);
    let x = err(e
        .app
        .relocate_installation(&e.id, "/no/such/folder/anywhere"));
    assert_eq!(x.code, ErrorCode::InvalidInput);

    // A folder another installation uses.
    let other = fresh(Edition::Legacy);
    e.app
        .register_installation(RegisterInstallationRequest {
            root_path: path_of(&other),
            display_name: Some("Other".into()),
            platform: None,
        })
        .expect("register other");
    let x = err(e.app.relocate_installation(&e.id, &path_of(&other)));
    assert!(x.message.contains("already registered"), "{}", x.message);

    // Nothing changed. The stored root is canonical: on Windows a temp folder can come as an
    // 8.3 short name (`RUNNER~1`), so compare against the canonical path, not the raw one.
    let inst = &e.app.list_installations().expect("list")[0];
    assert_eq!(
        inst.root_path,
        dunce::canonicalize(e.install.root())
            .expect("canonical")
            .to_string_lossy()
    );
}

#[test]
fn relocating_to_the_same_folder_keeps_working() {
    let e = env();
    let trainer = adopt(&e, &TRAINER, "Trainer");
    let r = e
        .app
        .relocate_installation(&e.id, &path_of(&e.install))
        .expect("relocate");
    assert_eq!(r.drifted_mods, 0);
    assert_eq!(state_of(&e, &trainer.id), ModState::Enabled);
}
