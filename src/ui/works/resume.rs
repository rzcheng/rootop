//! `y`: the picked session's resume command, put on the clipboard by the terminal itself (OSC 52,
//! an escape written to it: no program is run).

/// The command that picks a session up again, where its agent has one. It only finds sessions of
/// the folder it is run in, or says which folder to go to.
pub fn command(provider: &str, id: &str) -> Option<String> {
    // (an id goes into a shell: only what an id is made of, and never something read as a flag)
    let plain = id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && id.starts_with(|c: char| c.is_ascii_alphanumeric());
    if !plain {
        return None;
    }
    match provider {
        "claude" => Some(format!("claude --resume {id}")),
        "codex" => Some(format!("codex resume {id}")),
        "gemini" => Some(format!("gemini --resume {id}")),
        // (a ChatGPT work chat lives in its app)
        _ => None,
    }
}

/// The escape that puts `s` on the clipboard.
pub fn osc52(s: &str) -> Vec<u8> {
    let mut out = b"\x1b]52;c;".to_vec();
    out.extend(base64(s.as_bytes()));
    out.push(7);
    out
}

fn base64(b: &[u8]) -> Vec<u8> {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = vec![];
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for j in 0..4 {
            out.push(if j <= c.len() { A[(n >> (18 - 6 * j)) as usize & 63] } else { b'=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_agent_has_its_own_command_or_none() {
        assert_eq!(command("claude", "a3f9c1d2-00ff").as_deref(), Some("claude --resume a3f9c1d2-00ff"));
        assert_eq!(command("codex", "019a").as_deref(), Some("codex resume 019a"));
        assert_eq!(command("gemini", "77b0").as_deref(), Some("gemini --resume 77b0"));
        assert_eq!(command("chatgpt", "77b0"), None);
        for bad in ["", "a b", "a;b", "$(x)", "-p", "--help", "a\nb"] {
            assert_eq!(command("claude", bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_escape_carries_the_text_in_base64() {
        for (s, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy"), ("a?>~", "YT8+fg==")] {
            assert_eq!(osc52(s), format!("\x1b]52;c;{b}\x07").into_bytes(), "{s:?}");
        }
    }
}
