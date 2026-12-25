use std::path::Path;
use std::process::{Command, Output};

fn command(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(dir)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .env("TKT_UPDATE_CHECK", "0")
        .env("TKT_AGENT", "worker")
        .env_remove("TKT_ADVICE")
        .env_remove("TKT_NO_PUSH");
    command
}

fn git(dir: &Path, args: &[&str]) {
    let out = command("git", dir).args(args).output().unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
}

fn tkt(dir: &Path, args: &[&str]) -> Output {
    let out = command(env!("CARGO_BIN_EXE_tkt"), dir)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    out
}

fn warnings(out: &Output) -> usize {
    String::from_utf8_lossy(&out.stderr)
        .matches("others will not see it")
        .count()
}

/// A clone of a bare remote whose default branch is `trunk`, with one ticket pushed.
fn shared() -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("repo");
    git(
        temp.path(),
        &["init", "-q", "--bare", "-b", "trunk", "remote.git"],
    );
    git(temp.path(), &["init", "-q", "-b", "trunk", "repo"]);
    for (key, value) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(&root, &["config", key, value]);
    }
    std::fs::create_dir(root.join(".tickets")).unwrap();
    std::fs::write(
        root.join(".tickets/config.toml"),
        "[push]\nenabled = true\n",
    )
    .unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "start"]);
    git(&root, &["remote", "add", "origin", "../remote.git"]);
    git(&root, &["push", "-qu", "origin", "trunk"]);
    git(&root, &["remote", "set-head", "origin", "trunk"]);
    tkt(&root, &["new", "job", "--title", "Job"]);
    (temp, root)
}

#[test]
fn a_change_from_a_worktree_branch_names_the_branch_once() {
    let (temp, root) = shared();
    assert_eq!(
        warnings(&tkt(&root, &["note", "01", "--append", "here"])),
        0
    );

    let side = temp.path().join("side");
    git(&root, &["worktree", "add", "-q", "-b", "side", "../side"]);
    git(&side, &["push", "-qu", "origin", "side"]);
    for args in [
        &["claim", "01"][..],
        &["note", "01", "--append", "there"],
        &["edit", "01", "--priority", "high"],
        &["close", "01", "--check-all", "--resolution", "Done"],
    ] {
        let preview = tkt(&side, &[&["--dry-run"], args].concat());
        assert_eq!(warnings(&preview), 0, "{preview:?}");
        let out = tkt(&side, &[&["-q", "-o", "json"], args].concat());
        assert_eq!(warnings(&out), 1, "{out:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("side, not trunk"));
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            json["branch"],
            serde_json::json!({"name": "side", "default": "trunk"})
        );
    }
}

#[test]
fn a_branch_that_publishes_to_the_default_stays_quiet() {
    let (_temp, root) = shared();
    git(&root, &["switch", "-qc", "side", "--track", "origin/trunk"]);
    let out = tkt(&root, &["-o", "json", "note", "01", "--append", "x"]);
    assert_eq!(warnings(&out), 0, "{out:?}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("\"branch\""));
    // Kept local, the same change is only on the side branch.
    let args = ["--no-push", "note", "01", "--append", "y"];
    assert_eq!(warnings(&tkt(&root, &args)), 1);
}
