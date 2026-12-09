//! Renders the stat cards as standalone SVG strings.

use crate::github::Stats;

pub struct Theme {
    pub name: &'static str,
    text: &'static str,
    muted: &'static str,
    grid: &'static str,
    accent_from: &'static str,
    accent_to: &'static str,
}

pub const THEMES: [Theme; 2] = [
    Theme { name: "light", text: "#1f2328", muted: "#59636e", grid: "#d1d9e0", accent_from: "#7c3aed", accent_to: "#0d9f6e" },
    Theme { name: "dark", text: "#e6edf3", muted: "#9198a1", grid: "#30363d", accent_from: "#9945ff", accent_to: "#14f195" },
];

const FONT: &str = "-apple-system, BlinkMacSystemFont, 'Segoe UI', 'Noto Sans', Helvetica, Arial, sans-serif";

fn open(w: u32, h: u32, title: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{FONT}" role="img"><title>{title}</title>"#
    )
}

fn gradients(t: &Theme) -> String {
    format!(
        r#"<defs><linearGradient id="line" x1="0" x2="1"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient><linearGradient id="area" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="{a}" stop-opacity="0.28"/><stop offset="1" stop-color="{a}" stop-opacity="0"/></linearGradient></defs>"#,
        a = t.accent_from,
        b = t.accent_to
    )
}

pub fn stats_card(s: &Stats, t: &Theme) -> String {
    let rows = [
        ("Contributions (last year)", s.contributions),
        ("Commits (last year)", s.commits),
        ("Pull requests", s.pull_requests),
        ("Merged pull requests", s.merged_pull_requests),
        ("Repositories contributed to", s.contributed_to),
        ("Stars earned", s.stars),
    ];
    let mut out = open(420, 180, "GitHub stats");
    out += &gradients(t);
    out += &format!(r#"<text x="20" y="30" font-size="15" font-weight="600" fill="{}">GitHub stats</text>"#, t.text);
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = 62 + i as u32 * 21;
        out += &format!(
            r#"<rect x="20" y="{}" width="6" height="6" rx="1.5" fill="url(#line)"/><text x="34" y="{y}" font-size="13" fill="{}">{label}</text><text x="400" y="{y}" font-size="13" font-weight="600" text-anchor="end" fill="{}">{}</text>"#,
            y - 8,
            t.muted,
            t.text,
            num(*value)
        );
    }
    out + "</svg>"
}

pub fn languages_card(langs: &[(String, String, u64)], t: &Theme) -> String {
    let total: u64 = langs.iter().map(|l| l.2).sum::<u64>().max(1);
    let mut out = open(420, 180, "Top languages");
    out += &format!(
        r#"<text x="20" y="30" font-size="15" font-weight="600" fill="{}">Top languages</text><clipPath id="bar"><rect x="20" y="48" width="380" height="8" rx="4"/></clipPath><g clip-path="url(#bar)">"#,
        t.text
    );
    let mut x = 20.0;
    for (_, color, size) in langs {
        let w = 380.0 * *size as f64 / total as f64;
        out += &format!(r#"<rect x="{x:.2}" y="48" width="{w:.2}" height="8" fill="{color}"/>"#);
        x += w;
    }
    out += "</g>";
    for (i, (name, color, size)) in langs.iter().enumerate() {
        let (cx, y) = (20 + (i as u32 % 2) * 200, 92 + (i as u32 / 2) * 28);
        let pct = 100.0 * *size as f64 / total as f64;
        out += &format!(
            r#"<circle cx="{}" cy="{}" r="5" fill="{color}"/><text x="{}" y="{y}" font-size="13" fill="{}">{}</text><text x="{}" y="{y}" font-size="13" text-anchor="end" fill="{}">{pct:.1}%</text>"#,
            cx + 5,
            y - 4,
            cx + 16,
            t.text,
            escape(name),
            cx + 180,
            t.muted
        );
    }
    out + "</svg>"
}

pub fn activity_card(days: &[(String, u32)], t: &Theme) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (x0, x1, y0, y1) = (50.0, 830.0, 60.0, 200.0);

    // The calendar starts on a Sunday, so chunks of 7 are calendar weeks.
    let weeks: Vec<(&str, u32)> = days.chunks(7).map(|w| (w[0].0.as_str(), w.iter().map(|d| d.1).sum())).collect();
    let max = weeks.iter().map(|w| w.1).max().unwrap_or(0);
    let ymax = (max.div_ceil(10) * 10).max(10);
    let px = |i: usize| x0 + (x1 - x0) * i as f64 / (weeks.len().max(2) - 1) as f64;
    let py = |v: u32| y1 - (y1 - y0) * v as f64 / ymax as f64;

    let total: u32 = days.iter().map(|d| d.1).sum();
    let (current, longest) = streaks(days);

    let mut out = open(850, 240, "Contributions over the last 12 months");
    out += &gradients(t);
    out += &format!(
        r#"<text x="20" y="30" font-size="15" font-weight="600" fill="{}">Contributions</text><text x="830" y="30" font-size="13" text-anchor="end" fill="{}">{} in the last year · current streak {current}d · longest streak {longest}d</text>"#,
        t.text,
        t.muted,
        num(total)
    );
    for v in [0, ymax / 2, ymax] {
        let y = py(v);
        out += &format!(
            r#"<line x1="{x0}" x2="{x1}" y1="{y:.1}" y2="{y:.1}" stroke="{}" stroke-dasharray="3 4"/><text x="40" y="{:.1}" font-size="11" text-anchor="end" fill="{}">{v}</text>"#,
            t.grid,
            y + 4.0,
            t.muted
        );
    }

    let points: Vec<String> = weeks.iter().enumerate().map(|(i, w)| format!("{:.1},{:.1}", px(i), py(w.1))).collect();
    let line = points.join(" L");
    out += &format!(
        r#"<path d="M{x0},{y1} L{line} L{x1},{y1} Z" fill="url(#area)"/><path d="M{line}" fill="none" stroke="url(#line)" stroke-width="2.5" stroke-linejoin="round" stroke-linecap="round"/>"#
    );
    if let Some(last) = weeks.last() {
        out += &format!(r#"<circle cx="{x1}" cy="{:.1}" r="4" fill="{}"/>"#, py(last.1), t.accent_to);
    }

    // Month labels where a week starts in a new month, skipping ones that would overlap.
    let mut last_x = f64::MIN;
    for i in 1..weeks.len() {
        let month = &weeks[i].0[5..7];
        if month != &weeks[i - 1].0[5..7] && px(i) - last_x > 40.0 {
            let m: usize = month.parse().unwrap_or(1);
            out += &format!(r#"<text x="{:.1}" y="222" font-size="11" text-anchor="middle" fill="{}">{}</text>"#, px(i), t.muted, MONTHS[m - 1]);
            last_x = px(i);
        }
    }
    out + "</svg>"
}

/// (current, longest) streak in days. Today counts only once it has a contribution.
fn streaks(days: &[(String, u32)]) -> (u32, u32) {
    let (mut run, mut longest) = (0, 0);
    for d in days {
        run = if d.1 > 0 { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let today_empty = days.last().is_some_and(|d| d.1 == 0);
    let current = days.iter().rev().skip(today_empty as usize).take_while(|d| d.1 > 0).count() as u32;
    (current, longest)
}

fn num(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
