//! What a stranger reads first must not point at nothing: the links of the README, the guide, the
//! notes for contributors and the changelog lead to files and headings that exist, and so do the
//! paths that they name.

use std::fs;
use std::path::{Path, PathBuf};

const DOCUMENTS: [&str; 4] = [
    "README.md",
    "CONTRIBUTING.md",
    "CHANGELOG.md",
    "docs/guide.md",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The anchor that GitHub gives a heading: lower case, spaces as dashes, no punctuation.
fn anchor(heading: &str) -> String {
    heading
        .trim_start_matches('#')
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

fn anchors(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with('#'))
        .map(anchor)
        .collect()
}

/// The targets of the Markdown links `[text](target)` of a text.
fn links(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        if let Some(end) = rest.find(')') {
            found.push(rest[..end].to_string());
        }
    }
    found
}

#[test]
fn every_link_leads_to_a_file_and_a_heading_that_exist() {
    let mut checked = 0;
    for document in DOCUMENTS {
        let path = root().join(document);
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{document}: {e}"));
        for link in links(&text) {
            if link.starts_with("http://") || link.starts_with("https://") {
                continue;
            }
            let (file, heading) = link.split_once('#').unwrap_or((&link, ""));
            let target = if file.is_empty() {
                path.clone()
            } else {
                path.parent().unwrap().join(file)
            };
            assert!(
                target.exists(),
                "{document}: the link {link} leads to no file"
            );
            if !heading.is_empty() {
                let there = anchors(&fs::read_to_string(&target).unwrap());
                assert!(
                    there.contains(&heading.to_string()),
                    "{document}: the link {link} leads to no heading; there are {there:?}"
                );
            }
            checked += 1;
        }
    }
    assert!(checked >= 8, "only {checked} links were found");
}

#[test]
fn every_path_of_the_repository_that_is_named_exists() {
    // A word in backticks that starts like a path of this repository.
    let starts = [
        "docs/",
        "scripts/",
        "crates/",
        "ui/src",
        ".github/",
        "about.toml",
    ];
    let mut checked = 0;
    for document in DOCUMENTS {
        let text = fs::read_to_string(root().join(document)).unwrap();
        for (i, word) in text.split('`').enumerate() {
            // Every second piece is inside backticks; a path has no space.
            if i % 2 == 0 || word.contains(char::is_whitespace) || word.contains('*') {
                continue;
            }
            if starts.iter().any(|start| word.starts_with(start)) {
                let path = root().join(word.trim_end_matches('/'));
                assert!(
                    path.exists(),
                    "{document} names `{word}`, which does not exist"
                );
                checked += 1;
            }
        }
    }
    assert!(checked >= 4, "only {checked} paths were found");
}

#[test]
fn the_anchor_of_a_heading_is_made_as_github_makes_it() {
    assert_eq!(
        anchor("## The rights on the port"),
        "the-rights-on-the-port"
    );
    assert_eq!(anchor("# Rezik: the guide"), "rezik-the-guide");
    assert_eq!(
        anchor("### 0.1.0, not released yet"),
        "010-not-released-yet"
    );
}
