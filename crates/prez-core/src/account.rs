// PREZ: token-saving output compression for AI coding agents.
// Copyright (c) 2026 Hadi Sarhangi Fard
// GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
// Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT

//! Which account an agent is signed in with, for the event log.
//!
//! Read from the agent's own local files, never over the network. Only a name
//! (e-mail address, login or "API key …1a2b") is kept, never a token.
//!
//! `<home>/accounts.jsonl` remembers which account each session used, because
//! Claude Code's logs, where the LLM rows come from, do not name the account.

use crate::settings::{claude_dir, home, user_home};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Environment lookup, replaceable in tests.
type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Account {
    /// What the user recognises. Empty: not known.
    pub name: String,
    /// Claude: "account uuid/organization uuid". Empty for others.
    pub id: String,
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

fn named(name: impl Into<String>) -> Account {
    Account { name: name.into(), id: String::new() }
}

fn read_json(path: &Path) -> Value {
    fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()).unwrap_or(Value::Null)
}

/// Where Claude Code keeps the signed-in account: inside `CLAUDE_CONFIG_DIR` when set, else in the home folder.
pub fn claude_json() -> PathBuf {
    env("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(user_home).join(".claude.json")
}

/// The account in use now by `agent` ("" or "claude" is Claude Code). Called by the hook, so the environment is the agent's.
pub fn current(agent: &str) -> Account {
    let dir = |var: &str, default: &str| env(var).map(PathBuf::from).unwrap_or_else(|| user_home().join(default));
    match agent {
        "" | "claude" => claude(&read_json(&claude_json()), &env, &known_name),
        "codex" => codex(&read_json(&dir("CODEX_HOME", ".codex").join("auth.json"))),
        "copilot" => copilot(&fs::read_to_string(dir("COPILOT_HOME", ".copilot").join("config.json")).unwrap_or_default()),
        _ => Account::default(),
    }
}

/// The account in `~/.claude.json`, whatever the environment says: for the app, which is not started by Claude.
pub fn claude_login() -> Account {
    claude(&read_json(&claude_json()), &|_| None, &|_| None)
}

fn tail(key: &str, n: usize) -> String {
    let skip = key.chars().count().saturating_sub(n);
    key.chars().skip(skip).collect()
}

fn claude(cfg: &Value, env: Env, known: &dyn Fn(&str) -> Option<String>) -> Account {
    for (var, name) in [("CLAUDE_CODE_USE_BEDROCK", "Amazon Bedrock"), ("CLAUDE_CODE_USE_VERTEX", "Google Vertex AI"), ("CLAUDE_CODE_USE_FOUNDRY", "Microsoft Foundry")] {
        if env(var).is_some_and(|v| v != "0" && v != "false") {
            return named(name);
        }
    }
    if env("ANTHROPIC_AUTH_TOKEN").is_some() {
        return named("Auth token");
    }
    if let Some(key) = env("ANTHROPIC_API_KEY") {
        // Claude Code asks once whether to use the key; after a "no" it stays with the login.
        let end = tail(&key, 20);
        let refused = cfg.pointer("/customApiKeyResponses/rejected").and_then(Value::as_array).is_some_and(|a| a.iter().any(|v| v.as_str() == Some(&end)));
        if !refused {
            return named(format!("API key …{}", tail(&key, 4)));
        }
    }
    let s = |k: &str| cfg.pointer(&format!("/oauthAccount/{k}")).and_then(Value::as_str).unwrap_or("");
    let login = if s("emailAddress").is_empty() {
        Account::default()
    } else {
        let (email, org) = (s("emailAddress"), s("organizationName"));
        // A personal organization is called "<email>'s Organization": no news.
        let name = if org.is_empty() || org.contains(email) { email.to_string() } else { format!("{email} ({org})") };
        Account { name, id: format!("{}/{}", s("accountUuid"), s("organizationUuid")) }
    };
    // The Claude app hands its own sign-in to the session; it can differ from the terminal's.
    if let Some(uuid) = env("CLAUDE_CODE_ACCOUNT_UUID") {
        let org = env("CLAUDE_CODE_ORGANIZATION_UUID").unwrap_or_default();
        let id = format!("{uuid}/{org}");
        if login.id == id || (org.is_empty() && login.id.starts_with(&id)) {
            return login;
        }
        let name = known(&id).or_else(|| env("CLAUDE_CODE_USER_EMAIL")).unwrap_or_else(|| {
            let short = |s: &str| s.chars().take(8).collect::<String>();
            if org.is_empty() { format!("account {}", short(&uuid)) } else { format!("account {} (org {})", short(&uuid), short(&org)) }
        });
        return Account { name, id };
    }
    if env("CLAUDE_CODE_OAUTH_TOKEN").is_some() {
        return named(if env("CLAUDE_CODE_ENTRYPOINT").is_some_and(|e| e.contains("desktop")) { "Claude app" } else { "OAuth token" });
    }
    login
}

fn codex(auth: &Value) -> Account {
    let claims = auth.pointer("/tokens/id_token").and_then(Value::as_str).and_then(jwt_claims).unwrap_or(Value::Null);
    let api_key = auth.get("OPENAI_API_KEY").and_then(Value::as_str).filter(|k| !k.is_empty());
    let mode = auth.get("auth_mode").and_then(Value::as_str).unwrap_or("");
    if let (Some(key), true) = (api_key, mode.eq_ignore_ascii_case("apikey") || claims.is_null()) {
        return named(format!("API key …{}", tail(key, 4)));
    }
    let Some(email) = claims.get("email").and_then(Value::as_str) else { return Account::default() };
    // One address can have a personal plan and a workspace.
    let plan = claims.pointer("/https:~1~1api.openai.com~1auth/chatgpt_plan_type").and_then(Value::as_str).unwrap_or("");
    named(if matches!(plan, "team" | "business" | "enterprise" | "edu") { format!("{email} ({plan})") } else { email.to_string() })
}

/// `config.json` can start with `//` comment lines; the key was seen in both spellings.
fn copilot(text: &str) -> Account {
    let body: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let user = v.get("last_logged_in_user").or_else(|| v.get("lastLoggedInUser"));
    named(user.and_then(|u| u.get("login")).and_then(Value::as_str).unwrap_or(""))
}

/// The readable middle part of a sign-in token. The signature is not checked: this is only a label.
fn jwt_claims(jwt: &str) -> Option<Value> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in jwt.split('.').nth(1)?.bytes().filter(|c| *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6 | v as u32) & 0xffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    serde_json::from_slice(&out).ok()
}

// ------------------------------------------------------------ session notes

pub fn notes_path() -> PathBuf {
    home().join("accounts.jsonl")
}

fn notes() -> Vec<Value> {
    fs::read_to_string(notes_path()).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn known_name(id: &str) -> Option<String> {
    notes().iter().rev().find(|n| n["id"].as_str().is_some_and(|i| i == id || (id.ends_with('/') && i.starts_with(id)))).and_then(|n| n["account"].as_str()).map(str::to_string)
}

/// Remember that `session` uses `account` from now on. An empty session is the login in `~/.claude.json`.
/// `transcript` is the session's log: when it is outside the usual folder (`CLAUDE_CONFIG_DIR`),
/// its folder is noted too, so the app can follow it.
pub fn note(session: &str, account: &Account, transcript: Option<&str>) {
    let old = notes();
    let last = old.iter().rev().find(|n| n["session"].as_str() == Some(session));
    if account.name.is_empty() && last.is_none_or(|n| n["account"] == "") {
        return;
    }
    if last.is_some_and(|n| n["account"].as_str() == Some(&account.name)) {
        return;
    }
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let mut line = json!({"ts_ms": ts, "agent": "claude", "session": session, "account": account.name, "id": account.id});
    if let Some(dir) = transcript.and_then(projects_dir).filter(|d| *d != user_home().join(".claude").join("projects")) {
        line["dir"] = json!(dir.to_string_lossy());
    }
    let _ = fs::create_dir_all(home());
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(notes_path()) {
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}

/// `<config>/projects/<project>/<session>.jsonl` -> `<config>/projects`.
pub fn projects_dir(transcript: &str) -> Option<PathBuf> {
    let dir = Path::new(transcript).parent()?.parent()?;
    (dir.file_name()? == "projects").then(|| dir.to_path_buf())
}

/// The usual places of Claude Code's logs.
pub fn usual_projects() -> Vec<PathBuf> {
    let mut v = vec![claude_dir().join("projects"), user_home().join(".claude").join("projects")];
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Value {
        json!({"oauthAccount": {"accountUuid": "u1", "organizationUuid": "o1", "emailAddress": "a@x.com", "organizationName": "a@x.com's Organization"},
            "customApiKeyResponses": {"rejected": ["12345678901234567890"]}})
    }
    fn with(cfg: &Value, vars: &[(&str, &str)]) -> String {
        claude(cfg, &|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()), &|id| (id == "u2/o2").then(|| "b@x.com".into())).name
    }

    #[test]
    fn claude_accounts() {
        assert_eq!(with(&cfg(), &[]), "a@x.com");
        let mut team = cfg();
        team["oauthAccount"]["organizationName"] = json!("Acme");
        assert_eq!(with(&team, &[]), "a@x.com (Acme)");
        assert_eq!(with(&Value::Null, &[]), "");
        assert_eq!(with(&cfg(), &[("ANTHROPIC_API_KEY", "sk-ant-abcd")]), "API key …abcd");
        assert_eq!(with(&cfg(), &[("ANTHROPIC_API_KEY", "sk-12345678901234567890")]), "a@x.com", "a refused key is not used");
        assert_eq!(with(&cfg(), &[("CLAUDE_CODE_USE_BEDROCK", "1")]), "Amazon Bedrock");
    }

    #[test]
    fn claude_app_sign_in() {
        let e = |u, o| [("CLAUDE_CODE_ACCOUNT_UUID", u), ("CLAUDE_CODE_ORGANIZATION_UUID", o), ("CLAUDE_CODE_OAUTH_TOKEN", "t")];
        assert_eq!(with(&cfg(), &e("u1", "o1")), "a@x.com");
        assert_eq!(with(&cfg(), &e("u2", "o2")), "b@x.com", "seen before");
        assert_eq!(with(&cfg(), &e("u3-longer-uuid", "o3")), "account u3-longe (org o3)");
        assert_eq!(with(&cfg(), &[("CLAUDE_CODE_OAUTH_TOKEN", "t"), ("CLAUDE_CODE_ENTRYPOINT", "claude-desktop")]), "Claude app");
    }

    #[test]
    fn codex_accounts() {
        // {"email":"c@x.com","https://api.openai.com/auth":{"chatgpt_plan_type":"team"}}
        let jwt = "h.eyJlbWFpbCI6ImNAeC5jb20iLCJodHRwczovL2FwaS5vcGVuYWkuY29tL2F1dGgiOnsiY2hhdGdwdF9wbGFuX3R5cGUiOiJ0ZWFtIn19.s";
        assert_eq!(codex(&json!({"OPENAI_API_KEY": null, "tokens": {"id_token": jwt}})).name, "c@x.com (team)");
        assert_eq!(codex(&json!({"auth_mode": "apikey", "OPENAI_API_KEY": "sk-wxyz"})).name, "API key …wxyz");
        assert_eq!(codex(&Value::Null).name, "");
        assert_eq!(codex(&json!({"tokens": {"id_token": "broken"}})).name, "");
    }

    #[test]
    fn copilot_login() {
        assert_eq!(copilot("// managed\n{\"last_logged_in_user\": {\"host\": \"https://github.com\", \"login\": \"octo\"}}").name, "octo");
        assert_eq!(copilot("{\"lastLoggedInUser\": {\"login\": \"octo\"}}").name, "octo");
        assert_eq!(copilot("").name, "");
    }

    #[test]
    fn log_folder() {
        assert_eq!(projects_dir("/h/.claude-work/projects/-x/s.jsonl"), Some(PathBuf::from("/h/.claude-work/projects")));
        assert_eq!(projects_dir("/tmp/s.jsonl"), None);
    }
}
