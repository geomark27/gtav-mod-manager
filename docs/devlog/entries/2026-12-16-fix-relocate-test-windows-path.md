---
date: 2026-12-16
branch: fix/relocate-test-windows-path
type: fix
author: Marcos Ramos Jacome
agents: claude:orchestrator
pr: pending
version: unreleased
---

# Windows CI: canonical path in the relocate test

## What changes

- `crates/app/tests/manage_installation.rs`, test `relocating_is_refused_for_a_wrong_folder`:
  the final check ("nothing changed") compares the stored root with the **canonical** path of
  the fake install, not the raw temp path. Test only; the app does not change.

## Why

- The Windows CI run failed on that test. The runner's temp folder came as an 8.3 short name
  (`C:\Users\RUNNER~1\...`). The app stores the canonical long path
  (`C:\Users\runneradmin\...`, via `dunce::canonicalize` at registration). The comparison
  only passed on Linux, which has no short names.

## Files and areas

- `crates/app/tests/manage_installation.rs`

## How to test

- `make check` on WSL.
- The Windows CI run of the promotion PR: `manage_installation` 7/7.
