use std::path::Path;
use std::process::{Command, Output};

fn command(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(dir)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .env("TKT_UPDATE_CHECK", "0")
        .env("TKT_AGENT", "worker");
    command
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = command("git", dir).args(args).output().unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn tkt(dir: &Path, args: &[&str]) -> Output {
    command(env!("CARGO_BIN_EXE_tkt"), dir)
        .args(args)
        .output()
        .unwrap()
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = tkt(dir, args);
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn refused(dir: &Path, args: &[&str]) -> String {
    let out = tkt(dir, args);
    assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
    String::from_utf8(out.stderr).unwrap()
}

fn repo(ids: &[&str]) -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.name", "Test"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    std::fs::create_dir(root.join(".tickets")).unwrap();
    std::fs::write(
        root.join(".tickets/config.toml"),
        "[push]\nenabled = false\n",
    )
    .unwrap();
    for id in ids {
        std::fs::write(
            root.join(format!(".tickets/{id}-job.md")),
            format!(
                "---\nid: \"{id}\"\ntitle: \"Job {id}\"\nstatus: open\nblocked_by: []\n---\n\nWork.\n"
            ),
        )
        .unwrap();
    }
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "seed"]);
    temp
}

fn ticket(dir: &Path, id: &str) -> String {
    std::fs::read_to_string(dir.join(format!(".tickets/{id}-job.md"))).unwrap()
}

#[test]
fn a_number_without_leading_zeros_finds_its_only_ticket() {
    let temp = repo(&["01", "02", "03", "04", "05"]);
    let root = temp.path();
    ok(root, &["claim", "1"]);
    assert_eq!(
        git(root, &["log", "-1", "--format=%s"]),
        "chore(tickets): claim 01"
    );
    ok(root, &["edit", "2", "--parent", "1"]);
    assert!(ticket(root, "02").contains("parent: \"01\""));
    assert!(ok(root, &["children", "1"]).contains("02"));
    assert!(ok(root, &["ready", "--parent", "1"]).contains("02"));
    ok(root, &["close", "1", "--resolution", "Done"]);
    ok(root, &["renumber", "5", "09"]);
    assert!(root.join(".tickets/09-job.md").exists());

    // The replacement is compared and recorded under its real ID.
    let args = ["cancel", "3", "--reason", "duplicate", "--note", "same"];
    assert!(refused(root, &[&args[..], &["--by", "03"]].concat()).contains("being cancelled"));
    ok(root, &[&args[..], &["--by", "4"]].concat());
    let cancelled = ticket(root, "03");
    assert!(
        cancelled.contains("04") && !cancelled.contains(" 4\n"),
        "{cancelled}"
    );
    assert!(refused(root, &["claim", "77"]).contains("no ticket"));
}

#[test]
fn a_number_that_fits_two_tickets_is_refused() {
    let temp = repo(&["01", "001", "7", "07"]);
    let root = temp.path();
    let error = refused(root, &["claim", "1"]);
    assert!(error.contains("001-job.md, 01-job.md"), "{error}");
    assert!(error.contains("in full"), "{error}");
    // An exact ID is never ambiguous with a padded one.
    ok(root, &["claim", "01"]);
    ok(root, &["claim", "7"]);
    assert!(ticket(root, "7").contains("in_progress"));
    assert!(ticket(root, "07").contains("status: open"));
}

#[test]
fn one_note_reaches_several_tickets_in_one_commit_or_none() {
    let temp = repo(&["01", "02", "03"]);
    let root = temp.path();
    let before = git(root, &["rev-parse", "HEAD"]);
    refused(root, &["note", "01", "02", "99", "--append", "Moved"]);
    assert_eq!(git(root, &["rev-parse", "HEAD"]), before);
    assert_eq!(git(root, &["status", "--porcelain"]), "");

    let args = ["-o", "json", "note", "1", "02", "01", "--append", "Moved"];
    let json: serde_json::Value = serde_json::from_str(&ok(root, &args)).unwrap();
    assert_eq!(json["ids"], serde_json::json!(["01", "02"]));
    assert_eq!(git(root, &["rev-parse", "HEAD~1"]), before);
    for id in ["01", "02"] {
        assert_eq!(ticket(root, id).matches("Moved").count(), 1);
    }
    assert!(!ticket(root, "03").contains("Moved"));
}

#[test]
fn cancel_names_everything_missing_at_once() {
    let temp = repo(&["01"]);
    let root = temp.path();
    for (args, expected, absent) in [
        (
            &["cancel", "01"][..],
            &["--reason", "--note", "--by"][..],
            "",
        ),
        (
            &["cancel", "01", "--reason", "duplicate", "--note", " "],
            &["--note", "--by"],
            "--reason",
        ),
        (
            &["cancel", "01", "--reason", "obsolete"],
            &["--note"],
            "--by",
        ),
    ] {
        let error = refused(root, args);
        for flag in expected {
            assert!(error.contains(flag), "{args:?}: {error}");
        }
        assert!(absent.is_empty() || !error.contains(absent), "{error}");
    }
}

#[test]
fn blockers_are_stored_as_the_tickets_own_id() {
    let temp = repo(&["01"]);
    let root = temp.path();
    ok(
        root,
        &["new", "second", "--title", "Second", "--blocked-by", "1"],
    );
    ok(root, &["batch", "third:Third", "--blocked-by", "1"]);
    ok(root, &["new", "fourth", "--title", "Fourth"]);
    ok(root, &["edit", "4", "--blocked-by", "1,2"]);
    let blockers = |file: &str| {
        let text = std::fs::read_to_string(root.join(".tickets").join(file)).unwrap();
        text.lines()
            .find(|line| line.starts_with("blocked_by"))
            .unwrap()
            .to_owned()
    };
    assert_eq!(blockers("02-second.md"), "blocked_by: [\"01\"]");
    assert_eq!(blockers("03-third.md"), "blocked_by: [\"01\"]");
    assert_eq!(blockers("04-fourth.md"), "blocked_by: [\"01\", \"02\"]");
    refused(root, &["edit", "4", "--blocked-by", "4"]);
    ok(
        root,
        &["new", "fifth", "--title", "Fifth", "--blocked-by", "77"],
    );
    assert_eq!(blockers("05-fifth.md"), "blocked_by: [\"77\"]");

    ok(root, &["close", "1", "--resolution", "Done"]);
    assert!(ok(root, &["ready"]).contains("02"));
}
