//! `tkt close` — mark a ticket as done, append resolution.

use anyhow::Result;

use crate::commands::common::{
    domain_bail, is_dry_run, is_json_output, is_quiet, is_quiet_json, print_quiet_json_success,
    print_success, slug_from_filename,
};
use crate::config::EvidencePolicy;
use crate::core::{self, AcSelection, Status};
use crate::mutation::MutationContext;

pub fn run(
    id: &str,
    note: Option<&str>,
    ac_indices: &[u32],
    check_all: bool,
    force: bool,
    evidence: &[String],
) -> Result<i32> {
    let ctx = MutationContext::open()?;
    let t = ctx.find_ticket(id)?;
    let id = t.id.as_str();
    core::managed::check(&t.file)?;
    let transfer_errors: Vec<_> = core::ac_transfer::transfer_errors(&ctx.corpus)
        .into_iter()
        .filter(|(source, _)| source == id)
        .map(|(_, message)| message)
        .collect();
    if !transfer_errors.is_empty() {
        domain_bail!(
            GateFailed,
            "invalid acceptance-criterion transfer: {}",
            transfer_errors.join("; ")
        );
    }

    if force && !ctx.config.close_allow_force {
        return Err(crate::DomainError::with_hint(
            crate::ErrorKind::GateFailed,
            "--force is disabled by project config (close.allow_force = false)".to_string(),
            "remove --force, or set close.allow_force = true in .tickets/config.toml".to_string(),
        )
        .into());
    }

    if let Some(remote_status) = ctx.remote_status(t) {
        if remote_status == "done" {
            domain_bail!(AlreadyDone, "{} is already done (updated on remote)", id);
        }
    }
    if t.status == Status::Done {
        domain_bail!(AlreadyDone, "{} is already done", t.id);
    }
    if t.status == Status::Cancelled {
        return Err(crate::DomainError::with_hint(
            crate::ErrorKind::Conflict,
            format!("{} is cancelled and cannot be closed", t.id),
            format!("use tkt reopen {} before closing it", t.id),
        )
        .into());
    }

    // --- Evidence / validation_criteria pairing ---
    let criteria = &t.validation_criteria;
    let evidence_map = if !evidence.is_empty() && !criteria.is_empty() {
        Some(parse_evidence(evidence, criteria.len())?)
    } else {
        None
    };

    // --- Aggregated close gates ---
    // Collect every unmet requirement up front and report them together, so a
    // caller missing several inputs fixes them in ONE retry instead of being
    // drip-fed one rejection per round-trip. Each entry pairs a human reason
    // with the exact flag(s) that satisfy it.
    let policy = ctx.config.close_require_validation_evidence;
    let mut unmet: Vec<String> = Vec::new();
    let ac_stats = t.file.ac_stats();
    let mut remedies: Vec<&str> = Vec::new();

    if ctx.config.close_require_resolution && note.is_none() {
        unmet.push("no resolution (--resolution / --note)".to_string());
        remedies.push("--resolution \"...\"");
    }
    if ctx.config.close_require_validation_criteria && criteria.is_empty() {
        unmet.push("ticket has no validation_criteria (add via tkt edit --validation)".to_string());
        remedies.push("tkt edit <id> --validation \"...\"");
    }
    if policy == EvidencePolicy::Required && !criteria.is_empty() && evidence.is_empty() {
        unmet.push(format!(
            "{} validation criteria present but no --evidence provided",
            criteria.len()
        ));
        remedies.push("--evidence \"...\"");
    }
    if ctx.config.close_require_checked_acs
        && ac_stats.total > 0
        && ac_stats.unchecked == ac_stats.total
        && ac_indices.is_empty()
        && !check_all
    {
        unmet.push(format!(
            "all {} acceptance criteria unchecked",
            ac_stats.total
        ));
        remedies.push("--check-all (or --ac N,N)");
    }

    if !unmet.is_empty() && !force {
        let hint = format!(
            "supply: {} — or use --force with --resolution saying why",
            remedies.join(", ")
        );
        return Err(crate::DomainError::with_hint(
            crate::ErrorKind::GateFailed,
            format!(
                "close blocked by {} unmet gate(s): {}",
                unmet.len(),
                unmet.join("; ")
            ),
            hint,
        )
        .into());
    }

    if criteria.is_empty() && !evidence.is_empty() {
        eprintln!(
            "  {} --evidence ignored: ticket has no validation_criteria to map it to",
            crate::color::sym_warn(),
        );
    }

    let unproven: Vec<usize> = (0..criteria.len())
        .filter(|&i| {
            evidence_map
                .as_ref()
                .is_none_or(|items| items[i].is_empty())
        })
        .collect();
    if policy == EvidencePolicy::Required && !evidence.is_empty() && !unproven.is_empty() {
        // Singular/plural guard (English-only): one missing slot reads "criterion".
        let gap = format!(
            "{} of {} validation {} still need evidence (missing: {})",
            unproven.len(),
            criteria.len(),
            if unproven.len() == 1 {
                "criterion"
            } else {
                "criteria"
            },
            unproven
                .iter()
                .map(|i| (i + 1).to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        if !force {
            return Err(crate::DomainError::with_hint(
                crate::ErrorKind::GateFailed,
                gap,
                "supply one --evidence per criterion (positional or N=text), or --force with --resolution saying why".to_string(),
            )
            .into());
        }
        unmet.push(gap);
    }

    if !unmet.is_empty() && note.is_none_or(|reason| reason.trim().is_empty()) {
        return Err(crate::DomainError::with_hint(
            crate::ErrorKind::GateFailed,
            format!(
                "--force needs a reason to pass {} unmet gate(s): {}",
                unmet.len(),
                unmet.join("; ")
            ),
            "say why in --resolution \"...\"; the ticket keeps it".to_string(),
        )
        .into());
    }

    if policy != EvidencePolicy::Disabled && !unproven.is_empty() {
        if evidence.is_empty() {
            eprintln!(
                "  {} {} validation criteria present but no --evidence provided",
                crate::color::sym_warn(),
                criteria.len()
            );
        } else {
            eprintln!(
                "  {} {} evidence items for {} criteria ({} unevidenced)",
                crate::color::sym_warn(),
                evidence.len(),
                criteria.len(),
                unproven.len()
            );
        }
        for &i in &unproven {
            eprintln!("    {}. {}", i + 1, criteria[i]);
        }
    }

    // Dry-run: show what would happen

    let mut file = t.file.clone();

    file.set_status(Status::Done);

    let resolution = note.unwrap_or("TBD");
    let spike_branch = crate::git::current_branch(&ctx.repo)
        .ok()
        .filter(|b| b.starts_with("spike/"));

    let mut full_resolution = resolution.to_string();
    if !unmet.is_empty() {
        full_resolution.push_str(&format!(
            "\n\n{}{}",
            core::FORCED_CLOSE_PREFIX,
            unmet.join("; ")
        ));
    }
    if !criteria.is_empty() && (evidence_map.is_some() || policy != EvidencePolicy::Disabled) {
        full_resolution.push_str("\n\n### Verification");
        for (i, criterion) in criteria.iter().enumerate() {
            let line = match evidence_map.as_ref().map(|items| items[i].as_str()) {
                Some(proof) if !proof.is_empty() => format!("✓ {criterion} — \"{proof}\""),
                _ => format!("{} {criterion} — no evidence", core::UNPROVEN_MARK),
            };
            full_resolution.push_str(&format!("\n{}. {line}", i + 1));
        }
    }

    let full_resolution =
        if let Some((receipt, head)) = crate::features::check(&ctx.repo, &t.id, &t.title)? {
            ctx.feature_head
                .set(head)
                .expect("one close per invocation");
            format!("{full_resolution}\n\n{receipt}")
        } else {
            full_resolution
        };
    file.append_resolution(&chrono_date(), &full_resolution, spike_branch.as_deref());

    let after_stats = if check_all {
        file.check_acs(AcSelection::All)
    } else if !ac_indices.is_empty() {
        file.check_acs(AcSelection::Indices(ac_indices))
    } else {
        file.ac_stats()
    };

    let plan = super::sync_plan::update_status(&ctx.repo, &t.id, Status::Done)?;
    let plan_changed = plan.is_some();
    crate::effects::replace_together(plan.into_iter().chain([file.write_effect()]).collect())?;

    let rel_path = ctx.rel_path(&file.path);
    let mut paths = vec![rel_path.as_str()];
    if plan_changed {
        paths.push("docs/plan.md");
    }
    ctx.publish(
        &paths,
        &format!("chore(tickets): close {}", id),
        None,
        Some((crate::lifecycle::Event::Close, id)),
    )?;

    if is_dry_run() {
        if is_quiet_json() {
            print_quiet_json_success(&format!("would close {}", t.id));
            return Ok(0);
        }
        println!(
            "Would close {} {} (→ done)",
            t.id,
            slug_from_filename(&t.path)
        );
        if let Some(n) = note {
            println!("  Resolution: {}", n);
        }
        if evidence_map.is_some() {
            println!(
                "  Verification: {} of {} criteria with evidence",
                criteria.len() - unproven.len(),
                criteria.len()
            );
        }
        // Compute what would be unblocked
        let mut corpus_clone = ctx.corpus.clone();
        if let Some(ticket) = corpus_clone.iter_mut().find(|x| x.id == t.id) {
            ticket.status = Status::Done;
        }
        let unblocked: Vec<_> = core::frontier(&corpus_clone)
            .into_iter()
            .filter(|x| !core::frontier(&ctx.corpus).iter().any(|f| f.id == x.id))
            .collect();
        if !unblocked.is_empty() {
            let items: Vec<String> = unblocked
                .iter()
                .map(|x| format!("{} {}", x.id, x.title))
                .collect();
            println!("  Would unblock: {}", items.join(", "));
        }
        super::common::print_publication_preview(ctx.upstream.is_some());
        return Ok(0);
    }

    if is_quiet() {
        if is_json_output() {
            let verb = if note.is_some() {
                "Resolution written"
            } else {
                "Resolution stub appended"
            };
            print_success("closed", &t.id, &slug_from_filename(&file.path), verb);
        }
    } else {
        let verb = if note.is_some() {
            "Resolution written"
        } else {
            "Resolution stub appended"
        };
        print_success("closed", &t.id, &slug_from_filename(&file.path), verb);
        if after_stats.total > 0 {
            println!(
                "  acceptance criteria: {}/{} checked{}",
                after_stats.checked,
                after_stats.total,
                if after_stats.unchecked > 0 {
                    format!(
                        " {} {} unchecked",
                        crate::color::sym_warn(),
                        after_stats.unchecked
                    )
                } else {
                    format!(" {}", crate::color::sym_ok())
                }
            );
        }

        let pre_frontier: std::collections::HashSet<String> = core::frontier(&ctx.corpus)
            .iter()
            .map(|t| t.id.clone())
            .collect();
        match core::load_corpus(&ctx.tickets_dir) {
            Ok(new_corpus) => {
                let post_frontier: Vec<&core::Ticket> = core::frontier(&new_corpus)
                    .into_iter()
                    .filter(|t| !pre_frontier.contains(&t.id))
                    .collect();
                if !post_frontier.is_empty() {
                    let items: Vec<String> = post_frontier
                        .iter()
                        .map(|t| format!("{} {}", t.id, t.title))
                        .collect();
                    println!(
                        "  {} unblocked: {}",
                        crate::color::sym_arrow(),
                        items.join(", ")
                    );
                }
            }
            Err(e) => {
                eprintln!(
                    "  {} could not compute unblocked tickets: {}",
                    crate::color::sym_warn(),
                    e
                );
            }
        }
    }

    Ok(0)
}

/// Pure-Rust ISO 8601 date (YYYY-MM-DD) without external dependencies.
pub(crate) fn chrono_date() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;

    utc_date(secs)
}

pub(crate) fn utc_date(secs: i64) -> String {
    let days = secs.div_euclid(86400) as i32;
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i32) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    format!("{:04}-{:02}-{:02}", y, m, d)
}

/// Parse evidence strings into a vector indexed by criterion position.
/// Supports positional (fills in order) and named (`N=text`, 1-based index).
fn parse_evidence(evidence: &[String], criteria_count: usize) -> Result<Vec<String>> {
    let mut result: Vec<Option<String>> = vec![None; criteria_count];
    let mut positional_idx = 0;

    for item in evidence {
        // Check for named format: starts with digit(s) followed by '='
        if let Some(eq_pos) = item.find('=') {
            let prefix = &item[..eq_pos];
            if let Ok(n) = prefix.parse::<usize>() {
                if n == 0 || n > criteria_count {
                    domain_bail!(
                        GateFailed,
                        "--evidence {}={}: criterion {} does not exist (ticket has {})",
                        n,
                        &item[eq_pos + 1..],
                        n,
                        criteria_count
                    );
                }
                if result[n - 1].is_some() {
                    domain_bail!(
                        GateFailed,
                        "--evidence: criterion {} has duplicate evidence (index {} used twice)",
                        n,
                        n
                    );
                }
                result[n - 1] = Some(item[eq_pos + 1..].to_string());
                continue;
            }
        }
        // Positional: assign to next unfilled slot
        while positional_idx < criteria_count && result[positional_idx].is_some() {
            positional_idx += 1;
        }
        if positional_idx >= criteria_count {
            domain_bail!(
                GateFailed,
                "--evidence: more evidence items than validation criteria ({})",
                criteria_count
            );
        }
        result[positional_idx] = Some(item.clone());
        positional_idx += 1;
    }

    Ok(result
        .into_iter()
        .map(|opt| opt.unwrap_or_default())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::parse_evidence;
    use crate::{DomainError, ErrorKind};

    fn ev(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    /// Downcast an error to DomainError for inspecting kind/message/hint.
    fn as_domain(err: anyhow::Error) -> DomainError {
        // DomainError isn't Clone; rebuild the fields we assert on.
        let de = err
            .downcast_ref::<DomainError>()
            .expect("expected a DomainError");
        DomainError {
            kind: de.kind,
            message: de.message.clone(),
            hint: de.hint.clone(),
        }
    }

    #[test]
    fn positional_fills_in_order() {
        let got = parse_evidence(&ev(&["a", "b", "c"]), 3).unwrap();
        assert_eq!(got, vec!["a", "b", "c"]);
    }

    #[test]
    fn named_index_targets_specific_slot() {
        let got = parse_evidence(&ev(&["2=b", "1=a", "3=c"]), 3).unwrap();
        assert_eq!(got, vec!["a", "b", "c"]);
    }

    #[test]
    fn positional_and_named_interleave() {
        // Named writes slot 2; positional items fill the remaining slots (1 then 3),
        // skipping the already-filled slot 2. This is the edge the research flagged.
        let got = parse_evidence(&ev(&["2=B", "A", "C"]), 3).unwrap();
        assert_eq!(got, vec!["A", "B", "C"]);
    }

    #[test]
    fn named_out_of_range_is_gate_failed() {
        let err = parse_evidence(&ev(&["4=x"]), 3).unwrap_err();
        let de = as_domain(err);
        assert_eq!(de.kind, ErrorKind::GateFailed);
        assert!(de.message.contains("does not exist"), "{}", de.message);
    }

    #[test]
    fn named_index_zero_is_rejected() {
        let err = parse_evidence(&ev(&["0=x"]), 3).unwrap_err();
        assert_eq!(as_domain(err).kind, ErrorKind::GateFailed);
    }

    #[test]
    fn duplicate_named_index_is_rejected() {
        let err = parse_evidence(&ev(&["1=a", "1=b"]), 2).unwrap_err();
        let de = as_domain(err);
        assert_eq!(de.kind, ErrorKind::GateFailed);
        assert!(de.message.contains("duplicate"), "{}", de.message);
    }

    #[test]
    fn positional_then_named_collision_is_duplicate() {
        // Positional fills slot 1, then a named 1= targets the same slot → duplicate.
        let err = parse_evidence(&ev(&["a", "1=b"]), 2).unwrap_err();
        assert!(as_domain(err).message.contains("duplicate"));
    }

    #[test]
    fn more_evidence_than_criteria_overflows() {
        let err = parse_evidence(&ev(&["a", "b", "c"]), 2).unwrap_err();
        let de = as_domain(err);
        assert_eq!(de.kind, ErrorKind::GateFailed);
        assert!(de.message.contains("more evidence items"), "{}", de.message);
    }

    #[test]
    fn partial_evidence_preserves_missing_slots_for_severity_gate() {
        let got = parse_evidence(&ev(&["a"]), 3).unwrap();
        assert_eq!(got, vec!["a", "", ""]);
    }

    #[test]
    fn partial_named_evidence_preserves_missing_slots_for_severity_gate() {
        let got = parse_evidence(&ev(&["1=only"]), 2).unwrap();
        assert_eq!(got, vec!["only", ""]);
    }

    #[test]
    fn exact_fill_succeeds() {
        let got = parse_evidence(&ev(&["x", "y"]), 2).unwrap();
        assert_eq!(got, vec!["x", "y"]);
    }
}
