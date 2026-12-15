//! Gemini CLI: `~/.gemini/tmp/<projectHash>/chats/*.json`, one JSON document per chat that is
//! rewritten whole on every update. `projectHash` is the SHA-256 of the project root, so it is
//! matched by hashing the known project folders. Rows are only counted when newer than the last
//! counted timestamp of that file, so a rewrite never counts a message twice.

use super::source::{Ctx, Layout, Row, Source, Usage};
use super::util::{fnv, iso, sha256_hex};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

pub struct Gemini {
    pub home: String,
    /// projectHash → project path, built from the project roots' child folders
    hashes: HashMap<String, String>,
}

impl Gemini {
    pub fn new(home: &str, roots: &[String]) -> Self {
        let mut hashes = HashMap::new();
        if std::fs::metadata(format!("{home}/.gemini/tmp")).is_ok() {
            for r in roots {
                hashes.insert(sha256_hex(r.as_bytes()), r.clone());
                if let Ok(rd) = std::fs::read_dir(r) {
                    for e in rd.flatten() {
                        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                            let p = e.path().to_string_lossy().into_owned();
                            hashes.insert(sha256_hex(p.as_bytes()), p);
                        }
                    }
                }
            }
        }
        Gemini { home: home.into(), hashes }
    }
}

#[derive(Deserialize)]
struct Doc {
    #[serde(rename = "sessionId", default)]
    session: String,
    #[serde(rename = "projectHash", default)]
    project_hash: String,
    #[serde(default)]
    messages: Vec<Msg>,
}
#[derive(Deserialize)]
struct Msg {
    #[serde(default)]
    id: String,
    #[serde(default)]
    timestamp: String,
    #[serde(default)]
    model: String,
    tokens: Option<T>,
}
#[derive(Deserialize)]
struct T {
    #[serde(default)]
    input: u64,
    #[serde(default)]
    output: u64,
    #[serde(default)]
    cached: u64,
    #[serde(default)]
    thoughts: u64,
}

impl Source for Gemini {
    fn name(&self) -> &'static str {
        "gemini"
    }
    fn dirs(&self) -> Vec<String> {
        vec![format!("{}/.gemini/tmp", self.home)]
    }
    fn wants(&self, p: &Path) -> bool {
        p.extension().map(|e| e == "json").unwrap_or(false) && p.parent().and_then(|d| d.file_name()).map(|n| n == "chats").unwrap_or(false)
    }
    fn layout(&self) -> Layout {
        Layout::Whole
    }
    fn whole(&self, doc: &[u8], path: &Path, ctx: &mut Ctx, out: &mut Vec<Row>) {
        let Ok(d) = serde_json::from_slice::<Doc>(doc) else { return };
        let hash = if d.project_hash.is_empty() {
            // <hash>/chats/<file>.json
            path.parent().and_then(|c| c.parent()).and_then(|h| h.file_name()).and_then(|n| n.to_str()).unwrap_or("").to_string()
        } else {
            d.project_hash.clone()
        };
        let cwd = self.hashes.get(&hash).cloned().unwrap_or_default();
        ctx.session = d.session.clone();
        for m in d.messages {
            let Some(t) = m.tokens else { continue };
            // input includes the cached part; thoughts are billed as output
            let cached = t.cached.min(t.input);
            let u = Usage { input: t.input - cached, output: t.output + t.thoughts, cache_read: cached, cache_write_5m: 0, cache_write_1h: 0 };
            if u.is_zero() {
                continue;
            }
            out.push(Row {
                ts: iso(&m.timestamp),
                key: fnv(format!("{}:{}", d.session, m.id).as_bytes()),
                model: if m.model.is_empty() { "gemini".into() } else { m.model },
                cwd: cwd.clone(),
                session: d.session.clone(),
                usage: u,
                ..Default::default()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_hash_and_splits() {
        let mut g = Gemini { home: "/x".into(), hashes: HashMap::new() };
        g.hashes.insert(sha256_hex(b"/h/code/site"), "/h/code/site".into());
        let doc = format!(
            r#"{{"sessionId":"g1","projectHash":"{}","messages":[{{"id":"a","type":"user","content":"made-up"}},{{"id":"b","timestamp":"2026-01-02T03:04:05Z","type":"gemini","model":"gemini-2.5-pro","tokens":{{"input":100,"output":10,"cached":40,"thoughts":5,"total":155}}}}]}}"#,
            sha256_hex(b"/h/code/site")
        );
        let mut out = vec![];
        g.whole(doc.as_bytes(), Path::new("/x/chats/c.json"), &mut Ctx::default(), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].usage, Usage { input: 60, output: 15, cache_read: 40, cache_write_5m: 0, cache_write_1h: 0 });
        assert_eq!(out[0].cwd, "/h/code/site");
    }
}
