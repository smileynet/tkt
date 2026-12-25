use std::path::Path;
use std::process::{Command, Output};

fn cli(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tkt"))
        .current_dir(dir)
        .args(args)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .env("TKT_UPDATE_CHECK", "0")
        .env("TKT_ASCII", "0")
        .env_remove("TKT_AGENT")
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn repo(policy: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "test@example.invalid"],
        &["config", "user.name", "Test"],
        &["config", "commit.gpgsign", "false"],
    ] {
        assert!(Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .env("DO_NOT_TRACK", "1")
            .status()
            .unwrap()
            .success());
    }
    std::fs::create_dir(dir.path().join(".tickets")).unwrap();
    std::fs::write(
        dir.path().join(".tickets/config.toml"),
        format!("[close]\nrequire_validation_evidence = \"{policy}\"\n"),
    )
    .unwrap();
    let new = cli(
        dir.path(),
        &[
            "new",
            "job",
            "--title",
            "Job",
            "--body",
            "## Acceptance criteria\n\n- [ ] Works",
            "--validation",
            "First holds",
            "--validation",
            "Second holds",
        ],
    );
    assert!(new.status.success(), "{new:?}");
    dir
}

fn ticket(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(".tickets/01-job.md")).unwrap()
}

#[test]
fn warn_closes_name_every_unproven_criterion() {
    for (evidence, proven) in [(&[][..], false), (&["--evidence", "ran it"][..], true)] {
        let dir = repo("warn");
        let mut args = vec!["close", "01", "--check-all", "--resolution", "Shipped"];
        args.extend(evidence);
        let out = cli(dir.path(), &args);
        assert!(out.status.success(), "{out:?}");
        assert!(text(&out.stderr).contains("2. Second holds"), "{out:?}");
        assert_eq!(!text(&out.stderr).contains("1. First holds"), proven);

        let body = ticket(dir.path());
        assert!(body.contains("2. ✗ Second holds — no evidence"), "{body}");
        assert_eq!(body.contains("1. ✓ First holds — \"ran it\""), proven);
        let audit = text(&cli(dir.path(), &["audit", "--brief"]).stdout);
        let rule = if proven {
            "unproven-criteria"
        } else {
            "low-evidence-closure"
        };
        assert!(audit.contains(rule), "{audit}");
    }
}

#[test]
fn force_past_a_gate_needs_a_reason_and_keeps_it() {
    for extra in [&[][..], &["--check-all", "--evidence", "ran it"][..]] {
        let dir = repo("true");
        let before = ticket(dir.path());
        let mut args = vec!["close", "01", "--force"];
        args.extend(extra);
        for blank in [&[][..], &["--resolution", " "][..]] {
            let out = cli(dir.path(), &[&args[..], blank].concat());
            assert_eq!(out.status.code(), Some(1), "{out:?}");
            assert!(text(&out.stderr).contains("needs a reason"), "{out:?}");
            assert_eq!(ticket(dir.path()), before);
        }
        args.extend(["--resolution", "The rig is gone"]);
        let out = cli(dir.path(), &args);
        assert!(out.status.success(), "{out:?}");
        let body = ticket(dir.path());
        assert!(body.contains("The rig is gone\n\nForced past: "), "{body}");
        let audit = text(&cli(dir.path(), &["audit", "--brief"]).stdout);
        assert!(audit.contains("forced-closure"), "{audit}");
    }
}

#[test]
fn a_proven_close_leaves_nothing_to_audit_even_with_force() {
    for force in [false, true] {
        let dir = repo("true");
        let mut args = vec!["close", "01", "--check-all", "--resolution", "Shipped"];
        args.extend(["--evidence", "ran one", "--evidence", "ran two"]);
        if force {
            args.push("--force");
        }
        let out = cli(dir.path(), &args);
        assert!(out.status.success(), "{out:?}");
        assert!(!ticket(dir.path()).contains("Forced past"));
        let audit: serde_json::Value =
            serde_json::from_slice(&cli(dir.path(), &["audit"]).stdout).unwrap();
        assert_eq!(audit["findings"], serde_json::json!([]), "{audit}");
    }
}
