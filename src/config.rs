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
    /// Garden animation rate while the terminal has focus (frames per second, 4–60, default 24).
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
    /// "hd" (default): the Sky Garden at twice the kitty density, for graphics terminals whose
    /// cells are at least 12×24 device px (otherwise the standard look is used).
    /// "sd" | "lowres" | "standard": the standard look, lighter on CPU (see `Config::hd`)
    pub garden_density: String,
    /// Extra AI-agent markers: environment variables an agent exports to the processes it starts.
    pub agent: Vec<AgentSpec>,
    /// AI token usage read from coding agents' local logs (`[tokens]`)
    pub tokens: TokensCfg,
    /// what may appear in the garden besides the work itself (`[garden]`)
    pub garden: GardenCfg,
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

/// `[tokens] enabled = true, cost = false, value = true`, and price overrides:
/// `[tokens.prices."model-prefix"] input = 2.0, output = 10.0, cache_read = 0.1` ($ per million).
#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
pub struct TokensCfg {
    /// read Claude Code / Codex / Gemini CLI logs for per-project token usage
    pub enabled: bool,
    /// show offline ≈$ estimates from the start in the Ops and Machine views (`$` toggles them)
    pub cost: bool,
    /// the Tokens page shows the ≈$ value of the tokens (`$` on that page toggles it)
    pub value: bool,
    /// price rows that add to or replace the built-in table, by model-name prefix
    pub prices: std::collections::BTreeMap<String, PriceCfg>,
}
impl Default for TokensCfg {
    fn default() -> Self {
        TokensCfg { enabled: true, cost: false, value: true, prices: Default::default() }
    }
}

/// `[garden] seasons = true, rain = true, visitors = true, border = true, week = true,
/// hemisphere = "auto"`: each of the garden's extras can be left out.
#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
pub struct GardenCfg {
    /// the season's litter, trees and flecks on the land
    pub seasons: bool,
    /// a shower while more work waits than there are cores
    pub rain: bool,
    /// the giants on the horizon (a record day of tokens, a run over 24 hours)
    pub visitors: bool,
    /// the perennials beside the tree (days with agents)
    pub border: bool,
    /// the week scene (`v`)
    pub week: bool,
    /// "auto" (from the time zone's summer time) | "north" | "south": whose seasons
    pub hemisphere: String,
}
impl Default for GardenCfg {
    fn default() -> Self {
        GardenCfg { seasons: true, rain: true, visitors: true, border: true, week: true, hemisphere: "auto".into() }
    }
}

/// One `[tokens.prices."prefix"]` row, $ per million tokens. Left out: cache reads cost 0.1× input,
/// cache writes 1.25× (5-minute) and 2× (1-hour) input; `long_*` default to the base rates.
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct PriceCfg {
    pub input: f64,
    pub output: f64,
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
    pub cache_write_1h: Option<f64>,
    /// prompts over this many tokens are billed at the `long_*` rates
    pub long_over: Option<u64>,
    pub long_input: Option<f64>,
    pub long_output: Option<f64>,
    pub long_cache_read: Option<f64>,
    /// "YYYY-MM-DD": the row applies from this local day on
    pub since: Option<String>,
}

impl TokensCfg {
    /// The override rows for `tokens::prices::set_overrides` (rows with a bad date are skipped).
    pub fn price_rows(&self) -> Vec<crate::tokens::prices::Price> {
        use crate::tokens::prices::{Price, Rates, day_of};
        let rates = |i: f64, o: f64, r: Option<f64>, w: Option<f64>, w1: Option<f64>| Rates {
            input: i,
            output: o,
            read: r.unwrap_or(i * 0.1),
            write_5m: w.unwrap_or(i * 1.25),
            write_1h: w1.unwrap_or(i * 2.0),
        };
        self.prices
            .iter()
            .filter(|(k, c)| !k.is_empty() && c.input >= 0.0 && c.output >= 0.0)
            .filter_map(|(k, c)| {
                let since = match &c.since {
                    Some(d) => day_of(d)?,
                    None => i32::MIN,
                };
                let base = rates(c.input, c.output, c.cache_read, c.cache_write, c.cache_write_1h);
                let long = c.long_over.map(|n| {
                    let li = c.long_input.unwrap_or(c.input);
                    (n, rates(li, c.long_output.unwrap_or(c.output), c.long_cache_read.or(Some(base.read * li / c.input.max(1e-9))), None, None))
                });
                Some(Price { prefix: k.clone(), since, base, long })
            })
            .collect()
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
            // 16 readings a second (2026-11-28): the CPU graph's fast part gets a dot column per
            // reading; readings under 1.5 s apart are blended (~2 s), so the digits stay steady.
            // The per-process scan stays at most twice a second whatever the rate (`FULL_EVERY`)
            tick_secs: 1.0 / 16.0,
            history_mins: 10,
            notify: false,
            // off by default: OS notifications carry run and project names onto the lock screen
            // and into screen shares; opt in with `notify_terminal = true`
            notify_terminal: false,
            progress: vec![],
            calm: false,
            // 24 fps (2026-11-28), was 16: smoother motion; docs/how-it-works.md has the cost
            fps: 24.0,
            fps_unfocused: 24.0,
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
            garden_density: "hd".into(),
            agent: vec![],
            tokens: TokensCfg::default(),
            garden: GardenCfg::default(),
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

/// The names that pick the standard (lighter) look: `--sd`, `--lowres`, `--standard`.
pub const SD_NAMES: [&str; 3] = ["sd", "lowres", "standard"];

impl Config {
    /// HD asked for: the default, unless `garden_density` names the standard look. It still
    /// applies only in graphics terminals with big cells (`Caps::hd_on`).
    pub fn hd(&self) -> bool {
        !SD_NAMES.contains(&self.garden_density.trim().to_ascii_lowercase().as_str())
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
pub const TICKS: [f64; 18] = [1.0 / 60.0, 1.0 / 30.0, 1.0 / 24.0, 1.0 / 16.0, 1.0 / 12.0, 0.125, 0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];

/// How a tick reads in the header and the flash: `8hz` below a second, `2s` from a second up.
pub fn rate_label(tick: f64) -> String {
    // whole numbers as such, others to one place (--hz 1.5 is "1.5hz", --hz 0.3 "3.3s")
    let num = |v: f64| if (v - v.round()).abs() < 0.05 { format!("{:.0}", v) } else { format!("{v:.1}") };
    if tick < 1.0 { format!("{}hz", num(1.0 / tick)) } else { format!("{}s", num(tick)) }
}

impl Config {
    /// Keep a hand-written config in range: rates clamped (a `nan` falls back to the default;
    /// `f64::clamp` panics on NaN bounds), and roots without a trailing slash (`~/code/`
    /// would match no process's folder).
    pub fn sanitize(&mut self) {
        let d = Config::default();
        let or = |v: f64, def: f64| if v.is_finite() { v } else { def };
        self.tick_secs = or(self.tick_secs, d.tick_secs).clamp(MIN_TICK, 10.0);
        self.fps = or(self.fps, d.fps).clamp(4.0, 60.0);
        self.fps_unfocused = or(self.fps_unfocused, self.fps).clamp(2.0, self.fps);
        self.replay_after_mins = or(self.replay_after_mins, d.replay_after_mins).max(0.0);
        let hemi = self.garden.hemisphere.trim().to_ascii_lowercase();
        self.garden.hemisphere = if ["north", "south"].contains(&hemi.as_str()) { hemi } else { "auto".into() };
        for r in &mut self.roots {
            let t = r.trim_end_matches('/');
            *r = if t.is_empty() && !r.is_empty() { "/".into() } else { t.to_string() };
        }
    }
}

pub fn load() -> (Config, Option<String>) {
    let p = config_path();
    match std::fs::read_to_string(&p) {
        Ok(s) => match toml::from_str::<Config>(&s) {
            Ok(mut c) => {
                c.sanitize();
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
mod sanitize_tests {
    use super::*;

    /// `nan` is valid TOML: it falls back to the default instead of panicking at startup; out
    /// of range values are clamped; roots lose a trailing slash.
    #[test]
    fn a_hand_written_config_is_kept_in_range() {
        let mut c: Config =
            toml::from_str("fps = nan\nfps_unfocused = nan\ntick_secs = nan\nreplay_after_mins = nan\nroots = [\"~/code/\", \"/\", \"/srv//\", \"~/dev\"]")
                .unwrap();
        c.sanitize();
        let d = Config::default();
        assert_eq!((c.fps, c.fps_unfocused, c.tick_secs, c.replay_after_mins), (d.fps, d.fps, d.tick_secs, d.replay_after_mins));
        assert_eq!(c.roots, ["~/code", "/", "/srv", "~/dev"]);
        let mut c: Config = toml::from_str("fps = 1000.0\nfps_unfocused = 0.0\ntick_secs = -1.0\nreplay_after_mins = -5.0").unwrap();
        c.sanitize();
        assert_eq!((c.fps, c.fps_unfocused, c.tick_secs, c.replay_after_mins), (60.0, 2.0, MIN_TICK, 0.0));
        let mut c: Config = toml::from_str("fps = inf\nfps_unfocused = 8.0").unwrap();
        c.sanitize();
        assert_eq!((c.fps, c.fps_unfocused), (d.fps, 8.0));
    }
}

#[cfg(test)]
mod price_cfg_tests {
    use super::*;
    #[test]
    fn price_overrides_parse_with_defaults() {
        let c: Config = toml::from_str(
            r#"
[tokens.prices."gpt-6-astra"]
input = 10.0
output = 50.0
cache_read = 1.0
since = "2026-11-01"
[tokens.prices."my-model"]
input = 2.0
output = 8.0
[tokens.prices."broken"]
input = 1.0
output = 1.0
since = "soon"
"#,
        )
        .unwrap();
        assert!(c.tokens.value, "the token page shows ≈$ value by default");
        let rows = c.tokens.price_rows();
        assert_eq!(rows.len(), 2, "a row with a bad date is skipped");
        let m = rows.iter().find(|r| r.prefix == "my-model").unwrap();
        assert_eq!((m.base.read, m.base.write_5m, m.base.write_1h), (0.2, 2.5, 4.0));
        let a = rows.iter().find(|r| r.prefix == "gpt-6-astra").unwrap();
        assert_eq!(a.since, crate::tokens::prices::day_of("2026-11-01").unwrap());
        assert_eq!(a.base.read, 1.0);
    }
}

#[cfg(test)]
mod rate_tests {
    use super::*;

    #[test]
    fn hd_is_the_default_and_three_names_pick_the_standard_look() {
        assert!(Config::default().hd());
        for n in ["sd", "lowres", "standard", "SD", " LowRes "] {
            let c = Config { garden_density: n.into(), ..Config::default() };
            assert!(!c.hd(), "{n}");
        }
        assert!(Config { garden_density: "hd".into(), ..Config::default() }.hd());
    }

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
        assert_eq!(rate_label(tick_of_hz(0.3)), "3.3s");
        assert_eq!(rate_label(tick_of_hz(1.5)), "1.5hz");
        assert_eq!(rate_label(tick_of_hz(2.5)), "2.5hz");
        assert_eq!(rate_label(tick_of_hz(0.1)), "10s");
    }
}
