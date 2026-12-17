//! Claude Code: `~/.claude/projects/<encoded-cwd>/**/*.jsonl` (sessions and sub-agent
//! transcripts; the desktop app's Code tab writes here too). One line per content block of a
//! response; every copy of a response carries the same usage, keyed by message id + request id.

use super::source::{Ctx, Layout, Row, Source, Usage};
use super::state::{Entry, activity_of, wait_rule};
use super::util::{fnv, iso};
use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, SeqAccess, Visitor};
use std::borrow::Cow;
use std::path::Path;

pub struct Claude {
    pub home: String,
}

#[derive(Deserialize)]
struct Line<'a> {
    #[serde(rename = "type", borrow)]
    ty: Cow<'a, str>,
    #[serde(borrow, default)]
    timestamp: Cow<'a, str>,
    #[serde(borrow, default)]
    cwd: Cow<'a, str>,
    #[serde(rename = "sessionId", borrow, default)]
    session: Cow<'a, str>,
    #[serde(rename = "requestId", borrow, default)]
    request: Cow<'a, str>,
    #[serde(borrow)]
    message: Option<Msg<'a>>,
}
#[derive(Deserialize)]
struct Msg<'a> {
    #[serde(borrow, default)]
    id: Cow<'a, str>,
    #[serde(borrow, default)]
    model: Cow<'a, str>,
    usage: Option<U>,
    /// tool calls in this content block, by kind (names only; inputs and text are skipped)
    #[serde(default)]
    content: Tools,
}

/// Counts of `tool_use` blocks by [`super::source::TOOL_KINDS`]; everything else in `content`
/// (text, thinking, tool inputs) is skipped without being kept.
#[derive(Default)]
struct Tools([u8; 6]);
#[derive(Deserialize)]
struct TBlock<'a> {
    #[serde(rename = "type", borrow, default)]
    ty: Cow<'a, str>,
    #[serde(borrow, default)]
    name: Cow<'a, str>,
}
impl<'de> Deserialize<'de> for Tools {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Tools;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("string or list")
            }
            fn visit_str<E>(self, _: &str) -> Result<Tools, E> {
                Ok(Tools::default())
            }
            fn visit_unit<E>(self) -> Result<Tools, E> {
                Ok(Tools::default())
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Tools, A::Error> {
                let mut t = Tools::default();
                while let Some(b) = a.next_element::<Option<TBlock<'de>>>()? {
                    if let Some(b) = b.filter(|b| b.ty == "tool_use") {
                        let k = super::source::tool_kind(&b.name);
                        t.0[k] = t.0[k].saturating_add(1);
                    }
                }
                Ok(t)
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut a: A) -> Result<Tools, A::Error> {
                while a.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Tools::default())
            }
        }
        d.deserialize_any(V)
    }
}
#[derive(Deserialize, Default)]
struct U {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    cache_creation: Option<CC>,
}
#[derive(Deserialize, Default)]
struct CC {
    #[serde(default)]
    ephemeral_5m_input_tokens: u64,
    #[serde(default)]
    ephemeral_1h_input_tokens: u64,
}

// ---- v2 session state: only ids, tool names, stop reasons and timestamps (never text)

#[derive(Deserialize)]
struct SLine<'a> {
    #[serde(rename = "type", borrow)]
    ty: Cow<'a, str>,
    #[serde(borrow, default)]
    timestamp: Cow<'a, str>,
    #[serde(rename = "sessionId", borrow, default)]
    session: Cow<'a, str>,
    #[serde(borrow, default)]
    cwd: Cow<'a, str>,
    #[serde(rename = "isMeta", default)]
    meta: bool,
    #[serde(rename = "isCompactSummary", default)]
    compact: bool,
    message: Option<SMsg>,
}
#[derive(Deserialize)]
struct SMsg {
    #[serde(default)]
    stop_reason: Option<String>,
    #[serde(default)]
    content: Content,
}
/// `content`: a plain string (a typed prompt) or a list of blocks; text is skipped unread.
#[derive(Default)]
enum Content {
    #[default]
    None,
    Text,
    Blocks(Vec<Block>),
}
#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type", default)]
    ty: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    tool_use_id: String,
    #[serde(default)]
    input: Option<Input>,
}
#[derive(Deserialize)]
struct Input {
    #[serde(default)]
    timeout: Option<f64>,
}
impl<'de> Deserialize<'de> for Content {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Content;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("string or list")
            }
            fn visit_str<E>(self, _: &str) -> Result<Content, E> {
                Ok(Content::Text)
            }
            fn visit_unit<E>(self) -> Result<Content, E> {
                Ok(Content::None)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Content, A::Error> {
                let mut v = vec![];
                while let Some(b) = a.next_element::<Option<Block>>()? {
                    if let Some(b) = b.filter(|b| b.ty == "tool_use" || b.ty == "tool_result" || b.ty == "text") {
                        v.push(b);
                    }
                }
                Ok(Content::Blocks(v))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut a: A) -> Result<Content, A::Error> {
                while a.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Content::None)
            }
        }
        d.deserialize_any(V)
    }
}

/// Feed one line to the session's tail state (lines of recently written files only).
fn track(line: &str, ctx: &mut Ctx) {
    let a = line.contains("\"type\":\"assistant\"");
    if !a && !line.contains("\"type\":\"user\"") {
        return;
    }
    let Ok(l) = serde_json::from_str::<SLine>(line) else { return };
    let assistant = match &*l.ty {
        "assistant" => true,
        "user" => false,
        _ => return,
    };
    if ctx.session.is_empty() {
        ctx.session = l.session.into_owned();
    }
    if !l.cwd.is_empty() && ctx.cwd != l.cwd {
        ctx.cwd = l.cwd.into_owned();
    }
    let Some(m) = l.message else { return };
    let mut e = Entry { assistant, ts: iso(&l.timestamp), ..Default::default() };
    match m.content {
        Content::Blocks(bs) => {
            for b in bs {
                match &*b.ty {
                    "tool_use" => {
                        let id = fnv(b.id.as_bytes());
                        // v2 trails: what kind of work the call is
                        if let Some(a) = activity_of(&b.name) {
                            e.acts.push((id, a));
                        }
                        e.calls.push((id, wait_rule(&b.name, b.input.and_then(|i| i.timeout))))
                    }
                    "tool_result" => e.results.push(fnv(b.tool_use_id.as_bytes())),
                    _ => e.prompt |= !assistant,
                }
            }
        }
        Content::Text => e.prompt = !assistant,
        Content::None => {}
    }
    if assistant {
        e.end_turn = matches!(m.stop_reason.as_deref(), Some("end_turn") | Some("stop_sequence")) && e.calls.is_empty();
    } else {
        if l.meta || l.compact {
            e.prompt = false;
        }
        // the marker Claude Code writes when the user stops a turn (matched, never kept)
        if e.prompt && line.contains("[Request interrupted by user") {
            e.prompt = false;
            e.interrupted = true;
        }
    }
    ctx.tail.feed(&e);
}

impl Source for Claude {
    fn name(&self) -> &'static str {
        "claude"
    }
    fn dirs(&self) -> Vec<String> {
        super::source::claude_dirs(&self.home, super::source::env)
    }
    fn wants(&self, p: &Path) -> bool {
        p.extension().map(|e| e == "jsonl").unwrap_or(false)
    }
    fn layout(&self) -> Layout {
        Layout::Lines
    }
    fn line(&self, line: &str, ctx: &mut Ctx, out: &mut Vec<Row>) {
        if ctx.live {
            track(line, ctx);
        }
        // cheap prefilter: about 1 line in 7 is a usage line
        if !line.contains("\"usage\":{") || !line.contains("\"type\":\"assistant\"") {
            return;
        }
        let Ok(l) = serde_json::from_str::<Line>(line) else { return };
        if l.ty != "assistant" {
            return;
        }
        let Some(m) = l.message else { return };
        let Some(u) = m.usage else { return };
        if m.model == "<synthetic>" {
            return;
        }
        let (w5, w1) = match &u.cache_creation {
            Some(c) if c.ephemeral_5m_input_tokens + c.ephemeral_1h_input_tokens > 0 => (c.ephemeral_5m_input_tokens, c.ephemeral_1h_input_tokens),
            _ => (u.cache_creation_input_tokens, 0),
        };
        let key = if m.id.is_empty() { 0 } else { fnv(format!("{}:{}", m.id, l.request).as_bytes()) };
        out.push(Row {
            ts: iso(&l.timestamp),
            key,
            model: m.model.into_owned(),
            cwd: l.cwd.into_owned(),
            session: l.session.into_owned(),
            usage: Usage { input: u.input_tokens, output: u.output_tokens, cache_read: u.cache_read_input_tokens, cache_write_5m: w5, cache_write_1h: w1 },
            tools: m.content.0,
            window: 0,
            chat: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows(lines: &[&str]) -> Vec<Row> {
        let c = Claude { home: "/x".into() };
        let mut ctx = Ctx::default();
        let mut out = vec![];
        for l in lines {
            c.line(l, &mut ctx, &mut out);
        }
        out
    }
    const A: &str = r#"{"type":"assistant","timestamp":"2026-01-02T03:04:05.000Z","cwd":"/h/code/app","sessionId":"s1","requestId":"r1","message":{"id":"m1","model":"claude-sonnet-4-5","content":[{"type":"text","text":"made-up"}],"usage":{"input_tokens":10,"output_tokens":20,"cache_read_input_tokens":300,"cache_creation_input_tokens":40,"cache_creation":{"ephemeral_5m_input_tokens":30,"ephemeral_1h_input_tokens":10}}}}"#;
    #[test]
    fn parses_usage() {
        let r = rows(&[A]);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].usage, Usage { input: 10, output: 20, cache_read: 300, cache_write_5m: 30, cache_write_1h: 10 });
        assert_eq!(r[0].cwd, "/h/code/app");
        assert!(r[0].key != 0);
    }
    #[test]
    fn session_state_from_tail() {
        use crate::tokens::AgentState;
        let c = Claude { home: "/x".into() };
        let mut ctx = Ctx { live: true, ..Default::default() };
        let mut out = vec![];
        let feed = |l: &str, ctx: &mut Ctx, out: &mut Vec<Row>| c.line(l, ctx, out);
        let t0 = iso("2026-01-02T03:04:05.000Z");
        feed(
            r#"{"type":"user","timestamp":"2026-01-02T03:04:05.000Z","sessionId":"s1","message":{"role":"user","content":"made-up prompt"}}"#,
            &mut ctx,
            &mut out,
        );
        assert_eq!(ctx.session, "s1");
        assert_eq!(ctx.tail.state(t0 + 1.0).0, AgentState::Working);
        feed(
            r#"{"type":"assistant","timestamp":"2026-01-02T03:04:07.000Z","sessionId":"s1","message":{"stop_reason":"tool_use","content":[{"type":"tool_use","id":"tu1","name":"Edit","input":{"x":"made-up"}}]}}"#,
            &mut ctx,
            &mut out,
        );
        assert_eq!(ctx.tail.state(t0 + 4.0).0, AgentState::Working);
        assert_eq!(ctx.tail.state(t0 + 30.0), (AgentState::Waiting, t0 + 2.0));
        feed(
            r#"{"type":"user","timestamp":"2026-01-02T03:04:40.000Z","sessionId":"s1","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tu1","content":"made-up"}]}}"#,
            &mut ctx,
            &mut out,
        );
        assert_eq!(ctx.tail.state(t0 + 36.0).0, AgentState::Working);
        feed(r#"{"type":"system","subtype":"x","timestamp":"2026-01-02T03:04:41.000Z"}"#, &mut ctx, &mut out);
        feed(
            r#"{"type":"assistant","timestamp":"2026-01-02T03:04:50.000Z","sessionId":"s1","message":{"stop_reason":"end_turn","content":[{"type":"text","text":"made-up"}]}}"#,
            &mut ctx,
            &mut out,
        );
        assert_eq!(ctx.tail.state(t0 + 60.0), (AgentState::YourTurn, t0 + 45.0));
        // a question to the user: waiting at once
        feed(
            r#"{"type":"user","timestamp":"2026-01-02T03:05:00.000Z","sessionId":"s1","message":{"role":"user","content":[{"type":"text","text":"made-up"}]}}"#,
            &mut ctx,
            &mut out,
        );
        feed(
            r#"{"type":"assistant","timestamp":"2026-01-02T03:05:02.000Z","sessionId":"s1","message":{"stop_reason":"tool_use","content":[{"type":"tool_use","id":"tu2","name":"AskUserQuestion","input":{}}]}}"#,
            &mut ctx,
            &mut out,
        );
        assert_eq!(ctx.tail.state(t0 + 58.0).0, AgentState::Waiting);
        // not parsed when the file isn't live
        let mut cold = Ctx::default();
        feed(r#"{"type":"user","timestamp":"2026-01-02T03:04:05.000Z","sessionId":"s1","message":{"role":"user","content":"made-up"}}"#, &mut cold, &mut out);
        assert_eq!(cold.tail.state(t0).0, AgentState::Idle);
    }
    // v2 trails: synthetic lines (made up, never copied from a real log)
    #[test]
    fn activity_from_tool_calls() {
        use crate::tokens::state::Activity::*;
        let c = Claude { home: "/x".into() };
        let mut ctx = Ctx { live: true, ..Default::default() };
        let mut out = vec![];
        let t0 = iso("2026-01-02T03:04:05.000Z");
        let call = |ts: &str, id: &str, name: &str| {
            format!(
                r#"{{"type":"assistant","timestamp":"2026-01-02T03:{ts}.000Z","sessionId":"s1","message":{{"stop_reason":"tool_use","content":[{{"type":"tool_use","id":"{id}","name":"{name}","input":{{}}}}]}}}}"#
            )
        };
        let res = |ts: &str, id: &str| {
            format!(
                r#"{{"type":"user","timestamp":"2026-01-02T03:{ts}.000Z","sessionId":"s1","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{id}","content":"made-up"}}]}}}}"#
            )
        };
        c.line(
            r#"{"type":"user","timestamp":"2026-01-02T03:04:05.000Z","sessionId":"s1","message":{"role":"user","content":"made-up prompt"}}"#,
            &mut ctx,
            &mut out,
        );
        assert_eq!(ctx.tail.activity(t0 + 1.0), (Thinking, t0));
        for (k, (name, want)) in [
            ("Grep", Reading),
            ("Read", Reading),
            ("Glob", Reading),
            ("Edit", Writing),
            ("MultiEdit", Writing),
            ("Bash", Running),
            ("WebSearch", Web),
            ("WebFetch", Web),
        ]
        .iter()
        .enumerate()
        {
            let ts = format!("{:02}:{:02}", 5 + k, 0);
            c.line(&call(&ts, &format!("tu{k}"), name), &mut ctx, &mut out);
            let at = t0 + 55.0 + 60.0 * k as f64;
            assert_eq!(ctx.tail.activity(at + 1.0), (*want, at), "{name}");
            c.line(&res(&format!("{:02}:{:02}", 5 + k, 2), &format!("tu{k}")), &mut ctx, &mut out);
            // finished: it lingers on the result, then the agent is thinking again
            assert_eq!(ctx.tail.activity(at + 5.0).0, *want, "{name}");
            assert_eq!(ctx.tail.activity(at + 30.0).0, Thinking, "{name}");
        }
        // a tool that says nothing about the work keeps the last kind
        c.line(&call("20:00", "tw", "TodoWrite"), &mut ctx, &mut out);
        assert_eq!(ctx.tail.activity(t0 + 16.0 * 60.0 - 5.0 + 1.0).0, Thinking);
        // a sub-agent: delegating until its result arrives, whatever else happens meanwhile
        c.line(&call("21:00", "task1", "Task"), &mut ctx, &mut out);
        let at = t0 + 17.0 * 60.0 - 5.0;
        assert_eq!(ctx.tail.activity(at + 100.0), (Delegating, at));
        c.line(&call("21:10", "tu9", "Read"), &mut ctx, &mut out);
        assert_eq!(ctx.tail.activity(at + 11.0).0, Delegating);
        c.line(&res("21:12", "tu9"), &mut ctx, &mut out);
        c.line(&res("23:00", "task1"), &mut ctx, &mut out);
        assert_eq!(ctx.tail.activity(at + 130.0).0, Thinking);
        // the persisted tail survives a round trip through the cache
        let back: crate::tokens::state::Tail = serde_json::from_str(&serde_json::to_string(&ctx.tail).unwrap()).unwrap();
        assert_eq!(back.act, ctx.tail.act);
    }
    #[test]
    fn counts_tool_calls_by_kind() {
        let l = r#"{"type":"assistant","timestamp":"2026-01-02T03:04:05.000Z","cwd":"/h/code/app","sessionId":"s1","requestId":"r1","message":{"id":"m1","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"made-up"}},{"type":"tool_use","id":"t2","name":"Read","input":{}},{"type":"text","text":"made-up"}],"usage":{"input_tokens":1,"output_tokens":2}}}"#;
        let r = rows(&[l]);
        assert_eq!(r[0].tools, [1, 0, 1, 0, 0, 0]);
        assert_eq!(rows(&[A])[0].tools, [0; 6]);
    }
    #[test]
    fn skips_synthetic_and_others() {
        let syn = A.replace("claude-sonnet-4-5", "<synthetic>");
        let user = r#"{"type":"user","message":{"role":"user","content":"usage"}}"#;
        let cost = r#"{"type":"cost-state","modelUsage":{}}"#;
        assert!(rows(&[&syn, user, cost]).is_empty());
    }
}
