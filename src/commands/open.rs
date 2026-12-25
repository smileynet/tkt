//! `tkt open` — open the first web link in a ticket.

use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use anyhow::Result;
use regex::Regex;
use serde_json::json;

use crate::commands::common::{is_dry_run, is_json_output, is_quiet, tickets_dir};
use crate::core::{self, TicketFile};
use crate::{DomainError, ErrorKind};

// Control characters stay out: a ticket's text reaches the terminal and the launcher.
static RE_URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bhttps?://[^\s\p{Cc}\p{Cf}<>"'`|\\\[\]{}]+"#).unwrap());

/// Web links in body order, without the punctuation that ends a sentence or Markdown link.
fn urls(body: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for link in RE_URL.find_iter(body) {
        let mut url = link.as_str();
        while let Some(last) = url.chars().last() {
            let unopened = last == ')' && url.matches(')').count() > url.matches('(').count();
            if !unopened && !".,;:!?*".contains(last) {
                break;
            }
            url = &url[..url.len() - last.len_utf8()];
        }
        let has_host = url
            .split_once("://")
            .is_some_and(|(_, rest)| rest.starts_with(|c: char| c.is_alphanumeric()));
        if has_host && !found.contains(&url) {
            found.push(url);
        }
    }
    found
}

/// No shell on any platform: `cmd /c start` would run whatever follows an `&` in the link.
fn launcher(os: &str) -> (&'static str, &'static [&'static str]) {
    match os {
        "windows" => ("rundll32.exe", &["url.dll,FileProtocolHandler"]),
        "macos" => ("open", &[]),
        _ => ("xdg-open", &[]),
    }
}

fn launch(url: &str) -> Result<()> {
    let (program, args) = launcher(std::env::consts::OS);
    let failed = |reason: String| {
        DomainError::with_hint(
            ErrorKind::Io,
            format!("could not open {url}: {program} {reason}"),
            "open the link yourself; `tkt open ID --list` prints it".into(),
        )
    };
    let mut child = Command::new(program)
        .args(args)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| failed(format!("did not start: {error}")))?;
    // xdg-open can stay for as long as the browser runs, so only an early failure counts.
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        match child.try_wait()? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => return Err(failed(format!("failed ({status})")).into()),
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    Ok(())
}

pub fn run(id: &str, list: bool) -> Result<i32> {
    let corpus = core::load_corpus(&tickets_dir()?)?;
    let ticket = core::find_ticket(&corpus, id)?;
    let file = TicketFile::parse(&ticket.path)?;
    let urls = urls(&file.body);
    let Some(first) = urls.first() else {
        return Err(DomainError::new(
            ErrorKind::NotFound,
            format!("ticket {} has no http or https link", ticket.id),
        )
        .into());
    };
    let open = !list && !is_dry_run();
    if open {
        launch(first)?;
    }
    if is_json_output() {
        println!(
            "{}",
            json!({"id": ticket.id, "urls": urls, "opened": open.then_some(first), "dry_run": is_dry_run()})
        );
    } else if list {
        for (index, url) in urls.iter().enumerate() {
            if is_quiet() {
                println!("{url}");
            } else {
                println!("{}. {url}", index + 1);
            }
        }
    } else if !is_quiet() {
        println!("{} {first}", if open { "opened" } else { "would open" });
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_web_links_in_order_without_surrounding_punctuation() {
        let body = "See [the PR](https://example.com/pull/42), then <http://example.com/a?b=1&c=2>.\n\
            | https://example.com/wiki/Rust_(language) | HTTPS://EXAMPLE.COM/x! |\n\
            Again https://example.com/pull/42. **https://example.com/bold**\n\
            file:///etc/passwd javascript:alert(1) ftp://example.com https:// https://-x http://\u{1b}[31m";
        assert_eq!(
            urls(body),
            [
                "https://example.com/pull/42",
                "http://example.com/a?b=1&c=2",
                "https://example.com/wiki/Rust_(language)",
                "HTTPS://EXAMPLE.COM/x",
                "https://example.com/bold",
            ]
        );
    }

    #[test]
    fn every_platform_passes_the_link_as_one_argument_without_a_shell() {
        assert_eq!(
            launcher("windows"),
            ("rundll32.exe", &["url.dll,FileProtocolHandler"][..])
        );
        assert_eq!(launcher("macos"), ("open", &[][..]));
        assert_eq!(launcher("linux"), ("xdg-open", &[][..]));
    }
}
