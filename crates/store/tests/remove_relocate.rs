//! Integration tests for removing an installation and pointing it at another folder.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};

use common::*;
use gmm_domain::{
    BaselineTrust, DistributionPlatform, InstallationId, InstallationStatus, ModState, Profile,
    ProfileId, ProfileKind, root_key,
};
use gmm_store::{Error, InstallationFootprint, Relocation, SETTING_SELECTED_INSTALLATION};

/// Gives an installation a scan, an inventory row and a trusted baseline.
fn seed_folder_state(env: &Env, inst: InstallationId) {
    env.start_scan(inst, ts(1)).unwrap();
    env.replace_baseline(
        inst,
        &[(rp("GTA5.exe"), 10, sha(90))],
        BaselineTrust::Trusted,
        ts(1),
    )
    .unwrap();
    let conn = rusqlite::Connection::open(db_path(env)).unwrap();
    conn.execute(
        "INSERT INTO inventory_items (installation_id, path_key, rel_path, size, mtime_ns, \
         classification, first_seen_at, last_seen_at) \
         VALUES (?1, 'gta5.exe', 'GTA5.exe', 10, 0, 'original', 'x', 'x')",
        [inst.to_string()],
    )
    .unwrap();
}

fn user_profile(env: &Env, inst: InstallationId, name: &str) {
    let p = Profile {
        id: ProfileId::new(),
        installation_id: inst,
        name: name.into(),
        kind: ProfileKind::User,
        created_at: ts(2),
        updated_at: ts(2),
    };
    env.create_profile(&p, &[]).unwrap();
}

fn relocation(root: &str) -> Relocation {
    Relocation {
        root_path: PathBuf::from(root),
        root_key: root_key(Path::new(root)),
        platform: DistributionPlatform::Epic,
        status: InstallationStatus::Ok,
        exe_version: Some("2.0".into()),
        updated_at: ts(50),
    }
}

#[test]
fn footprint_counts_what_removal_deletes() {
    let (env, inst) = setup();
    let other = add_installation(&env, "D:/Other");
    adopt_mod_files(
        &env,
        inst,
        "A",
        ModState::Enabled,
        &[("a.dll", 1), ("shared.dll", 3)],
        1,
    );
    adopt_mod(&env, inst, "B", ModState::Disabled, 2, 2);
    adopt_mod(&env, other, "C", ModState::Enabled, 3, 3);
    user_profile(&env, inst, "Mine");

    let f = env.installation_footprint(inst).unwrap();
    assert_eq!(
        f,
        InstallationFootprint {
            mods: 2,
            enabled_mods: 1,
            profiles: 1,
            transactions: 2,
            // sha(3) is also used by the other installation's mod.
            vault_objects_only_here: 2,
            vault_bytes_only_here: 20,
        }
    );
    assert!(matches!(
        env.installation_footprint(InstallationId::new()),
        Err(Error::NotFound { .. })
    ));
}

#[test]
fn delete_removes_everything_of_the_installation_and_keeps_vault_rows() {
    let (env, inst) = setup();
    let other = add_installation(&env, "D:/Other");
    adopt_mod_files(&env, inst, "A", ModState::Enabled, &[("a.dll", 1)], 1);
    adopt_mod(&env, other, "C", ModState::Enabled, 3, 2);
    user_profile(&env, inst, "Mine");
    seed_folder_state(&env, inst);
    env.set_setting(SETTING_SELECTED_INSTALLATION, &inst.to_string())
        .unwrap();

    env.delete_installation(inst).unwrap();

    assert!(env.get_installation(inst).unwrap().is_none());
    assert!(env.get_installation(other).unwrap().is_some());
    assert_eq!(count(&env, "mods"), 1);
    assert_eq!(count(&env, "mod_entries"), 1);
    assert_eq!(count(&env, "profiles"), 0);
    assert_eq!(count(&env, "transactions"), 1);
    assert_eq!(count(&env, "scans"), 0);
    assert_eq!(count(&env, "inventory_items"), 0);
    assert_eq!(count(&env, "baseline_entries"), 0);
    assert_eq!(count(&env, "ownership_confirmations"), 1);
    // The copy of the removed mod stays in the registry, now unreferenced.
    assert_eq!(count(&env, "vault_objects"), 2);
    let orphans: Vec<_> = env
        .unreferenced_vault_objects()
        .unwrap()
        .into_iter()
        .map(|(s, _)| s)
        .collect();
    assert_eq!(orphans, vec![sha(1)]);
    assert_eq!(
        env.get_setting(SETTING_SELECTED_INSTALLATION).unwrap(),
        None
    );

    assert!(matches!(
        env.delete_installation(inst),
        Err(Error::NotFound { .. })
    ));
}

#[test]
fn delete_keeps_a_selection_of_another_installation() {
    let (env, inst) = setup();
    let other = add_installation(&env, "D:/Other");
    env.set_setting(SETTING_SELECTED_INSTALLATION, &other.to_string())
        .unwrap();
    env.delete_installation(inst).unwrap();
    assert_eq!(
        env.get_setting(SETTING_SELECTED_INSTALLATION).unwrap(),
        Some(other.to_string())
    );
}

#[test]
fn delete_works_with_unresolved_history() {
    let (env, inst) = setup();
    // An open transaction with steps (left by a crash).
    new_tx(&env, inst, gmm_domain::TransactionKind::Adopt, 1);
    env.delete_installation(inst).unwrap();
    assert_eq!(count(&env, "transactions"), 0);
    assert_eq!(count(&env, "transaction_steps"), 0);
}

#[test]
fn relocate_keeps_mods_and_history_and_drops_folder_state() {
    let (env, inst) = setup();
    let m = adopt_mod(&env, inst, "A", ModState::Enabled, 1, 1);
    user_profile(&env, inst, "Mine");
    seed_folder_state(&env, inst);

    env.relocate_installation(inst, &relocation("E:/Games/GTA V"))
        .unwrap();

    let got = env.get_installation(inst).unwrap().unwrap();
    assert_eq!(got.root_path, PathBuf::from("E:/Games/GTA V"));
    assert_eq!(got.root_key, root_key(Path::new("E:/Games/GTA V")));
    assert_eq!(got.platform, DistributionPlatform::Epic);
    assert_eq!(got.exe_version.as_deref(), Some("2.0"));
    assert_eq!(got.baseline, BaselineTrust::None);
    assert_eq!(got.updated_at, ts(50));
    assert_eq!(got.display_name, "T");
    assert_eq!(env.get_mod(m.id).unwrap().unwrap().state, ModState::Enabled);
    assert_eq!(count(&env, "profiles"), 1);
    assert_eq!(count(&env, "transactions"), 1);
    assert_eq!(count(&env, "scans"), 0);
    assert_eq!(count(&env, "inventory_items"), 0);
    assert_eq!(count(&env, "baseline_entries"), 0);
}

#[test]
fn relocate_onto_a_registered_folder_is_a_conflict_and_changes_nothing() {
    let (env, inst) = setup();
    add_installation(&env, "D:/Other");
    seed_folder_state(&env, inst);
    assert!(matches!(
        env.relocate_installation(inst, &relocation("d:/other/")),
        Err(Error::Conflict { .. })
    ));
    let got = env.get_installation(inst).unwrap().unwrap();
    assert_eq!(got.root_path, PathBuf::from("C:/Games/Test"));
    assert_eq!(got.baseline, BaselineTrust::Trusted);
    assert_eq!(count(&env, "inventory_items"), 1);
    assert!(matches!(
        env.relocate_installation(InstallationId::new(), &relocation("F:/x")),
        Err(Error::NotFound { .. })
    ));
}
