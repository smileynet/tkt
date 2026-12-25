//! Pure audit rules — each function takes a corpus (and optionally an injectable
//! dependency) and returns `Vec<Finding>`. No I/O, no git, no filesystem.

use std::path::Path;

use crate::core::{self, Status, Ticket};
use crate::findings::Finding;

/// Check resolution quality on done tickets:
/// - Missing `## Resolution` section entirely
/// - Resolution is empty or still "TBD"
///
/// `resolution_baseline_id` is the ADR 0003 grandfather cutoff: done tickets whose
/// numeric ID is below it are exempt from both resolution-quality rules (the
/// pre-protocol corpus whose evidence cannot be honestly reconstructed). `None`
/// disables the exemption. The cutoff never affects any other rule.
pub fn check_resolution_quality(
    corpus: &[Ticket],
    resolution_baseline_id: Option<u64>,
) -> Vec<Finding> {
    let mut findings = Vec::new();

    for t in corpus.iter().filter(|t| t.status == Status::Done) {
        // Grandfather pre-protocol tickets below the cutoff (ADR 0003).
        if let Some(cutoff) = resolution_baseline_id {
            if t.id.parse::<u64>().is_ok_and(|id| id < cutoff) {
                continue;
            }
        }

        let fname = filename(t);

        let Some(range) = core::resolution_section_range(&t.body) else {
            findings.push(Finding {
                file: fname,
                rule: "missing-resolution".into(),
                message: "done ticket has no Resolution section".into(),
                severity: "warning".into(),
            });
            continue;
        };

        let content = t.body[range].trim();
        let has_content = !content.is_empty() && content != "TBD";

        if !has_content {
            findings.push(Finding {
                file: fname,
                rule: "tbd-resolution".into(),
                message: "resolution is empty or still TBD".into(),
                severity: "warning".into(),
            });
        }
    }

    findings
}

/// Check AC completeness on done tickets:
/// - All AC boxes unchecked (none checked) on a done ticket
pub fn check_ac_completeness(corpus: &[Ticket]) -> Vec<Finding> {
    let mut findings = Vec::new();

    for t in corpus.iter().filter(|t| t.status == Status::Done) {
        let stats = t.file.ac_stats();
        if stats.unchecked > 0 && stats.checked == 0 {
            findings.push(Finding {
                file: filename(t),
                rule: "all-acs-unchecked-on-done".into(),
                message: format!("{} unchecked box(es), none checked", stats.unchecked),
                severity: "warning".into(),
            });
        }
    }

    findings
}

/// Check for stale WIP tickets — in_progress for more than 7 days.
///
/// `last_commit_ts` is an injectable function that returns the unix timestamp
/// of the last commit touching a given path, or `None` if unavailable.
pub fn check_stale_wip(
    corpus: &[Ticket],
    now: u64,
    last_commit_ts: impl Fn(&Path) -> Option<u64>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let threshold = 7 * 24 * 60 * 60; // 7 days

    for t in corpus.iter().filter(|t| t.status == Status::InProgress) {
        if let Some(ts) = last_commit_ts(&t.path) {
            if now > ts && (now - ts) > threshold {
                let days = (now - ts) / (24 * 60 * 60);
                findings.push(Finding {
                    file: filename(t),
                    rule: "stale-wip".into(),
                    message: format!("in_progress for {} days (last commit)", days),
                    severity: "info".into(),
                });
            }
        }
    }

    findings
}

/// Check frontier health — high-priority tickets still open on the frontier.
pub fn check_frontier_health(corpus: &[Ticket]) -> Vec<Finding> {
    let mut findings = Vec::new();

    let frontier_ids: std::collections::HashSet<&str> = core::frontier(corpus)
        .iter()
        .map(|t| t.id.as_str())
        .collect();

    for t in corpus {
        if t.status == Status::Open && t.is_high_priority() && frontier_ids.contains(t.id.as_str())
        {
            findings.push(Finding {
                file: filename(t),
                rule: "high-priority-open".into(),
                message: "high-priority ticket still open".into(),
                severity: "info".into(),
            });
        }
    }

    findings
}

/// Flag done tickets closed with validation criteria nobody proved.
pub fn check_validation_evidence(corpus: &[Ticket]) -> Vec<Finding> {
    let mut findings = Vec::new();

    for t in corpus.iter().filter(|t| t.status == Status::Done) {
        if t.validation_criteria.is_empty() {
            continue;
        }
        let has_verification = t.body.contains("### Verification") && t.body.contains("✓");
        let unproven: Vec<&str> = resolution(t)
            .lines()
            .filter(|line| {
                let numbered = line
                    .split_once(". ")
                    .filter(|(n, _)| n.parse::<u32>().is_ok());
                // Closes before 0.6.0 ticked the criterion and wrote "(no evidence)".
                numbered.is_some_and(|(_, rest)| {
                    rest.starts_with(core::UNPROVEN_MARK) || rest.ends_with("— \"(no evidence)\"")
                })
            })
            .filter_map(|line| line.split_once('.').map(|(number, _)| number))
            .collect();

        let (rule, message) = if !has_verification {
            (
                "low-evidence-closure",
                format!(
                    "{} validation criteria defined but no evidence recorded",
                    t.validation_criteria.len()
                ),
            )
        } else if !unproven.is_empty() {
            (
                "unproven-criteria",
                format!(
                    "closed without evidence for validation criteria {}",
                    unproven.join(", ")
                ),
            )
        } else {
            continue;
        };
        findings.push(Finding {
            file: filename(t),
            rule: rule.into(),
            message,
            severity: "warning".into(),
        });
    }

    findings
}

/// List closes that --force took past an unmet gate.
pub fn check_forced_closures(corpus: &[Ticket]) -> Vec<Finding> {
    corpus
        .iter()
        .filter(|t| t.status == Status::Done)
        .filter_map(|t| {
            let gates = resolution(t)
                .lines()
                .find_map(|line| line.strip_prefix(core::FORCED_CLOSE_PREFIX))?;
            Some(Finding {
                file: filename(t),
                rule: "forced-closure".into(),
                message: format!("closed with --force past: {gates}"),
                severity: "warning".into(),
            })
        })
        .collect()
}

fn resolution(t: &Ticket) -> &str {
    core::resolution_section_range(&t.body).map_or("", |range| &t.body[range])
}

/// Check that cancellation history includes one of the supported reasons and a note.
pub fn check_cancellation_quality(corpus: &[Ticket]) -> Vec<Finding> {
    corpus
        .iter()
        .filter(|ticket| ticket.status == Status::Cancelled)
        .filter_map(|ticket| {
            let record = core::cancellation_record(&ticket.body);
            let reason_valid = record
                .as_ref()
                .and_then(|record| record.reason.as_deref())
                .is_some_and(|reason| core::CANCELLATION_REASONS.contains(&reason));
            let note_present = record
                .as_ref()
                .and_then(|record| record.note.as_deref())
                .is_some_and(|note| !note.trim().is_empty());
            if reason_valid && note_present {
                None
            } else {
                Some(Finding {
                    file: filename(ticket),
                    rule: "cancellation-quality".into(),
                    message: "cancellation must carry a supported reason and a note".into(),
                    severity: "warning".into(),
                })
            }
        })
        .collect()
}

fn filename(t: &Ticket) -> String {
    t.path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

// --- Deep audit rules (--deep) ---
// Only PURELY MECHANICAL checks belong here. Judgment calls (evidence quality,
// resolution substance, force justification adequacy) belong to the companion
// skill (references/audit-quality.md) where agents can reason about context.

/// Check evidence count vs criteria count on done tickets.
/// Purely mechanical: if N criteria defined, there should be N evidence items.
pub fn check_evidence_count(corpus: &[Ticket]) -> Vec<Finding> {
    let mut findings = Vec::new();

    for t in corpus.iter().filter(|t| t.status == Status::Done) {
        if t.validation_criteria.is_empty() {
            continue;
        }

        // Look for evidence in the Verification section
        let evidence_lines: Vec<&str> = t
            .body
            .lines()
            .skip_while(|l| !l.contains("### Verification"))
            .skip(1)
            .take_while(|l| !l.starts_with("## ") && !l.starts_with("### "))
            .filter(|l| l.starts_with("- ") || l.starts_with("✓"))
            .collect();

        if !evidence_lines.is_empty() && evidence_lines.len() < t.validation_criteria.len() {
            findings.push(Finding {
                file: filename(t),
                rule: "evidence-count-mismatch".into(),
                message: format!(
                    "{} validation criteria but only {} evidence items",
                    t.validation_criteria.len(),
                    evidence_lines.len()
                ),
                severity: "warning".into(),
            });
        }
    }

    findings
}

/// Check for template-only tickets (closed with no real content added).
/// Purely mechanical: exact string match for placeholder text.
/// Skips tickets with migration/superseded resolutions (legitimate force-close pattern).
pub fn check_template_only(corpus: &[Ticket]) -> Vec<Finding> {
    let mut findings = Vec::new();

    for t in corpus.iter().filter(|t| t.status == Status::Done) {
        // Skip tickets with migration resolutions — template body is expected
        let resolution_lower = core::resolution_section_range(&t.body)
            .map(|range| t.body[range].to_lowercase())
            .unwrap_or_default();
        if resolution_lower.contains("migrated to")
            || resolution_lower.contains("superseded by")
            || resolution_lower.contains("moved to")
        {
            continue;
        }

        if crate::findings::has_completed_template_content(&t.body) {
            findings.push(Finding {
                file: filename(t),
                rule: "template-only-closure".into(),
                message: "closed with template placeholders still present".into(),
                severity: "warning".into(),
            });
        }
    }

    findings
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    // --- Resolution quality ---

    #[test]
    fn resolution_quality_missing_section() {
        let corpus = vec![done_ticket("01", "auth", "# Auth\n\nSome body text.\n")];
        let findings = check_resolution_quality(&corpus, None);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "missing-resolution");
    }

    #[test]
    fn resolution_quality_tbd() {
        let corpus = vec![done_ticket(
            "01",
            "auth",
            "# Auth\n\n## Resolution (2026-01-01)\n\nTBD\n",
        )];
        let findings = check_resolution_quality(&corpus, None);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "tbd-resolution");
    }

    #[test]
    fn resolution_quality_empty() {
        let corpus = vec![done_ticket(
            "01",
            "auth",
            "# Auth\n\n## Resolution (2026-01-01)\n\n",
        )];
        let findings = check_resolution_quality(&corpus, None);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "tbd-resolution");
    }

    #[test]
    fn resolution_quality_good() {
        let corpus = vec![done_ticket(
            "01",
            "auth",
            "# Auth\n\n## Resolution (2026-01-01)\n\nShipped JWT tokens.\n",
        )];
        let findings = check_resolution_quality(&corpus, None);
        assert!(findings.is_empty());
    }

    #[test]
    fn resolution_quality_skips_non_done() {
        let corpus = vec![open_ticket(
            "01",
            "auth",
            "# Auth\n\nNo resolution section.\n",
        )];
        let findings = check_resolution_quality(&corpus, None);
        assert!(findings.is_empty());
    }

    // --- Grandfather cutoff (ADR 0003) ---

    #[test]
    fn cutoff_exempts_below_missing_resolution() {
        // Pre-protocol done ticket (id 02) with no Resolution: exempt under cutoff 36.
        let corpus = vec![done_ticket("02", "legacy", "# Legacy\n\nNo resolution.\n")];
        let findings = check_resolution_quality(&corpus, Some(36));
        assert!(
            findings.is_empty(),
            "ticket below cutoff should be exempt from missing-resolution"
        );
    }

    #[test]
    fn cutoff_exempts_below_tbd_resolution() {
        // Cutoff exempts the tbd-resolution rule too, not just missing-resolution.
        let corpus = vec![done_ticket(
            "02",
            "legacy",
            "# Legacy\n\n## Resolution (2026-01-01)\n\nTBD\n",
        )];
        let findings = check_resolution_quality(&corpus, Some(36));
        assert!(
            findings.is_empty(),
            "ticket below cutoff should be exempt from tbd-resolution"
        );
    }

    #[test]
    fn cutoff_does_not_exempt_at_or_above() {
        // A post-cutoff done ticket (id == cutoff) with no Resolution still fires.
        let corpus = vec![done_ticket("36", "modern", "# Modern\n\nNo resolution.\n")];
        let findings = check_resolution_quality(&corpus, Some(36));
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "missing-resolution");
    }

    #[test]
    fn cutoff_post_cutoff_still_fires() {
        // Well above the cutoff: unambiguously still fires missing-resolution.
        let corpus = vec![done_ticket("200", "recent", "# Recent\n\nNo resolution.\n")];
        let findings = check_resolution_quality(&corpus, Some(36));
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "missing-resolution");
    }

    #[test]
    fn cutoff_none_disables_exemption() {
        // No cutoff configured: even a low-id pre-protocol ticket fires.
        let corpus = vec![done_ticket("02", "legacy", "# Legacy\n\nNo resolution.\n")];
        let findings = check_resolution_quality(&corpus, None);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "missing-resolution");
    }

    #[test]
    fn cutoff_does_not_affect_low_evidence_closure() {
        // The cutoff is specific to resolution-quality rules. low-evidence-closure
        // runs independently and must still fire for a sub-cutoff ticket.
        let content =
            "---\nid: \"02\"\ntitle: \"legacy\"\nstatus: done\nblocked_by: []\nvalidation_criteria:\n  - \"criterion one\"\n---\n\n# Legacy\n\n## Resolution (2026-01-01)\n\nShipped.\n";
        let corpus = vec![Ticket::parse_str(content, &PathBuf::from("02-legacy.md")).unwrap()];
        // Resolution-quality is clean (has content) AND below cutoff — no finding there.
        assert!(check_resolution_quality(&corpus, Some(36)).is_empty());
        // But low-evidence-closure fires regardless of the cutoff.
        let evidence = check_validation_evidence(&corpus);
        assert_eq!(evidence.len(), 1);
        assert_eq!(evidence[0].rule, "low-evidence-closure");
    }

    #[test]
    fn cutoff_does_not_affect_ac_completeness() {
        // AC-completeness runs independently of the resolution cutoff.
        let corpus = vec![done_ticket(
            "02",
            "legacy",
            "# Legacy\n\n## Acceptance criteria\n\n- [ ] First\n\n## Resolution (2026-01-01)\n\nShipped.\n",
        )];
        // Below cutoff: no resolution-quality finding.
        assert!(check_resolution_quality(&corpus, Some(36)).is_empty());
        // But AC-completeness still fires (all boxes unchecked on a done ticket).
        let ac = check_ac_completeness(&corpus);
        assert_eq!(ac.len(), 1);
        assert_eq!(ac[0].rule, "all-acs-unchecked-on-done");
    }

    // --- AC completeness ---

    #[test]
    fn ac_completeness_all_unchecked() {
        let corpus = vec![done_ticket(
            "01",
            "auth",
            "# Auth\n\n## Acceptance criteria\n\n- [ ] First\n- [ ] Second\n\n## Resolution (2026-01-01)\n\nDone\n",
        )];
        let findings = check_ac_completeness(&corpus);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "all-acs-unchecked-on-done");
        assert!(findings[0].message.contains("2 unchecked"));
    }

    #[test]
    fn ac_completeness_partially_checked_ok() {
        let corpus = vec![done_ticket(
            "01",
            "auth",
            "# Auth\n\n## Acceptance criteria\n\n- [x] First\n- [ ] Second\n\n## Resolution (2026-01-01)\n\nDone\n",
        )];
        let findings = check_ac_completeness(&corpus);
        assert!(findings.is_empty());
    }

    #[test]
    fn ac_completeness_no_ac_section_ok() {
        let corpus = vec![done_ticket(
            "01",
            "auth",
            "# Auth\n\n## Resolution (2026-01-01)\n\nDone\n",
        )];
        let findings = check_ac_completeness(&corpus);
        assert!(findings.is_empty());
    }

    // --- Stale WIP ---

    #[test]
    fn stale_wip_detected() {
        let corpus = vec![wip_ticket("01", "auth")];
        let now = 1_000_000;
        let eight_days_ago = now - 8 * 24 * 60 * 60;
        let findings = check_stale_wip(&corpus, now, |_| Some(eight_days_ago));
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "stale-wip");
        assert!(findings[0].message.contains("8 days"));
    }

    #[test]
    fn stale_wip_recent_ok() {
        let corpus = vec![wip_ticket("01", "auth")];
        let now = 1_000_000;
        let two_days_ago = now - 2 * 24 * 60 * 60;
        let findings = check_stale_wip(&corpus, now, |_| Some(two_days_ago));
        assert!(findings.is_empty());
    }

    #[test]
    fn stale_wip_no_timestamp_ok() {
        let corpus = vec![wip_ticket("01", "auth")];
        let findings = check_stale_wip(&corpus, 1_000_000, |_| None);
        assert!(findings.is_empty());
    }

    #[test]
    fn stale_wip_skips_non_wip() {
        let corpus = vec![open_ticket("01", "auth", "# Auth\n")];
        let old_ts = 0;
        let findings = check_stale_wip(&corpus, 1_000_000, |_| Some(old_ts));
        assert!(findings.is_empty());
    }

    // --- Frontier health ---

    #[test]
    fn frontier_health_high_priority_flagged() {
        let corpus = vec![open_ticket_with_priority("01", "auth", "high")];
        let findings = check_frontier_health(&corpus);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule, "high-priority-open");
    }

    #[test]
    fn frontier_health_medium_priority_ok() {
        let corpus = vec![open_ticket_with_priority("01", "auth", "medium")];
        let findings = check_frontier_health(&corpus);
        assert!(findings.is_empty());
    }

    #[test]
    fn frontier_health_blocked_high_not_flagged() {
        // High priority but blocked — not on frontier
        let corpus = vec![
            open_ticket("99", "blocker", "# Blocker\n"),
            blocked_high_ticket("01", "auth", "99"),
        ];
        let findings = check_frontier_health(&corpus);
        assert!(findings.is_empty());
    }

    // --- Test helpers ---

    fn done_ticket(id: &str, slug: &str, body: &str) -> Ticket {
        let content = format!(
            "---\nid: \"{}\"\ntitle: \"{}\"\nstatus: done\nblocked_by: []\n---\n{}",
            id, slug, body
        );
        Ticket::parse_str(&content, &PathBuf::from(format!("{}-{}.md", id, slug))).unwrap()
    }

    fn open_ticket(id: &str, slug: &str, body: &str) -> Ticket {
        let content = format!(
            "---\nid: \"{}\"\ntitle: \"{}\"\nstatus: open\nblocked_by: []\n---\n{}",
            id, slug, body
        );
        Ticket::parse_str(&content, &PathBuf::from(format!("{}-{}.md", id, slug))).unwrap()
    }

    fn wip_ticket(id: &str, slug: &str) -> Ticket {
        let content = format!(
            "---\nid: \"{}\"\ntitle: \"{}\"\nstatus: in_progress\nblocked_by: []\n---\n\n# {}\n",
            id, slug, slug
        );
        Ticket::parse_str(&content, &PathBuf::from(format!("{}-{}.md", id, slug))).unwrap()
    }

    fn open_ticket_with_priority(id: &str, slug: &str, priority: &str) -> Ticket {
        let content = format!(
            "---\nid: \"{}\"\ntitle: \"{}\"\nstatus: open\nblocked_by: []\npriority: {}\n---\n\n# {}\n",
            id, slug, priority, slug
        );
        Ticket::parse_str(&content, &PathBuf::from(format!("{}-{}.md", id, slug))).unwrap()
    }

    fn blocked_high_ticket(id: &str, slug: &str, blocked_by: &str) -> Ticket {
        let content = format!(
            "---\nid: \"{}\"\ntitle: \"{}\"\nstatus: open\nblocked_by: [\"{}\"]\npriority: high\n---\n\n# {}\n",
            id, slug, blocked_by, slug
        );
        Ticket::parse_str(&content, &PathBuf::from(format!("{}-{}.md", id, slug))).unwrap()
    }
}
