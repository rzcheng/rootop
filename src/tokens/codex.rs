//! Codex CLI: `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`, moved to
//! `~/.codex/archived_sessions/` later (the file name is the identity, so a move is not a new
//! file). The first line (`session_meta`) has the working directory, `turn_context` lines the
//! model, and each `event_msg` / `token_count` the usage of the last response.
//! `.jsonl.zst` archives are skipped.
//!
//! The ChatGPT app runs its work chats through a bundled Codex, which writes the same logs; their
//! `session_meta` names the app (`originator`), and their rows are counted under "chatgpt".
//! Live state: `task_started` / `task_complete` / `turn_aborted` events mark a turn's start and end.

use super::source::{Ctx, Layout, Row, Source, Usage};
use super::state::{Entry, Last};
use super::util::{fnv, iso};
use serde::Deserialize;
use std::borrow::Cow;
use std::path::Path;

pub struct Codex {
    pub home: String,
}

#[derive(Deserialize)]
struct Line<'a> {
    #[serde(rename = "type", borrow, default)]
    ty: Cow<'a, str>,
    #[serde(borrow, default)]
    timestamp: Cow<'a, str>,
    #[serde(borrow)]
    payload: Option<Payload<'a>>,
}
#[derive(Deserialize)]
struct Payload<'a> {
    #[serde(rename = "type", borrow, default)]
    ty: Cow<'a, str>,
    #[serde(borrow, default)]
    cwd: Cow<'a, str>,
    #[serde(borrow, default)]
    id: Cow<'a, str>,
    #[serde(borrow, default)]
    model: Cow<'a, str>,
    #[serde(borrow, default)]
    originator: Cow<'a, str>,
    info: Option<Info>,
}
#[derive(Deserialize)]
struct Info {
    total_token_usage: Option<U>,
    last_token_usage: Option<U>,
    #[serde(default)]
    model_context_window: Option<u64>,
}
#[derive(Deserialize, Default)]
struct U {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cached_input_tokens: u64,
    #[serde(default)]
    cache_write_input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    total_tokens: u64,
}

/// The `originator` of a ChatGPT work chat's log.
const CHAT_ORIGINATOR: &str = "codex_work_desktop";

/// ChatGPT work chats: no folders of their own (their rows come from the Codex logs, see
/// [`Row::chat`]); here so the agent has a name and an index.
pub struct Chat;

impl Source for Chat {
    fn name(&self) -> &'static str {
        "chatgpt"
    }
    fn dirs(&self) -> Vec<String> {
        vec![]
    }
    fn wants(&self, _: &Path) -> bool {
        false
    }
    fn layout(&self) -> Layout {
        Layout::Lines
    }
}

impl Source for Codex {
    fn name(&self) -> &'static str {
        "codex"
    }
    fn dirs(&self) -> Vec<String> {
        vec![format!("{}/.codex/sessions", self.home), format!("{}/.codex/archived_sessions", self.home)]
    }
    fn wants(&self, p: &Path) -> bool {
        let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        n.starts_with("rollout-") && n.ends_with(".jsonl")
    }
    fn layout(&self) -> Layout {
        Layout::Lines
    }
    fn file_key(&self, p: &Path) -> String {
        format!("codex:{}", p.file_name().and_then(|n| n.to_str()).unwrap_or(""))
    }
    fn line(&self, line: &str, ctx: &mut Ctx, out: &mut Vec<Row>) {
        let meta = line.contains("\"session_meta\"");
        let turn = !meta && line.contains("\"turn_context\"");
        let tok = !meta && !turn && line.contains("\"token_count\"");
        // a turn's start and end, for the live state (only while the file is fresh)
        let edge = ctx.live
            && !meta
            && !turn
            && !tok
            && (line.contains("\"task_started\"") || line.contains("\"task_complete\"") || line.contains("\"turn_aborted\""));
        if !(meta || turn || tok || edge) {
            return;
        }
        let Ok(l) = serde_json::from_str::<Line>(line) else { return };
        let Some(p) = l.payload else { return };
        match l.ty.as_ref() {
            "session_meta" => {
                if !p.cwd.is_empty() {
                    ctx.cwd = p.cwd.into_owned();
                }
                if !p.id.is_empty() {
                    ctx.session = p.id.into_owned();
                }
                ctx.chat = p.originator == CHAT_ORIGINATOR;
            }
            "turn_context" => {
                if !p.model.is_empty() {
                    ctx.model = p.model.into_owned();
                }
                if !p.cwd.is_empty() {
                    ctx.cwd = p.cwd.into_owned();
                }
            }
            "event_msg" if matches!(p.ty.as_ref(), "task_started" | "task_complete" | "turn_aborted") => {
                let ts = iso(&l.timestamp);
                let e = match p.ty.as_ref() {
                    "task_started" => Entry { ts, prompt: true, ..Default::default() },
                    "task_complete" => Entry { ts, assistant: true, end_turn: true, ..Default::default() },
                    _ => Entry { ts, interrupted: true, ..Default::default() },
                };
                ctx.tail.feed(&e);
            }
            "event_msg" if p.ty == "token_count" => {
                let Some(info) = p.info else { return };
                let window = info.model_context_window.unwrap_or(0);
                let Some(last) = info.last_token_usage else { return };
                // the same event is re-sent (e.g. rate-limit refreshes): count only when the
                // running total moves
                let total = info.total_token_usage.map(|t| t.total_tokens).unwrap_or(0);
                if total != 0 && total == ctx.last_total {
                    return;
                }
                ctx.last_total = total;
                // cached and cache-write input are part of input_tokens; reasoning is part of output
                let cached = last.cached_input_tokens.min(last.input_tokens);
                let cw = last.cache_write_input_tokens.min(last.input_tokens - cached);
                let u = Usage { input: last.input_tokens - cached - cw, output: last.output_tokens, cache_read: cached, cache_write_5m: cw, cache_write_1h: 0 };
                if u.is_zero() {
                    return;
                }
                // a response inside a turn: still on it (keeps a long turn from reading idle)
                if ctx.live && ctx.tail.last == Last::Busy {
                    ctx.tail.feed(&Entry { ts: iso(&l.timestamp), assistant: true, ..Default::default() });
                }
                out.push(Row {
                    ts: iso(&l.timestamp),
                    // (no running total, no key: each response counts on its own instead of being
                    // merged into one as if streamed)
                    key: if total == 0 { 0 } else { fnv(format!("{}:{}", ctx.session, total).as_bytes()) },
                    model: if ctx.model.is_empty() { "codex".into() } else { ctx.model.clone() },
                    cwd: ctx.cwd.clone(),
                    session: ctx.session.clone(),
                    usage: u,
                    window,
                    chat: ctx.chat,
                    ..Default::default()
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_once_and_splits_cache() {
        let c = Codex { home: "/x".into() };
        let mut ctx = Ctx::default();
        let mut out = vec![];
        let lines = [
            r#"{"timestamp":"2026-01-02T03:04:05Z","type":"session_meta","payload":{"id":"s9","cwd":"/h/code/api"}}"#,
            r#"{"timestamp":"2026-01-02T03:04:06Z","type":"turn_context","payload":{"cwd":"/h/code/api","model":"gpt-5-codex"}}"#,
            r#"{"timestamp":"2026-01-02T03:04:07Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":120},"last_token_usage":{"input_tokens":100,"cached_input_tokens":60,"output_tokens":20,"reasoning_output_tokens":5,"total_tokens":120}}}}"#,
            r#"{"timestamp":"2026-01-02T03:04:08Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":120},"last_token_usage":{"input_tokens":100,"cached_input_tokens":60,"output_tokens":20,"total_tokens":120}}}}"#,
        ];
        for l in lines {
            c.line(l, &mut ctx, &mut out);
        }
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].usage, Usage { input: 40, output: 20, cache_read: 60, cache_write_5m: 0, cache_write_1h: 0 });
        assert_eq!(out[0].cwd, "/h/code/api");
        assert_eq!(out[0].model, "gpt-5-codex");
    }

    /// Events without a running total (older Codex builds) are separate responses: each one
    /// has its own row with no dedupe key, so the reader adds them all instead of keeping the
    /// largest as if they were one response streamed.
    #[test]
    fn responses_without_a_running_total_each_count() {
        let c = Codex { home: "/x".into() };
        let mut ctx = Ctx::default();
        let mut out = vec![];
        c.line(r#"{"timestamp":"2026-01-02T03:04:05Z","type":"session_meta","payload":{"id":"s1","cwd":"/h/code/api"}}"#, &mut ctx, &mut out);
        for k in 0..3 {
            let l = format!(
                r#"{{"timestamp":"2026-01-02T03:04:0{}Z","type":"event_msg","payload":{{"type":"token_count","info":{{"last_token_usage":{{"input_tokens":100,"output_tokens":{},"total_tokens":120}}}}}}}}"#,
                6 + k,
                20 + k
            );
            c.line(&l, &mut ctx, &mut out);
        }
        assert_eq!(out.len(), 3);
        assert!(out.iter().all(|r| r.key == 0), "no dedupe key without a total");
        assert_eq!(out.iter().map(|r| r.usage.output).sum::<u64>(), 63);
    }

    #[test]
    fn a_chatgpt_work_chat_is_tagged_and_its_turns_give_a_live_state() {
        use super::super::AgentState;
        let c = Codex { home: "/x".into() };
        let mut ctx = Ctx { live: true, ..Default::default() };
        let mut out = vec![];
        let feed = |l: &str, ctx: &mut Ctx, out: &mut Vec<Row>| c.line(l, ctx, out);
        feed(
            r#"{"timestamp":"2026-01-02T03:04:05Z","type":"session_meta","payload":{"id":"w1","cwd":"/h/code/web-app","originator":"codex_work_desktop"}}"#,
            &mut ctx,
            &mut out,
        );
        feed(r#"{"timestamp":"2026-01-02T03:04:06Z","type":"event_msg","payload":{"type":"task_started"}}"#, &mut ctx, &mut out);
        let t0 = super::iso("2026-01-02T03:04:06Z");
        assert_eq!(ctx.tail.state(t0 + 5.0).0, AgentState::Working, "a turn started: working");
        feed(
            r#"{"timestamp":"2026-01-02T03:04:09Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":50},"last_token_usage":{"input_tokens":40,"output_tokens":10,"total_tokens":50}}}}"#,
            &mut ctx,
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert!(out[0].chat, "rows of a work chat are the chatgpt agent's");
        feed(r#"{"timestamp":"2026-01-02T03:04:12Z","type":"event_msg","payload":{"type":"task_complete"}}"#, &mut ctx, &mut out);
        assert_eq!(ctx.tail.state(t0 + 10.0).0, AgentState::YourTurn, "the turn ended: your turn");
        // a plain Codex session is not
        let mut ctx2 = Ctx::default();
        let mut out2 = vec![];
        feed(
            r#"{"timestamp":"2026-01-02T03:04:05Z","type":"session_meta","payload":{"id":"c1","cwd":"/h/code/demo-lab","originator":"codex_cli_rs"}}"#,
            &mut ctx2,
            &mut out2,
        );
        feed(
            r#"{"timestamp":"2026-01-02T03:04:09Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":50},"last_token_usage":{"input_tokens":40,"output_tokens":10,"total_tokens":50}}}}"#,
            &mut ctx2,
            &mut out2,
        );
        assert!(!out2[0].chat);
    }
}
