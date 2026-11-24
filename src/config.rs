use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}
impl OneOrMany {
    pub fn keys(&self) -> Vec<String> {
        match self {
            OneOrMany::One(s) => vec![s.clone()],
            OneOrMany::Many(v) => v.clone(),
        }
    }
}

/// One `[[progress]]` source.
#[derive(Deserialize, Clone, Debug)]
pub struct ProgressSpec {
    /// Only used in the global config: which project this applies to.
    pub project: Option<String>,
    pub glob: String,
    #[serde(default = "d_done")]
    pub done: String,
    #[serde(default = "d_total")]
    pub total: OneOrMany,
    #[serde(default)]
    pub phase: Option<String>,
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default = "d_now")]
    pub now: String,
    #[serde(default)]
    pub label: Option<String>,
    /// Optional batch label shown in the Runs header.
    #[serde(default)]
    pub batch: Option<String>,
}
fn d_done() -> String {
    "done".into()
}
fn d_total() -> OneOrMany {
    OneOrMany::One("total".into())
}
fn d_now() -> String {
    "now".into()
}

impl ProgressSpec {
    pub fn default_for(_root: &Path) -> Self {
        ProgressSpec {
            project: None,
            glob: "**/.rootop/*.json".into(),
            done: d_done(),
            total: d_total(),
            phase: Some("phase".into()),
            start: Some("t0".into()),
            now: d_now(),
            label: None,
            batch: None,
        }
    }
}

#[derive(Deserialize, Default, Debug)]
pub struct ProjectFile {
    #[serde(default)]
    pub progress: Vec<ProgressSpec>,
}

#[derive(Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub roots: Vec<String>,
    pub tick_secs: f64,
    pub history_mins: u32,
    pub notify: bool,
    pub progress: Vec<ProgressSpec>,
    pub calm: bool,
    /// Garden animation rate while the terminal has focus (frames per second, 4–30, default 16).
    pub fps: f64,
    /// Rate while another window or pane has focus (default: the same; lower saves CPU while
    /// rootop sits in a side panel, at the cost of smoothness exactly when it is watched).
    pub fps_unfocused: f64,
    /// Folders under ~ the disk scan never enters (TCC-protected app data etc).
    pub disk_skip: Vec<String>,
    /// "auto" | "truecolor" | "256"
    pub color: String,
    /// "auto" (OSC 11 query) | "dark" | "light"
    pub theme: String,
    /// "auto" (kitty graphics when the terminal supports it) | "off" (half blocks only)
    pub graphics: String,
    /// Extra AI-agent markers: environment variables an agent exports to the processes it starts.
    pub agent: Vec<AgentSpec>,
    /// AI token usage read from coding agents' local logs (`[tokens]`)
    pub tokens: TokensCfg,
    /// The Lantern: when something needs you and the terminal is unfocused, a desktop
    /// notification through the terminal itself (OSC 9; Ghostty, iTerm2, kitty), merged, at
    /// most one a minute. No subprocess.
    pub notify_terminal: bool,
    /// v2 rewind: back after this many minutes away, offer the replay in the footer (0 = off)
    pub replay_after_mins: f64,
    /// ... and play it right away instead of offering it (default off: a returning glance is
    /// not interrupted)
    pub replay_auto: bool,
}

/// `[tokens] enabled = true, cost = false`
#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
pub struct TokensCfg {
    /// read Claude Code / Codex / Gemini CLI logs for per-project token usage
    pub enabled: bool,
    /// show offline ≈$ estimates from the start (`$` toggles them)
    pub cost: bool,
}
impl Default for TokensCfg {
    fn default() -> Self {
        TokensCfg { enabled: true, cost: false }
    }
}

/// `[[agent]] session = "MY_AGENT_SESSION_ID"`, optional `pid = "MY_AGENT_PID"`, `name = "my-agent"`.
#[derive(Deserialize, Debug, Clone)]
pub struct AgentSpec {
    pub session: String,
    #[serde(default)]
    pub pid: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
}
impl Default for Config {
    fn default() -> Self {
        Config {
            roots: vec!["~/code".into(), "~/projects".into(), "~/src".into(), "~/dev".into()],
            // measured: a data tick costs about 1.5 ms (≈ +0.07% of a core going from 2 s to 1 s);
            // 1 s readings are blended with the previous tick's so the digits don't jump
            tick_secs: 1.0,
            history_mins: 10,
            notify: false,
            // off by default: OS notifications carry run and project names onto the lock screen
            // and into screen shares; opt in with `notify_terminal = true`
            notify_terminal: false,
            progress: vec![],
            calm: false,
            // measured (paired live runs, 2026-11-23): with the cached garden backdrops 16 fps costs
            // +11–14% over what 12 fps cost before them; 20 fps would be about +47%
            fps: 16.0,
            fps_unfocused: 16.0,
            disk_skip: vec![
                "~/Library/Containers".into(),
                "~/Library/Group Containers".into(),
                "~/Library/Mail".into(),
                "~/Library/Messages".into(),
                "~/Library/Safari".into(),
                "~/Library/Photos".into(),
                "~/Pictures/Photos Library.photoslibrary".into(),
                "~/.Trash".into(),
            ],
            color: "auto".into(),
            theme: "auto".into(),
            graphics: "auto".into(),
            agent: vec![],
            tokens: TokensCfg::default(),
            replay_after_mins: 10.0, // v2 rewind
            replay_auto: false,
        }
    }
}

pub fn expand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        PathBuf::from(crate::sys::home()).join(rest)
    } else if p == "~" {
        PathBuf::from(crate::sys::home())
    } else {
        PathBuf::from(p)
    }
}

pub fn config_path() -> PathBuf {
    expand("~/.config/rootop/config.toml")
}

/// The fastest data tick: 60 updates a second (`--hz 60`).
pub const MIN_TICK: f64 = 1.0 / 60.0;

/// `--hz N`: N data updates a second, as a tick (0.1 to 60 Hz).
pub fn tick_of_hz(hz: f64) -> f64 {
    let hz = if hz.is_finite() { hz } else { 1.0 };
    (1.0 / hz.clamp(0.1, 60.0)).clamp(MIN_TICK, 10.0)
}

/// The refresh steps `+` / `-` walk (seconds per tick).
pub const TICKS: [f64; 17] = [1.0 / 60.0, 1.0 / 30.0, 1.0 / 24.0, 1.0 / 12.0, 0.125, 0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];

/// How a tick reads in the header and the flash: `8hz` below a second, `2s` from a second up.
pub fn rate_label(tick: f64) -> String {
    if tick < 1.0 { format!("{:.0}hz", 1.0 / tick) } else { format!("{tick}s") }
}

pub fn load() -> (Config, Option<String>) {
    let p = config_path();
    match std::fs::read_to_string(&p) {
        Ok(s) => match toml::from_str::<Config>(&s) {
            Ok(mut c) => {
                c.tick_secs = c.tick_secs.clamp(MIN_TICK, 10.0);
                c.fps = c.fps.clamp(4.0, 30.0);
                c.fps_unfocused = c.fps_unfocused.clamp(2.0, c.fps);
                (c, None)
            }
            Err(e) => (Config::default(), Some(format!("config error: {e}"))),
        },
        Err(_) => (Config::default(), None),
    }
}

pub fn load_project_file(root: &Path) -> Option<Result<ProjectFile, String>> {
    let p = root.join(".rootop.toml");
    let s = std::fs::read_to_string(p).ok()?;
    Some(toml::from_str::<ProjectFile>(&s).map_err(|e| e.to_string()))
}

#[cfg(test)]
mod rate_tests {
    use super::*;

    #[test]
    fn hz_maps_to_a_tick_and_back_to_a_label() {
        assert_eq!(tick_of_hz(1.0), 1.0);
        assert_eq!(tick_of_hz(8.0), 0.125);
        assert_eq!(tick_of_hz(24.0), 1.0 / 24.0);
        assert_eq!(tick_of_hz(60.0), 1.0 / 60.0);
        assert_eq!(tick_of_hz(500.0), 1.0 / 60.0); // capped at 60 Hz
        assert_eq!(rate_label(1.0 / 60.0), "60hz");
        assert_eq!(rate_label(1.0 / 30.0), "30hz");
        assert_eq!(rate_label(1.0 / 24.0), "24hz");
        assert_eq!(rate_label(1.0 / 12.0), "12hz");
        assert_eq!(tick_of_hz(0.01), 10.0);
        assert_eq!(rate_label(0.125), "8hz");
        assert_eq!(rate_label(0.5), "2hz");
        assert_eq!(rate_label(1.0), "1s");
        assert_eq!(rate_label(2.0), "2s");
    }
}
