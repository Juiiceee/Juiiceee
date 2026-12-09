//! Generates the SVG stat cards shown in the profile README.
//!
//! Usage: GITHUB_TOKEN=... cargo run --release -- [output_dir]

mod github;
mod svg;

use std::{env, fs, path::Path};

const LOGIN: &str = "Juiiceee";
/// Repositories left out of the language breakdown.
const EXCLUDED_REPOS: &[&str] = &["github-readme-stats", "Site-web-Louisbehr.com"];
/// Languages hidden from the breakdown.
const HIDDEN_LANGUAGES: &[&str] = &["Makefile", "Shell", "JavaScript", "Swift", "CSS"];
const LANGUAGE_COUNT: usize = 6;

fn main() -> github::Result<()> {
    let token = env::var("GITHUB_TOKEN").map_err(|_| "GITHUB_TOKEN is not set")?;
    let out_dir = env::args().nth(1).unwrap_or_else(|| "stats".into());
    fs::create_dir_all(&out_dir)?;

    let mut stats = github::fetch(&token, LOGIN, EXCLUDED_REPOS)?;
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
