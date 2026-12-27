//! Structured criteria use the existing validation and checklist formats.
use super::{ac_transfer, ticket, validate, TicketFile};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Criterion {
    id: String,
    text: String,
}

fn ids(file: &TicketFile) -> Result<Vec<String>> {
    let ids: Vec<String> = serde_json::from_str(file.get("criterion_ids").unwrap_or("[]"))?;
    let mut seen = BTreeSet::new();
    for id in &ids {
        validate::validate_slug(id).map_err(anyhow::Error::msg)?;
        ensure!(seen.insert(id), "Duplicate criterion ID");
    }
    Ok(ids)
}

pub fn check(file: &TicketFile) -> Result<()> {
    if file.get("criterion_ids").is_none() {
        return Ok(());
    }
    let keys = ids(file)?;
    let checks = ac_transfer::criteria(file);
    let validation =
        ticket::parse_validation_criteria(file.get("validation_criteria").unwrap_or(""));
    ensure!(
        !keys.is_empty()
            && keys.len() == checks.len()
            && checks
                .iter()
                .map(|c| c.text)
                .eq(validation.iter().map(String::as_str))
            && checks.iter().all(|c| c.state != ">"),
        "Managed criteria diverge. Use batch --input to edit criteria together"
    );
    Ok(())
}

pub fn apply(file: &mut TicketFile, rows: &[Criterion]) -> Result<()> {
    ensure!(!rows.is_empty(), "Expected at least one criterion");
    check(file)?;
    let keys = ids(file)?;
    let checks = ac_transfer::criteria(file);
    let validation =
        ticket::parse_validation_criteria(file.get("validation_criteria").unwrap_or(""));
    let texts: Vec<_> = rows.iter().map(|r| r.text.as_str()).collect();
    let new_keys: Vec<_> = rows.iter().map(|r| r.id.as_str()).collect();
    for text in &texts {
        validate::validate_free_text(text, "criterion", 4096).map_err(anyhow::Error::msg)?;
        ensure!(
            !text.is_empty() && text.trim() == *text && !text.contains("<!-- tkt-"),
            "Expected a plain, nonempty criterion"
        );
    }
    let range = super::ac_section_range(&file.body);
    if let Some(r) = range.as_ref() {
        ensure!(
            file.body[r.clone()]
                .lines()
                .filter(|s| !s.trim().is_empty())
                .count()
                == checks.len()
                && checks
                    .iter()
                    .all(|c| c.state != ">" && !c.text.contains("<!-- tkt-")),
            "Cannot replace prose or transfers in the checklist"
        );
    }
    let prior: Vec<_> = if keys.is_empty() {
        ensure!(
            (validation.is_empty() || validation == texts)
                && (checks.is_empty() || checks.iter().map(|c| c.text).eq(texts.iter().copied())),
            "Legacy criteria differ. Reconcile before migration"
        );
        new_keys.clone()
    } else {
        keys.iter().map(String::as_str).collect()
    };
    let mut lines = String::new();
    for (key, c) in prior.iter().zip(&checks) {
        ensure!(
            c.state == " " || new_keys.contains(key),
            "Cannot remove a checked criterion"
        );
    }
    for row in rows {
        let checked = prior
            .iter()
            .zip(&checks)
            .any(|(key, c)| *key == row.id && c.text == row.text && c.state != " ");
        lines.push_str(&format!(
            "- [{}] {}\n",
            if checked { "x" } else { " " },
            row.text
        ));
    }
    if let Some(r) = range {
        file.body.replace_range(r, &format!("\n{lines}\n"));
    } else {
        let at =
            super::note_suffix(&file.body).map_or(file.body.len(), |s| file.body.len() - s.len());
        file.body
            .insert_str(at, &format!("\n## Acceptance criteria\n\n{lines}\n"));
    }
    file.set_validation_criteria(&texts);
    file.set_field("criterion_ids", &serde_json::to_string(&new_keys)?);
    check(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_checks_both_views_and_reorders_by_id() {
        let mut f=TicketFile::parse_str("---\nid: \"01\"\ntitle: Test\nstatus: open\nblocked_by: []\nvalidation_criteria: [\"A\", \"B\"]\n---\n## Acceptance criteria\n\n- [x] A\n- [ ] B\n\n## Notes\n\nKeep me.\n",std::path::Path::new("01-x.md")).unwrap();
        let mut rows: Vec<Criterion> =
            serde_json::from_str(r#"[{"id":"one","text":"A"},{"id":"two","text":"B"}]"#).unwrap();
        let mut wrong = f.clone();
        wrong.body = wrong.body.replace("] A", "] Other");
        assert!(apply(&mut wrong, &rows).is_err());
        apply(&mut f, &rows).unwrap();
        rows.reverse();
        apply(&mut f, &rows).unwrap();
        assert!(f.body.contains("- [ ] B\n- [x] A"));
        rows[1].text = "Changed".into();
        apply(&mut f, &rows).unwrap();
        assert!(f.body.contains("- [ ] Changed"));
        assert!(f.body.ends_with("Keep me.\n"));
        check(&TicketFile::parse_str(&f.serialize(), &f.path).unwrap()).unwrap();
    }
}
