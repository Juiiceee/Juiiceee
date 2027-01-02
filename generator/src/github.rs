//! Minimal GitHub GraphQL client: fetches everything the cards need.

use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::collections::HashMap;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub struct Stats {
    pub contributions: u32,
    pub commits: u32,
    pub pull_requests: u32,
    pub merged_pull_requests: u32,
    pub contributed_to: u32,
    pub stars: u32,
    /// (date "YYYY-MM-DD", count) for the last ~12 months, oldest first.
    pub days: Vec<(String, u32)>,
    /// (name, color, bytes), largest first.
    pub languages: Vec<(String, String, u64)>,
}

pub fn fetch_with_fallback(
    token: &str,
    fallback_token: &str,
    login: &str,
    excluded: &[String],
) -> Result<Stats> {
    if token.is_empty() {
        eprintln!(
            "::warning::STATS_TOKEN is not configured; using GITHUB_TOKEN. Private repository stats may be unavailable."
        );
        return fetch(fallback_token, login, excluded);
    }

    match fetch(token, login, excluded) {
        Err(error) if token != fallback_token && is_unauthorized(&error) => {
            eprintln!(
                "::warning::STATS_TOKEN was rejected (HTTP 401); using GITHUB_TOKEN. Private repository stats may be unavailable."
            );
            fetch(fallback_token, login, excluded)
        }
        result => result,
    }
}

fn is_unauthorized(error: &Box<dyn std::error::Error>) -> bool {
    matches!(
        error.downcast_ref::<ureq::Error>(),
        Some(ureq::Error::Status(401, _))
    )
}

pub fn fetch(token: &str, login: &str, excluded: &[String]) -> Result<Stats> {
    let user: UserData = query(token, USER_QUERY, json!({ "login": login }))?;
    let u = user.user;
    let c = u.contributions_collection;

    let mut stars = 0;
    let mut langs: HashMap<String, (String, u64)> = HashMap::new();
    let mut cursor: Option<String> = None;
    loop {
        let page: RepoData = query(token, REPOS_QUERY, json!({ "login": login, "after": cursor }))?;
        let repos = page.user.repositories;
        for repo in repos.nodes {
            stars += repo.stargazer_count;
            if is_excluded(excluded, login, &repo.name_with_owner) {
                continue;
            }
            for edge in repo.languages.edges {
                let color = edge.node.color.unwrap_or_else(|| "#8b949e".into());
                langs.entry(edge.node.name).or_insert((color, 0)).1 += edge.size;
            }
        }
        if !repos.page_info.has_next_page {
            break;
        }
        cursor = repos.page_info.end_cursor;
    }

    // Organization repositories the user contributed to (stars there aren't theirs).
    let orgs: OrgRepoData = query(token, ORG_REPOS_QUERY, json!({ "login": login }))?;
    for repo in orgs.user.repositories_contributed_to.nodes {
        if is_excluded(excluded, login, &repo.name_with_owner) {
            continue;
        }
        for edge in repo.languages.edges {
            let color = edge.node.color.unwrap_or_else(|| "#8b949e".into());
            langs.entry(edge.node.name).or_insert((color, 0)).1 += edge.size;
        }
    }

    let mut languages: Vec<_> = langs.into_iter().map(|(n, (c, s))| (n, c, s)).collect();
    languages.sort_by(|a, b| b.2.cmp(&a.2));

    let days = c
        .contribution_calendar
        .weeks
        .into_iter()
        .flat_map(|w| w.contribution_days)
        .map(|d| (d.date, d.contribution_count))
        .collect();

    Ok(Stats {
        contributions: c.contribution_calendar.total_contributions,
        commits: c.total_commit_contributions + c.restricted_contributions_count,
        pull_requests: u.pull_requests.total_count,
        merged_pull_requests: u.merged_pull_requests.total_count,
        contributed_to: u.repositories_contributed_to.total_count,
        stars,
        days,
        languages,
    })
}

/// Entries: "name" (own repo), "owner/name", or "owner/*" (whole organization).
fn is_excluded(excluded: &[String], login: &str, name_with_owner: &str) -> bool {
    let (owner, name) = name_with_owner.split_once('/').unwrap_or(("", name_with_owner));
    excluded.iter().any(|e| match e.split_once('/') {
        Some((o, "*")) => o.eq_ignore_ascii_case(owner),
        Some(_) => e.eq_ignore_ascii_case(name_with_owner),
        None => owner.eq_ignore_ascii_case(login) && e.eq_ignore_ascii_case(name),
    })
}

fn query<T: DeserializeOwned>(token: &str, query: &str, variables: Value) -> Result<T> {
    let res: Value = ureq::post("https://api.github.com/graphql")
        .set("Authorization", &format!("bearer {token}"))
        .set("User-Agent", "profile-stats")
        .send_json(json!({ "query": query, "variables": variables }))?
        .into_json()?;
    if let Some(errors) = res.get("errors") {
        return Err(format!("GraphQL error: {errors}").into());
    }
    Ok(serde_json::from_value(res["data"].clone())?)
}

const USER_QUERY: &str = r#"
query($login: String!) {
  user(login: $login) {
    pullRequests { totalCount }
    mergedPullRequests: pullRequests(states: MERGED) { totalCount }
    repositoriesContributedTo(contributionTypes: [COMMIT, PULL_REQUEST, ISSUE, REPOSITORY]) { totalCount }
    contributionsCollection {
      totalCommitContributions
      restrictedContributionsCount
      contributionCalendar {
        totalContributions
        weeks { contributionDays { date contributionCount } }
      }
    }
  }
}"#;

const REPOS_QUERY: &str = r#"
query($login: String!, $after: String) {
  user(login: $login) {
    repositories(first: 100, after: $after, ownerAffiliations: OWNER, isFork: false) {
      pageInfo { hasNextPage endCursor }
      nodes {
        nameWithOwner
        stargazerCount
        languages(first: 20, orderBy: { field: SIZE, direction: DESC }) {
          edges { size node { name color } }
        }
      }
    }
  }
}"#;

const ORG_REPOS_QUERY: &str = r#"
query($login: String!) {
  user(login: $login) {
    repositoriesContributedTo(first: 100, includeUserRepositories: false, contributionTypes: [COMMIT, PULL_REQUEST, REPOSITORY]) {
      nodes {
        nameWithOwner
        languages(first: 20, orderBy: { field: SIZE, direction: DESC }) {
          edges { size node { name color } }
        }
      }
    }
  }
}"#;

// --- Response shapes ---

#[derive(Deserialize)]
struct OrgRepoData {
    user: OrgRepoUser,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OrgRepoUser {
    repositories_contributed_to: OrgRepos,
}

#[derive(Deserialize)]
struct OrgRepos {
    nodes: Vec<OrgRepo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OrgRepo {
    name_with_owner: String,
    languages: Languages,
}

#[derive(Deserialize)]
struct UserData {
    user: User,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    pull_requests: Count,
    merged_pull_requests: Count,
    repositories_contributed_to: Count,
    contributions_collection: Contributions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Count {
    total_count: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contributions {
    total_commit_contributions: u32,
    restricted_contributions_count: u32,
    contribution_calendar: Calendar,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Calendar {
    total_contributions: u32,
    weeks: Vec<Week>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Week {
    contribution_days: Vec<Day>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date: String,
    contribution_count: u32,
}

#[derive(Deserialize)]
struct RepoData {
    user: RepoUser,
}

#[derive(Deserialize)]
struct RepoUser {
    repositories: Repos,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repos {
    page_info: PageInfo,
    nodes: Vec<Repo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repo {
    name_with_owner: String,
    stargazer_count: u32,
    languages: Languages,
}

#[derive(Deserialize)]
struct Languages {
    edges: Vec<LanguageEdge>,
}

#[derive(Deserialize)]
struct LanguageEdge {
    size: u64,
    node: Language,
}

#[derive(Deserialize)]
struct Language {
    name: String,
    color: Option<String>,
}
