//! Codex CLI: `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`, moved to
//! `~/.codex/archived_sessions/` later (the file name is the identity, so a move is not a new
//! file). The first line (`session_meta`) has the working directory, `turn_context` lines the
//! model, and each `event_msg` / `token_count` the usage of the last response.
//! `.jsonl.zst` archives are skipped.

use super::source::{Ctx, Layout, Row, Source, Usage};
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
        if !(meta || turn || tok) {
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
            }
            "turn_context" => {
                if !p.model.is_empty() {
                    ctx.model = p.model.into_owned();
                }
                if !p.cwd.is_empty() {
                    ctx.cwd = p.cwd.into_owned();
                }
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
                out.push(Row {
                    ts: iso(&l.timestamp),
                    key: fnv(format!("{}:{}", ctx.session, total).as_bytes()),
                    model: if ctx.model.is_empty() { "codex".into() } else { ctx.model.clone() },
                    cwd: ctx.cwd.clone(),
                    session: ctx.session.clone(),
                    usage: u,
                    window,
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
}
