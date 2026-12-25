//! `tkt assign` / `tkt unassign` — say who open work is for without starting it.

use anyhow::Result;

use crate::commands::common::{domain_bail, is_dry_run, is_json_output, is_quiet};
use crate::core::{AgentId, Status};
use crate::mutation::MutationContext;

pub fn run(
    ids: &[String],
    to: Option<&AgentId>,
    caller: Option<&AgentId>,
    force: bool,
) -> Result<i32> {
    let ctx = MutationContext::open()?;
    let mut changed = Vec::new();
    for id in ids {
        let ticket = ctx.find_ticket(id)?;
        ctx.require_current(ticket)?;
        if !matches!(ticket.status, Status::Open | Status::Backlog) {
            domain_bail!(
                Conflict,
                "{} is {}; only open or backlog work can be assigned",
                ticket.id,
                ticket.status.as_str()
            );
        }
        let owner = ticket.assignee.as_ref();
        if !force {
            if let Some(owner) = owner.filter(|owner| Some(*owner) != to && Some(*owner) != caller)
            {
                domain_bail!(
                    Conflict,
                    "{} is assigned to {} (use --force to change it)",
                    ticket.id,
                    owner.as_str()
                );
            }
            if let Some(agent) = to.filter(|_| ticket.agent_eligibility.check(to).is_err()) {
                domain_bail!(
                    GateFailed,
                    "{} may not take {} under its agents list (use --force to assign it anyway)",
                    agent.as_str(),
                    ticket.id
                );
            }
        }
        if owner != to
            && !changed
                .iter()
                .any(|other: &&crate::core::Ticket| other.id == ticket.id)
        {
            changed.push(ticket);
        }
    }

    let mut paths = Vec::new();
    let mut effects = Vec::new();
    for ticket in &changed {
        let mut file = ticket.file.clone();
        file.set_assignee(to);
        effects.push(file.write_effect());
        paths.push(ctx.rel_path(&file.path));
    }
    crate::effects::replace_together(effects)?;
    let names: Vec<&str> = changed.iter().map(|ticket| ticket.id.as_str()).collect();
    let action = match to {
        Some(agent) => format!("assign {} to {}", names.join(", "), agent.as_str()),
        None => format!("unassign {}", names.join(", ")),
    };
    if !changed.is_empty() {
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        ctx.publish(&paths, &format!("chore(tickets): {action}"), None, None)?;
    }

    let result = match (changed.is_empty(), is_dry_run()) {
        (true, _) => "nothing to change".to_string(),
        (false, true) => format!("would {action}"),
        (false, false) => action,
    };
    if is_json_output() {
        println!(
            "{}",
            crate::mutation::with_branch(
                serde_json::json!({"ok": true, "result": result, "ids": names, "assignee": to.map(AgentId::as_str), "dry_run": is_dry_run()})
            )
        );
    } else if !is_quiet() {
        println!("{} {result}", crate::color::sym_ok());
        if is_dry_run() && !changed.is_empty() {
            super::common::print_publication_preview(ctx.upstream.is_some());
        }
    }
    Ok(0)
}
