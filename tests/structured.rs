use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};
#[test]
fn structured_batches_are_reviewable_and_repeatable() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let git = |args: &[&str]| {
        let o = Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(o.status.success(), "{o:?}");
        String::from_utf8(o.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q"]);
    git(&["config", "user.name", "Test"]);
    git(&["config", "user.email", "test@example.invalid"]);
    fs::create_dir(root.join(".tickets")).unwrap();
    git(&["commit", "--allow-empty", "-qm", "init"]);
    let run = |data: &Value, args: &[&str], ok: bool| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_tkt"))
            .current_dir(root)
            .args(["--no-push", "-o", "json", "batch", "--input", "-"])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin
            .take()
            .unwrap()
            .write_all(data.to_string().as_bytes())
            .unwrap();
        let o = c.wait_with_output().unwrap();
        assert_eq!(o.status.success(), ok, "{o:?}");
        if !ok {
            return Value::Null;
        }
        serde_json::from_slice::<Value>(&o.stdout).unwrap_or_else(|_| panic!("{o:?}"))["result"]
            .clone()
    };
    let plan = json!({"create":[
        {"ref":"end","slug":"second","title":"Finish","body":"Keep me.","tags":["demo"],"criteria":[{"id":"proof","text":"Works"}],"depends_on":["@start"],"features":["art@1"]},
        {"ref":"start","slug":"first","title":"Start","body":"Begin","criteria":[{"id":"ready","text":"Ready"}]}]});
    let mut cycle = plan.clone();
    cycle["create"][1]["depends_on"] = json!(["@end"]);
    run(&cycle, &[], false);
    let mut invalid = plan.clone();
    invalid["create"][1]["criteria"] = json!([{"id":"dup","text":"A"},{"id":"dup","text":"B"}]);
    run(&invalid, &[], false);
    let dry = run(&plan, &["--dry-run"], true);
    assert_eq!(fs::read_dir(root.join(".tickets")).unwrap().count(), 0);
    let result = run(&plan, &[], true);
    assert_eq!(dry, result);
    let a = result["ids"]["end"].as_str().unwrap();
    let b = result["ids"]["start"].as_str().unwrap();
    assert_eq!(
        result["pending_links"],
        json!([{"rule":"art@1","tickets":[a]}])
    );
    let head = git(&["rev-parse", "HEAD"]);
    assert_eq!(run(&plan, &[], true)["replayed"], true);
    assert_eq!(git(&["rev-parse", "HEAD"]), head);
    let path = root.join(format!(".tickets/{a}-second.md"));
    let before = fs::read_to_string(&path).unwrap();
    assert!(before.contains(&format!("blocked_by: [\"{b}\"]")));
    let edit = json!({"head":head,"edit":[{"id":a,"depends_on":[],"criteria":[{"id":"proof","text":"Improved"}]},{"id":b,"depends_on":[a]}]});
    let invalid =
        json!({"head":head,"edit":[{"id":a,"title":"Changed"},{"id":b,"depends_on":[a]}]});
    run(&invalid, &["--dry-run"], false);
    run(&edit, &["--review", "wrong"], false);
    fs::write(&path, format!("{before}\nLocal edit\n")).unwrap();
    run(&edit, &["--dry-run"], false);
    fs::write(&path, &before).unwrap();
    let preview = run(&edit, &["--dry-run"], true);
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    fs::write(root.join("unrelated"), "preserve").unwrap();
    git(&["add", "unrelated"]);
    let apply = ["--review", preview["review"].as_str().unwrap()];
    run(&edit, &apply, true);
    run(&edit, &apply, false);
    let after = fs::read_to_string(&path).unwrap();
    assert!(after.contains("Keep me.") && after.contains("- [ ] Improved"));
    assert_eq!(git(&["diff", "--cached", "--name-only"]), "unrelated");
}
