use serde_json::Value;
use std::path::Path;
use std::process::{Command, Output};

fn run(dir: &Path, args: &[&str], agent: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tkt"));
    command
        .current_dir(dir)
        .args(args)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_DEBUG", "0")
        .env_remove("TKT_DEBUG_FORMAT")
        .env("TKT_NO_USER_CONFIG", "1")
        .env_remove("TKT_AGENT")
        .env_remove("CREW_ENV");
    if let Some(agent) = agent {
        command.env("TKT_AGENT", agent);
    }
    command.output().unwrap()
}

fn ok(dir: &Path, args: &[&str], agent: Option<&str>) -> String {
    let output = run(dir, args, agent);
    assert!(
        output.status.success(),
        "{:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        vec!["init", "-q"],
        vec!["config", "user.name", "test"],
        vec!["config", "user.email", "test@test"],
    ] {
        assert!(Command::new("git")
            .current_dir(dir.path())
            .args(args)
            .status()
            .unwrap()
            .success());
    }
    std::fs::create_dir(dir.path().join(".tickets")).unwrap();
    std::fs::write(
        dir.path().join(".tickets/config.toml"),
        "[push]\nenabled = false\n",
    )
    .unwrap();
    assert!(Command::new("git")
        .current_dir(dir.path())
        .args(["add", "."])
        .status()
        .unwrap()
        .success());
    assert!(Command::new("git")
        .current_dir(dir.path())
        .args(["commit", "-qm", "seed"])
        .status()
        .unwrap()
        .success());
    dir
}

fn ticket(dir: &Path, id: &str, status: &str, assignee: Option<&str>) {
    let assignee = assignee
        .map(|agent| format!("assignee: \"{agent}\"\n"))
        .unwrap_or_default();
    std::fs::write(
        dir.join(format!(".tickets/{id}-test.md")),
        format!(
            "---\nid: \"{id}\"\ntitle: \"Ticket {id}\"\nstatus: {status}\nblocked_by: []\n{assignee}---\n\nBody.\n"
        ),
    )
    .unwrap();
}

fn rows(output: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(output)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn claim_assigns_identity_and_rejects_other_owner_unless_forced() {
    let dir = repo();
    let path = dir.path();
    ticket(path, "01", "open", None);
    ticket(path, "02", "open", Some("codex"));

    let failed = run(path, &["--agent", "claude", "claim", "02"], None);
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("assigned to codex"));
    let unchanged = std::fs::read_to_string(path.join(".tickets/02-test.md")).unwrap();
    assert!(unchanged.contains("status: open"));
    assert!(unchanged.contains("assignee: \"codex\""));

    ok(path, &["--agent", "codex", "claim", "01"], None);
    let claimed = std::fs::read_to_string(path.join(".tickets/01-test.md")).unwrap();
    assert!(claimed.contains("status: in_progress"));
    assert!(claimed.contains("assignee: \"codex\""));

    ok(path, &["--agent", "claude", "claim", "02", "--force"], None);
    let reassigned = std::fs::read_to_string(path.join(".tickets/02-test.md")).unwrap();
    assert!(reassigned.contains("status: in_progress"));
    assert!(reassigned.contains("assignee: \"claude\""));
}

#[test]
fn reopening_a_claimed_ticket_names_the_owner_it_keeps() {
    let dir = repo();
    let path = dir.path();
    for id in ["01", "02", "03", "04"] {
        ticket(path, id, "in_progress", Some("codex"));
    }
    ticket(path, "05", "open", Some("codex"));
    ticket(path, "06", "in_progress", None);
    let edit = |id: &str, status: &str, extra: &[&str]| {
        let output = run(
            path,
            &[&["edit", id, "--status", status], extra].concat(),
            None,
        );
        assert!(output.status.success());
        output
    };

    let reopened = edit("01", "open", &[]);
    let hint = String::from_utf8(reopened.stderr).unwrap();
    assert!(hint.contains("01 is still assigned to codex"), "{hint}");
    assert!(hint.contains("tkt unassign 01 --force"), "{hint}");
    let kept = std::fs::read_to_string(path.join(".tickets/01-test.md")).unwrap();
    assert!(kept.contains("status: open") && kept.contains("assignee: \"codex\""));

    let json = rows(&edit("02", "backlog", &["-o", "json"]).stdout);
    assert_eq!(json[0]["hints"][0]["code"], "still-assigned");
    assert_eq!(
        json[0]["hints"][0]["suggested_command"],
        "tkt unassign 02 --force"
    );
    ok(path, &["unassign", "02", "--force"], None);

    let quiet = edit("03", "open", &["-q"]);
    assert!(quiet.stdout.is_empty() && quiet.stderr.is_empty());
    for (id, status) in [("04", "in_progress"), ("05", "backlog"), ("06", "open")] {
        let stderr = String::from_utf8(edit(id, status, &[]).stderr).unwrap();
        assert!(!stderr.contains("still assigned"), "{id}: {stderr}");
    }
}

#[test]
fn ready_and_query_expose_assignee_and_ready_filters_other_owners() {
    let dir = repo();
    let path = dir.path();
    ticket(path, "01", "open", None);
    ticket(path, "02", "open", Some("codex"));
    ticket(path, "03", "in_progress", Some("codex"));

    let anonymous_ready = rows(&run(path, &["ready", "--json"], None).stdout);
    assert_eq!(anonymous_ready.len(), 1);
    assert_eq!(anonymous_ready[0]["id"], "01");
    assert_eq!(anonymous_ready[0]["assignee"], Value::Null);

    let codex_ready = rows(&run(path, &["ready", "--json"], Some("codex")).stdout);
    assert_eq!(codex_ready.len(), 2);
    assert_eq!(codex_ready[1]["assignee"], "codex");

    let query = rows(&run(path, &["query"], None).stdout);
    assert_eq!(query[0]["assignee"], Value::Null);
    assert_eq!(query[1]["assignee"], "codex");
    assert_eq!(query[2]["assignee"], "codex");

    let manifest: Value = serde_json::from_str(&ok(path, &["capabilities"], None)).unwrap();
    assert!(manifest["commands"]["ready"]["output"]["description"]
        .as_str()
        .unwrap()
        .contains("assigned to another agent"));
    assert!(manifest["commands"]["query"]["output"]["description"]
        .as_str()
        .unwrap()
        .contains("assignee"));
}

#[test]
fn malformed_assignee_is_rejected_by_ticket_parser() {
    let dir = repo();
    let path = dir.path();
    ticket(path, "01", "open", Some("Invalid_ID"));

    let output = run(path, &["query"], None);
    assert!(rows(&output.stdout).is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid agent id"));
}

#[test]
fn missing_identity_cannot_take_another_agents_assigned_ticket() {
    let dir = repo();
    let path = dir.path();
    ticket(path, "01", "open", Some("codex"));

    let ready = rows(&run(path, &["ready", "--json"], None).stdout);
    assert!(ready.is_empty());
    let failed = run(path, &["claim", "01"], None);
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("assigned to codex"));

    ok(path, &["claim", "01", "--force"], None);
    let claimed = std::fs::read_to_string(path.join(".tickets/01-test.md")).unwrap();
    assert!(claimed.contains("status: in_progress"));
    assert!(claimed.contains("assignee: \"codex\""));
}

fn field(dir: &Path, id: &str, name: &str) -> Value {
    ok(dir, &["query", "--all-context"], None)
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|ticket| ticket["id"] == id)
        .unwrap()[name]
        .clone()
}

fn head_count(dir: &Path) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["rev-list", "--count", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn assigning_reserves_open_work_until_its_agent_claims_it() {
    let dir = repo();
    let path = dir.path();
    for slug in ["one", "two", "three"] {
        ok(path, &["new", slug, "--title", slug], None);
    }
    let before = head_count(path).parse::<u32>().unwrap();
    ok(
        path,
        &["assign", "01", "02", "--to", "worker-a"],
        Some("lead"),
    );
    assert_eq!(head_count(path), (before + 1).to_string());
    assert_eq!(field(path, "01", "status"), "open");
    assert_eq!(field(path, "01", "assignee"), "worker-a");

    let other = run(path, &["ready", "--json"], Some("worker-b"));
    let listed = String::from_utf8(other.stdout).unwrap();
    assert!(
        listed.contains("\"03\"") && !listed.contains("\"01\""),
        "{listed}"
    );
    assert!(String::from_utf8_lossy(&other.stderr).contains("Hidden: 2"));
    assert!(ok(path, &["ready", "--json"], Some("worker-a")).contains("\"id\":\"01\""));

    // One refused ticket leaves the whole request undone.
    let refused = run(
        path,
        &["assign", "03", "01", "--to", "worker-b"],
        Some("lead"),
    );
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--force"));
    assert_eq!(field(path, "03", "assignee"), Value::Null);
    assert!(!run(path, &["unassign", "01"], Some("lead"))
        .status
        .success());

    ok(path, &["claim", "01"], Some("worker-a"));
    let started = run(path, &["assign", "01", "--to", "worker-b", "--force"], None);
    assert!(!started.status.success(), "claimed work is not reassigned");

    // The owner can hand it on; anyone else needs --force.
    ok(
        path,
        &["assign", "02", "--to", "worker-b"],
        Some("worker-a"),
    );
    ok(path, &["unassign", "02", "--force"], Some("lead"));
    assert_eq!(field(path, "02", "assignee"), Value::Null);
    assert!(!run(path, &["assign", "02", "--to", "Not A Slug"], None)
        .status
        .success());

    ok(path, &["edit", "03", "--agents", "worker-a"], None);
    assert!(!run(path, &["assign", "03", "--to", "worker-b"], None)
        .status
        .success());
}

#[test]
fn unclaim_releases_only_old_claims_and_only_when_told() {
    let dir = repo();
    let path = dir.path();
    std::fs::create_dir(path.join("docs")).unwrap();
    std::fs::write(
        path.join("docs/plan.md"),
        "| ID | Work | Status |\n|---|---|---|\n| 01 | One | open |\n| 02 | Two | open |\n| 03 | Three | open |\n",
    )
    .unwrap();
    git(path, &["add", "."], None);
    git(path, &["commit", "-qm", "plan"], None);
    for slug in ["one", "two", "three", "four"] {
        ok(path, &["new", slug, "--title", slug], None);
    }
    let long_ago = Some("2026-01-01T00:00:00Z");
    for id in ["01", "02", "03"] {
        ok(path, &["claim", id], Some("sleeper"));
        git(path, &["commit", "-q", "--amend", "--no-edit"], long_ago);
    }
    // A note shows someone is there. An unrelated edit does not.
    ok(
        path,
        &["note", "02", "--append", "Still going"],
        Some("sleeper"),
    );
    ok(path, &["edit", "01", "--priority", "high"], None);
    ok(path, &["claim", "04"], Some("fresh"));
    let long = "é".repeat(150);
    ok(path, &["note", "03", "--append", &long], Some("sleeper"));
    git(path, &["commit", "-q", "--amend", "--no-edit"], long_ago);

    let before = head_count(path);
    let preview = ok(path, &["unclaim", "--older-than", "24h"], None);
    assert!(preview.contains("01") && preview.contains("03") && preview.contains("sleeper"));
    assert!(
        !preview.contains("  02  ") && !preview.contains("  04  "),
        "{preview}"
    );
    assert!(preview.contains("--apply"));
    assert!(preview.contains(&format!("last note: {}…", "é".repeat(100))));
    assert_eq!(head_count(path), before);
    assert_eq!(field(path, "01", "status"), "in_progress");

    ok(
        path,
        &["unclaim", "--older-than", "24h", "--apply"],
        Some("lead"),
    );
    for id in ["01", "03"] {
        assert_eq!(field(path, id, "status"), "open");
        assert_eq!(field(path, id, "assignee"), Value::Null);
    }
    for id in ["02", "04"] {
        assert_eq!(field(path, id, "status"), "in_progress");
    }
    let body = std::fs::read_to_string(path.join(".tickets/01-one.md")).unwrap();
    assert!(
        body.contains("By: lead") && body.contains("sleeper held it"),
        "{body}"
    );
    let plan = std::fs::read_to_string(path.join("docs/plan.md")).unwrap();
    assert!(plan.contains("| 01 | One | open |") && plan.contains("| 03 | Three | open |"));
    assert!(plan.contains("| 02 | Two | in_progress |"), "{plan}");

    assert!(ok(path, &["unclaim", "--older-than", "24h"], None).contains("No claims"));
    for bad in ["never", "0h", "soon"] {
        assert!(!run(path, &["unclaim", "--older-than", bad], None)
            .status
            .success());
    }
    assert!(!run(path, &["unclaim", "01", "--older-than", "1h"], None)
        .status
        .success());
}

fn git(dir: &Path, args: &[&str], committed: Option<&str>) {
    let mut command = Command::new("git");
    command.current_dir(dir).args(args);
    if let Some(at) = committed {
        command.env("GIT_COMMITTER_DATE", at);
    }
    assert!(command.status().unwrap().success());
}
