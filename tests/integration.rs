//! Integration tests — exercises tkt commands against real git repos.
//!
//! Each test creates a tempdir with a bare remote + clone, seeds .tickets/,
//! and runs the tkt binary via Command.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

/// Path to the tkt binary (cargo builds it before running tests).
fn tkt_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_tkt"))
}

/// Run tkt in a given directory, return (exit_code, stdout+stderr).
fn run_tkt(dir: &Path, args: &[&str]) -> (i32, String) {
    let output = Command::new(tkt_bin())
        .args(args)
        .current_dir(dir)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .env_remove("TKT_DEBUG")
        .env_remove("TKT_DEBUG_FORMAT")
        .env("XDG_STATE_HOME", dir.join("private-state"))
        .output()
        .expect("failed to execute tkt");
    let code = output.status.code().unwrap_or(1);
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (code, out)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-C", &dir.to_string_lossy()])
        .args(args)
        .output()
        .expect("git failed");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// Set up a bare remote + clone with a seeded .tickets/ directory.
fn setup_repo() -> (TempDir, PathBuf) {
    static TEMPLATE: std::sync::OnceLock<crate::support::Template> = std::sync::OnceLock::new();
    let tmp = TempDir::new().unwrap();
    TEMPLATE
        .get_or_init(|| crate::support::Template::capture(|dir| {
    let remote = dir.join("remote.git");
    let clone = dir.join("work");

    // Create bare remote
    Command::new("git")
        .args(["init", "--bare", "-q", "-b", "main"])
        .arg(&remote)
        .output()
        .unwrap();

    // Clone
    Command::new("git")
        .args(["clone", "-q"])
        .arg(&remote)
        .arg(&clone)
        .output()
        .unwrap();

    git(&clone, &["config", "user.email", "test@test"]);
    git(&clone, &["config", "user.name", "test"]);
    git(&clone, &["config", "core.autocrlf", "false"]);
    // Git's background upkeep would be a third of the programs these tests start.
    for repo in [&remote, &clone] {
        git(repo, &["config", "maintenance.auto", "false"]);
        git(repo, &["config", "gc.auto", "0"]);
        git(repo, &["config", "receive.autogc", "false"]);
    }

    // Create .tickets/ with a seed ticket
    std::fs::create_dir_all(clone.join(".tickets")).unwrap();
    std::fs::write(
        clone.join(".tickets/01-seed.md"),
        "---\nid: \"01\"\ntitle: \"Seed ticket\"\nstatus: done\nblocked_by: []\n---\n\n# Seed\n\n- [x] Done\n\n## Resolution (2026-01-01)\n\nSeeded for tests.\n",
    ).unwrap();

    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "seed"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

        }))
        .write(tmp.path());
    let clone = tmp.path().join("work");
    (tmp, clone)
}

#[test]
fn preview_publication_matches_actual_push_policy() {
    for mode in ["shared", "disabled", "flag", "no-remote"] {
        let (tmp, repo) = setup_repo();
        let remote = tmp.path().join("remote.git");
        if mode == "disabled" {
            std::fs::write(repo.join(".tickets/config.toml"), "[push]\nenabled=false\n").unwrap();
        }
        if mode == "no-remote" {
            git(&repo, &["remote", "remove", "origin"]);
        }
        let state = || {
            (
                git(&repo, &["status", "--porcelain", "-uall"]),
                git(&repo, &["ls-files", "--stage"]),
                git(&repo, &["show-ref"]),
                git(&remote, &["show-ref"]),
            )
        };
        let original = state();
        let mut args = vec!["new", "probe", "--title", "Probe"];
        if mode == "flag" {
            args.push("--no-push");
        }
        let preview = |cmd: &[&str]| {
            let (code, out) = run_tkt(&repo, &[&["--dry-run"][..], cmd].concat());
            assert_eq!(code, 0, "{mode}: {out}");
            let expected = if mode == "shared" {
                "Would commit and attempt to push"
            } else {
                "Would commit locally only"
            };
            assert!(out.contains(expected), "{mode}: {out}");
        };
        preview(&args);
        let (code, json) = run_tkt(
            &repo,
            &[&["--dry-run", "-q", "-o", "json"][..], &args].concat(),
        );
        assert_eq!(code, 0, "{json}");
        assert!(
            json.lines()
                .all(|line| serde_json::from_str::<serde_json::Value>(line).is_ok()),
            "{json}"
        );
        assert!(json.contains("\"id\":\"02\""), "{json}");
        assert_eq!(state(), original);
        let (code, out) = run_tkt(&repo, &args);
        assert_eq!(code, 0, "{out}");
        let head = git(&repo, &["rev-parse", "HEAD"]);
        assert_eq!(
            git(&remote, &["rev-parse", "main"]) == head,
            mode == "shared"
        );
        let before = state();
        for cmd in [
            vec!["claim", "02"],
            vec!["close", "02", "--check-all", "--resolution", "Verified"],
            vec!["cancel", "02", "--reason", "obsolete", "--note", "Retired"],
            vec!["batch", "a:First", "b:Second"],
        ] {
            preview(&[&cmd[..], &args[4..]].concat());
        }
        assert_eq!(state(), before);
        let cancel = ["cancel", "02", "--reason", "obsolete", "--note", "Retired"];
        let (code, out) = run_tkt(&repo, &[&cancel[..], &args[4..]].concat());
        assert_eq!(code, 0, "{out}");
        let before = state();
        preview(&[&["reopen", "02"][..], &args[4..]].concat());
        assert_eq!(state(), before);
    }
}

#[test]
fn test_ready_shows_frontier() {
    let (_tmp, clone) = setup_repo();

    // Add an open ticket that depends on the done seed
    std::fs::write(
        clone.join(".tickets/02-feature.md"),
        "---\nid: \"02\"\ntitle: \"Feature\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# Feature\n\n- [ ] TBD\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add feature"]);

    let (code, out) = run_tkt(&clone, &["ready"]);
    assert_eq!(code, 0, "ready should succeed: {}", out);
    assert!(
        out.contains("02"),
        "should show ticket 02 on frontier: {}",
        out
    );
    assert!(out.contains("Feature"), "should show title: {}", out);
}

#[test]
fn test_ready_excludes_blocked() {
    let (_tmp, clone) = setup_repo();

    // Ticket blocked by non-existent dep
    std::fs::write(
        clone.join(".tickets/02-blocked.md"),
        "---\nid: \"02\"\ntitle: \"Blocked\"\nstatus: open\nblocked_by: [\"99\"]\n---\n\n# Blocked\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add blocked"]);

    let (code, out) = run_tkt(&clone, &["ready"]);
    assert_eq!(code, 0);
    assert!(
        !out.contains("02"),
        "blocked ticket should not be on frontier: {}",
        out
    );
}

#[test]
fn test_ready_uses_one_capability_model_for_env_and_requires() {
    let (_tmp, clone) = setup_repo();
    std::fs::write(
        clone.join(".tickets/02-legacy-env.md"),
        "---\nid: \"02\"\ntitle: \"Legacy env\"\nstatus: open\nblocked_by: []\nenv: corp\n---\n\n# Legacy\n",
    )
    .unwrap();
    std::fs::write(
        clone.join(".tickets/03-capability.md"),
        "---\nid: \"03\"\ntitle: \"Capability\"\nstatus: open\nblocked_by: []\nrequires: [gpu]\n---\n\n# Capability\n",
    )
    .unwrap();
    std::fs::write(
        clone.join(".tickets/04-no-match.md"),
        "---\nid: \"04\"\ntitle: \"No match\"\nstatus: open\nblocked_by: []\nrequires: [linux]\n---\n\n# No match\n",
    )
    .unwrap();
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[ready]\ndefault_env = \"corp\"\n\n[machine]\ncapabilities = \"gpu\"\n",
    )
    .unwrap();

    let (code, out) = run_tkt(&clone, &["ready"]);
    assert_eq!(code, 0, "ready should succeed: {}", out);
    assert!(
        out.contains("02  Legacy env"),
        "legacy env should map to capability: {}",
        out
    );
    assert!(
        out.contains("03  Capability"),
        "explicit capability should match: {}",
        out
    );
    assert!(
        !out.contains("04  No match"),
        "unsatisfied capability must be excluded: {}",
        out
    );

    let (code, out) = run_tkt(
        &clone,
        &["new", "mixed", "--env", "corp", "--requires", "gpu"],
    );
    assert_eq!(code, 1, "mixed creation must be rejected: {}", out);
    assert!(
        out.contains("mutually exclusive"),
        "should explain boundary: {}",
        out
    );
    assert!(!clone.join(".tickets/05-mixed.md").exists());
}

#[test]
fn test_new_creates_and_pushes() {
    let (_tmp, clone) = setup_repo();

    let (code, out) = run_tkt(&clone, &["new", "my-feature", "--title", "My Feature"]);
    assert_eq!(code, 0, "new should succeed: {}", out);
    assert!(out.contains("created"), "should say created: {}", out);
    assert!(
        out.contains("02") && out.contains("my-feature"),
        "should create 02 my-feature: {}",
        out
    );

    // Verify file exists
    assert!(clone.join(".tickets/02-my-feature.md").exists());

    // Verify it was pushed (commit is on remote)
    let log = git(&clone, &["log", "--oneline", "origin/main"]);
    assert!(
        log.contains("new 02 my-feature"),
        "should be pushed: {}",
        log
    );
}

#[test]
fn test_lifecycle_new_claim_close() {
    let (_tmp, clone) = setup_repo();

    // New
    let (code, _) = run_tkt(&clone, &["new", "lifecycle-test", "--title", "Lifecycle"]);
    assert_eq!(code, 0);

    // Claim
    let (code, out) = run_tkt(&clone, &["claim", "02"]);
    assert_eq!(code, 0, "claim should succeed: {}", out);
    assert!(out.contains("claimed"), "should say claimed: {}", out);

    // Verify status changed
    let content = std::fs::read_to_string(clone.join(".tickets/02-lifecycle-test.md")).unwrap();
    assert!(content.contains("status: in_progress"));

    // Close
    let (code, out) = run_tkt(&clone, &["close", "02", "--note", "All done", "--force"]);
    assert_eq!(code, 0, "close should succeed: {}", out);
    assert!(out.contains("closed"), "should say closed: {}", out);

    // Verify status and resolution
    let content = std::fs::read_to_string(clone.join(".tickets/02-lifecycle-test.md")).unwrap();
    assert!(content.contains("status: done"));
    assert!(content.contains("## Resolution"));
    assert!(content.contains("All done"));
}

#[test]
fn test_claim_rejects_non_open() {
    let (_tmp, clone) = setup_repo();

    // Trying to claim the seed ticket (already done)
    let (code, out) = run_tkt(&clone, &["claim", "01"]);
    assert_ne!(code, 0, "claim of done ticket should fail");
    assert!(
        out.contains("done") || out.contains("not open"),
        "should explain why: {}",
        out
    );
}

#[test]
fn test_close_rejects_already_done() {
    let (_tmp, clone) = setup_repo();

    let (code, out) = run_tkt(&clone, &["close", "01"]);
    assert_ne!(code, 0, "close of done ticket should fail");
    assert!(
        out.contains("already done"),
        "should say already done: {}",
        out
    );
}

#[test]
fn test_validate_finds_issues() {
    let (_tmp, clone) = setup_repo();

    // Add a ticket with a dangling blocked_by
    std::fs::write(
        clone.join(".tickets/02-dangling.md"),
        "---\nid: \"02\"\ntitle: \"Dangling\"\nstatus: open\nblocked_by: [\"99\"]\n---\n\n# Dangling\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add dangling"]);

    let (code, out) = run_tkt(&clone, &["validate", "--brief"]);
    assert_eq!(code, 1, "validate should fail with dangling ref: {}", out);
    assert!(
        out.contains("dangling-blocked-by"),
        "should report dangling ref: {}",
        out
    );
}

#[test]
fn test_validate_passes_clean_corpus() {
    let (_tmp, clone) = setup_repo();

    let (code, out) = run_tkt(&clone, &["validate", "--brief"]);
    assert_eq!(code, 0, "validate should pass clean corpus: {}", out);
    assert!(out.contains("pass"), "should say pass: {}", out);
}

#[test]
fn test_validate_stub_body_advisory() {
    let (_tmp, clone) = setup_repo();

    // Open ticket with the default `tkt new` template stub body
    std::fs::write(
        clone.join(".tickets/02-stub.md"),
        "---\nid: \"02\"\ntitle: \"Stub\"\nstatus: open\nblocked_by: []\n---\n\n# Stub\n\n## What to build\n\nTBD\n\n## Acceptance criteria\n\n- [ ] TBD\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add stub"]);

    // Advisory: reported but exit 0 by default
    let (code, out) = run_tkt(&clone, &["validate", "--brief"]);
    assert_eq!(code, 0, "stub-body should be advisory (exit 0): {}", out);
    assert!(
        out.contains("stub-body"),
        "should report stub-body: {}",
        out
    );
}

#[test]
fn test_validate_stub_body_strict() {
    let (_tmp, clone) = setup_repo();

    std::fs::write(
        clone.join(".tickets/02-stub.md"),
        "---\nid: \"02\"\ntitle: \"Stub\"\nstatus: open\nblocked_by: []\n---\n\n# Stub\n\n## What to build\n\nTBD\n\n## Acceptance criteria\n\n- [ ] TBD\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add stub"]);

    // --strict escalates the warning to a failure
    let (code, out) = run_tkt(&clone, &["validate", "--strict", "--brief"]);
    assert_eq!(code, 1, "--strict should fail on stub-body: {}", out);
    assert!(
        out.contains("stub-body"),
        "should report stub-body: {}",
        out
    );
}

#[test]
fn test_validate_no_false_stub() {
    let (_tmp, clone) = setup_repo();

    // Open ticket with a real, filled-in body — no template placeholders
    std::fs::write(
        clone.join(".tickets/02-real.md"),
        "---\nid: \"02\"\ntitle: \"Real\"\nstatus: open\nblocked_by: []\n---\n\n# Real\n\n## What to build\n\nImplement the widget cache with LRU eviction.\n\n## Acceptance criteria\n\n- [ ] cache evicts least-recently-used entry at capacity\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add real"]);

    let (code, out) = run_tkt(&clone, &["validate", "--brief"]);
    assert_eq!(code, 0, "filled body should pass: {}", out);
    assert!(
        !out.contains("stub-body"),
        "no false stub-body on filled body: {}",
        out
    );
}

#[test]
fn test_plan_dirty_rejected_and_absent_unchanged() {
    let (_tmp, clone) = setup_repo();
    assert_eq!(
        run_tkt(&clone, &["new", "planned", "--title", "Planned"]).0,
        0
    );
    assert_eq!(run_tkt(&clone, &["claim", "02"]).0, 0);
    assert!(!clone.join("docs/plan.md").exists());
    assert!(!git(&clone, &["show", "--pretty=", "--name-only", "HEAD"]).contains("docs/plan.md"));
    assert_eq!(
        run_tkt(
            &clone,
            &["close", "02", "--resolution", "Verified", "--check-all"]
        )
        .0,
        0
    );
    assert!(!clone.join("docs/plan.md").exists());
    assert!(!git(&clone, &["show", "--pretty=", "--name-only", "HEAD"]).contains("docs/plan.md"));
    assert_eq!(run_tkt(&clone, &["new", "dirty", "--title", "Dirty"]).0, 0);
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    std::fs::write(clone.join("docs/plan.md"), "| 03 | Dirty | open |\n").unwrap();
    let before = git(&clone, &["rev-parse", "HEAD"]);
    let (code, out) = run_tkt(&clone, &["claim", "03"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("uncommitted changes"), "{out}");
    assert_eq!(before, git(&clone, &["rev-parse", "HEAD"]));
    assert!(std::fs::read_to_string(clone.join(".tickets/03-dirty.md"))
        .unwrap()
        .contains("status: open"));
}

#[test]
#[cfg(windows)]
fn a_failed_ticket_write_leaves_the_plan_and_other_tickets_alone() {
    let (_tmp, clone) = setup_repo();
    for slug in ["locked", "other"] {
        assert_eq!(run_tkt(&clone, &["new", slug, "--title", slug]).0, 0);
    }
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    std::fs::write(clone.join("docs/plan.md"), "| 02 | Locked | open |\n").unwrap();
    git(&clone, &["add", "docs/plan.md"]);
    git(&clone, &["commit", "-qm", "plan"]);
    let ticket = clone.join(".tickets/02-locked.md");
    let lock = |locked: bool| {
        let mut permissions = std::fs::metadata(&ticket).unwrap().permissions();
        permissions.set_readonly(locked);
        std::fs::set_permissions(&ticket, permissions).unwrap();
    };
    for args in [
        vec!["assign", "03", "02", "--to", "worker"],
        vec!["unassign", "03", "02", "--force"],
        vec!["claim", "02"],
        vec!["note", "01", "02", "--append", "Both or neither"],
        vec![
            "cancel",
            "02",
            "--reason",
            "obsolete",
            "--note",
            "No longer needed",
        ],
    ] {
        lock(true);
        let (code, out) = run_tkt(&clone, &args);
        assert_eq!(code, 2, "{out}");
        lock(false);
        assert_eq!(
            git(&clone, &["status", "--porcelain", "-uno"]),
            "",
            "{args:?}"
        );
        let (code, out) = run_tkt(&clone, &args);
        assert_eq!(code, 0, "{out}");
    }
}

#[test]
fn new_keeps_the_ticket_when_uncommitted_work_blocks_the_rebase() {
    let (tmp, clone) = setup_repo();
    let other = tmp.path().join("other");
    git(tmp.path(), &["clone", "-q", "remote.git", "other"]);
    git(&other, &["config", "user.email", "test@test"]);
    git(&other, &["config", "user.name", "test"]);
    git(&clone, &["config", "rebase.autoStash", "false"]);
    std::fs::write(clone.join("notes.txt"), "one\n").unwrap();
    git(&clone, &["add", "notes.txt"]);
    git(&clone, &["commit", "-qm", "notes"]);
    git(&clone, &["push", "-q"]);
    git(&other, &["pull", "-q"]);
    assert_eq!(
        run_tkt(&other, &["new", "theirs", "--title", "Theirs"]).0,
        0
    );

    std::fs::write(clone.join("notes.txt"), "two\n").unwrap();
    git(&clone, &["add", "notes.txt"]);
    let head = git(&clone, &["rev-parse", "HEAD"]);
    let (code, out) = run_tkt(&clone, &["new", "mine", "--title", "Mine"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("uncommitted changes"), "{out}");
    assert_eq!(git(&clone, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        git(&clone, &["status", "--porcelain", "-uno"]),
        "M  notes.txt"
    );

    git(&clone, &["commit", "-qm", "two"]);
    git(&clone, &["pull", "-q", "--rebase"]);
    let (code, out) = run_tkt(&clone, &["new", "mine", "--title", "Mine"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn test_plan_status_mutations() {
    let (_tmp, clone) = setup_repo();
    let (code, out) = run_tkt(&clone, &["new", "planned", "--title", "Planned"]);
    assert_eq!(code, 0, "{out}");
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    std::fs::write(
        clone.join("docs/plan.md"),
        "| 01 | Seed | ✅ done |\n| 02 | Planned | open |\n",
    )
    .unwrap();
    git(&clone, &["add", "docs/plan.md"]);
    git(&clone, &["commit", "-qm", "plan"]);
    for args in [
        vec!["claim", "02"],
        vec!["edit", "02", "--status", "open"],
        vec!["close", "02", "--resolution", "Verified", "--check-all"],
    ] {
        let (code, out) = run_tkt(&clone, &args);
        assert_eq!(code, 0, "{out}");
        let files = git(&clone, &["show", "--pretty=", "--name-only", "HEAD"]);
        assert!(files.contains("docs/plan.md"), "{files}");
        let (code, out) = run_tkt(&clone, &["sync-plan", "--check"]);
        assert_eq!(code, 0, "{out}");
    }
}

#[test]
fn test_plan_missing_rows_fix() {
    let (_tmp, clone) = setup_repo();
    assert_eq!(
        run_tkt(&clone, &["new", "unplanned", "--title", "Unplanned"]).0,
        0
    );
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    std::fs::write(clone.join("docs/plan.md"), "| 01 | Seed | ✅ done |\n").unwrap();
    assert_eq!(run_tkt(&clone, &["sync-plan", "--check"]).0, 1);
    assert_eq!(run_tkt(&clone, &["sync-plan", "--fix"]).0, 0);
    assert_eq!(run_tkt(&clone, &["sync-plan", "--check"]).0, 0);
}

#[test]
fn test_sync_plan_detects_drift() {
    let (_tmp, clone) = setup_repo();

    // Add an open ticket and a plan that says it's done
    std::fs::write(
        clone.join(".tickets/02-drifted.md"),
        "---\nid: \"02\"\ntitle: \"Drifted\"\nstatus: open\nblocked_by: []\n---\n\n# Drifted\n",
    )
    .unwrap();
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    std::fs::write(
        clone.join("docs/plan.md"),
        "| 01 | Seed | ✅ done |\n| 02 | Drifted | ✅ done |\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add drifted"]);

    let (code, out) = run_tkt(&clone, &["sync-plan", "--check", "--brief"]);
    assert_eq!(code, 1, "should detect drift: {}", out);
    assert!(
        out.contains("plan-status-drift"),
        "should report drift: {}",
        out
    );
}

#[test]
fn test_sync_plan_compares_every_lifecycle_and_repairs_unknown_cells() {
    let (_tmp, root) = setup_repo();
    std::fs::create_dir_all(root.join("docs")).unwrap();
    let head = git(&root, &["rev-parse", "HEAD"]);
    for (status, cell) in [
        ("open", "done"),
        ("in_progress", "open"),
        ("backlog", "in_progress"),
        ("done", "backlog"),
        ("open", "✅ open"),
        ("open", "unknown"),
        ("cancelled", "cancelled (wontfix)"),
    ] {
        std::fs::write(root.join(".tickets/02-state.md"),format!("---\nid: \"02\"\ntitle: \"State\"\nstatus: {status}\nblocked_by: []\n---\n\n## Cancellation\n\n- Reason: obsolete\n")).unwrap();
        let plan=format!("# User prose stays\n\n| 01 | Seed | ✅ done |\n| 02 | State | {cell} |\n\nMore user prose.\n");
        std::fs::write(root.join("docs/plan.md"), &plan).unwrap();
        let (code, text) = run_tkt(&root, &["sync-plan", "--check", "--brief"]);
        assert_eq!(code, 1, "{status}/{cell}: {text}");
        assert!(
            text.contains(if cell == "unknown" || cell == "✅ open" {
                "plan-status-invalid"
            } else {
                "plan-status-drift"
            }),
            "{text}"
        );
        assert_eq!(run_tkt(&root, &["sync-plan", "--brief"]).0, 0);
        assert_eq!(run_tkt(&root, &["sync-plan", "--strict", "--brief"]).0, 1);
        assert_eq!(
            run_tkt(&root, &["sync-plan", "--fix", "--dry-run", "--brief"]).0,
            0
        );
        assert_eq!(
            std::fs::read_to_string(root.join("docs/plan.md")).unwrap(),
            plan
        );
        let (code, text) = run_tkt(&root, &["sync-plan", "--fix", "--brief"]);
        assert_eq!(code, 0, "{text}");
        let fixed = std::fs::read_to_string(root.join("docs/plan.md")).unwrap();
        let expected = match status {
            "done" => "✅ done",
            "cancelled" => "cancelled (obsolete)",
            other => other,
        };
        assert!(
            fixed.contains(&format!("| 02 | State | {expected} |")),
            "{fixed}"
        );
        assert!(fixed.starts_with("# User prose stays\n"));
        assert!(fixed.ends_with("More user prose.\n"));
        assert_eq!(run_tkt(&root, &["sync-plan", "--check", "--brief"]).0, 0);
        assert_eq!(git(&root, &["rev-parse", "HEAD"]), head);
    }
}

#[test]
fn test_sync_plan_matching_lifecycle_cells_are_unchanged() {
    let (_tmp, root) = setup_repo();
    std::fs::create_dir_all(root.join("docs")).unwrap();
    for (status, cell) in [
        ("open", "open"),
        ("in_progress", "in_progress"),
        ("backlog", "backlog"),
        ("done", "done"),
        ("done", "✅ done"),
        ("cancelled", "cancelled (obsolete)"),
    ] {
        std::fs::write(root.join(".tickets/02-state.md"),format!("---\nid: \"02\"\ntitle: \"State\"\nstatus: {status}\nblocked_by: []\n---\n\n## Cancellation\n\n- Reason: obsolete\n")).unwrap();
        let plan = format!("| 01 | Seed | ✅ done |\n| 02 | State | {cell} |\n");
        std::fs::write(root.join("docs/plan.md"), &plan).unwrap();
        let (code, text) = run_tkt(&root, &["sync-plan", "--check", "--strict", "--brief"]);
        assert_eq!(code, 0, "{text}");
        assert_eq!(run_tkt(&root, &["sync-plan", "--fix", "--brief"]).0, 0);
        assert_eq!(
            std::fs::read_to_string(root.join("docs/plan.md")).unwrap(),
            plan
        );
    }
}

#[test]
fn test_sync_plan_fix_corrects_status() {
    let (_tmp, clone) = setup_repo();

    // Add a done ticket but plan says open
    std::fs::write(
        clone.join(".tickets/02-fixable.md"),
        "---\nid: \"02\"\ntitle: \"Fixable\"\nstatus: done\nblocked_by: []\n---\n\n# Fixable\n",
    )
    .unwrap();
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    std::fs::write(
        clone.join("docs/plan.md"),
        "| 01 | Seed | ✅ done |\n| 02 | Fixable | open |\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add fixable"]);

    let (code, out) = run_tkt(&clone, &["sync-plan", "--fix", "--brief"]);
    assert_eq!(code, 0, "fix should succeed: {}", out);

    // Verify the plan was updated
    let plan = std::fs::read_to_string(clone.join("docs/plan.md")).unwrap();
    assert!(
        plan.contains("✅ done"),
        "plan should now say done for ticket 02: {}",
        plan
    );
}

#[test]
fn test_sync_plan_advisory_default() {
    let (_tmp, clone) = setup_repo();

    // Open ticket, plan says done → derivable drift
    std::fs::write(
        clone.join(".tickets/02-drifted.md"),
        "---\nid: \"02\"\ntitle: \"Drifted\"\nstatus: open\nblocked_by: []\n---\n\n# Drifted\n",
    )
    .unwrap();
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    std::fs::write(
        clone.join("docs/plan.md"),
        "| 01 | Seed | ✅ done |\n| 02 | Drifted | ✅ done |\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add drifted"]);

    // Default run (no --check/--strict): derivable drift is advisory → exit 0
    let (code, out) = run_tkt(&clone, &["sync-plan", "--brief"]);
    assert_eq!(code, 0, "default run should be advisory (exit 0): {}", out);
    assert!(
        out.contains("plan-status-drift"),
        "drift should still be reported as advisory: {}",
        out
    );
}

#[test]
fn test_sync_plan_check_gate() {
    let (_tmp, clone) = setup_repo();

    std::fs::write(
        clone.join(".tickets/02-drifted.md"),
        "---\nid: \"02\"\ntitle: \"Drifted\"\nstatus: open\nblocked_by: []\n---\n\n# Drifted\n",
    )
    .unwrap();
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    std::fs::write(
        clone.join("docs/plan.md"),
        "| 01 | Seed | ✅ done |\n| 02 | Drifted | ✅ done |\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add drifted"]);

    // --check repurposed as the CI gate: drift now fails
    let (code, out) = run_tkt(&clone, &["sync-plan", "--check", "--brief"]);
    assert_eq!(code, 1, "--check should gate on drift (exit 1): {}", out);
}

#[test]
fn test_sync_plan_orphan_row_errors() {
    let (_tmp, clone) = setup_repo();

    // Plan references id 99 with no matching ticket → non-derivable conflict (error)
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    std::fs::write(
        clone.join("docs/plan.md"),
        "| 01 | Seed | ✅ done |\n| 99 | Ghost | open |\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add orphan plan row"]);

    // Even the default (advisory) run fails on a genuine conflict
    let (code, out) = run_tkt(&clone, &["sync-plan", "--brief"]);
    assert_eq!(
        code, 1,
        "orphan plan row should error even by default: {}",
        out
    );
    assert!(
        out.contains("plan-orphan-row"),
        "should report orphan row: {}",
        out
    );
}

#[test]
fn test_sync_plan_fix_dryrun() {
    let (_tmp, clone) = setup_repo();

    std::fs::write(
        clone.join(".tickets/02-fixable.md"),
        "---\nid: \"02\"\ntitle: \"Fixable\"\nstatus: done\nblocked_by: []\n---\n\n# Fixable\n",
    )
    .unwrap();
    std::fs::create_dir_all(clone.join("docs")).unwrap();
    let original = "| 01 | Seed | ✅ done |\n| 02 | Fixable | open |\n";
    std::fs::write(clone.join("docs/plan.md"), original).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add fixable"]);

    // --fix --dry-run must NOT write the plan file
    let (code, out) = run_tkt(&clone, &["sync-plan", "--fix", "--dry-run", "--brief"]);
    assert_eq!(code, 0, "dry-run fix should exit 0: {}", out);
    let plan = std::fs::read_to_string(clone.join("docs/plan.md")).unwrap();
    assert_eq!(
        plan, original,
        "dry-run must not modify the plan file: {}",
        plan
    );
}

#[test]
fn test_edit_changes_field() {
    let (_tmp, clone) = setup_repo();

    // Add an open ticket
    std::fs::write(
        clone.join(".tickets/02-editable.md"),
        "---\nid: \"02\"\ntitle: \"Editable\"\nstatus: open\nblocked_by: []\n---\n\n# Editable\n\n- [ ] AC1\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add editable"]);

    let (code, out) = run_tkt(&clone, &["edit", "02", "--priority", "high"]);
    assert_eq!(code, 0, "edit should succeed: {}", out);

    let content = std::fs::read_to_string(clone.join(".tickets/02-editable.md")).unwrap();
    assert!(
        content.contains("priority: high"),
        "should have priority: {}",
        content
    );

    // Ready should show it with HIGH flag
    let (_, out) = run_tkt(&clone, &["ready"]);
    assert!(
        out.contains("[HIGH]") || out.contains("02"),
        "should show on frontier: {}",
        out
    );
}

#[test]
fn test_validate_detects_self_cycle() {
    let (_tmp, clone) = setup_repo();

    // Remove seed ticket to avoid id conflict
    std::fs::remove_file(clone.join(".tickets/01-seed.md")).unwrap();

    // Ticket that depends on itself
    std::fs::write(
        clone.join(".tickets/01-self-cycle.md"),
        "---\nid: \"01\"\ntitle: \"Self cycle\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# Self\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add self-cycle"]);

    let (code, out) = run_tkt(&clone, &["validate", "--brief"]);
    assert_eq!(code, 1, "should fail with cycle: {}", out);
    assert!(out.contains("cycle"), "should mention cycle: {}", out);
    assert!(out.contains("01"), "should mention id 01: {}", out);
}

#[test]
fn test_validate_detects_two_node_cycle() {
    let (_tmp, clone) = setup_repo();

    // Remove seed ticket to avoid id conflict
    std::fs::remove_file(clone.join(".tickets/01-seed.md")).unwrap();

    std::fs::write(
        clone.join(".tickets/01-alpha.md"),
        "---\nid: \"01\"\ntitle: \"Alpha\"\nstatus: open\nblocked_by: [\"02\"]\n---\n\n# A\n",
    )
    .unwrap();
    std::fs::write(
        clone.join(".tickets/02-beta.md"),
        "---\nid: \"02\"\ntitle: \"Beta\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# B\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add cycle pair"]);

    let (code, out) = run_tkt(&clone, &["validate", "--brief"]);
    assert_eq!(code, 1, "should fail with cycle: {}", out);
    assert!(out.contains("cycle"), "should mention cycle: {}", out);
    assert!(
        out.contains("01") && out.contains("02"),
        "should mention both ids: {}",
        out
    );
}

#[test]
fn test_validate_no_false_positive_on_acyclic() {
    let (_tmp, clone) = setup_repo();

    // Remove seed ticket to set up clean chain
    std::fs::remove_file(clone.join(".tickets/01-seed.md")).unwrap();

    // Linear chain: 03 depends on 02 depends on 01, all valid
    std::fs::write(
        clone.join(".tickets/01-first.md"),
        "---\nid: \"01\"\ntitle: \"First\"\nstatus: done\nblocked_by: []\n---\n\n# F\n",
    )
    .unwrap();
    std::fs::write(
        clone.join(".tickets/02-second.md"),
        "---\nid: \"02\"\ntitle: \"Second\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# S\n",
    )
    .unwrap();
    std::fs::write(
        clone.join(".tickets/03-third.md"),
        "---\nid: \"03\"\ntitle: \"Third\"\nstatus: open\nblocked_by: [\"02\"]\n---\n\n# T\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add chain"]);

    let (code, out) = run_tkt(&clone, &["validate", "--brief"]);
    assert_eq!(code, 0, "acyclic chain should pass: {}", out);
    assert!(!out.contains("cycle"), "should not mention cycle: {}", out);
}

#[test]
fn test_exit_code_2_on_crash() {
    // Running tkt in a directory with no git repo should exit 2 (operational crash)
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().to_path_buf();
    std::fs::create_dir_all(dir.join(".tickets")).unwrap();
    std::fs::write(
        dir.join(".tickets/01-test.md"),
        "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n",
    )
    .unwrap();

    // No git init — so git commands will fail (operational crash)
    let (code, out) = run_tkt(&dir, &["ready"]);
    assert_eq!(code, 2, "should exit 2 on git crash: {}", out);
    assert!(out.contains("crash"), "error should say crash: {}", out);
}

#[test]
fn test_exit_code_1_on_domain_error() {
    let (_tmp, clone) = setup_repo();

    // Claim a ticket that is already done → domain error → exit 1
    let (code, out) = run_tkt(&clone, &["claim", "01"]);
    assert_eq!(code, 1, "domain error should exit 1: {}", out);
    assert!(
        !out.contains("crash"),
        "domain error should not say crash: {}",
        out
    );
}

#[test]
fn test_query_outputs_json_lines() {
    let (_tmp, clone) = setup_repo();

    // Add a second ticket with optional fields
    std::fs::write(
        clone.join(".tickets/02-feature.md"),
        "---\nid: \"02\"\ntitle: \"A feature\"\nstatus: open\nblocked_by: [\"01\"]\nenv: corp\npriority: high\nspec: \"my-spec\"\n---\n\n# Feature\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add feature"]);

    let (code, out) = run_tkt(&clone, &["query"]);
    assert_eq!(code, 0, "query should succeed: {}", out);

    // Should have 2 lines (one per ticket)
    let lines: Vec<&str> = out.trim().lines().collect();
    assert_eq!(lines.len(), 2, "should have 2 tickets: {}", out);

    // Each line should be valid JSON (parseable with basic checks)
    for line in &lines {
        assert!(
            line.starts_with('{') && line.ends_with('}'),
            "should be JSON object: {}",
            line
        );
        assert!(line.contains("\"id\""), "should have id: {}", line);
        assert!(line.contains("\"title\""), "should have title: {}", line);
        assert!(line.contains("\"status\""), "should have status: {}", line);
        assert!(
            line.contains("\"blocked_by\""),
            "should have blocked_by: {}",
            line
        );
    }

    // Second ticket should have optional fields
    let line2 = lines[1];
    assert!(line2.contains("\"env\""), "should have env: {}", line2);
    assert!(
        line2.contains("\"priority\""),
        "should have priority: {}",
        line2
    );
    assert!(line2.contains("\"spec\""), "should have spec: {}", line2);
}

#[test]
fn test_query_preserves_hand_edited_plain_scalar_backslashes() {
    let (_tmp, clone) = setup_repo();

    std::fs::write(
        clone.join(".tickets/02-unquoted.md"),
        "---\nid: 02\ntitle: C:\\notes\nstatus: open\nblocked_by: []\nspec: regex \\d+\n---\n\n# Hand edited\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add hand edited ticket"]);

    let (code, out) = run_tkt(&clone, &["query"]);
    assert_eq!(code, 0, "query should succeed: {}", out);
    assert!(
        out.contains(r#""title":"C:\\notes""#),
        "query must retain the title backslash: {}",
        out
    );
    assert!(
        out.contains(r#""spec":"regex \\d+""#),
        "query must retain the spec backslash: {}",
        out
    );
}

#[test]
fn test_renumber_refuses_one_item_block_style_citation_before_writing() {
    let (_tmp, clone) = setup_repo();
    let citer = clone.join(".tickets/02-citer.md");
    std::fs::write(
        &citer,
        "---\nid: \"02\"\ntitle: \"Citer\"\nstatus: open\nblocked_by:\n  - \"01\"\n---\n\n# Citer\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add citer"]);
    let seed = clone.join(".tickets/01-seed.md");
    let before_seed = std::fs::read_to_string(&seed).unwrap();
    let before_citer = std::fs::read_to_string(&citer).unwrap();

    let (code, out) = run_tkt(&clone, &["renumber", "01", "05"]);
    assert_eq!(code, 1, "renumber should reject a cited ID: {}", out);
    assert!(
        out.contains("birth window"),
        "should explain the refusal: {}",
        out
    );
    assert_eq!(std::fs::read_to_string(&seed).unwrap(), before_seed);
    assert_eq!(std::fs::read_to_string(&citer).unwrap(), before_citer);
    assert!(!clone.join(".tickets/05-seed.md").exists());
}

#[test]
fn test_renumber_refuses_malformed_ticket_before_writing() {
    let (_tmp, clone) = setup_repo();
    let seed = clone.join(".tickets/01-seed.md");
    let before_seed = std::fs::read_to_string(&seed).unwrap();
    let malformed = clone.join(".tickets/02-broken.md");
    std::fs::write(&malformed, "not frontmatter\n").unwrap();

    let (code, out) = run_tkt(&clone, &["renumber", "01", "05"]);
    assert_eq!(
        code, 1,
        "renumber should reject a malformed corpus: {}",
        out
    );
    assert!(
        out.contains("frontmatter") || out.contains("unparseable"),
        "should explain the malformed ticket: {}",
        out
    );
    assert_eq!(std::fs::read_to_string(&seed).unwrap(), before_seed);
    assert!(malformed.exists());
    assert!(!clone.join(".tickets/05-seed.md").exists());
}

#[test]
fn test_competing_allocation_no_collision() {
    // Two clones allocate: first pushes, second gets rejected and reallocates
    let tmp = TempDir::new().unwrap();
    let remote = tmp.path().join("remote.git");
    let clone_a = tmp.path().join("clone-a");
    let clone_b = tmp.path().join("clone-b");

    // Create bare remote
    Command::new("git")
        .args(["init", "--bare", "-q", "-b", "main"])
        .arg(&remote)
        .output()
        .unwrap();

    // Clone A
    Command::new("git")
        .args(["clone", "-q"])
        .arg(&remote)
        .arg(&clone_a)
        .output()
        .unwrap();
    git(&clone_a, &["config", "user.email", "a@test"]);
    git(&clone_a, &["config", "user.name", "a"]);
    git(&clone_a, &["config", "core.autocrlf", "false"]);
    std::fs::create_dir_all(clone_a.join(".tickets")).unwrap();
    std::fs::write(
        clone_a.join(".tickets/01-seed.md"),
        "---\nid: \"01\"\ntitle: \"Seed\"\nstatus: done\nblocked_by: []\n---\n\n# Seed\n",
    )
    .unwrap();
    git(&clone_a, &["add", "-A"]);
    git(&clone_a, &["commit", "-qm", "seed"]);
    git(&clone_a, &["push", "-q", "origin", "HEAD:main"]);

    // Clone B
    Command::new("git")
        .args(["clone", "-q"])
        .arg(&remote)
        .arg(&clone_b)
        .output()
        .unwrap();
    git(&clone_b, &["config", "user.email", "b@test"]);
    git(&clone_b, &["config", "user.name", "b"]);
    git(&clone_b, &["config", "core.autocrlf", "false"]);

    // A allocates and pushes first
    let (code_a, out_a) = run_tkt(&clone_a, &["new", "alpha", "--title", "Alpha ticket"]);
    assert_eq!(code_a, 0, "A should succeed: {}", out_a);
    assert!(
        out_a.contains("02") && out_a.contains("alpha"),
        "A should get 02 alpha: {}",
        out_a
    );

    // B allocates — will try 02, get rejected, rebase, get 03
    let (code_b, out_b) = run_tkt(&clone_b, &["new", "beta", "--title", "Beta ticket"]);
    assert_eq!(code_b, 0, "B should succeed after retry: {}", out_b);
    // B should NOT get 02 (that's taken by A)
    assert!(
        out_b.contains("03") && out_b.contains("beta"),
        "B should get 03 beta: {}",
        out_b
    );
}

#[test]
fn test_stale_claim_fails_cleanly() {
    // Clone A closes a ticket, then Clone B (stale) tries to claim it
    let tmp = TempDir::new().unwrap();
    let remote = tmp.path().join("remote.git");
    let clone_a = tmp.path().join("clone-a");
    let clone_b = tmp.path().join("clone-b");

    Command::new("git")
        .args(["init", "--bare", "-q", "-b", "main"])
        .arg(&remote)
        .output()
        .unwrap();

    // Clone A: create an open ticket
    Command::new("git")
        .args(["clone", "-q"])
        .arg(&remote)
        .arg(&clone_a)
        .output()
        .unwrap();
    git(&clone_a, &["config", "user.email", "a@test"]);
    git(&clone_a, &["config", "user.name", "a"]);
    git(&clone_a, &["config", "core.autocrlf", "false"]);
    std::fs::create_dir_all(clone_a.join(".tickets")).unwrap();
    std::fs::write(
        clone_a.join(".tickets/01-target.md"),
        "---\nid: \"01\"\ntitle: \"Target\"\nstatus: open\nblocked_by: []\n---\n\n# Target\n",
    )
    .unwrap();
    git(&clone_a, &["add", "-A"]);
    git(&clone_a, &["commit", "-qm", "seed"]);
    git(&clone_a, &["push", "-q", "origin", "HEAD:main"]);

    // Clone B: from same state
    Command::new("git")
        .args(["clone", "-q"])
        .arg(&remote)
        .arg(&clone_b)
        .output()
        .unwrap();
    git(&clone_b, &["config", "user.email", "b@test"]);
    git(&clone_b, &["config", "user.name", "b"]);
    git(&clone_b, &["config", "core.autocrlf", "false"]);

    // A closes the ticket and pushes
    let (code, _) = run_tkt(&clone_a, &["close", "01"]);
    assert_eq!(code, 0, "A close should succeed");

    // B tries to claim (should fail because preflight fetch reveals ticket is now done)
    let (code_b, out_b) = run_tkt(&clone_b, &["claim", "01"]);
    assert_eq!(code_b, 1, "B claim should fail: {}", out_b);
    assert!(
        out_b.contains("not open") || out_b.contains("done"),
        "should say not open: {}",
        out_b
    );
}

#[test]
fn test_no_remote_works_locally() {
    // A repo with no remote should allow all local operations
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("local-only");

    Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .arg(&dir)
        .output()
        .unwrap();
    git(&dir, &["config", "user.email", "test@test"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    std::fs::create_dir_all(dir.join(".tickets")).unwrap();
    std::fs::write(
        dir.join(".tickets/01-local.md"),
        "---\nid: \"01\"\ntitle: \"Local ticket\"\nstatus: open\nblocked_by: []\n---\n\n# Local\n",
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "init"]);

    // New should work with "no remote" messaging
    let (code, out) = run_tkt(&dir, &["new", "feature", "--title", "A feature"]);
    assert_eq!(code, 0, "new should succeed locally: {}", out);
    assert!(
        out.contains("local only"),
        "should mention local only: {}",
        out
    );

    // Claim should work
    let (code, out) = run_tkt(&dir, &["claim", "01"]);
    assert_eq!(code, 0, "claim should succeed locally: {}", out);

    // Ready should work
    let (code, _) = run_tkt(&dir, &["ready"]);
    assert_eq!(code, 0, "ready should succeed locally");
}

#[test]
fn test_argument_boundary_safety() {
    let (_tmp, clone) = setup_repo();

    // Title with quotes and special chars
    let (code, out) = run_tkt(
        &clone,
        &["new", "special", "--title", "Fix \"ready\" & stuff"],
    );
    assert_eq!(code, 0, "new with special title should succeed: {}", out);

    // Verify the file content is valid
    let files: Vec<_> = std::fs::read_dir(clone.join(".tickets"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().contains("special"))
        .collect();
    assert_eq!(files.len(), 1, "should create one file");
    let content = std::fs::read_to_string(files[0].path()).unwrap();
    assert!(content.contains("---"), "should have valid frontmatter");
    assert!(content.contains("title:"), "should have title field");

    // Title with backslash
    let (code, _) = run_tkt(&clone, &["new", "backslash", "--title", "path\\to\\thing"]);
    assert_eq!(code, 0, "backslash title should succeed");
}

#[test]
fn test_push_failure_no_rebase_on_unreachable() {
    // Configure a remote that doesn't exist — push failure should not trigger rebase
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("bad-remote");

    Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .arg(&dir)
        .output()
        .unwrap();
    git(&dir, &["config", "user.email", "test@test"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    git(
        &dir,
        &[
            "remote",
            "add",
            "origin",
            "https://nonexistent.invalid/repo.git",
        ],
    );
    std::fs::create_dir_all(dir.join(".tickets")).unwrap();
    std::fs::write(
        dir.join(".tickets/01-test.md"),
        "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n",
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "init"]);

    // Edit should fail because push to unreachable remote fails
    let (code, out) = run_tkt(&dir, &["edit", "01", "--priority", "high"]);
    assert_ne!(code, 0, "should fail with unreachable remote: {}", out);
    // Should NOT silently succeed
    assert!(
        !out.contains("✓ edited"),
        "should not report success: {}",
        out
    );
}

/// Regression for #180: when the file write + local commit succeed but the push
/// fails (non-race, e.g. unreachable remote), the mutation is NOT rolled back —
/// the local commit and the on-disk change are left intact — and the user gets a
/// structured, recoverable message ("committed locally, but the push failed" +
/// a hint to re-run), not a bare crash or a false success.
#[cfg(unix)]
#[test]
fn test_push_failure_after_commit_preserves_local_state() {
    use std::os::unix::fs::PermissionsExt;

    // A reachable remote rejects only the push, after the preflight fetch succeeds.
    let (_tmp, dir) = setup_repo();
    let remote = _tmp.path().join("remote.git");

    std::fs::write(
        dir.join(".tickets/02-test.md"),
        "---\nid: \"02\"\ntitle: \"Test\"\nstatus: in_progress\nblocked_by: []\n---\n\n\
         # Test\n\n## Acceptance criteria\n\n- [ ] A\n",
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "add ticket"]);
    git(&dir, &["push", "-q", "origin", "HEAD:main"]);
    let head_before = git(&dir, &["rev-parse", "HEAD"]);

    let hooks = remote.join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let reject = hooks.join("pre-receive");
    std::fs::write(&reject, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&reject, std::fs::Permissions::from_mode(0o755)).unwrap();
    git(
        &remote,
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );

    // Close mutates the file, commits locally, then fails on push.
    let (code, out) = run_tkt(
        &dir,
        &["close", "02", "--check-all", "--resolution", "done"],
    );

    // Surfaced as an operational error (exit 2), not a silent success.
    assert_eq!(code, 2, "push failure should exit 2: {}", out);
    assert!(
        !out.contains("✓ closed"),
        "must not report success when the push failed: {}",
        out
    );
    // Actionable, recoverable message — not a bare "crash".
    assert!(
        out.contains("was created locally but was not pushed") && out.contains("push failed"),
        "must explain the change is committed locally and the push failed: {}",
        out
    );
    assert!(
        out.contains("hint:") && out.contains("git push"),
        "must give a copy-pasteable recovery hint (git push): {}",
        out
    );

    // The mutation is preserved locally — NOT rolled back.
    let head_after = git(&dir, &["rev-parse", "HEAD"]);
    assert_ne!(
        head_before, head_after,
        "the close commit must remain (no auto-rollback): {}",
        out
    );
    let content = std::fs::read_to_string(dir.join(".tickets/02-test.md")).unwrap();
    assert!(
        content.contains("status: done"),
        "on-disk file must retain the mutation (not rolled back): {}",
        content
    );
}

/// Run tkt with extra environment variables, capturing stdout and stderr separately.
/// Pass empty string as value to remove the variable from the child's environment.
fn run_tkt_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    let mut cmd = Command::new(tkt_bin());
    cmd.args(args).current_dir(dir);
    cmd.env_remove("TKT_DEBUG");
    cmd.env_remove("TKT_DEBUG_FORMAT");
    cmd.env("XDG_STATE_HOME", dir.join("private-state"));
    cmd.env("TKT_NO_USER_CONFIG", "1");
    for (k, v) in env {
        if v.is_empty() {
            cmd.env_remove(k);
        } else {
            cmd.env(k, v);
        }
    }
    let output = cmd
        .env("DO_NOT_TRACK", "1")
        .output()
        .expect("failed to execute tkt");
    let code = output.status.code().unwrap_or(1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    (code, stdout, stderr)
}

#[test]
fn test_debug_mode_emits_to_stderr() {
    let (_tmp, clone) = setup_repo();
    // Add an open ticket so ready has something to show
    std::fs::write(
        clone.join(".tickets/02-open.md"),
        "---\nid: \"02\"\ntitle: \"Open task\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# Open\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-m", "add open ticket"]);
    git(&clone, &["push"]);

    let (code, stdout, stderr) = run_tkt_env(&clone, &["ready"], &[("TKT_DEBUG", "stderr")]);
    assert_eq!(code, 0);
    // Stdout has normal output
    assert!(
        stdout.contains("02"),
        "stdout should list ticket: {}",
        stdout
    );
    // Stderr has debug trace
    assert!(
        stderr.contains("[tkt:debug]"),
        "stderr should have debug prefix: {}",
        stderr
    );
    assert!(
        stderr.contains("cmd=ready"),
        "stderr should show command: {}",
        stderr
    );
    assert!(
        stderr.contains("exit=0"),
        "stderr should show exit code: {}",
        stderr
    );
    assert!(
        stderr.contains("corpus loaded"),
        "stderr should show corpus stats: {}",
        stderr
    );
}

#[test]
fn test_debug_mode_json_format() {
    let (_tmp, clone) = setup_repo();
    let (code, _stdout, stderr) = run_tkt_env(&clone, &["ready"], &[("TKT_DEBUG", "json")]);
    assert_eq!(code, 0);
    // Stderr should have JSON lines
    let debug_lines: Vec<&str> = stderr
        .lines()
        .filter(|l| l.starts_with('{') && l.contains("\"level\":\"debug\""))
        .collect();
    assert!(
        !debug_lines.is_empty(),
        "should have JSON debug lines in stderr: {}",
        stderr
    );
    // Each line should be valid JSON
    for line in &debug_lines {
        let _: serde_json::Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("invalid JSON in debug output: {} — line: {}", e, line));
    }
}

#[test]
fn test_close_errors_on_all_unchecked_acs() {
    let (_tmp, clone) = setup_repo();

    // Create a ticket with unchecked ACs
    std::fs::write(
        clone.join(".tickets/02-testclose.md"),
        "---\nid: \"02\"\ntitle: \"Test close\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# Test\n\n## Acceptance criteria\n\n- [ ] First AC\n- [ ] Second AC\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-m", "add ticket"]);
    git(&clone, &["push"]);

    // Close without --force should fail
    let (code, out) = run_tkt(&clone, &["close", "02", "--note", "Done"]);
    assert_eq!(code, 1, "should fail with all unchecked: {}", out);
    assert!(
        out.contains("unchecked") || out.contains("acceptance"),
        "should mention unchecked ACs: {}",
        out
    );

    // Close with --force should succeed
    let (code, out) = run_tkt(&clone, &["close", "02", "--note", "Done", "--force"]);
    assert_eq!(code, 0, "should succeed with --force: {}", out);
    assert!(out.contains("closed"), "should say closed: {}", out);
}

#[test]
fn test_close_allows_partially_checked_acs() {
    let (_tmp, clone) = setup_repo();

    // Create a ticket with mixed ACs (one checked, one not)
    std::fs::write(
        clone.join(".tickets/02-partial.md"),
        "---\nid: \"02\"\ntitle: \"Partial\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# Test\n\n## Acceptance criteria\n\n- [x] Done AC\n- [ ] Pending AC\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-m", "add ticket"]);
    git(&clone, &["push"]);

    // Close should succeed (not all unchecked)
    let (code, out) = run_tkt(&clone, &["close", "02", "--note", "Shipped"]);
    assert_eq!(code, 0, "should succeed with partial ACs: {}", out);
    assert!(out.contains("closed"), "should say closed: {}", out);
    assert!(out.contains("1/2 checked"), "should show AC count: {}", out);
}

#[test]
fn test_close_gates_batched() {
    let (_tmp, clone) = setup_repo();

    // Enable multiple gates: resolution + evidence, plus default checked-ACs
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[close]\nrequire_resolution = true\nrequire_validation_evidence = \"true\"\n",
    )
    .unwrap();
    // Ticket with criteria AND all-unchecked ACs
    std::fs::write(
        clone.join(".tickets/02-multi.md"),
        "---\nid: \"02\"\ntitle: \"Multi\"\nstatus: open\nblocked_by: []\nvalidation_criteria:\n  - \"must verify\"\n---\n\n# Multi\n\n## Acceptance criteria\n\n- [ ] A\n- [ ] B\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add multi"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // Bare close: THREE gates unmet (resolution, evidence, unchecked ACs).
    // They must all be reported in ONE message.
    let (code, out) = run_tkt(&clone, &["close", "02"]);
    assert_eq!(code, 1, "should be blocked: {}", out);
    assert!(
        out.contains("3 unmet gate"),
        "should batch all three gates: {}",
        out
    );
    assert!(out.contains("--resolution"), "names resolution: {}", out);
    assert!(out.contains("--evidence"), "names evidence: {}", out);
    assert!(
        out.contains("--check-all") || out.contains("acceptance criteria"),
        "names AC remedy: {}",
        out
    );
}

#[test]
fn test_close_gate_hint_populated() {
    let (_tmp, clone) = setup_repo();

    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[close]\nrequire_resolution = true\n",
    )
    .unwrap();
    std::fs::write(
        clone.join(".tickets/02-hint.md"),
        "---\nid: \"02\"\ntitle: \"Hint\"\nstatus: open\nblocked_by: []\n---\n\n# Hint\n\n## Acceptance criteria\n\n- [x] A\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add hint ticket"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // JSON envelope must carry a hint naming the missing flag
    let (code, out) = run_tkt(&clone, &["-o", "json", "close", "02"]);
    assert_eq!(code, 1, "should be blocked: {}", out);
    assert!(
        out.contains("\"hint\""),
        "gate error should populate a hint: {}",
        out
    );
    assert!(
        out.contains("\"kind\":\"gate_failed\""),
        "should be gate_failed kind: {}",
        out
    );
}

#[test]
fn test_close_partial_evidence_kind_is_gate_failed() {
    let (_tmp, clone) = setup_repo();

    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[close]\nrequire_validation_evidence = \"true\"\n",
    )
    .unwrap();
    // Two criteria, but we'll supply evidence for only one → partial evidence gate (G5)
    std::fs::write(
        clone.join(".tickets/02-partialev.md"),
        "---\nid: \"02\"\ntitle: \"PartialEv\"\nstatus: open\nblocked_by: []\nvalidation_criteria:\n  - \"first\"\n  - \"second\"\n---\n\n# PartialEv\n\n## Acceptance criteria\n\n- [x] A\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add partialev"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // Supply 1 of 2 evidence items → G5 partial-evidence gate fires.
    // Must surface as gate_failed (previously mis-kinded as validation).
    let (code, out) = run_tkt(
        &clone,
        &[
            "-o",
            "json",
            "close",
            "02",
            "--note",
            "done",
            "--evidence",
            "1=only first",
        ],
    );
    assert_eq!(code, 1, "partial evidence should be blocked: {}", out);
    assert!(
        out.contains("\"kind\":\"gate_failed\""),
        "G5 must be gate_failed, not validation: {}",
        out
    );
    // #179: the error names BOTH counts and which criteria are missing, and carries
    // a hint with the repeatable/N=text syntax + a corrected-command template.
    assert!(
        out.contains("1 of 2 validation") && out.contains("missing: 2"),
        "error must name expected+actual counts and the missing criteria: {}",
        out
    );
    assert!(
        out.contains("\"hint\"")
            && out.contains("one --evidence per criterion")
            && out.contains("N=text"),
        "hint must explain the repeatable/N=text syntax: {}",
        out
    );
}

/// #179: with exactly one missing criterion, the parse_evidence message uses the
/// singular "criterion" (not "criteria"). Force it with a 2-criterion ticket where
/// one criterion is filled and one is left missing.
#[test]
fn test_close_evidence_error_singular_form() {
    let (_tmp, clone) = setup_repo();
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[close]\nrequire_validation_evidence = \"true\"\n",
    )
    .unwrap();
    std::fs::write(
        clone.join(".tickets/02-two.md"),
        "---\nid: \"02\"\ntitle: \"Two\"\nstatus: open\nblocked_by: []\n\
         validation_criteria:\n  - \"first\"\n  - \"second\"\n---\n\n# Two\n\n\
         ## Acceptance criteria\n\n- [x] A\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add two"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // Fill only criterion 1 (named) → exactly criterion 2 missing → singular branch.
    let (code, out) = run_tkt(
        &clone,
        &[
            "close",
            "02",
            "--check-all",
            "--note",
            "done",
            "--evidence",
            "1=first proof",
        ],
    );
    assert_eq!(code, 1, "one missing criterion should block: {}", out);
    assert!(
        out.contains("1 of 2 validation criterion still need") && out.contains("missing: 2"),
        "must use singular 'criterion' for a single missing item: {}",
        out
    );
}

#[test]
fn test_close_resolution_flag_works() {
    let (_tmp, clone) = setup_repo();

    // Create a ticket with no ACs (body without checkboxes)
    std::fs::write(
        clone.join(".tickets/02-noacflag.md"),
        "---\nid: \"02\"\ntitle: \"No AC\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# No AC ticket\n\nJust a description.\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-m", "add ticket"]);
    git(&clone, &["push"]);

    // Close with --resolution flag
    let (code, out) = run_tkt(
        &clone,
        &["close", "02", "--resolution", "Implemented the feature"],
    );
    assert_eq!(code, 0, "should succeed: {}", out);
    assert!(out.contains("closed"), "should say closed: {}", out);

    // Verify resolution text in file
    let content = std::fs::read_to_string(clone.join(".tickets/02-noacflag.md")).unwrap();
    assert!(content.contains("Implemented the feature"));
}

#[test]
fn test_close_ac_flag_bypasses_all_unchecked_error() {
    let (_tmp, clone) = setup_repo();

    // Create a ticket with all unchecked ACs
    std::fs::write(
        clone.join(".tickets/02-acbypass.md"),
        "---\nid: \"02\"\ntitle: \"AC bypass\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# Test\n\n## Acceptance criteria\n\n- [ ] First\n- [ ] Second\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-m", "add ticket"]);
    git(&clone, &["push"]);

    // Close with --ac 1 should succeed (checks one, so not all-unchecked after)
    let (code, out) = run_tkt(&clone, &["close", "02", "--note", "Done", "--ac", "1"]);
    assert_eq!(code, 0, "should succeed with --ac: {}", out);
    assert!(out.contains("1/2 checked"), "should show AC count: {}", out);
}

#[test]
fn test_close_shows_unblocked_tickets() {
    let (_tmp, clone) = setup_repo();

    // Create ticket 02 (open, blocked by 01 which is done) and 03 (blocked by 02)
    std::fs::write(
        clone.join(".tickets/02-blocker.md"),
        "---\nid: \"02\"\ntitle: \"Blocker\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# Blocker\n\n## Acceptance criteria\n\n- [ ] Done\n",
    ).unwrap();
    std::fs::write(
        clone.join(".tickets/03-blocked.md"),
        "---\nid: \"03\"\ntitle: \"Was Blocked\"\nstatus: open\nblocked_by: [\"02\"]\n---\n\n# Was Blocked\n\n## Acceptance criteria\n\n- [ ] Done\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add tickets"]);
    git(&clone, &["push"]);

    // Close 02 → should unblock 03
    let (code, out) = run_tkt(
        &clone,
        &["close", "02", "--check-all", "--resolution", "Done"],
    );
    assert_eq!(code, 0, "close should succeed: {}", out);
    assert!(
        out.contains("unblocked"),
        "should show unblocked tickets: {}",
        out
    );
    assert!(
        out.contains("03") && out.contains("Was Blocked"),
        "should name the unblocked ticket: {}",
        out
    );
}

#[test]
fn test_ready_hierarchy_format() {
    let (_tmp, clone) = setup_repo();

    // Add two open tickets
    std::fs::write(
        clone.join(".tickets/02-alpha.md"),
        "---\nid: \"02\"\ntitle: \"Alpha\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# Alpha\n",
    )
    .unwrap();
    std::fs::write(
        clone.join(".tickets/03-beta.md"),
        "---\nid: \"03\"\ntitle: \"Beta\"\nstatus: open\nblocked_by: [\"01\"]\npriority: high\n---\n\n# Beta\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add tickets"]);

    let (code, out) = run_tkt(&clone, &["ready"]);
    assert_eq!(code, 0, "ready should succeed: {}", out);
    assert!(
        out.contains("Ready (2):"),
        "should show header with count: {}",
        out
    );
    assert!(
        out.contains("  03") && out.contains("  02"),
        "should show indented items: {}",
        out
    );
    assert!(out.contains("[HIGH]"), "should show priority flag: {}", out);
}

#[test]
fn test_new_quiet_outputs_bare_id() {
    let (_tmp, clone) = setup_repo();

    let (code, out) = run_tkt(
        &clone,
        &["new", "quiet-test", "--title", "Quiet Test", "-q"],
    );
    assert_eq!(code, 0, "new -q should succeed: {}", out);
    let stdout_only = String::from_utf8_lossy(
        &Command::new(tkt_bin())
            .args(["new", "another", "--title", "Another", "-q"])
            .current_dir(&clone)
            .env("DO_NOT_TRACK", "1")
            .env("TKT_NO_USER_CONFIG", "1")
            .output()
            .unwrap()
            .stdout,
    )
    .to_string();
    let trimmed = stdout_only.trim();
    // Should be exactly a numeric ID with no other text
    assert!(
        trimmed.chars().all(|c| c.is_ascii_digit()),
        "quiet output should be bare ID only, got: {:?}",
        trimmed
    );
    assert!(!trimmed.is_empty(), "quiet output should not be empty");
}

#[test]
fn test_audit_reports_quality_issues() {
    let (_tmp, clone) = setup_repo();

    // Create a done ticket with all ACs unchecked and no resolution
    std::fs::write(
        clone.join(".tickets/02-bad.md"),
        "---\nid: \"02\"\ntitle: \"Badly closed\"\nstatus: done\nblocked_by: []\n---\n\n# Badly closed\n\n## Acceptance criteria\n\n- [ ] Never checked\n- [ ] Also unchecked\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add bad ticket"]);

    // Audit should find issues
    let (code, out) = run_tkt(&clone, &["audit", "--brief"]);
    assert_eq!(code, 0, "audit should pass (warnings only): {}", out);
    assert!(
        out.contains("all-acs-unchecked-on-done"),
        "should report unchecked ACs: {}",
        out
    );
    assert!(
        out.contains("missing-resolution"),
        "should report missing resolution: {}",
        out
    );
    assert!(
        out.contains("02-bad.md"),
        "should name the offending file: {}",
        out
    );
}

#[test]
fn test_rebase_resolves_id_collision() {
    let tmp = TempDir::new().unwrap();
    let remote = tmp.path().join("remote.git");
    let clone_a = tmp.path().join("clone_a");
    let clone_b = tmp.path().join("clone_b");

    // Create bare remote
    Command::new("git")
        .args(["init", "--bare", "-q", "-b", "main"])
        .arg(&remote)
        .output()
        .unwrap();

    // Clone A and B
    for clone in [&clone_a, &clone_b] {
        Command::new("git")
            .args(["clone", "-q"])
            .arg(&remote)
            .arg(clone)
            .output()
            .unwrap();
        git(clone, &["config", "user.email", "test@test"]);
        git(clone, &["config", "user.name", "test"]);
    }

    // Seed a ticket in A and push
    std::fs::create_dir_all(clone_a.join(".tickets")).unwrap();
    std::fs::write(
        clone_a.join(".tickets/01-seed.md"),
        "---\nid: \"01\"\ntitle: \"Seed\"\nstatus: done\nblocked_by: []\n---\n\n# Seed\n",
    )
    .unwrap();
    git(&clone_a, &["add", "-A"]);
    git(&clone_a, &["commit", "-qm", "seed"]);
    git(&clone_a, &["push", "-q"]);

    // A creates ticket 02 and pushes (claims it)
    std::fs::write(
        clone_a.join(".tickets/02-alpha.md"),
        "---\nid: \"02\"\ntitle: \"Alpha\"\nstatus: open\nblocked_by: []\n---\n\n# Alpha\n",
    )
    .unwrap();
    git(&clone_a, &["add", "-A"]);
    git(&clone_a, &["commit", "-qm", "alpha"]);
    git(&clone_a, &["push", "-q"]);

    // B (stale, doesn't know about A's 02) creates its own 02
    std::fs::create_dir_all(clone_b.join(".tickets")).unwrap();
    // First pull the seed
    git(&clone_b, &["pull", "-q"]);
    // Now create a conflicting 02 locally (without fetching A's push)
    std::fs::write(
        clone_b.join(".tickets/02-beta.md"),
        "---\nid: \"02\"\ntitle: \"Beta\"\nstatus: open\nblocked_by: []\n---\n\n# Beta\n",
    )
    .unwrap();
    // Also create 03 that depends on 02
    std::fs::write(
        clone_b.join(".tickets/03-gamma.md"),
        "---\nid: \"03\"\ntitle: \"Gamma\"\nstatus: open\nblocked_by: [\"02\"]\n---\n\n# Gamma\n",
    )
    .unwrap();
    git(&clone_b, &["add", "-A"]);
    git(&clone_b, &["commit", "-qm", "beta and gamma"]);

    // Now A pushes another ticket (so B is behind)
    // B runs tkt rebase — should detect collision on 02 and renumber
    let (code, out) = run_tkt(&clone_b, &["--dry-run", "rebase"]);
    assert_eq!(code, 0, "rebase --dry-run should succeed: {}", out);
    assert!(
        out.contains("02") && out.contains("beta"),
        "should identify the collision: {}",
        out
    );

    // Now do the real rebase
    let (code, out) = run_tkt(&clone_b, &["rebase"]);
    assert_eq!(code, 0, "rebase should succeed: {}", out);
    assert!(
        out.contains("Renumbered"),
        "should report renumbering: {}",
        out
    );

    // Verify: 02-beta.md should no longer exist, a new ID should
    assert!(
        !clone_b.join(".tickets/02-beta.md").exists(),
        "old file should be gone"
    );
    // The new file should be 03-beta.md or 04-beta.md (next available)
    let files: Vec<String> = std::fs::read_dir(clone_b.join(".tickets"))
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.contains("beta"))
        .collect();
    assert_eq!(
        files.len(),
        1,
        "should have exactly one beta file: {:?}",
        files
    );
    let beta_file = &files[0];
    assert!(
        !beta_file.starts_with("02-"),
        "beta should have a new ID, not 02: {}",
        beta_file
    );

    // Verify blocked_by was updated in gamma
    let gamma_content = std::fs::read_to_string(clone_b.join(".tickets/03-gamma.md")).unwrap();
    // gamma's blocked_by should now reference the new beta ID, not "02"
    assert!(
        !gamma_content.contains("blocked_by: [\"02\"]"),
        "gamma's blocked_by should be updated: {}",
        gamma_content
    );
}

// --- Config command tests ---

/// Run tkt with a custom XDG_CONFIG_HOME (isolates config file from real user).
fn run_tkt_with_config(dir: &Path, args: &[&str], config_home: &Path) -> (i32, String) {
    let output = Command::new(tkt_bin())
        .args(args)
        .current_dir(dir)
        .env("DO_NOT_TRACK", "1")
        .env_remove("TKT_NO_USER_CONFIG")
        .env_remove("TKT_DEBUG")
        .env_remove("TKT_DEBUG_FORMAT")
        .env("XDG_CONFIG_HOME", config_home)
        .env("XDG_STATE_HOME", config_home.join("state"))
        .output()
        .expect("failed to execute tkt");
    let code = output.status.code().unwrap_or(1);
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (code, out)
}

#[test]
fn test_config_set_get_list() {
    let (_tmp, clone) = setup_repo();
    let config_dir = _tmp.path().join("config-home");

    // Initially, get returns default
    let (code, out) = run_tkt_with_config(&clone, &["config", "--get", "debug"], &config_dir);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "false");

    // Set debug = true
    let (code, out) = run_tkt_with_config(&clone, &["config", "--set", "debug=true"], &config_dir);
    assert_eq!(code, 0);
    assert!(out.contains("debug"), "set output: {}", out);

    // Get now returns true
    let output = Command::new(tkt_bin())
        .args(["config", "--get", "debug"])
        .current_dir(&clone)
        .env("DO_NOT_TRACK", "1")
        .env_remove("TKT_NO_USER_CONFIG")
        .env_remove("TKT_DEBUG")
        .env_remove("TKT_DEBUG_FORMAT")
        .env("XDG_CONFIG_HOME", &config_dir)
        .env("XDG_STATE_HOME", config_dir.join("state"))
        .output()
        .expect("failed to execute tkt");
    assert_eq!(output.status.code().unwrap_or(1), 0);
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "true");

    // List shows the config entry
    let (code, out) = run_tkt_with_config(&clone, &["config", "--list"], &config_dir);
    assert_eq!(code, 0);
    assert!(out.contains("debug"), "list output: {}", out);
    assert!(out.contains("config"), "should show config source: {}", out);
}

#[test]
fn test_config_unset_reverts_to_default() {
    let (_tmp, clone) = setup_repo();
    let config_dir = _tmp.path().join("config-home");

    // Set then unset
    run_tkt_with_config(&clone, &["config", "--set", "debug=true"], &config_dir);
    let (code, out) = run_tkt_with_config(&clone, &["config", "--unset", "debug"], &config_dir);
    assert_eq!(code, 0);
    assert!(out.contains("unset"), "unset output: {}", out);

    // Get returns default again
    let (code, out) = run_tkt_with_config(&clone, &["config", "--get", "debug"], &config_dir);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), "false");
}

#[test]
fn test_config_env_overrides_config_file() {
    let (_tmp, clone) = setup_repo();
    let config_dir = _tmp.path().join("config-home");

    // Set debug=false in config
    run_tkt_with_config(&clone, &["config", "--set", "debug=false"], &config_dir);

    // But env var should override — run with TKT_DEBUG=1 and check output
    let output = Command::new(tkt_bin())
        .args(["config", "--get", "debug"])
        .current_dir(&clone)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .env("TKT_DEBUG", "1")
        .env("XDG_CONFIG_HOME", &config_dir)
        .env("XDG_STATE_HOME", config_dir.join("state"))
        .env_remove("TKT_DEBUG_FORMAT")
        .output()
        .expect("failed to execute tkt");
    let out = String::from_utf8_lossy(&output.stdout).to_string();
    // config --get respects precedence: env TKT_DEBUG=1 → returns "1"
    assert_eq!(out.trim(), "1");
}

#[test]
fn test_config_debug_with_explicit_human_format_enables_stderr_output() {
    let (_tmp, clone) = setup_repo();
    let config_dir = _tmp.path().join("config-home");

    // Enable debug via config
    run_tkt_with_config(&clone, &["config", "--set", "debug=true"], &config_dir);
    run_tkt_with_config(
        &clone,
        &["config", "--set", "debug.format=human"],
        &config_dir,
    );

    // The explicit human format selects stderr instead of the default log.
    let output = Command::new(tkt_bin())
        .args(["ready"])
        .current_dir(&clone)
        .env("DO_NOT_TRACK", "1")
        .env_remove("TKT_NO_USER_CONFIG")
        .env_remove("TKT_DEBUG")
        .env("XDG_CONFIG_HOME", &config_dir)
        .env("XDG_STATE_HOME", config_dir.join("state"))
        .env_remove("TKT_DEBUG_FORMAT")
        .output()
        .expect("failed to execute tkt");
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(
        stderr.contains("[tkt:debug]"),
        "debug from config should produce debug output: stderr={:?}",
        stderr
    );
}

// --- Project config tests ---

#[test]
fn test_project_config_require_resolution_blocks_bare_close() {
    let (_tmp, clone) = setup_repo();

    // Add project config requiring resolution
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[close]\nrequire_resolution = true\n",
    )
    .unwrap();

    // Add an open ticket
    std::fs::write(
        clone.join(".tickets/02-feature.md"),
        "---\nid: \"02\"\ntitle: \"Feature\"\nstatus: open\nblocked_by: []\n---\n\n# Feature\n\n## Acceptance criteria\n\n- [x] Done\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add config and ticket"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // Try to close without --resolution — should fail
    let (code, out) = run_tkt(&clone, &["close", "02"]);
    assert_eq!(code, 1, "bare close should fail: {}", out);
    assert!(
        out.contains("--resolution"),
        "should mention resolution requirement: {}",
        out
    );

    // Close with --resolution — should succeed
    let (code, out) = run_tkt(&clone, &["close", "02", "--resolution", "Done"]);
    assert_eq!(code, 0, "close with resolution should succeed: {}", out);
}

#[test]
fn test_project_config_push_disabled_skips_push() {
    let (_tmp, clone) = setup_repo();

    // Add project config disabling push
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[push]\nenabled = false\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add config"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // Add an open ticket
    std::fs::write(
        clone.join(".tickets/02-task.md"),
        "---\nid: \"02\"\ntitle: \"Task\"\nstatus: open\nblocked_by: []\n---\n\n# Task\n\n## Acceptance criteria\n\n- [x] AC\n",
    ).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add task"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // Close the ticket — should succeed locally without pushing
    let (code, out) = run_tkt(&clone, &["close", "02", "--resolution", "Done"]);
    assert_eq!(code, 0, "close should succeed: {}", out);

    // Verify the close commit is local but NOT pushed
    let local_head = git(&clone, &["rev-parse", "HEAD"]);
    let remote_head = git(&clone, &["rev-parse", "origin/main"]);
    assert_ne!(
        local_head, remote_head,
        "push.enabled=false should skip push (local should be ahead)"
    );
}

#[test]
fn test_new_with_push_disabled_allocates_remote_aware_ids() {
    let tmp = TempDir::new().unwrap();
    let remote = tmp.path().join("remote.git");
    let clone_a = tmp.path().join("clone_a");
    let clone_b = tmp.path().join("clone_b");

    Command::new("git")
        .args(["init", "--bare", "-q", "-b", "main"])
        .arg(&remote)
        .output()
        .unwrap();
    for clone in [&clone_a, &clone_b] {
        Command::new("git")
            .args(["clone", "-q"])
            .arg(&remote)
            .arg(clone)
            .output()
            .unwrap();
        git(clone, &["config", "user.email", "test@test"]);
        git(clone, &["config", "user.name", "test"]);
    }

    // A seeds ticket 01 and pushes.
    std::fs::create_dir_all(clone_a.join(".tickets")).unwrap();
    std::fs::write(
        clone_a.join(".tickets/01-seed.md"),
        "---\nid: \"01\"\ntitle: \"Seed\"\nstatus: done\nblocked_by: []\n---\n\n# Seed\n\n## Resolution (2026-01-01)\n\nSeeded.\n",
    )
    .unwrap();
    git(&clone_a, &["add", "-A"]);
    git(&clone_a, &["commit", "-qm", "seed"]);
    git(&clone_a, &["push", "-q"]);

    // B syncs up to 01, disables push, and never pulls again.
    git(&clone_b, &["pull", "-q"]);
    std::fs::write(
        clone_b.join(".tickets/config.toml"),
        "[push]\nenabled = false\n",
    )
    .unwrap();
    git(&clone_b, &["add", "-A"]);
    git(&clone_b, &["commit", "-qm", "disable push"]);

    // A allocates 02 and 03 on the remote after B went quiet.
    let (code, out) = run_tkt(&clone_a, &["new", "alpha", "--title", "Alpha"]);
    assert_eq!(code, 0, "A new alpha: {}", out);
    let (code, out) = run_tkt(&clone_a, &["new", "beta", "--title", "Beta"]);
    assert_eq!(code, 0, "A new beta: {}", out);

    // B allocates without pulling: the read-only fetch must make it skip 02/03.
    let (code, out) = run_tkt(&clone_b, &["new", "local-work", "--title", "Local work"]);
    assert_eq!(code, 0, "new with push disabled should succeed: {}", out);
    assert!(
        out.contains("created 04"),
        "allocation must skip remote ids 02/03 even though push is disabled: {}",
        out
    );
    assert!(clone_b.join(".tickets/04-local-work.md").exists());

    // Publication stays suppressed: the allocation commit is local-only.
    let local_head = git(&clone_b, &["rev-parse", "HEAD"]);
    let remote_head = git(&clone_b, &["rev-parse", "origin/main"]);
    assert_ne!(local_head, remote_head, "push must stay disabled");

    // No duplicate ids in B's corpus after the remote-aware allocation.
    let (code, out) = run_tkt(&clone_b, &["validate"]);
    assert_eq!(code, 0, "validate should pass (warnings allowed): {}", out);
    assert!(!out.contains("duplicate-id"), "no duplicate ids: {}", out);
}

#[test]
fn test_new_with_push_disabled_tolerates_unreachable_remote() {
    let (tmp, clone) = setup_repo();
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[push]\nenabled = false\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "disable push"]);
    // Point origin at a path that cannot be fetched or queried.
    git(
        &clone,
        &[
            "remote",
            "set-url",
            "origin",
            tmp.path().join("gone.git").to_str().unwrap(),
        ],
    );

    let (code, out) = run_tkt(&clone, &["new", "offline-work", "--title", "Offline work"]);
    assert_eq!(
        code, 0,
        "local-only allocation must survive an unreachable remote: {}",
        out
    );
    assert!(clone.join(".tickets/02-offline-work.md").exists());
    assert!(
        out.contains("local state only"),
        "the degraded allocation mode must be announced loudly: {}",
        out
    );
}

#[test]
fn test_validate_reports_duplicate_id_files_as_error() {
    let (_tmp, clone) = setup_repo();
    // A persisted collision: two files sharing id 02.
    for slug in ["alpha", "beta"] {
        std::fs::write(
            clone.join(format!(".tickets/02-{slug}.md")),
            format!(
                "---\nid: \"02\"\ntitle: \"{}\"\nstatus: open\nblocked_by: []\n---\n\n# {}\n",
                slug, slug
            ),
        )
        .unwrap();
    }
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "duplicate ids"]);

    let (code, out) = run_tkt(&clone, &["validate"]);
    assert_eq!(code, 1, "duplicate ids must fail validate: {}", out);
    assert!(out.contains("duplicate-id"), "rule name: {}", out);
    assert!(
        out.contains("02-alpha.md") && out.contains("02-beta.md"),
        "both files named: {}",
        out
    );
}

#[test]
fn test_mutations_refuse_ambiguous_duplicate_id() {
    let (_tmp, clone) = setup_repo();
    // A persisted collision: two open tickets sharing id 02.
    for slug in ["alpha", "beta"] {
        std::fs::write(
            clone.join(format!(".tickets/02-{slug}.md")),
            format!(
                "---\nid: \"02\"\ntitle: \"{}\"\nstatus: open\nblocked_by: []\n---\n\n# {}\n\n## Acceptance criteria\n\n- [x] done\n",
                slug, slug
            ),
        )
        .unwrap();
    }
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "duplicate ids"]);

    let (code, out) = run_tkt(&clone, &["claim", "02"]);
    assert_ne!(code, 0, "claiming an ambiguous id must fail: {}", out);
    assert!(
        out.contains("ambiguous"),
        "error must say the id is ambiguous: {}",
        out
    );
    assert!(
        out.contains("02-alpha.md") && out.contains("02-beta.md"),
        "error must name both files: {}",
        out
    );

    let (code, out) = run_tkt(&clone, &["close", "02", "--resolution", "done"]);
    assert_ne!(code, 0, "closing an ambiguous id must fail: {}", out);
    assert!(out.contains("ambiguous"), "{}", out);

    // Neither file was mutated.
    for slug in ["alpha", "beta"] {
        let content =
            std::fs::read_to_string(clone.join(format!(".tickets/02-{slug}.md"))).unwrap();
        assert!(content.contains("status: open"), "{slug} must be untouched");
    }
}

#[test]
fn test_project_config_show_dumps_settings() {
    let (_tmp, clone) = setup_repo();

    // Add project config
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[close]\nrequire_resolution = true\n\n[push]\nenabled = false\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add config"]);

    let (code, out) = run_tkt(&clone, &["config", "--show"]);
    assert_eq!(code, 0, "config --show should succeed: {}", out);
    assert!(
        out.contains("close.require_resolution"),
        "should show close.require_resolution: {}",
        out
    );
    assert!(
        out.contains("push.enabled"),
        "should show push.enabled: {}",
        out
    );
    assert!(
        out.contains("project"),
        "should annotate source as project: {}",
        out
    );
}

#[test]
fn test_project_config_unknown_key_warns() {
    let (_tmp, clone) = setup_repo();

    // Add project config with unknown key
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[mystery]\nfoo = true\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add config"]);

    let (code, out) = run_tkt(&clone, &["config", "--show"]);
    assert_eq!(code, 0, "should succeed with warning: {}", out);
    assert!(
        out.contains("unknown config key"),
        "should warn about unknown key: {}",
        out
    );
}

// --- Color/symbol tests ---

#[test]
fn test_no_color_produces_no_ansi() {
    let (_tmp, clone) = setup_repo();

    // Run with NO_COLOR=1 — output should contain no ANSI escape codes
    let (code, _stdout, stderr) = run_tkt_env(&clone, &["close", "01"], &[("NO_COLOR", "1")]);
    // Ticket 01 is already done, so this will produce an error
    assert_eq!(code, 1);
    // Error output should have no ANSI escape sequences
    assert!(
        !stderr.contains("\x1b["),
        "NO_COLOR=1 should suppress ANSI codes in stderr: {:?}",
        stderr
    );
}

#[test]
fn test_color_always_produces_ansi() {
    let (_tmp, clone) = setup_repo();

    // Run with --color=always — error output should contain ANSI codes
    let (code, _stdout, stderr) = run_tkt_env(&clone, &["--color=always", "close", "01"], &[]);
    assert_eq!(code, 1);
    // Error output should have ANSI escape sequences (red for ✗)
    assert!(
        stderr.contains("\x1b["),
        "--color=always should produce ANSI codes in stderr: {:?}",
        stderr
    );
}

#[test]
fn test_ascii_mode_produces_ascii_symbols() {
    let (_tmp, clone) = setup_repo();

    // Run with TKT_ASCII=1 — should use [err] instead of ✗
    let (code, _stdout, stderr) = run_tkt_env(&clone, &["close", "01"], &[("TKT_ASCII", "1")]);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("[err]"),
        "TKT_ASCII=1 should produce [err] instead of ✗: {:?}",
        stderr
    );
    assert!(
        !stderr.contains("✗"),
        "TKT_ASCII=1 should NOT contain ✗: {:?}",
        stderr
    );
}

#[test]
fn test_error_output_includes_program_name() {
    let (_tmp, clone) = setup_repo();

    let (code, _stdout, stderr) = run_tkt_env(&clone, &["close", "01"], &[]);
    assert_eq!(code, 1);
    assert!(
        stderr.contains("tkt:"),
        "error output should include program name: {:?}",
        stderr
    );
}

#[test]
fn test_json_error_envelope_is_last_stderr_line() {
    let (_tmp, clone) = setup_repo();

    let (code, _stdout, stderr) = run_tkt_env(&clone, &["-o", "json", "close", "01"], &[]);
    assert_eq!(code, 1, "closing a done ticket should fail: {}", stderr);
    assert!(
        stderr.contains("tkt:"),
        "human error should be retained: {}",
        stderr
    );
    let last = stderr
        .lines()
        .last()
        .expect("error output should not be empty");
    let envelope: serde_json::Value = serde_json::from_str(last)
        .unwrap_or_else(|_| panic!("last stderr line must be JSON: {last}"));
    assert_eq!(envelope["ok"], false);
    assert_eq!(envelope["exit_code"], 1);
    assert_eq!(envelope["error"]["kind"], "already_done");
}

// --- Filter and view tests ---

#[test]
fn test_query_status_filter() {
    let (_tmp, clone) = setup_repo();

    // Seed has status: done. Add an open ticket.
    std::fs::write(
        clone.join(".tickets/02-open.md"),
        "---\nid: \"02\"\ntitle: \"Open task\"\nstatus: open\nblocked_by: []\n---\n\n# Open\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add open"]);

    // Filter for done — should return only ticket 01
    let (code, out) = run_tkt(&clone, &["query", "--status", "done"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("\"01\""),
        "should include done ticket: {}",
        out
    );
    assert!(
        !out.contains("\"02\""),
        "should exclude open ticket: {}",
        out
    );

    // Filter for open — should return only ticket 02
    let (code, out) = run_tkt(&clone, &["query", "--status", "open"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("\"02\""),
        "should include open ticket: {}",
        out
    );
    assert!(
        !out.contains("\"01\""),
        "should exclude done ticket: {}",
        out
    );
}

#[test]
fn test_blocked_shows_blockers() {
    let (_tmp, clone) = setup_repo();

    // Add a ticket blocked by the done seed (should be on frontier, NOT blocked)
    std::fs::write(
        clone.join(".tickets/02-unblocked.md"),
        "---\nid: \"02\"\ntitle: \"Unblocked\"\nstatus: open\nblocked_by: [\"01\"]\n---\n\n# Unblocked\n",
    )
    .unwrap();
    // Add a ticket blocked by something NOT done
    std::fs::write(
        clone.join(".tickets/03-blocked.md"),
        "---\nid: \"03\"\ntitle: \"Blocked task\"\nstatus: open\nblocked_by: [\"02\"]\n---\n\n# Blocked\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add tickets"]);

    let (code, out) = run_tkt(&clone, &["blocked"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("03") && out.contains("Blocked task"),
        "should show blocked ticket 03: {}",
        out
    );
    assert!(
        out.contains("blocked by: 02"),
        "should show the blocker: {}",
        out
    );
    assert!(
        !out.contains("02  Unblocked"),
        "should NOT show unblocked ticket 02 as blocked: {}",
        out
    );
}

#[test]
fn test_validate_fix_quotes_ids_and_removes_invalid_env() {
    let (_tmp, clone) = setup_repo();

    // Create a ticket with unquoted id and invalid env
    std::fs::write(
        clone.join(".tickets/02-unquoted.md"),
        "---\nid: 02\ntitle: \"Unquoted\"\nstatus: open\nblocked_by: [01]\nenv: custom-invalid\n---\n\n# Unquoted\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add unquoted ticket"]);

    // Dry run first
    let (code, out) = run_tkt(&clone, &["validate", "--fix", "--dry-run"]);
    assert_eq!(code, 0, "dry-run should succeed: {}", out);
    assert!(
        out.contains("Would fix"),
        "should show dry-run plan: {}",
        out
    );
    assert!(
        out.contains("quoted id"),
        "should plan to quote id: {}",
        out
    );
    assert!(
        out.contains("removed invalid env"),
        "should plan to remove env: {}",
        out
    );

    // Verify file NOT modified (dry-run)
    let content = std::fs::read_to_string(clone.join(".tickets/02-unquoted.md")).unwrap();
    assert!(content.contains("id: 02"), "dry-run should not modify file");

    // Now apply
    let (code, out) = run_tkt(&clone, &["validate", "--fix"]);
    assert_eq!(code, 0, "fix should succeed: {}", out);
    assert!(out.contains("Fixed"), "should report fixes: {}", out);

    // Verify file IS modified
    let content = std::fs::read_to_string(clone.join(".tickets/02-unquoted.md")).unwrap();
    assert!(
        content.contains("id: \"02\""),
        "id should be quoted: {}",
        content
    );
    assert!(
        !content.contains("env:"),
        "invalid env should be removed: {}",
        content
    );
    assert!(
        content.contains("blocked_by: [\"01\"]"),
        "blocked_by should be quoted: {}",
        content
    );
}

#[test]
fn test_fix_normalizes_blocked_by_padding_and_slug() {
    // #162: validate --fix and lint --fix resolve underpadded + slug blocked_by
    // refs against the corpus, and leave genuinely-dangling refs untouched.
    let (_tmp, clone) = setup_repo();
    // Corpus already seeds 01-seed.md (id "01").
    std::fs::write(
        clone.join(".tickets/05-target.md"),
        "---\nid: \"05\"\ntitle: \"Target\"\nstatus: open\nblocked_by: []\n---\n\n# Target\n",
    )
    .unwrap();
    // Underpadded ref "5" (should pad to "05") and a dangling "99" (left alone).
    std::fs::write(
        clone.join(".tickets/06-padref.md"),
        "---\nid: \"06\"\ntitle: \"PadRef\"\nstatus: open\nblocked_by: [\"5\", \"99\"]\n---\n\n# PadRef\n",
    )
    .unwrap();
    // Numeric-prefixed slug ref -> bare id "05".
    std::fs::write(
        clone.join(".tickets/07-slugref.md"),
        "---\nid: \"07\"\ntitle: \"SlugRef\"\nstatus: open\nblocked_by: [\"05-target\"]\n---\n\n# SlugRef\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add ref tickets"]);

    // Before: validate flags dangling-by-format.
    let (code, out) = run_tkt(&clone, &["validate"]);
    assert_eq!(code, 1, "validate should flag dangling refs: {}", out);
    assert!(
        out.contains("dangling-blocked-by"),
        "expect dangling: {}",
        out
    );

    // Apply the fix. Post-fix validation re-runs and still reports the genuinely
    // dangling "99" (correctly left alone), so the overall exit is 1 — but the
    // resolvable refs are repaired.
    let (_code, out) = run_tkt(&clone, &["validate", "--fix"]);
    assert!(out.contains("Fixed"), "should report fixes: {}", out);
    assert!(
        out.contains("dangling-blocked-by"),
        "99 still dangling after fix: {}",
        out
    );

    let padref = std::fs::read_to_string(clone.join(".tickets/06-padref.md")).unwrap();
    assert!(
        padref.contains("blocked_by: [\"05\", \"99\"]"),
        "5 padded to 05, 99 left dangling: {}",
        padref
    );
    let slugref = std::fs::read_to_string(clone.join(".tickets/07-slugref.md")).unwrap();
    assert!(
        slugref.contains("blocked_by: [\"05\"]"),
        "slug ref resolved to 05: {}",
        slugref
    );

    // Idempotence: a second fix makes no further change to the resolved refs.
    let (_code, _) = run_tkt(&clone, &["validate", "--fix"]);
    let padref2 = std::fs::read_to_string(clone.join(".tickets/06-padref.md")).unwrap();
    assert!(
        padref2.contains("blocked_by: [\"05\", \"99\"]"),
        "idempotent: {}",
        padref2
    );

    // lint --check should now agree there is nothing left to normalize on 07.
    let (code, _) = run_tkt(&clone, &["lint", "--check", "07"]);
    assert_eq!(code, 0, "07 should be canonical after fix");
}

#[test]
fn test_fix_regression_gate_aborts_on_new_finding() {
    // #166: a fix that introduces a NEW finding must abort with exit 1 and advise revert.
    // Natural case: status closed->done (Tier-2 map) introduces missing-resolution on a
    // done ticket that has no Resolution section.
    let (_tmp, clone) = setup_repo();
    std::fs::write(
        clone.join(".tickets/02-closed.md"),
        "---\nid: \"02\"\ntitle: \"Closed\"\nstatus: closed\nblocked_by: []\n---\n\n# Closed\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add closed ticket"]);

    let (code, out) = run_tkt(&clone, &["validate", "--fix"]);
    assert_eq!(code, 1, "regression must abort with exit 1: {}", out);
    assert!(
        out.contains("introduced") && out.contains("new finding"),
        "should report the regression: {}",
        out
    );
    assert!(
        out.contains("git checkout"),
        "should advise revert: {}",
        out
    );
}

#[test]
fn test_validation_criteria_and_evidence_flow() {
    let (_tmp, clone) = setup_repo();

    // Create a ticket with validation criteria
    let (code, out) = run_tkt(
        &clone,
        &[
            "new",
            "auth",
            "--title",
            "Implement auth",
            "--validation",
            "cargo test passes",
            "--validation",
            "login returns JWT",
        ],
    );
    assert_eq!(code, 0, "new should succeed: {}", out);

    // Verify the file has validation_criteria
    let content = std::fs::read_to_string(clone.join(".tickets/02-auth.md")).unwrap();
    assert!(
        content.contains("validation_criteria:"),
        "should have vc field: {}",
        content
    );
    assert!(
        content.contains("cargo test passes"),
        "should have first criterion: {}",
        content
    );

    // Close with evidence (positional)
    let (code, out) = run_tkt(
        &clone,
        &[
            "close",
            "02",
            "--note",
            "All verified",
            "--evidence",
            "49 passed, 0 failed",
            "--evidence",
            "POST /login returns JWT",
            "--check-all",
        ],
    );
    assert_eq!(code, 0, "close with evidence should succeed: {}", out);

    // Verify the resolution section has evidence
    let content = std::fs::read_to_string(clone.join(".tickets/02-auth.md")).unwrap();
    assert!(
        content.contains("### Verification"),
        "should have Verification section: {}",
        content
    );
    assert!(
        content.contains("✓ cargo test passes"),
        "should have first criterion with checkmark: {}",
        content
    );
    assert!(
        content.contains("49 passed, 0 failed"),
        "should have first evidence: {}",
        content
    );
}

#[test]
fn test_evidence_named_mapping() {
    let (_tmp, clone) = setup_repo();

    // Create ticket with 3 criteria
    let (code, _) = run_tkt(
        &clone,
        &[
            "new",
            "multi",
            "--title",
            "Multi criteria",
            "--validation",
            "A passes",
            "--validation",
            "B passes",
            "--validation",
            "C passes",
        ],
    );
    assert_eq!(code, 0);

    // Close with named evidence (out of order)
    let (code, out) = run_tkt(
        &clone,
        &[
            "close",
            "02",
            "--note",
            "Done",
            "--evidence",
            "3=C verified",
            "--evidence",
            "1=A verified",
            "--evidence",
            "2=B verified",
            "--check-all",
        ],
    );
    assert_eq!(code, 0, "named evidence should succeed: {}", out);

    let content = std::fs::read_to_string(clone.join(".tickets/02-multi.md")).unwrap();
    assert!(
        content.contains("✓ A passes — \"A verified\""),
        "criterion 1 should map to evidence 1: {}",
        content
    );
    assert!(
        content.contains("✓ C passes — \"C verified\""),
        "criterion 3 should map to evidence 3: {}",
        content
    );
}

#[test]
fn test_evidence_gate_blocks_when_configured() {
    let (_tmp, clone) = setup_repo();

    // Set config to require evidence
    std::fs::create_dir_all(clone.join(".tickets")).ok();
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[close]\nrequire_validation_evidence = \"true\"\n",
    )
    .unwrap();

    // Create ticket with criteria
    let (code, _) = run_tkt(
        &clone,
        &[
            "new",
            "gated",
            "--title",
            "Gated ticket",
            "--validation",
            "must verify",
        ],
    );
    assert_eq!(code, 0);

    // Try to close without evidence — should fail
    let (code, out) = run_tkt(&clone, &["close", "02", "--note", "Done", "--check-all"]);
    assert_eq!(code, 1, "should be blocked: {}", out);
    assert!(
        out.contains("no --evidence provided"),
        "should explain why blocked: {}",
        out
    );

    // Close with --force should work
    let (code, out) = run_tkt(
        &clone,
        &["close", "02", "--note", "Done", "--check-all", "--force"],
    );
    assert_eq!(code, 0, "force should override: {}", out);
}

#[test]
fn test_evidence_duplicate_named_index_rejected() {
    let (_tmp, clone) = setup_repo();
    // Create a ticket with 2 validation criteria
    let ticket_content = "---\nid: \"02\"\ntitle: \"Two criteria\"\nstatus: open\nblocked_by: []\nvalidation_criteria:\n  - \"first check\"\n  - \"second check\"\n---\n\n# Two criteria\n";
    std::fs::write(clone.join(".tickets/02-two-criteria.md"), ticket_content).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add ticket"]);

    // Enable evidence gate
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[close]\nrequire_validation_evidence = \"true\"\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "config"]);

    // Try to close with duplicate named index (1=foo, 1=bar) — should fail
    let (code, out) = run_tkt(
        &clone,
        &[
            "close",
            "02",
            "--check-all",
            "--note",
            "done",
            "--evidence",
            "1=first evidence",
            "--evidence",
            "1=duplicate first",
        ],
    );
    assert_eq!(code, 1, "duplicate evidence index should fail: {}", out);
    assert!(
        out.contains("duplicate evidence"),
        "should mention duplicate: {}",
        out
    );
}

/// Regression for #178: text-mode `close --evidence` under the strict evidence
/// gate must complete, apply the close (status -> done), and record evidence —
/// without hitting the `crash: writing` fs-write path. The pre-existing success
/// tests use the default `warn` config; this one combines strict gate + full
/// evidence + default (text) output, the exact downstream repro shape.
#[test]
fn test_close_evidence_text_mode_strict_gate_writes_done() {
    let (_tmp, clone) = setup_repo();

    // Strict gate — mirrors this repo's .tickets/config.toml and the #178 repro.
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[close]\nrequire_validation_evidence = \"true\"\n",
    )
    .unwrap();

    // Ticket with two validation criteria.
    std::fs::write(
        clone.join(".tickets/02-ev.md"),
        "---\nid: \"02\"\ntitle: \"Ev\"\nstatus: in_progress\nblocked_by: []\n\
         validation_criteria:\n  - \"c1 works\"\n  - \"c2 works\"\n---\n\n\
         # Ev\n\n## Acceptance criteria\n\n- [ ] A\n- [ ] B\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add ev"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // DEFAULT TEXT MODE (no `-o json`) — the #178 trigger.
    let (code, out) = run_tkt(
        &clone,
        &[
            "close",
            "02",
            "--check-all",
            "--evidence",
            "c1 evidence",
            "--evidence",
            "c2 evidence",
            "--resolution",
            "done",
        ],
    );
    assert_eq!(code, 0, "text-mode evidence close must not crash: {}", out);
    assert!(
        !out.contains("crash: writing"),
        "must not hit the fs-write crash path: {}",
        out
    );

    let content = std::fs::read_to_string(clone.join(".tickets/02-ev.md")).unwrap();
    assert!(
        content.contains("status: done"),
        "must reach done: {}",
        content
    );
    assert!(
        content.contains("### Verification"),
        "must record evidence in a Verification section: {}",
        content
    );
    assert!(
        content.contains("c1 evidence") && content.contains("c2 evidence"),
        "must record both evidence values: {}",
        content
    );
}

/// Regression for #178: when the ticket file can't be written, the failure is
/// surfaced as an environment I/O error (exit 2) that names the underlying OS
/// cause and carries an actionable hint — not a bare "crash". Writes are atomic
/// (temp + rename), so the write is blocked by making the *directory*
/// unwritable (renaming into it fails), not the file (rename replaces the dir
/// entry regardless of the old file's mode).
#[cfg(unix)]
#[test]
fn test_close_write_failure_surfaces_os_error() {
    use std::os::unix::fs::PermissionsExt;

    let (_tmp, clone) = setup_repo();
    std::fs::write(
        clone.join(".tickets/02-ro.md"),
        "---\nid: \"02\"\ntitle: \"RO\"\nstatus: in_progress\nblocked_by: []\n\
         validation_criteria:\n  - \"c1 works\"\n---\n\n\
         # RO\n\n## Acceptance criteria\n\n- [ ] A\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add ro"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // Make the .tickets/ directory read-only so the atomic temp-write / rename
    // into it fails.
    let tickets_dir = clone.join(".tickets");
    let mut perms = std::fs::metadata(&tickets_dir).unwrap().permissions();
    perms.set_mode(0o555);
    std::fs::set_permissions(&tickets_dir, perms).unwrap();

    let (code, out) = run_tkt(
        &clone,
        &[
            "close",
            "02",
            "--check-all",
            "--evidence",
            "c1 evidence",
            "--resolution",
            "done",
        ],
    );

    // Restore perms so the tempdir can be cleaned up.
    let mut perms = std::fs::metadata(&tickets_dir).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&tickets_dir, perms).unwrap();

    let has_temp = std::fs::read_dir(&tickets_dir)
        .unwrap()
        .flatten()
        .any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".02-ro.md.tmp.")
        });
    assert!(!has_temp, "failed write must clean up its temporary file");

    assert_eq!(code, 2, "write failure is an I/O error (exit 2): {}", out);
    assert!(
        !out.contains("crash"),
        "environment I/O failure must not be labeled a 'crash': {}",
        out
    );
    assert!(
        out.contains("cannot write"),
        "should report the failing write: {}",
        out
    );
    assert!(
        out.contains("os error") || out.contains("Permission denied"),
        "must surface the underlying OS cause, not just the path: {}",
        out
    );
    assert!(
        out.contains("hint:") && out.contains("chmod"),
        "must include an actionable hint: {}",
        out
    );
}

/// Windows counterpart to the Unix permissions regression above. The lock allows
/// the CLI to read the ticket but denies deletion/replacement, so the final
/// rename fails after parsing and temp creation.
#[cfg(windows)]
#[test]
fn test_close_write_failure_surfaces_os_error() {
    use std::os::windows::fs::OpenOptionsExt;

    let (_tmp, clone) = setup_repo();
    let ticket_path = clone.join(".tickets/02-ro.md");
    std::fs::write(
        &ticket_path,
        "---\nid: \"02\"\ntitle: \"RO\"\nstatus: in_progress\nblocked_by: []\n\
         validation_criteria:\n  - \"c1 works\"\n---\n\n\
         # RO\n\n## Acceptance criteria\n\n- [ ] A\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add ro"]);
    git(&clone, &["push", "-q", "origin", "HEAD:main"]);

    // FILE_SHARE_READ permits parse/read but denies the rename's replacement of
    // the destination. Keep the handle alive while the CLI runs.
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0x0000_0001) // FILE_SHARE_READ
        .open(&ticket_path)
        .unwrap();

    let (code, out) = run_tkt(
        &clone,
        &[
            "close",
            "02",
            "--check-all",
            "--evidence",
            "c1 evidence",
            "--resolution",
            "done",
        ],
    );
    drop(lock);

    let has_temp = std::fs::read_dir(clone.join(".tickets"))
        .unwrap()
        .flatten()
        .any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".02-ro.md.tmp.")
        });
    assert!(!has_temp, "failed write must clean up its temporary file");
    assert_eq!(code, 2, "write failure is an I/O error (exit 2): {}", out);
    assert!(
        !out.contains("crash"),
        "environment I/O failure must not be labeled a 'crash': {}",
        out
    );
    assert!(
        out.contains("cannot write"),
        "should report the failing write: {}",
        out
    );
    assert!(
        out.contains("hint:") && out.contains("chmod"),
        "must include an actionable hint: {}",
        out
    );
}

#[test]
fn test_init_creates_tickets_dir_and_config() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .output()
        .unwrap();

    let (code, out) = run_tkt(&repo, &["init"]);
    assert_eq!(code, 0, "init should succeed: {}", out);
    assert!(
        repo.join(".tickets").exists(),
        ".tickets/ should be created"
    );
    assert!(
        repo.join(".tickets/config.toml").exists(),
        "config.toml should be created"
    );
}

#[test]
fn test_init_idempotent() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .output()
        .unwrap();

    // Run init twice
    let (code, _) = run_tkt(&repo, &["init"]);
    assert_eq!(code, 0);
    let (code, out) = run_tkt(&repo, &["init"]);
    assert_eq!(code, 0, "second init should succeed: {}", out);
    assert!(
        out.contains("already exists"),
        "should say already exists: {}",
        out
    );
}

#[test]
fn test_init_write_creates_agents_md_with_markers() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .output()
        .unwrap();

    // Write some existing content
    std::fs::write(repo.join("AGENTS.md"), "# My Project\n\nCustom content.\n").unwrap();

    let (code, _) = run_tkt(&repo, &["init", "--write"]);
    assert_eq!(code, 0);

    let content = std::fs::read_to_string(repo.join("AGENTS.md")).unwrap();
    assert!(
        content.contains("# My Project"),
        "should preserve existing content: {}",
        content
    );
    assert!(
        content.contains("<!-- tkt:begin -->"),
        "should have begin marker: {}",
        content
    );
    assert!(
        content.contains("<!-- tkt:end -->"),
        "should have end marker: {}",
        content
    );
    assert!(
        content.contains("tkt ready"),
        "should have tkt commands: {}",
        content
    );

    // Run again — should update, not duplicate
    let (code, _) = run_tkt(&repo, &["init", "--write"]);
    assert_eq!(code, 0);
    let content = std::fs::read_to_string(repo.join("AGENTS.md")).unwrap();
    let marker_count = content.matches("<!-- tkt:begin -->").count();
    assert_eq!(marker_count, 1, "should have exactly one marker block");
}

#[test]
fn test_hand_edits_do_not_eject_tickets() {
    // Ticket 132: BOM, comment lines, and space-before-colon must not eject tickets.
    let (_tmp, clone) = setup_repo();

    // BOM-prefixed file (bytes: EF BB BF then "---\n...")
    std::fs::write(
        clone.join(".tickets/02-bom.md"),
        "\u{FEFF}---\nid: \"02\"\ntitle: \"BOM ticket\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n",
    )
    .unwrap();
    // Comment line inside frontmatter
    std::fs::write(
        clone.join(".tickets/03-comment.md"),
        "---\n# a hand note\nid: \"03\"\ntitle: \"Comment ticket\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n",
    )
    .unwrap();
    // Space before colon
    std::fs::write(
        clone.join(".tickets/04-spaced.md"),
        "---\nid : \"04\"\ntitle : \"Spaced ticket\"\nstatus : open\nblocked_by : []\n---\n\n# Body\n",
    )
    .unwrap();

    let (code, out, _err) = run_tkt_env(&clone, &["query"], &[]);
    assert_eq!(code, 0, "query should succeed: {}", out);
    let ids: Vec<&str> = out.trim().lines().collect();
    // seed (01) + 3 hand-edited = 4 tickets, none ejected
    assert_eq!(ids.len(), 4, "all hand-edited tickets should load: {}", out);
    assert!(out.contains("\"id\":\"02\""), "BOM ticket present: {}", out);
    assert!(
        out.contains("\"id\":\"03\""),
        "comment ticket present: {}",
        out
    );
    assert!(
        out.contains("\"id\":\"04\""),
        "space-colon ticket present: {}",
        out
    );
}

#[test]
fn test_broken_file_still_skipped_with_warning() {
    // Ticket 132: genuinely-broken files must still be skipped, with a stderr warning.
    let (_tmp, clone) = setup_repo();

    // No closing fence — unparseable
    std::fs::write(
        clone.join(".tickets/02-broken.md"),
        "---\nid: \"02\"\ntitle: \"Broken\"\nstatus: open\nblocked_by: []\n\n# never closed\n",
    )
    .unwrap();

    let (code, out, err) = run_tkt_env(&clone, &["query"], &[]);
    assert_eq!(code, 0, "query should still succeed on survivors: {}", out);
    // Only the seed ticket loads
    assert_eq!(
        out.trim().lines().count(),
        1,
        "broken file skipped: {}",
        out
    );
    assert!(
        err.contains("skipping") && err.contains("02-broken.md"),
        "stderr should warn about skipped file: {}",
        err
    );
}

#[test]
fn test_validate_flags_hand_flipped_done() {
    // Ticket 154: a done ticket with no ## Resolution (hand-flipped, not closed via
    // tkt close) is flagged by validate — warning by default, error under --strict.
    let (_tmp, clone) = setup_repo();

    // Hand-flipped: status done, no Resolution section
    std::fs::write(
        clone.join(".tickets/02-handflipped.md"),
        "---\nid: \"02\"\ntitle: \"Hand flipped\"\nstatus: done\nblocked_by: []\n---\n\n# Body\n\n- [x] did it\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add hand-flipped"]);

    // Default: warning, exit 0
    let (code, out) = run_tkt(&clone, &["validate", "--brief"]);
    assert_eq!(code, 0, "warning should not fail default validate: {}", out);
    assert!(
        out.contains("missing-resolution"),
        "should flag missing resolution: {}",
        out
    );

    // Strict: warning promoted to failure, exit 1
    let (code, out) = run_tkt(&clone, &["validate", "--brief", "--strict"]);
    assert_eq!(code, 1, "strict should fail on missing resolution: {}", out);
}

#[test]
fn test_validate_fix_advises_on_hand_flipped_done() {
    // Ticket 154: --fix must NOT fabricate a resolution — it advises the agent to
    // re-close properly.
    let (_tmp, clone) = setup_repo();

    std::fs::write(
        clone.join(".tickets/02-handflipped.md"),
        "---\nid: \"02\"\ntitle: \"Hand flipped\"\nstatus: done\nblocked_by: []\n---\n\n# Body\n\n- [x] did it\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add hand-flipped"]);

    let (code, out) = run_tkt(&clone, &["validate", "--fix"]);
    assert_eq!(code, 1, "advisory present → exit 1: {}", out);
    assert!(
        out.contains("no resolution recorded"),
        "should advise on missing resolution: {}",
        out
    );
    assert!(
        out.contains("tkt close"),
        "suggestion should name tkt close: {}",
        out
    );

    // The file body must be UNCHANGED — no fabricated resolution
    let content = std::fs::read_to_string(clone.join(".tickets/02-handflipped.md")).unwrap();
    assert!(
        !content.contains("## Resolution"),
        "fix must not fabricate a resolution: {}",
        content
    );
}

/// Local-only repo (no remote) with push disabled, for rapid `new` bursts.
fn setup_local_repo() -> (TempDir, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("repo");
    std::fs::create_dir_all(&dir).unwrap();
    Command::new("git")
        .arg("init")
        .arg("-q")
        .arg(&dir)
        .output()
        .unwrap();
    git(&dir, &["config", "user.email", "test@test"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    std::fs::create_dir_all(dir.join(".tickets")).unwrap();
    std::fs::write(
        dir.join(".tickets/config.toml"),
        "[push]\nenabled = false\n",
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "init"]);
    (tmp, dir)
}

#[test]
fn test_batch_nudge_trigger() {
    let (_tmp, dir) = setup_local_repo();

    // First two creates with a shared tag: no nudge yet
    for slug in ["a", "b"] {
        let (code, _o, err) =
            run_tkt_env(&dir, &["new", slug, "--title", slug, "--tags", "ui"], &[]);
        assert_eq!(code, 0);
        assert!(
            !err.contains("tkt batch"),
            "no nudge before threshold: {}",
            err
        );
    }
    // Third create sharing the tag: stderr nudge fires
    let (code, stdout, stderr) =
        run_tkt_env(&dir, &["new", "c", "--title", "c", "--tags", "ui"], &[]);
    assert_eq!(code, 0, "create should still succeed: {}", stderr);
    assert!(
        stderr.contains("tkt batch"),
        "3rd shared-tag new should nudge on stderr: {}",
        stderr
    );
    // Nudge must NOT pollute stdout
    assert!(
        !stdout.contains("tkt batch"),
        "nudge must not touch stdout: {}",
        stdout
    );
}

#[test]
fn test_batch_nudge_json() {
    let (_tmp, dir) = setup_local_repo();

    for slug in ["a", "b"] {
        let _ = run_tkt_env(&dir, &["new", slug, "--title", slug, "--tags", "api"], &[]);
    }
    // JSON mode: hint appears in hints[] array on the 3rd
    let (code, stdout, _err) = run_tkt_env(
        &dir,
        &["-o", "json", "new", "c", "--title", "c", "--tags", "api"],
        &[],
    );
    assert_eq!(code, 0, "create should succeed: {}", stdout);
    assert!(
        stdout.contains("\"hints\""),
        "JSON envelope should carry hints[]: {}",
        stdout
    );
    assert!(
        stdout.contains("\"code\":\"prefer-batch\""),
        "hint should carry the prefer-batch code: {}",
        stdout
    );
    assert!(
        stdout.contains("\"suggested_command\""),
        "hint should carry a suggested_command: {}",
        stdout
    );
}

#[test]
fn test_batch_nudge_optout() {
    let (_tmp, dir) = setup_local_repo();

    // TKT_ADVICE=0 must suppress the nudge even after the threshold
    for slug in ["a", "b", "c"] {
        let (code, stdout, stderr) = run_tkt_env(
            &dir,
            &["new", slug, "--title", slug, "--tags", "ui"],
            &[("TKT_ADVICE", "0")],
        );
        assert_eq!(code, 0);
        assert!(
            !stderr.contains("tkt batch") && !stdout.contains("tkt batch"),
            "TKT_ADVICE=0 should suppress nudge: out={} err={}",
            stdout,
            stderr
        );
    }
}

#[test]
fn test_global_dry_run_prevents_lint_context_config_and_renumber_writes() {
    let (_tmp, clone) = setup_repo();
    let ticket = clone.join(".tickets/01-seed.md");
    let original = std::fs::read_to_string(&ticket).unwrap();
    std::fs::write(&ticket, original.replace("id: \"01\"", "id : 01")).unwrap();
    let noncanonical = std::fs::read_to_string(&ticket).unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "make seed noncanonical"]);

    let (code, out) = run_tkt(&clone, &["--dry-run", "lint"]);
    assert_eq!(code, 0, "dry-run lint should succeed: {}", out);
    assert_eq!(std::fs::read_to_string(&ticket).unwrap(), noncanonical);

    let (code, out) = run_tkt(&clone, &["--dry-run", "context", "backend"]);
    assert_eq!(code, 0, "dry-run context should succeed: {}", out);
    assert!(!clone.join(".tickets/.context").exists());

    let config_home = clone.join("dry-run-config");
    let (code, stdout, stderr) = run_tkt_env(
        &clone,
        &["--dry-run", "config", "--set", "debug=true"],
        &[
            ("TKT_NO_USER_CONFIG", ""),
            ("XDG_CONFIG_HOME", config_home.to_str().unwrap()),
        ],
    );
    assert_eq!(code, 0, "dry-run config should succeed: {stdout}{stderr}");
    assert!(
        !config_home.join("tkt/config.toml").exists(),
        "dry-run config must not create a user config"
    );

    let (code, out) = run_tkt(&clone, &["--dry-run", "renumber", "01", "02"]);
    assert_eq!(code, 0, "dry-run renumber should succeed: {}", out);
    assert!(out.contains("Would renumber"), "should preview: {}", out);
    assert_eq!(std::fs::read_to_string(&ticket).unwrap(), noncanonical);
    assert!(!clone.join(".tickets/02-seed.md").exists());
    let worktree_status = git(&clone, &["status", "--porcelain"]);
    assert!(
        worktree_status.is_empty(),
        "dry-run must not create a commit or worktree changes: {worktree_status}"
    );
}

#[test]
fn test_global_dry_run_init_does_not_create_files() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .output()
        .unwrap();

    let (code, out) = run_tkt(&repo, &["--dry-run", "init", "--all"]);
    assert_eq!(code, 0, "dry-run init should succeed: {}", out);
    assert!(!repo.join(".tickets").exists());
    assert!(!repo.join("AGENTS.md").exists());
    assert!(!repo.join(".kiro").exists());
}

#[test]
fn test_migrate_preview_is_no_write_and_apply_requires_confirm() {
    let (_tmp, repo) = setup_local_repo();
    let legacy = repo.join(".tickets/legacy.md");
    let original = "---\nstatus: open\ndeps: []\n---\n\n# Legacy\n\nMigrate me.\n";
    std::fs::write(&legacy, original).unwrap();
    let status_before = git(&repo, &["status", "--porcelain"]);

    let (code, out) = run_tkt(&repo, &["--dry-run", "migrate", "--from", "tk"]);
    assert_eq!(code, 0, "migration preview should succeed: {}", out);
    assert!(
        out.contains("Migration plan"),
        "should show a plan: {}",
        out
    );
    assert_eq!(std::fs::read_to_string(&legacy).unwrap(), original);
    assert!(!repo.join(".tickets/.migrate-reviewed").exists());
    assert!(!repo.join(".tickets.bak").exists());
    assert_eq!(git(&repo, &["status", "--porcelain"]), status_before);

    let (code, out) = run_tkt(&repo, &["migrate", "--from", "tk"]);
    assert_eq!(code, 1, "unconfirmed migration must fail: {}", out);
    assert!(
        out.contains("--confirm"),
        "should explain the confirmation: {}",
        out
    );
    assert_eq!(std::fs::read_to_string(&legacy).unwrap(), original);

    let (code, out) = run_tkt(&repo, &["migrate", "--from", "tk", "--confirm"]);
    assert_eq!(code, 0, "confirmed migration should succeed: {}", out);
    assert!(!legacy.exists());
    assert!(repo.join(".tickets/01-legacy.md").exists());
    assert!(repo.join(".tickets.bak/legacy.md").exists());
}

#[test]
fn test_race_detection_uses_tracking_ref_for_master_and_non_origin_remote() {
    let tmp = TempDir::new().unwrap();
    let remote = tmp.path().join("remote.git");
    let clone = tmp.path().join("work");
    Command::new("git")
        .args(["init", "--bare", "-q", "-b", "master"])
        .arg(&remote)
        .output()
        .unwrap();
    Command::new("git")
        .args(["clone", "-q", "--origin", "upstream"])
        .arg(&remote)
        .arg(&clone)
        .output()
        .unwrap();
    git(&clone, &["config", "user.email", "test@test"]);
    git(&clone, &["config", "user.name", "test"]);
    std::fs::create_dir_all(clone.join(".tickets")).unwrap();
    std::fs::write(
        clone.join(".tickets/01-seed.md"),
        "---\nid: \"01\"\ntitle: \"Seed\"\nstatus: done\nblocked_by: []\n---\n\n# Seed\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "seed"]);
    git(&clone, &["push", "-q", "upstream", "HEAD:master"]);

    let (code, out) = run_tkt(&clone, &["new", "tracked", "--title", "Tracked"]);
    assert_eq!(code, 0, "new should use upstream/master: {}", out);
    assert!(
        git(&clone, &["log", "--oneline", "upstream/master"]).contains("new 02 tracked"),
        "ticket commit should reach the tracking ref"
    );
}

#[test]
fn test_race_detection_falls_back_to_remote_head_without_tracking() {
    let (_tmp, clone) = setup_repo();
    git(&clone, &["branch", "--unset-upstream"]);

    let (code, out) = run_tkt(&clone, &["new", "fallback", "--title", "Fallback"]);
    assert_eq!(code, 0, "new should use origin/HEAD fallback: {}", out);
    assert!(clone.join(".tickets/02-fallback.md").exists());
}

#[test]
fn test_remote_without_upstream_and_detached_head_fail_before_mutation() {
    let (_tmp, repo) = setup_local_repo();
    std::fs::write(
        repo.join(".tickets/config.toml"),
        "[push]\nenabled = true\n",
    )
    .unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "enable push"]);
    git(
        &repo,
        &[
            "remote",
            "add",
            "upstream",
            "https://example.invalid/tkt.git",
        ],
    );
    let (code, out) = run_tkt(&repo, &["new", "no-upstream", "--title", "No upstream"]);
    assert_ne!(
        code, 0,
        "unresolvable remote must not become local-only: {}",
        out
    );
    assert!(!repo.join(".tickets/01-no-upstream.md").exists());

    let (_tmp, clone) = setup_repo();
    git(&clone, &["checkout", "--detach"]);
    let head_before = git(&clone, &["rev-parse", "HEAD"]);
    let (code, out) = run_tkt(&clone, &["new", "detached", "--title", "Detached"]);
    assert_ne!(code, 0, "detached remote mutation must fail: {}", out);
    assert!(
        out.contains("detached HEAD"),
        "should explain the safe path: {}",
        out
    );
    assert_eq!(git(&clone, &["rev-parse", "HEAD"]), head_before);
    assert!(!clone.join(".tickets/02-detached.md").exists());
}

#[test]
fn test_partial_evidence_respects_warn_true_and_false_and_criteria_less_warns() {
    for (severity, expected_code, expects_warning) in
        [("warn", 0, true), ("true", 1, false), ("false", 0, false)]
    {
        let (_tmp, clone) = setup_repo();
        std::fs::write(
            clone.join(".tickets/config.toml"),
            format!("[close]\nrequire_validation_evidence = \"{severity}\"\n"),
        )
        .unwrap();
        std::fs::write(
            clone.join(".tickets/02-evidence.md"),
            "---\nid: \"02\"\ntitle: \"Evidence\"\nstatus: open\nblocked_by: []\nvalidation_criteria:\n  - \"one\"\n  - \"two\"\n---\n\n# Evidence\n\n## Acceptance criteria\n\n- [x] Done\n",
        )
        .unwrap();
        let (code, out) = run_tkt(
            &clone,
            &["close", "02", "--resolution", "done", "--evidence", "first"],
        );
        assert_eq!(code, expected_code, "severity {severity}: {out}");
        assert_eq!(
            out.contains("unevidenced"),
            expects_warning,
            "severity {severity}: {out}"
        );
    }

    let (_tmp, clone) = setup_repo();
    let (code, out) = run_tkt(
        &clone,
        &[
            "close",
            "01",
            "--resolution",
            "done",
            "--evidence",
            "orphan proof",
        ],
    );
    assert_eq!(code, 1, "seed is already done: {out}");

    std::fs::write(
        clone.join(".tickets/02-no-criteria.md"),
        "---\nid: \"02\"\ntitle: \"No criteria\"\nstatus: open\nblocked_by: []\n---\n\n# No criteria\n",
    )
    .unwrap();
    let (code, out) = run_tkt(
        &clone,
        &[
            "close",
            "02",
            "--resolution",
            "done",
            "--evidence",
            "orphan proof",
        ],
    );
    assert_eq!(code, 0, "criteria-less close should still succeed: {out}");
    assert!(out.contains("--evidence ignored"), "should warn: {out}");
}

#[test]
fn test_uppercase_checkbox_counts_as_checked_at_close() {
    // #141: a hand-typed `- [X]` must be seen as checked by the close gate.
    // With a mix of one `[X]` (checked) and one `[ ]` (unchecked), the
    // require_checked_acs gate ("all unchecked") must NOT fire — proving the
    // uppercase box is counted. Before the fix `[X]` was invisible, so the
    // ticket read as all-unchecked and close was blocked vacuously.
    let (_tmp, clone) = setup_repo();
    std::fs::write(
        clone.join(".tickets/02-upper.md"),
        "---\nid: \"02\"\ntitle: \"Upper\"\nstatus: open\nblocked_by: []\n---\n\n# Upper\n\n## Acceptance criteria\n\n- [X] Hand-checked uppercase\n- [ ] Still open\n",
    )
    .unwrap();

    // No --check-all: the gate should still pass because at least one box is checked.
    let (code, out) = run_tkt(&clone, &["close", "02", "--resolution", "done"]);
    assert_eq!(
        code, 0,
        "uppercase [X] must count as checked so the gate does not block: {}",
        out
    );
    let content = std::fs::read_to_string(clone.join(".tickets/02-upper.md")).unwrap();
    assert!(
        content.contains("status: done"),
        "ticket should be closed: {}",
        content
    );
}

#[test]
fn test_uppercase_checkbox_not_flagged_as_all_unchecked_on_done() {
    // #141 / AC3: audit must not vacuously flag a done ticket whose completed
    // work is recorded with `- [X]`. Before the fix, an uppercase box was
    // invisible, so a done ticket with `[X]` + `[ ]` read as "none checked"
    // and tripped `all-acs-unchecked-on-done`.
    let (_tmp, clone) = setup_repo();
    std::fs::write(
        clone.join(".tickets/02-done-upper.md"),
        "---\nid: \"02\"\ntitle: \"Done upper\"\nstatus: done\nblocked_by: []\n---\n\n# Done upper\n\n## Acceptance criteria\n\n- [X] Finished work\n- [ ] Follow-up\n\n## Resolution (2026-01-01)\n\nClosed with uppercase checkbox.\n",
    )
    .unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-qm", "add done-upper"]);

    let (code, out) = run_tkt(&clone, &["audit", "--brief"]);
    // audit is advisory (exit 0); the point is the specific rule must be absent.
    assert_eq!(code, 0, "audit is advisory: {}", out);
    assert!(
        !out.contains("all-acs-unchecked-on-done"),
        "an [X]-checked done ticket must not be flagged all-unchecked: {}",
        out
    );
}

/// Seed a local repo with a mixed-defect corpus: one unparseable file (no
/// frontmatter fence), one stub body, and one done ticket missing a Resolution.
/// Returns the repo dir. Used to prove doctor and validate agree (#150).
fn setup_mixed_defect_repo() -> (TempDir, PathBuf) {
    let (tmp, dir) = setup_local_repo();
    std::fs::write(dir.join(".tickets/01-bad.md"), "no fence here\njust text\n").unwrap();
    std::fs::write(
        dir.join(".tickets/02-stub.md"),
        "---\nid: \"02\"\ntitle: \"Stub\"\nstatus: open\nblocked_by: []\n---\n\n# Stub\n\n## What to build\n\nTBD\n\n## Acceptance criteria\n\n- [ ] TBD\n",
    )
    .unwrap();
    std::fs::write(
        dir.join(".tickets/03-done.md"),
        "---\nid: \"03\"\ntitle: \"Done\"\nstatus: done\nblocked_by: []\n---\n\n# Done\n",
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "mixed defects"]);
    (tmp, dir)
}

#[test]
fn test_doctor_and_validate_agree_on_strict_result() {
    // #150: a health command must not give a stronger clean signal than the
    // validation command it summarizes. On a corpus with an unparseable file,
    // a stub body, and a missing-resolution closure, both must fail under
    // --strict (and both must fail even without --strict, since the
    // unparseable file is an error).
    let (_tmp, dir) = setup_mixed_defect_repo();

    let (vcode, vout) = run_tkt(&dir, &["validate", "--strict", "--brief"]);
    let (dcode, dout) = run_tkt(&dir, &["doctor", "--strict"]);
    assert_eq!(
        vcode, dcode,
        "doctor and validate must agree on strict exit: validate={} ({}), doctor={} ({})",
        vcode, vout, dcode, dout
    );
    assert_eq!(
        dcode, 1,
        "mixed-defect corpus must fail doctor --strict: {}",
        dout
    );

    // Non-strict: the unparseable error alone fails both.
    let (vcode, _vout) = run_tkt(&dir, &["validate", "--brief"]);
    let (dcode, dout) = run_tkt(&dir, &["doctor"]);
    assert_eq!(vcode, 1, "unparseable error fails validate");
    assert_eq!(dcode, 1, "unparseable error must fail doctor too: {}", dout);
}

#[test]
fn test_doctor_names_unparseable_ticket() {
    // #150 / AC2: doctor must report an unparseable ticket with file context
    // instead of silently treating it as absent (load_corpus drops it).
    let (_tmp, dir) = setup_mixed_defect_repo();

    let (code, out) = run_tkt(&dir, &["doctor", "--strict"]);
    assert_eq!(
        code, 1,
        "corpus with an unparseable file must fail: {}",
        out
    );
    assert!(
        out.contains("01-bad.md") && out.contains("unparseable"),
        "doctor must name the unparseable file: {}",
        out
    );
}

#[test]
fn test_doctor_and_validate_agree_on_clean_corpus() {
    // A clean corpus must pass both, under strict and non-strict.
    let (_tmp, dir) = setup_local_repo();
    std::fs::write(
        dir.join(".tickets/01-clean.md"),
        "---\nid: \"01\"\ntitle: \"Clean\"\nstatus: open\nblocked_by: []\n---\n\n# Clean\n\nReal body content.\n",
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "clean"]);

    let (vcode, _v) = run_tkt(&dir, &["validate", "--strict", "--brief"]);
    let (dcode, dout) = run_tkt(&dir, &["doctor", "--strict"]);
    assert_eq!(vcode, 0, "clean corpus passes validate");
    assert_eq!(dcode, 0, "clean corpus passes doctor: {}", dout);
}
#[test]
fn test_update_interval_user_config_contract() {
    let (_tmp, clone) = setup_repo();
    let home = _tmp.path().join("interval-home");
    let (code, out) =
        run_tkt_with_config(&clone, &["config", "--get", "update_check.interval"], &home);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out.trim(), "24h");
    for value in ["1h", "24h", "7d", "never"] {
        let pair = format!("update_check.interval={value}");
        let (code, out) = run_tkt_with_config(&clone, &["config", "--set", &pair], &home);
        assert_eq!(code, 0, "{out}");
        let (code, out) =
            run_tkt_with_config(&clone, &["config", "--get", "update_check.interval"], &home);
        assert_eq!(code, 0, "{out}");
        assert_eq!(out.trim(), value);
    }
    let path = home.join("tkt/config.toml");
    let before = std::fs::read(&path).unwrap();
    for value in [
        "0h",
        "-1h",
        "1.5h",
        "1m",
        "overflow",
        "18446744073709551615d",
    ] {
        let pair = format!("update_check.interval={value}");
        for prefix in [
            vec!["config", "--set"],
            vec!["--dry-run", "config", "--set"],
        ] {
            let mut args = prefix;
            args.push(&pair);
            let (code, out) = run_tkt_with_config(&clone, &args, &home);
            assert_eq!(code, 1, "{out}");
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
    }
    let (code, out) = run_tkt_with_config(
        &clone,
        &["config", "--project", "--set", "update_check.interval=7d"],
        &home,
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("user-only"), "{out}");
    let (code, out) = run_tkt_with_config(
        &clone,
        &["--dry-run", "config", "--set", "update_check.interval=1h"],
        &home,
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let output = Command::new(tkt_bin())
        .args(["config", "--get", "update_check.interval"])
        .current_dir(&clone)
        .env("DO_NOT_TRACK", "1")
        .env_remove("TKT_NO_USER_CONFIG")
        .env("XDG_CONFIG_HOME", &home)
        .env("TKT_UPDATE_CHECK_INTERVAL", "1h")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "1h");
    let (code, out) = run_tkt_with_config(
        &clone,
        &["config", "--unset", "update_check.interval"],
        &home,
    );
    assert_eq!(code, 0, "{out}");
    let (_, out) =
        run_tkt_with_config(&clone, &["config", "--get", "update_check.interval"], &home);
    assert_eq!(out.trim(), "24h");
}
#[test]
fn test_historical_fixture_contract() {
    let (_tmp, clone) = setup_repo();
    std::fs::remove_file(clone.join(".tickets/01-seed.md")).unwrap();
    for (name, text) in [
        (
            "01-basic.md",
            include_str!("parity/fixtures/.tickets/01-basic.md"),
        ),
        (
            "02-with-deps.md",
            include_str!("parity/fixtures/.tickets/02-with-deps.md"),
        ),
        (
            "03-adversarial.md",
            include_str!("parity/fixtures/.tickets/03-adversarial.md"),
        ),
    ] {
        std::fs::write(clone.join(".tickets").join(name), text).unwrap();
    }
    let query = Command::new(tkt_bin())
        .arg("query")
        .current_dir(&clone)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .output()
        .unwrap();
    assert!(query.status.success(), "{query:?}");
    let rows: Vec<serde_json::Value> = String::from_utf8(query.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 3);
    let quoted = rows.iter().find(|row| row["id"] == "03").unwrap();
    assert_eq!(quoted["title"], "Fix \"ready\" command's edge cases");
    let ready = Command::new(tkt_bin())
        .args(["ready", "--json"])
        .current_dir(&clone)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .env("CREW_ENV", "personal")
        .output()
        .unwrap();
    assert!(ready.status.success(), "{ready:?}");
    let rows: Vec<serde_json::Value> = String::from_utf8(ready.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["id"], "02");
    assert_eq!(rows[0]["blocked_by"], serde_json::json!(["01"]));
    assert_eq!(rows[0]["pending_blockers"], serde_json::json!([]));
    assert_eq!(rows[0]["env"], "personal");
    assert_eq!(rows[0]["priority"], "high");
    assert_eq!(rows[0]["spec"], "my-spec");
    assert_eq!(rows[1]["title"], "Fix \"ready\" command's edge cases");
}
#[test]
fn validate_source_ref_union_and_explicit_gate() {
    let (_tmp, clone) = setup_repo();
    let path = clone.join(".tickets/02-source.md");
    let base = "---\nid: \"02\"\ntitle: \"Source\"\nstatus: open\nblocked_by: []\n---\n\n## What to build\n\nImplement a bounded source check.\n\n## Acceptance criteria\n\n- [ ] Reports absent provenance.\n";
    std::fs::write(&path, base).unwrap();
    let (code, out) = run_tkt(&clone, &["validate", "--strict"]);
    assert_eq!(code, 0, "{out}");
    let result: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(result["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule"] == "no-source-reference" && f["severity"] == "info"));
    for (field, body) in [
        ("spec: \"design\"\n", ""),
        ("blocked_by: [\"01\"]\n", ""),
        ("parent: \"01\"\n", ""),
        ("", "See #01."),
        ("", "See docs/design.md."),
        ("", "See `.memory/decision.md`."),
        ("", "See specs/feature.md."),
        ("", "See https://example.com/source."),
    ] {
        let replacement = if field.starts_with("blocked_by:") {
            field.to_string()
        } else {
            format!("blocked_by: []\n{field}")
        };
        let text = base.replace("blocked_by: []\n", &replacement);
        std::fs::write(&path, format!("{text}\n{body}\n")).unwrap();
        let (code, out) = run_tkt(&clone, &["validate"]);
        assert_eq!(code, 0, "{out}");
        let result: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(
            !result["findings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f["rule"] == "no-source-reference"),
            "{field} {body}: {out}"
        );
    }
    std::fs::write(
        &path,
        format!("{base}\n```md\n#01 docs/example.md https://example.com\n```\n"),
    )
    .unwrap();
    let (_, out) = run_tkt(&clone, &["validate"]);
    assert!(out.contains("no-source-reference"), "{out}");
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[validate]\nrequire_source_reference = true\n",
    )
    .unwrap();
    let (code, out) = run_tkt(&clone, &["validate"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("no-source-reference"), "{out}");
    assert!(out.contains("\"severity\":\"error\""), "{out}");
    for status in ["backlog", "done", "cancelled"] {
        let mut text = base.replace("status: open", &format!("status: {status}"));
        if status == "done" {
            text.push_str(
                "\n## Resolution\n\nDelivered the bounded check with isolated fixture evidence.\n",
            );
        }
        if status == "cancelled" {
            text.push_str("\n## Cancellation\n\n- Reason: obsolete\n\nRetired this old design.\n");
        }
        std::fs::write(&path, text).unwrap();
        let (_, out) = run_tkt(&clone, &["validate"]);
        assert!(!out.contains("no-source-reference"), "{status}: {out}");
    }
}
#[test]
fn frontier_readiness_is_bounded_advisory_and_preserves_queue() {
    let (_tmp, clone) = setup_repo();
    std::fs::write(
        clone.join(".tickets/config.toml"),
        "[machine]\ncapabilities = \"cpu\"\n",
    )
    .unwrap();
    for (id, status, extra, body) in [
        (
            "02",
            "open",
            "priority: high\n",
            "Work needs explicit slots.",
        ),
        (
            "03",
            "open",
            "parent: \"06\"\nvalidation_criteria:\n  - \"Verify the behavior\"\n",
            "## Acceptance criteria\n\n- [ ] Works as specified.",
        ),
        ("04", "open", "blocked_by: [\"05\"]\n", "Blocked work."),
        ("05", "backlog", "", "Parked work."),
        ("06", "open", "", "Container work."),
        ("07", "open", "requires: [gpu]\n", "Wrong machine."),
        ("08", "in_progress", "", "Already started."),
    ] {
        let deps = if extra.starts_with("blocked_by:") {
            ""
        } else {
            "blocked_by: []\n"
        };
        std::fs::write(clone.join(format!(".tickets/{id}-case.md")), format!("---\nid: \"{id}\"\ntitle: \"Case {id}\"\nstatus: {status}\n{deps}{extra}---\n\n{body}\n")).unwrap();
    }
    let ready = || {
        let (code, out) = run_tkt(&clone, &["ready", "--json"]);
        assert_eq!(code, 0, "{out}");
        out
    };
    let before = ready();
    let ids: Vec<String> = before
        .lines()
        .map(|line| {
            serde_json::from_str::<serde_json::Value>(line).unwrap()["id"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(ids, ["02", "03"]);
    for args in [
        vec!["validate", "--strict"],
        vec!["-q", "validate", "--strict"],
    ] {
        let (code, out) = run_tkt(&clone, &args);
        assert_eq!(code, 0, "{out}");
        let result: serde_json::Value = serde_json::from_str(&out).unwrap();
        let rows: Vec<_> = result["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["rule"] == "frontier-readiness")
            .collect();
        assert_eq!(rows.len(), 1, "{out}");
        assert_eq!(rows[0]["file"], "02-case.md");
        assert_eq!(rows[0]["severity"], "info");
        for slot in [
            "source reference",
            "acceptance criterion",
            "validation criterion",
        ] {
            assert!(rows[0]["message"].as_str().unwrap().contains(slot), "{out}");
        }
    }
    assert_eq!(ready(), before);
    let path = clone.join(".tickets/02-case.md");
    let source = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        format!("{source}\n## Acceptance criteria\n\n```md\n- [ ] Quoted example\n```\n"),
    )
    .unwrap();
    let (_, out) = run_tkt(&clone, &["validate"]);
    let result: serde_json::Value = serde_json::from_str(&out).unwrap();
    let finding = result["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule"] == "frontier-readiness")
        .unwrap();
    assert!(finding["message"]
        .as_str()
        .unwrap()
        .contains("acceptance criterion"));
}

#[test]
fn tracked_branch_observes_integration_without_merging() {
    let (_tmp, repo) = setup_repo();
    git(&repo, &["branch", "topic"]);
    let (code, msg) = run_tkt(&repo, &["new", "main-next"]);
    assert_eq!(code, 0, "{msg}");
    let main = git(&repo, &["rev-parse", "HEAD"]);
    git(&repo, &["switch", "topic"]);
    git(&repo, &["push", "-u", "origin", "topic"]);
    git(
        &repo,
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/topic:refs/remotes/origin/topic",
        ],
    );
    git(&repo, &["update-ref", "-d", "refs/remotes/origin/main"]);
    let (code, msg) = run_tkt(&repo, &["new", "branch-item"]);
    assert_eq!(code, 0, "{msg}");
    assert!(repo.join(".tickets/03-branch-item.md").exists(), "{msg}");
    assert!(!repo.join(".tickets/02-main-next.md").exists());
    assert_eq!(main, git(&repo, &["rev-parse", "main"]));
    assert_eq!(
        git(&repo, &["rev-parse", "HEAD"]),
        git(&repo, &["rev-parse", "origin/topic"])
    );
}

#[test]
fn allocation_authority_is_independent_of_publication() {
    let (_tmp, repo) = setup_repo();
    git(&repo, &["branch", "topic"]);
    git(&repo, &["switch", "-c", "trunk"]);
    git(&repo, &["push", "-u", "origin", "trunk"]);
    let (code, msg) = run_tkt(&repo, &["new", "trunk-work"]);
    assert_eq!(code, 0, "{msg}");
    git(&repo, &["switch", "topic"]);
    git(&repo, &["remote", "add", "fork", "../remote.git"]);
    git(&repo, &["push", "-u", "fork", "topic"]);
    assert_ne!(run_tkt(&repo, &["new", "ambiguous"]).0, 0);
    std::fs::write(
        repo.join(".tickets/config.toml"),
        "[allocation]\nremote = \"origin\"\nbranch = \"trunk\"\n",
    )
    .unwrap();
    let (code, msg) = run_tkt(&repo, &["batch", "one:One", "two:Two", "--no-push"]);
    assert_eq!(code, 0, "{msg}");
    assert!(repo.join(".tickets/03-one.md").exists(), "{msg}");
    assert!(repo.join(".tickets/04-two.md").exists());
    assert_ne!(
        git(&repo, &["rev-parse", "HEAD"]),
        git(&repo, &["rev-parse", "fork/topic"])
    );
    let before = git(&repo, &["show-ref"]);
    assert_eq!(run_tkt(&repo, &["new", "preview", "--dry-run"]).0, 0);
    assert_eq!(git(&repo, &["show-ref"]), before);
}

fn reservation_setup() -> (TempDir, PathBuf) {
    let (tmp, dir) = setup_repo();
    std::fs::write(
        dir.join(".tickets/config.toml"),
        "[allocation]\nmode = \"reserve\"\n",
    )
    .unwrap();
    git(&dir, &["add", ".tickets/config.toml"]);
    git(&dir, &["commit", "-qm", "enable ledger"]);
    git(&dir, &["push", "-u", "origin", "main"]);
    let (code, out) = run_tkt(&dir, &["allocation", "--init", "10"]);
    assert_eq!(code, 0, "{out}");
    (tmp, dir)
}

#[test]
fn reservation_concurrent_clones() {
    let (tmp, dir) = reservation_setup();
    let before = git(&dir, &["rev-parse", "HEAD"]);
    let mut jobs = Vec::new();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(20));
    for n in 0..20 {
        let branch = format!("work-{n}");
        git(tmp.path(), &["clone", "-q", "remote.git", &branch]);
        let work = tmp.path().join(&branch);
        git(&work, &["config", "user.email", "test@example.org"]);
        git(&work, &["config", "user.name", "Tester"]);
        git(&work, &["checkout", "-qb", &branch]);
        git(&work, &["push", "-qu", "origin", "HEAD"]);
        let start = barrier.clone();
        jobs.push(std::thread::spawn(move || {
            start.wait();
            let (code, out) = run_tkt(&work, &["new", "task", "-q"]);
            assert_eq!(code, 0, "{out}");
            out.trim().parse::<u64>().unwrap()
        }));
    }
    let mut ids: Vec<_> = jobs.into_iter().map(|j| j.join().unwrap()).collect();
    ids.sort();
    assert_eq!(ids, (11..31).collect::<Vec<_>>());
    assert_eq!(
        git(&dir, &["ls-remote", "origin", "refs/heads/main"])
            .split_whitespace()
            .next(),
        Some(before.as_str())
    );
}

#[test]
fn reservation_replay() {
    let (_tmp, dir) = reservation_setup();
    let journal = dir.join(".git/tkt-reservation.json");
    let lock = dir.join(".git/index.lock");
    std::fs::write(&lock, "").unwrap();
    let args = ["new", "resume"];
    let (code, out) = run_tkt(&dir, &args);
    assert_ne!(code, 0, "{out}");
    let bytes = std::fs::read(&journal).unwrap();
    std::fs::remove_file(lock).unwrap();
    let ticket = dir.join(".tickets/11-resume.md");
    if ticket.exists() {
        std::fs::remove_file(&ticket).unwrap();
    }
    let ledger = || git(&dir, &["ls-remote", "origin", "refs/heads/tkt/allocations"]);
    let accepted = ledger();
    assert_ne!(run_tkt(&dir, &["new", "different"]).0, 0);
    let (code, out) = run_tkt(&dir, &args);
    assert_eq!(code, 0, "{out}");
    assert!(ticket.exists() && !journal.exists());
    std::fs::write(&journal, &bytes).unwrap();
    assert_ne!(run_tkt(&dir, &args).0, 0);
    assert_eq!(ledger(), accepted);
    let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        run_tkt(
            &dir,
            &["allocation", "--abandon", data["request"].as_str().unwrap()]
        )
        .0,
        0
    );
    assert!(!journal.exists());
    assert_eq!(ledger(), accepted);
}

#[test]
fn reservation_range() {
    let (_tmp, dir) = reservation_setup();
    let (code, out) = run_tkt(&dir, &["batch", "first:First", "second:Second"]);
    assert_eq!(code, 0, "{out}");
    assert!(dir.join(".tickets/11-first.md").exists());
    assert!(dir.join(".tickets/12-second.md").exists());
    assert_eq!(run_tkt(&dir, &["new", "third"]).0, 0);
    assert!(dir.join(".tickets/13-third.md").exists());
}

#[test]
fn reservation_offline() {
    let (_tmp, dir) = reservation_setup();
    let refs = || git(&dir, &["ls-remote", "origin"]);
    let before = refs();
    let draft = dir.join(".git/tkt-draft-later.md");
    assert_eq!(
        run_tkt(&dir, &["draft", "later", "--body", "Example", "--dry-run"]).0,
        0
    );
    assert!(!draft.exists());
    assert_eq!(run_tkt(&dir, &["draft", "later", "--body", "Example"]).0, 0);
    assert_ne!(
        run_tkt(&dir, &["draft", "later", "--body", "Replacement"]).0,
        0
    );
    assert_eq!(std::fs::read_to_string(draft).unwrap(), "Example");
    assert_ne!(run_tkt(&dir, &["new", "later", "--no-push"]).0, 0);
    assert_eq!(run_tkt(&dir, &["new", "later", "--dry-run"]).0, 0);
    assert_eq!(refs(), before);
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
    assert!(!dir.join(".git/tkt-reservation.json").exists());
}
