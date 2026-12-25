//! `tkt unclaim` — find claims nobody is working on, and release them when told to.

use anyhow::Result;

use super::note::{last_note, with_note};
use crate::commands::common::{domain_bail, is_dry_run, is_json_output, is_quiet};
use crate::core::{AgentId, Status, Ticket, TicketFile};
use crate::git;
use crate::mutation::MutationContext;

/// Characters of a note shown to a person; JSON carries the whole line.
const NOTE_WIDTH: usize = 100;

struct Claim<'a> {
    ticket: &'a Ticket,
    owner: &'a str,
    idle: u64,
}

pub fn run(ids: &[String], older_than: &str, apply: bool, caller: Option<&AgentId>) -> Result<i32> {
    let limit = crate::config::parse_hours_or_days(older_than)?;
    let ctx = MutationContext::open()?;
    let mut candidates = Vec::new();
    for id in ids {
        let ticket = ctx.find_ticket(id)?;
        if ticket.status != Status::InProgress {
            domain_bail!(
                Conflict,
                "{} is {}, not claimed",
                ticket.id,
                ticket.status.as_str()
            );
        }
        candidates.push(ticket);
    }
    if ids.is_empty() {
        candidates.extend(ctx.corpus.iter().filter(|t| t.status == Status::InProgress));
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut claims = Vec::new();
    for ticket in candidates {
        // No history means the claim was never committed, so its age is unknown.
        let Some(active) = last_activity(&ctx, ticket)? else {
            continue;
        };
        let idle = now.saturating_sub(active);
        if idle > limit && !claims.iter().any(|c: &Claim| c.ticket.id == ticket.id) {
            let owner = ticket
                .assignee
                .as_ref()
                .map_or("anonymous", AgentId::as_str);
            claims.push(Claim {
                ticket,
                owner,
                idle,
            });
        }
    }

    if apply && !claims.is_empty() {
        release(&ctx, &claims, caller)?;
    }
    report(&claims, apply);
    Ok(0)
}

fn release(ctx: &MutationContext, claims: &[Claim], caller: Option<&AgentId>) -> Result<()> {
    let actor = caller.map_or("anonymous", AgentId::as_str);
    let mut files = Vec::new();
    let mut paths = Vec::new();
    for claim in claims {
        ctx.require_current(claim.ticket)?;
        let mut file = claim.ticket.file.clone();
        file.set_status(Status::Open);
        file.set_assignee(None);
        file.body = with_note(
            &file.body,
            actor,
            &format!(
                "Claim released. {} held it, with no claim or note for {}.",
                claim.owner,
                age(claim.idle)
            ),
        );
        paths.push(ctx.rel_path(&file.path));
        files.push(file);
    }
    let ids: Vec<&str> = claims.iter().map(|c| c.ticket.id.as_str()).collect();
    let plan = super::sync_plan::update_status_cells(&ctx.repo, &ids, Status::Open.as_str())?;
    if plan.is_some() {
        paths.push("docs/plan.md".into());
    }
    crate::effects::replace_together(
        plan.into_iter()
            .chain(files.iter().map(TicketFile::write_effect))
            .collect(),
    )?;
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    ctx.publish(
        &paths,
        &format!("chore(tickets): unclaim {}", ids.join(", ")),
        None,
        None,
    )
}

/// When the ticket was last claimed or noted, here or upstream. Other edits
/// don't count: a board-wide cleanup says nothing about the worker. A claim made
/// another way falls back to the file's last commit.
fn last_activity(ctx: &MutationContext, ticket: &Ticket) -> Result<Option<u64>> {
    let path = ctx.rel_path(&ticket.file.path);
    let mut args = vec!["log", "--format=%ct %s", "HEAD"];
    if let Some(upstream) = &ctx.upstream {
        args.push(&upstream.reference);
    }
    args.extend(["--", &path]);
    let log = git::git(&ctx.repo, &args)?;
    let commits: Vec<(u64, &str)> = log
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(at, subject)| Some((at.parse().ok()?, subject)))
        .collect();
    let marked = commits
        .iter()
        .filter(|(_, subject)| {
            subject
                .strip_prefix("chore(tickets): ")
                .is_some_and(|event| event.starts_with("claim ") || event.starts_with("note "))
        })
        .map(|(at, _)| *at)
        .max();
    Ok(marked.or_else(|| commits.iter().map(|(at, _)| *at).max()))
}

fn age(seconds: u64) -> String {
    let hours = seconds / 3600;
    match hours / 24 {
        0 => format!("{hours}h"),
        days => format!("{days}d {}h", hours % 24),
    }
}

fn report(claims: &[Claim], apply: bool) {
    let released = apply && !is_dry_run();
    if is_json_output() {
        let rows: Vec<_> = claims
            .iter()
            .map(|c| {
                serde_json::json!({
                    "id": c.ticket.id,
                    "title": c.ticket.title,
                    "owner": c.ticket.assignee.as_ref().map(AgentId::as_str),
                    "idle_seconds": c.idle,
                    "last_note": last_note(&c.ticket.body),
                })
            })
            .collect();
        println!(
            "{}",
            crate::mutation::with_branch(
                serde_json::json!({"ok": true, "released": released, "dry_run": is_dry_run(), "claims": rows})
            )
        );
        return;
    }
    if is_quiet() {
        return;
    }
    for c in claims {
        println!(
            "  {}  {}  [{}, idle {}]",
            c.ticket.id,
            c.ticket.title,
            c.owner,
            age(c.idle)
        );
        if let Some(note) = last_note(&c.ticket.body) {
            let short: String = note.chars().take(NOTE_WIDTH).collect();
            let more = if short.len() < note.len() { "…" } else { "" };
            println!("      last note: {short}{more}");
        }
    }
    match (claims.len(), released) {
        (0, _) => println!("No claims that old."),
        (n, true) => println!("{} released {n} claim(s)", crate::color::sym_ok()),
        (n, false) => println!(
            "Would release {n} claim(s). A quiet job can still be alive: check, then add --apply."
        ),
    }
}
