//! Generates the SVG stat cards shown in the profile README.
//!
//! Usage: GITHUB_TOKEN=... [EXCLUDED_REPOS=...] cargo run --release -- [output_dir]
//!
//! EXCLUDED_REPOS (kept in a secret) lists repositories left out of the language
//! breakdown, separated by commas or newlines: "name" for an own repository,
//! "owner/name" for an organization's, "owner/*" for a whole organization.

mod github;
mod svg;

use std::{env, fs, path::Path};

const LOGIN: &str = "Juiiceee";
/// Languages hidden from the breakdown.
const HIDDEN_LANGUAGES: &[&str] = &["Makefile", "Shell", "JavaScript", "MDX", "CSS"];
const LANGUAGE_COUNT: usize = 6;

fn main() -> github::Result<()> {
    let fallback_token = env::var("GITHUB_TOKEN").map_err(|_| "GITHUB_TOKEN is not set")?;
    let token = env::var("STATS_TOKEN")
        .ok()
        .filter(|token| !token.is_empty())
        .unwrap_or_else(|| fallback_token.clone());
    let out_dir = env::args().nth(1).unwrap_or_else(|| "stats".into());
    fs::create_dir_all(&out_dir)?;

    let excluded: Vec<String> = env::var("EXCLUDED_REPOS")
        .unwrap_or_default()
        .split([',', '\n'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let mut stats = github::fetch_with_fallback(&token, &fallback_token, LOGIN, &excluded)?;
    stats.languages.retain(|l| !HIDDEN_LANGUAGES.iter().any(|h| h.eq_ignore_ascii_case(&l.0)));
    stats.languages.truncate(LANGUAGE_COUNT);

    for theme in &svg::THEMES {
        let write = |card: &str, svg: String| fs::write(Path::new(&out_dir).join(format!("{card}-{}.svg", theme.name)), svg);
        write("stats", svg::stats_card(&stats, theme))?;
        write("languages", svg::languages_card(&stats.languages, theme))?;
        write("activity", svg::activity_card(&stats.days, theme))?;
    }
    println!("Cards written to {out_dir}/");
    Ok(())
}
