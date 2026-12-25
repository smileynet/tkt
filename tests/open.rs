//! `tkt open` never starts a real browser here: Unix gets a stand-in launcher on PATH.

use std::path::Path;
use std::process::{Command, Output};

fn tkt(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tkt"));
    command
        .current_dir(root)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .env("XDG_STATE_HOME", root.join("private-state"))
        .env_remove("TKT_DEBUG");
    command
}

fn text(output: &Output) -> (Option<i32>, String, String) {
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn repo() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    assert!(Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .current_dir(temp.path())
        .status()
        .unwrap()
        .success());
    let tickets = temp.path().join(".tickets");
    std::fs::create_dir(&tickets).unwrap();
    for (id, body) in [
        (
            "01",
            "PR: https://example.com/pull/42?a=1&b=2 and https://example.com/docs.",
        ),
        ("02", "Only file:///etc/passwd here."),
    ] {
        std::fs::write(
            tickets.join(format!("{id}-t.md")),
            format!("---\nid: \"{id}\"\ntitle: \"T\"\nstatus: open\nblocked_by: []\n---\n\n# T\n\n{body}\n"),
        )
        .unwrap();
    }
    temp
}

#[test]
fn lists_and_previews_links_without_opening_them() {
    let temp = repo();
    let run = |args: &[&str]| text(&tkt(temp.path()).args(args).output().unwrap());
    let (code, out, err) = run(&["open", "1", "--list"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        out,
        "1. https://example.com/pull/42?a=1&b=2\n2. https://example.com/docs\n"
    );
    let (code, out, _) = run(&["open", "01", "--dry-run"]);
    assert_eq!(code, Some(0));
    assert_eq!(out, "would open https://example.com/pull/42?a=1&b=2\n");
    let (_, out, _) = run(&["open", "01", "--list", "-o", "json"]);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["urls"].as_array().unwrap().len(), 2);
    assert!(json["opened"].is_null());
}

/// Invisible and text-reversing characters can make a link look like it goes elsewhere.
#[test]
fn links_stop_at_control_and_invisible_characters() {
    let temp = repo();
    let path = temp.path().join(".tickets/02-t.md");
    let ticket = std::fs::read_to_string(&path).unwrap();
    for hidden in ['\u{9b}', '\u{200b}', '\u{202e}'] {
        let link = format!("https://example.com/a{hidden}b");
        std::fs::write(&path, ticket.replace("file:///etc/passwd", &link)).unwrap();
        let (code, out, err) = text(
            &tkt(temp.path())
                .args(["open", "2", "--list"])
                .output()
                .unwrap(),
        );
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(out, "1. https://example.com/a\n");
    }
}

#[test]
fn reports_a_missing_ticket_and_a_ticket_without_links() {
    let temp = repo();
    for (id, message) in [("99", "99"), ("02", "no http or https link")] {
        let (code, out, err) = text(&tkt(temp.path()).args(["open", id]).output().unwrap());
        assert_eq!(code, Some(1), "{out}{err}");
        assert!(err.contains(message), "{err}");
    }
}

#[test]
#[cfg(unix)]
fn hands_the_first_link_to_the_launcher_and_reports_its_failure() {
    use std::os::unix::fs::PermissionsExt;
    let temp = repo();
    let bin = temp.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let launcher = bin.join(if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    });
    let log = temp.path().join("launched");
    let run = |exit: i32| {
        std::fs::write(
            &launcher,
            format!("#!/bin/sh\nprintf '%s\\n' \"$#\" \"$@\" > \"$LAUNCHED\"\nexit {exit}\n"),
        )
        .unwrap();
        std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::var("PATH").unwrap();
        text(
            &tkt(temp.path())
                .args(["open", "01"])
                .env("PATH", format!("{}:{path}", bin.display()))
                .env("LAUNCHED", &log)
                .output()
                .unwrap(),
        )
    };
    let (code, out, err) = run(0);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "opened https://example.com/pull/42?a=1&b=2\n");
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "1\nhttps://example.com/pull/42?a=1&b=2\n"
    );
    let (code, _, err) = run(3);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("could not open"), "{err}");
}
