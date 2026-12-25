use std::path::Path;
use std::process::{Command, Output};

const FIRST: &str = "Make a new worker dig and unload slower than the player";
const REPEAT: &str = "Make a new worker dig and unload slower than you do";

fn tkt(dir: &Path, args: &[&str], advice: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tkt"));
    command
        .current_dir(dir)
        .args(args)
        .env("DO_NOT_TRACK", "1")
        .env("TKT_NO_USER_CONFIG", "1")
        .env("TKT_UPDATE_CHECK", "0")
        .env_remove("TKT_ADVICE");
    if let Some(value) = advice {
        command.env("TKT_ADVICE", value);
    }
    let out = command.output().unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    out
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn json(out: &Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout).unwrap()
}

fn repo() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.name", "Test"],
        &["config", "user.email", "test@example.invalid"],
    ] {
        let git = Command::new("git").current_dir(&temp).args(args).status();
        assert!(git.unwrap().success());
    }
    std::fs::create_dir(temp.path().join(".tickets")).unwrap();
    std::fs::write(
        temp.path().join(".tickets/config.toml"),
        "[push]\nenabled = false\n",
    )
    .unwrap();
    for (slug, title) in [
        ("slow", FIRST),
        ("save", "Save the city when the window closes"),
        ("fix-1", "Fixture 1"),
    ] {
        let out = tkt(temp.path(), &["new", slug, "--title", title], None);
        assert_eq!(stderr(&out), "", "{title}");
    }
    tkt(
        temp.path(),
        &["close", "01", "--check-all", "--resolution", "Done"],
        None,
    );
    temp
}

#[test]
fn a_repeated_title_names_the_earlier_ticket_even_when_closed() {
    let temp = repo();
    let root = temp.path();
    let new = ["new", "slow-2", "--title", REPEAT];
    let preview = tkt(root, &[&["--dry-run"], &new[..]].concat(), None);
    assert!(stderr(&preview).contains(FIRST), "{preview:?}");

    let out = tkt(root, &new, None);
    let text = stderr(&out);
    assert!(text.contains(&format!("01 \"{FIRST}\" (done)")), "{text}");
    assert!(text.contains("--by 01"), "{text}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains(FIRST));

    let out = tkt(
        root,
        &["-o", "json", "new", "slow-3", "--title", REPEAT],
        None,
    );
    let hints = json(&out)["hints"].clone();
    assert_eq!(hints.as_array().unwrap().len(), 2, "{hints}");
    // The identical title comes before the similar one.
    assert!(hints[0]["message"].as_str().unwrap().contains("04"));
    assert_eq!(hints[1]["code"], "similar-ticket");

    let pair = format!("slow-4:{REPEAT}");
    let out = tkt(
        root,
        &["-o", "json", "batch", &pair, "sky:Paint the sky blue"],
        None,
    );
    assert_eq!(json(&out)["hints"].as_array().unwrap().len(), 3);
    let out = tkt(root, &["batch", &format!("slow-5:{REPEAT}")], None);
    assert!(stderr(&out).contains(FIRST));
}

#[test]
fn unrelated_titles_and_silenced_advice_print_nothing() {
    let temp = repo();
    let root = temp.path();
    for title in ["Draw rivers on the map", "Fixture 2", "Save files as text"] {
        let out = tkt(
            root,
            &["-o", "json", "new", "other", "--title", title],
            None,
        );
        assert!(json(&out).get("hints").is_none(), "{title}: {out:?}");
        assert_eq!(stderr(&out), "");
    }
    let new = ["new", "again", "--title", REPEAT];
    assert_eq!(stderr(&tkt(root, &new, Some("0"))), "");
    assert_eq!(stderr(&tkt(root, &[&["-q"], &new[..]].concat(), None)), "");
}
