use std::fs;
use std::path::Path;
use std::process::Command;

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(root)
        .env("DO_NOT_TRACK", "1")
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn feature_policy_blocks_before_mutation_including_when_removed_or_forced() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "Test"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    fs::create_dir(root.join(".tickets")).unwrap();
    fs::create_dir(root.join(".features")).unwrap();
    fs::create_dir(root.join("docs")).unwrap();
    let path = root.join(".tickets/01-feature.md");
    let plan = root.join("docs/plan.md");
    let policy = root.join(".features/policy.json");
    fs::write(
        &path,
        "---\nid: \"01\"\ntitle: Product\nstatus: open\nblocked_by: []\n---\n- [ ] Complete\n",
    )
    .unwrap();
    fs::write(
        &plan,
        "| ID | Title | Status |\n|---|---|---|\n| 01 | Product | open |\n",
    )
    .unwrap();
    fs::write(&policy, "{}").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "initial"]);
    git(
        root,
        &[
            "config",
            "--local",
            "tkt.ftrPath",
            root.join("missing").to_str().unwrap(),
        ],
    );
    let before = || {
        (
            fs::read(&path).unwrap(),
            fs::read(&plan).unwrap(),
            git(root, &["write-tree"]),
            git(root, &["rev-parse", "HEAD"]),
        )
    };
    for remove in [false, true] {
        if remove {
            fs::remove_file(&policy).unwrap();
        }
        for flag in ["--force", "--dry-run", "--no-push"] {
            let prior = before();
            let out = Command::new(env!("CARGO_BIN_EXE_tkt"))
                .current_dir(root)
                .env("DO_NOT_TRACK", "1")
                .env("TKT_NO_USER_CONFIG", "1")
                .env("TKT_UPDATE_CHECK", "0")
                .args([
                    "close",
                    "01",
                    "--check-all",
                    "--resolution",
                    "done",
                    flag,
                    "-o",
                    "json",
                ])
                .output()
                .unwrap();
            assert!(!out.status.success());
            let error = String::from_utf8_lossy(&out.stderr);
            assert!(
                error.contains("gate_failed") && error.contains("Feature gate"),
                "{error}"
            );
            assert_eq!(before(), prior);
        }
    }
}
