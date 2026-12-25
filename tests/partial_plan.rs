use std::path::Path;
use std::process::{Command, Output};

fn tkt(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tkt"))
        .current_dir(dir)
        .args(args)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .env("TKT_UPDATE_CHECK", "0")
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Six open tickets; the plan lists 01 with a stale status.
fn repo(partial: bool) -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let init = Command::new("git")
        .current_dir(root)
        .args(["init", "-q"])
        .status();
    assert!(init.unwrap().success());
    std::fs::create_dir(root.join(".tickets")).unwrap();
    std::fs::create_dir(root.join("docs")).unwrap();
    let setting = if partial {
        "[plan]\npartial = true\n"
    } else {
        ""
    };
    std::fs::write(root.join(".tickets/config.toml"), setting).unwrap();
    for id in 1..=6 {
        std::fs::write(
            root.join(format!(".tickets/0{id}-job.md")),
            format!(
                "---\nid: \"0{id}\"\ntitle: \"Job\"\nstatus: open\nblocked_by: []\n---\n\nWork.\n"
            ),
        )
        .unwrap();
    }
    plan(root, "| 01 | Job | backlog |\n");
    temp
}

fn plan(root: &Path, rows: &str) {
    let table = format!("Next:\n\n| ID | Work | Status |\n|---|---|---|\n{rows}");
    std::fs::write(root.join("docs/plan.md"), table).unwrap();
}

fn read(root: &Path) -> String {
    std::fs::read_to_string(root.join("docs/plan.md")).unwrap()
}

#[test]
fn a_partial_plan_is_judged_only_on_the_rows_it_has() {
    let temp = repo(true);
    let root = temp.path();
    let stale = tkt(root, &["sync-plan", "--check"]);
    assert_eq!(stale.status.code(), Some(1));
    assert!(!text(&stale.stdout).contains("missing-plan-row"));

    let fixed = tkt(root, &["sync-plan", "--fix"]);
    assert!(fixed.status.success(), "{fixed:?}");
    assert_eq!(text(&fixed.stderr), "");
    let after = read(root);
    assert!(after.ends_with("| 01 | Job | open |\n"), "{after}");
    assert!(tkt(root, &["sync-plan", "--check"]).status.success());

    plan(root, "| 01 | Job | open |\n| 99 | Gone | open |\n");
    let unknown = tkt(root, &["sync-plan", "--check"]);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(text(&unknown.stdout).contains("plan-orphan-row"));
}

#[test]
fn a_whole_plan_says_how_many_rows_it_will_add() {
    let temp = repo(false);
    let root = temp.path();
    let check = tkt(root, &["sync-plan", "--check"]);
    assert_eq!(check.status.code(), Some(1));
    assert_eq!(text(&check.stdout).matches("missing-plan-row").count(), 5);

    let before = read(root);
    let preview = tkt(root, &["--dry-run", "sync-plan", "--fix"]);
    assert!(
        text(&preview.stderr).contains("would add 5 rows"),
        "{preview:?}"
    );
    assert_eq!(read(root), before);

    let fixed = tkt(root, &["sync-plan", "--fix"]);
    assert!(text(&fixed.stderr).contains("adding 5 rows"), "{fixed:?}");
    assert!(text(&fixed.stderr).contains("plan.partial"));
    assert_eq!(read(root).matches("| Job | open |").count(), 6);

    // One or two new tickets are ordinary upkeep.
    plan(
        root,
        &(1..=4)
            .map(|id| format!("| 0{id} | Job | open |\n"))
            .collect::<String>(),
    );
    let few = tkt(root, &["sync-plan", "--fix"]);
    assert_eq!(text(&few.stderr), "");
    assert!(read(root).contains("| 06 | Job | open |"));
}
