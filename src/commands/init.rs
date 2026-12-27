//! `tkt init` — scaffold .tickets/ and deploy agent integration files.
//!
//! The short block and manual are baked into the binary and deployed to users'
//! projects. When updating them, also update the other agent guidance surfaces:
//! see `docs/agents/agent-guidance-surfaces.md` for the full sync checklist.

use crate::effects::{read_text, FileEffect, FilePlan, Mode};
use anyhow::Result;

use crate::color::{sym_ok, sym_warn};
use crate::commands::common::{
    is_dry_run, is_json_output, is_quiet, is_quiet_json, print_quiet_json_success,
};

// --- Marker constants ---

const MARKER_BEGIN: &str = "<!-- tkt:begin -->";
const MARKER_END: &str = "<!-- tkt:end -->";

/// The one copy of the full rules, printed by `tkt manual`.
pub const MANUAL: &str = include_str!("manual.md");

/// What an agent gets wrong without being told. Every session loads this, so
/// anything else belongs in the manual.
const SHORT_BLOCK: &str = r#"## Tickets

Work is tracked with [tkt](https://github.com/smileynet/tkt) in `.tickets/`. Ticket files own lifecycle status and closure evidence; docs/plan.md owns intended human sequencing.

```
tkt ready                      # work that can start now
tkt claim <id>                 # take it before you start
tkt new <slug> --title "..."   # file work you discover
tkt batch --input plan.json --dry-run  # preview linked work
tkt close <id> --check-all --evidence "..." --resolution "..."
```

- The plan or an explicit user request selects the ticket. Claim it first, naming yourself with `--agent NAME` or `TKT_AGENT`.
- Finish only with `tkt close`, giving one true `--evidence` per validation criterion. Never edit `status` by hand.
- Park work with `tkt edit <id> --status backlog`. Retire it with `tkt cancel`.

Read the full manual before you file, order, hand off or close tickets: `tkt manual`{COPY}. `tkt capabilities -o json` lists every command and flag.
"#;

const CURSOR_HEADER: &str =
    "---\ndescription: tkt ticket management workflow\nalwaysApply: true\n---\n\n";
const WINDSURF_HEADER: &str = "---\ntrigger: always_on\n---\n\n";

/// Files agents load every session. They get the short block; any other
/// `--write FILE` gets the manual.
const INSTRUCTION_FILES: &[&str] = &[
    "AGENTS.md",
    "AGENTS.override.md",
    "CLAUDE.md",
    "CLAUDE.local.md",
    "GEMINI.md",
    "QWEN.md",
    "copilot-instructions.md",
    ".cursorrules",
    ".windsurfrules",
];

fn is_instruction_file(path: &std::path::Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            INSTRUCTION_FILES
                .iter()
                .any(|known| known.eq_ignore_ascii_case(name))
        })
}

fn short_block(copies: &[String]) -> String {
    let copy = match copies.first() {
        Some(path) => format!(" (also in {path})"),
        None => String::new(),
    };
    SHORT_BLOCK.replace("{COPY}", &copy)
}

/// Copies of the manual this project keeps in its own files. A file that only
/// quotes the marker does not start with it.
fn manual_copies(repo_root: &std::path::Path) -> Vec<String> {
    let listed = crate::git::git(
        repo_root,
        &[
            "grep",
            "--untracked",
            "-lF",
            MARKER_BEGIN,
            "--",
            "*.md",
            ":!.tickets",
        ],
    )
    .unwrap_or_default(); // git grep exits 1 when nothing matches
    listed
        .lines()
        .filter(|file| {
            let path = repo_root.join(file);
            !is_instruction_file(&path)
                && std::fs::read_to_string(&path).is_ok_and(|text| {
                    text.trim_start_matches('\u{feff}')
                        .starts_with(MARKER_BEGIN)
                })
        })
        .map(str::to_owned)
        .collect()
}

// --- Default config ---

const DEFAULT_CONFIG: &[(&str, &str, &str)] = &[
    ("push", "enabled", "true"),
    ("close", "require_validation_criteria", "false"),
    ("close", "require_validation_evidence", "\"warn\""),
];

/// A project value beats the user's, so write only what the user has not chosen.
fn default_config(user: &std::collections::BTreeMap<String, String>) -> String {
    let mut text = String::new();
    let mut current = "";
    for (section, key, value) in DEFAULT_CONFIG {
        if *section != current {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&format!("[{section}]\n"));
            current = section;
        }
        if user.contains_key(&format!("{section}.{key}")) {
            text.push_str(&format!(
                "# {key}: each user's own config decides. Set it here to choose for everyone.\n"
            ));
        } else {
            text.push_str(&format!("{key} = {value}\n"));
        }
    }
    text
}

// --- Entry point ---

pub fn run(
    write: Option<Option<String>>,
    target: Option<&str>,
    all: bool,
    agent_only: bool,
    write_nudge: Option<super::native_nudge::Target>,
    nudge_action: super::native_nudge::Action,
) -> Result<i32> {
    if let Some(target) = write_nudge {
        return super::native_nudge::run(target, nudge_action);
    }
    let repo_root = crate::git::repo_root_cwd()?;

    let writes = !agent_only || all || target.is_some() || write.is_some();
    let preview_file = write.as_ref().and_then(|file| file.clone());

    // Step 1: Project bootstrapping (unless --agent-only)
    if !agent_only {
        bootstrap_project(&repo_root)?;
    }

    // Step 2: Agent instructions
    let copies = manual_copies(&repo_root);
    let block = short_block(&copies);
    let write_requested = write.is_some();
    if all {
        write_all_targets(&repo_root, &block)?;
    } else if let Some(t) = target {
        write_target(&repo_root, t, &block)?;
    } else if let Some(filename) = write {
        let file = filename.unwrap_or_else(|| "AGENTS.md".to_string());
        let path = repo_root.join(&file);
        let manual = !is_instruction_file(&path);
        write_with_markers(&path, if manual { MANUAL } else { &block })?;
        if !is_quiet() && !is_dry_run() {
            let what = if manual { "full manual" } else { "tkt section" };
            println!("  {} updated {} ({})", sym_ok(), file, what);
        }
    } else {
        // Under --agent-only the block is the output, so -q keeps it.
        let show = if agent_only {
            !is_quiet_json()
        } else {
            !is_quiet() && !is_dry_run()
        };
        if show {
            print!("{}", block);
        }
    }
    if all || target.is_some() || write_requested {
        for copy in &copies {
            write_with_markers(&repo_root.join(copy), MANUAL)?;
            if !is_quiet() && !is_dry_run() {
                println!("  {} updated {} (full manual)", sym_ok(), copy);
            }
        }
    }

    if !agent_only && !is_quiet() && !is_dry_run() {
        println!(
            "\nAgent setup recommendations:\n  - Project instructions: tkt init --write\n  - Workflow skills: install the tkt plugin separately, or run node tools/deploy.mjs from a source checkout.\n  - CLI installation does not include workflow skills.\n  - Command schemas: tkt capabilities -o json\n  - Setup guide: https://github.com/smileynet/tkt#ai-agent-integration"
        );
    }

    if writes && is_dry_run() {
        if is_quiet_json() {
            print_quiet_json_success("would initialize project");
        } else {
            println!("Would initialize tkt files in {}", repo_root.display());
            if all {
                println!("Would update all supported agent instruction targets");
            } else if let Some(target) = target {
                println!("Would update {} agent instructions", target);
            } else if let Some(file) = preview_file {
                println!("Would update {}", file);
            }
        }
    } else if writes && is_quiet() {
        print_quiet_json_success("initialized project");
    }
    Ok(0)
}

pub fn print_manual() -> Result<i32> {
    if is_json_output() {
        println!("{}", serde_json::json!({ "manual": MANUAL }));
    } else {
        print!("{MANUAL}");
    }
    Ok(0)
}

// --- Project bootstrapping ---

fn bootstrap_project(repo_root: &std::path::Path) -> Result<()> {
    let tickets_dir = repo_root.join(".tickets");
    let existed = tickets_dir.exists();
    FilePlan(vec![FileEffect::Directory(tickets_dir.clone())]).execute(Mode::current())?;

    if existed {
        if !is_quiet() && !is_dry_run() {
            println!("  {} .tickets/ already exists", sym_ok());
        }
    } else {
        if !is_quiet() && !is_dry_run() {
            println!("  {} created .tickets/", sym_ok());
        }
    }

    let config_path = tickets_dir.join("config.toml");
    if read_text(&config_path)?.is_some() {
        if !is_quiet() && !is_dry_run() {
            println!("  {} .tickets/config.toml already exists", sym_ok());
        }
    } else {
        FilePlan(vec![FileEffect::write(
            config_path,
            None,
            default_config(&crate::config::user_values()),
        )])
        .execute(Mode::current())?;
        if !is_quiet() && !is_dry_run() {
            println!("  {} created .tickets/config.toml", sym_ok());
        }
    }

    // Ensure .context is gitignored (session state, not committed)
    let gitignore_path = tickets_dir.join(".gitignore");
    let before = read_text(&gitignore_path)?;
    let needs_context_ignore = !before.as_deref().unwrap_or_default().contains(".context");
    if needs_context_ignore {
        let mut content = before.clone().unwrap_or_default();
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(".context\n");
        FilePlan(vec![FileEffect::write(gitignore_path, before, content)])
            .execute(Mode::current())?;
        if !is_quiet() && !is_dry_run() {
            println!("  {} .tickets/.gitignore (.context excluded)", sym_ok());
        }
    }

    Ok(())
}

// --- Target writing ---

fn write_all_targets(repo_root: &std::path::Path, block: &str) -> Result<()> {
    // AGENTS.md (markers)
    let agents_path = repo_root.join("AGENTS.md");
    write_with_markers(&agents_path, block)?;
    if !is_quiet() && !is_dry_run() {
        println!("  {} updated AGENTS.md (tkt section)", sym_ok());
    }

    // CLAUDE.md (markers)
    let claude_path = repo_root.join("CLAUDE.md");
    write_with_markers(&claude_path, block)?;
    if !is_quiet() && !is_dry_run() {
        println!("  {} updated CLAUDE.md (tkt section)", sym_ok());
    }

    // .cursor/rules/tkt.mdc (owned file)
    write_owned_file(
        repo_root,
        ".cursor/rules/tkt.mdc",
        &format!("{CURSOR_HEADER}{block}"),
    )?;

    // .kiro/steering/tkt.md (owned file)
    write_owned_file(repo_root, ".kiro/steering/tkt.md", block)?;

    // .github/copilot-instructions.md (markers, only if .github/ exists)
    let github_dir = repo_root.join(".github");
    if github_dir.exists() {
        let copilot_path = github_dir.join("copilot-instructions.md");
        write_with_markers(&copilot_path, block)?;
        if !is_quiet() && !is_dry_run() {
            println!(
                "  {} updated .github/copilot-instructions.md (tkt section)",
                sym_ok()
            );
        }
    } else if !is_quiet() && !is_dry_run() {
        println!(
            "  {} skipped .github/copilot-instructions.md (.github/ doesn't exist)",
            sym_warn()
        );
    }

    // .windsurf/rules/tkt.md (owned file)
    write_owned_file(
        repo_root,
        ".windsurf/rules/tkt.md",
        &format!("{WINDSURF_HEADER}{block}"),
    )?;

    Ok(())
}

fn write_target(repo_root: &std::path::Path, target: &str, block: &str) -> Result<()> {
    match target {
        "agents" | "codex" | "opencode" => {
            let path = repo_root.join("AGENTS.md");
            write_with_markers(&path, block)?;
            if !is_quiet() && !is_dry_run() {
                println!("  {} updated AGENTS.md (tkt section)", sym_ok());
            }
        }
        "claude" => {
            let path = repo_root.join("CLAUDE.md");
            write_with_markers(&path, block)?;
            if !is_quiet() && !is_dry_run() {
                println!("  {} updated CLAUDE.md (tkt section)", sym_ok());
            }
        }
        "cursor" => {
            write_owned_file(
                repo_root,
                ".cursor/rules/tkt.mdc",
                &format!("{CURSOR_HEADER}{block}"),
            )?;
        }
        "kiro" => {
            write_owned_file(repo_root, ".kiro/steering/tkt.md", block)?;
        }
        "copilot" => {
            let github_dir = repo_root.join(".github");
            if github_dir.exists() {
                let path = github_dir.join("copilot-instructions.md");
                write_with_markers(&path, block)?;
                if !is_quiet() && !is_dry_run() {
                    println!(
                        "  {} updated .github/copilot-instructions.md (tkt section)",
                        sym_ok()
                    );
                }
            } else if !is_quiet() && !is_dry_run() {
                println!(
                    "  {} skipped .github/copilot-instructions.md (.github/ doesn't exist)",
                    sym_warn()
                );
            }
        }
        "windsurf" => {
            write_owned_file(
                repo_root,
                ".windsurf/rules/tkt.md",
                &format!("{WINDSURF_HEADER}{block}"),
            )?;
        }
        _ => {
            anyhow::bail!("unknown target: {}", target);
        }
    }
    Ok(())
}

// --- File writing helpers ---

/// Write content between markers in a file. Creates file if missing, appends if no markers found.
fn write_with_markers(path: &std::path::Path, content: &str) -> Result<()> {
    let wrapped = format!("{}\n{}{}\n", MARKER_BEGIN, content, MARKER_END);

    let before = read_text(path)?;
    if before.is_none() {
        let mut effects = Vec::new();
        if let Some(parent) = path.parent() {
            effects.push(FileEffect::Directory(parent.to_path_buf()));
        }
        effects.push(FileEffect::write(path.to_path_buf(), before, wrapped));
        FilePlan(effects).execute(Mode::current())?;
        return Ok(());
    }

    let existing = before.as_ref().unwrap();

    let result = if let (Some(begin), Some(end)) =
        (existing.find(MARKER_BEGIN), existing.find(MARKER_END))
    {
        // Replace between markers (inclusive)
        let end_of_marker = end + MARKER_END.len();
        // Skip trailing newline after end marker if present
        let end_pos = if existing[end_of_marker..].starts_with('\n') {
            end_of_marker + 1
        } else {
            end_of_marker
        };
        let mut result = String::with_capacity(existing.len());
        result.push_str(&existing[..begin]);
        result.push_str(&wrapped);
        result.push_str(&existing[end_pos..]);
        result
    } else {
        // Append with blank line separator
        let mut result = existing.clone();
        if !result.ends_with('\n') {
            result.push('\n');
        }
        result.push('\n');
        result.push_str(&wrapped);
        result
    };
    FilePlan(vec![FileEffect::write(path.to_path_buf(), before, result)])
        .execute(Mode::current())?;

    Ok(())
}

/// Write a file that tkt fully owns (no markers needed). Creates parent dirs.
fn write_owned_file(repo_root: &std::path::Path, rel_path: &str, content: &str) -> Result<()> {
    let path = repo_root.join(rel_path);
    let before = read_text(&path)?;
    let verb = if before.is_some() {
        "updated"
    } else {
        "created"
    };
    let mut effects = Vec::new();
    if let Some(parent) = path.parent() {
        effects.push(FileEffect::Directory(parent.to_path_buf()));
    }
    effects.push(FileEffect::write(path, before, content.into()));
    FilePlan(effects).execute(Mode::current())?;
    if !is_quiet() && !is_dry_run() {
        println!("  {} {} {}", sym_ok(), verb, rel_path);
    }
    Ok(())
}
