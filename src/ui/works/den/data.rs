//! What an agent's page has to say, from everything rootop knows of it. Pure: no drawing, no clock
//! but `now`.

use crate::tokens::page::{Page, Sess};
use crate::tokens::state::Activity;
use crate::tokens::story::{Story, What};
use crate::ui::color::{Rgb, hex};
use crate::ui::works::board::{self, Agent, Board, Doing, Prob, Wait};

/// A process its session launched.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub name: String,
    /// its arguments, short
    pub what: String,
    /// % of one core
    pub cpu: f32,
    pub mem: u64,
    pub up: f64,
    /// the run it is, and how far (0..1), where it reports its progress
    pub run: Option<(String, f32)>,
}

/// One agent's page.
pub struct Facts<'a> {
    pub b: &'a Board,
    /// which one
    pub i: usize,
    pub a: &'a Agent,
    pub sess: Option<&'a Sess>,
    /// None: its log has none (or it was not read yet)
    pub story: Option<&'a Story>,
    pub procs: &'a [Proc],
    /// work tokens a minute, lately (the last 10 minutes in 30 s bins; empty: not known)
    pub spark: &'a [f32],
    pub rate: f32,
    pub now: f64,
    pub show_cost: bool,
}

impl<'a> Facts<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn of(b: &'a Board, i: usize, page: &'a Page, story: Option<&'a Story>, procs: &'a [Proc], rate: f32, now: f64, show_cost: bool) -> Facts<'a> {
        let a = &b.agents[i];
        let at = page.sess.iter().position(|s| s.id == a.id);
        let spark = at.and_then(|k| page.live.iter().find(|l| l.i == k)).map_or(&[][..], |l| &l.spark[..]);
        Facts { b, i, a, sess: at.map(|k| &page.sess[k]), story, procs, spark, rate, now, show_cost }
    }

    /// Its processes are known: only Claude Code marks what it launches (others, when the
    /// config names their marker: then there is something to show).
    pub fn tagged(&self) -> bool {
        self.a.provider == "claude" || !self.procs.is_empty()
    }

    /// The others on its project, in the board's order.
    pub fn near(&self) -> Vec<usize> {
        (0..self.b.agents.len()).filter(|&j| j != self.i && self.b.agents[j].project == self.a.project).collect()
    }

    /// Helpers still out, and back.
    pub fn helpers(&self) -> Vec<&crate::tokens::story::Helper> {
        let mut v: Vec<_> = self.story.map_or(vec![], |s| s.helpers.iter().collect());
        v.sort_by(|a, b| (a.end > 0.0).cmp(&(b.end > 0.0)).then(b.end.max(b.at).total_cmp(&a.end.max(a.at))));
        v
    }

    /// When it was at work, as far as its log tells: see [`turns`].
    pub fn turns(&self) -> Vec<(f64, f64)> {
        // (one that asks you something stopped when it asked)
        let till = if self.a.waiting().is_some() || self.a.put_off.is_some() { self.a.since } else { self.now };
        self.story.map_or(vec![], |st| turns(st, till))
    }

    /// Of the time its log tells: the seconds it was at work, and those it waited for you.
    pub fn shares(&self) -> Option<(f64, f64)> {
        let first = self.story?.beats.first()?.at;
        let work: f64 = self.turns().iter().map(|t| t.1 - t.0).sum();
        Some((work, (self.now - first - work).max(0.0)))
    }

    /// When its turn began: your last prompt.
    pub fn turn(&self) -> Option<f64> {
        self.story?.beats.iter().rev().find(|b| b.what == What::You).map(|b| b.at)
    }
}

/// What it is seen doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Pose {
    /// asks you something: rings for you
    Ask,
    /// its turn is over: holds out what it wrote
    Done,
    Write,
    Read,
    Run,
    Think,
    Web,
    /// sends helpers out
    Lead,
    /// at work, on what the log doesn't say
    Tinker,
    Idle,
    Nap,
    /// working, but silent for long
    Stall,
    /// held by a limit
    Limit,
    Crash,
}

/// The light its state gives the room.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Mood {
    /// it waits for you: the one warm one
    Warm,
    Lively,
    Soft,
    Moon,
    Cold,
}

pub fn mood(p: Pose) -> Mood {
    match p {
        Pose::Ask | Pose::Done => Mood::Warm,
        Pose::Nap => Mood::Moon,
        Pose::Idle | Pose::Stall => Mood::Soft,
        Pose::Limit | Pose::Crash => Mood::Cold,
        _ => Mood::Lively,
    }
}

/// What an agent is seen doing.
pub fn pose(a: &Agent) -> Pose {
    match (a.doing, &a.prob) {
        (Doing::Wait(Wait::Ask), _) => Pose::Ask,
        (_, Prob::Crashed(_)) => Pose::Crash,
        (_, Prob::Limited(_)) => Pose::Limit,
        (Doing::Wait(Wait::Done), _) => Pose::Done,
        (Doing::Work(_), Prob::Stalled(_)) => Pose::Stall,
        (Doing::Work(k), _) => match k {
            Activity::Writing => Pose::Write,
            Activity::Reading => Pose::Read,
            Activity::Running => Pose::Run,
            Activity::Thinking => Pose::Think,
            Activity::Web => Pose::Web,
            Activity::Delegating => Pose::Lead,
            Activity::None => Pose::Tinker,
        },
        (Doing::Idle, _) => Pose::Idle,
        (Doing::Nap, _) => Pose::Nap,
    }
}

// ------------------------------------------------------------------ kinds of step: lane, colour, word

/// The tapestry's lanes, and the colour each kind of step has everywhere on the page.
pub const LANES: [(&str, Rgb); 5] =
    [("read", hex(0x46b8a6)), ("edit", hex(0x86cc66)), ("run", hex(0x9a80f0)), ("web", hex(0x56a8f0)), ("helpers", hex(0xdc7cba))];
pub const YOU: Rgb = hex(0xefe6d0);
pub const OTHER: Rgb = hex(0x8c96b4);
pub const BAD: Rgb = hex(0xe0607c);

pub fn lane(w: What) -> Option<usize> {
    match w {
        What::Read => Some(0),
        What::Edit => Some(1),
        What::Run | What::Tool => Some(2),
        What::Web => Some(3),
        What::Helper => Some(4),
        _ => None,
    }
}

pub fn colour(w: What) -> Rgb {
    match w {
        What::You | What::Asks => YOU,
        What::Failed => BAD,
        What::Tool => OTHER,
        w => lane(w).map_or(OTHER, |l| LANES[l].1),
    }
}

/// The colours of what fills the context ([`crate::tokens::story::PARTS`]).
pub const FILL: [Rgb; 6] = [hex(0x52649c), YOU, LANES[0].1, LANES[2].1, LANES[3].1, LANES[1].1];

// ------------------------------------------------------------------ the journal

/// A line of the journal: a step, several alike in a row, or a wait.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub at: f64,
    /// 0: not over
    pub end: f64,
    /// None: it waited for you
    pub what: Option<What>,
    pub text: String,
    pub n: usize,
    pub bad: bool,
}

impl Row {
    pub fn verb(&self) -> &'static str {
        match self.what {
            None => "waited",
            Some(What::You) => "you",
            Some(What::Says) => "says",
            Some(What::Read) => "read",
            Some(What::Edit) => "edit",
            Some(What::Run) => "run",
            Some(What::Web) => "web",
            Some(What::Helper) => "helper",
            Some(What::Tool) => "tool",
            Some(What::Asks) => "asks",
            Some(What::Done) => "done",
            Some(What::Stopped) => "stopped",
            Some(What::Failed) => "failed",
            Some(What::Compacted) => "context",
        }
    }
}

/// A wait for you shorter than this is not worth a line.
const WAITED_S: f64 = 20.0;

/// The journal, the newest first: alike steps in a row are one line, and between a finished turn
/// and your next prompt stands how long it waited.
pub fn journal(st: &Story) -> Vec<Row> {
    let mut v: Vec<Row> = vec![];
    let mut names: Vec<String> = vec![];
    let mut rest: Option<f64> = None;
    for b in &st.beats {
        if b.what == What::You
            && let Some(t) = rest.take().filter(|t| b.at - t > WAITED_S)
        {
            v.push(Row { at: t, end: b.at, what: None, text: "for you".into(), n: 1, bad: false });
        }
        if matches!(b.what, What::Done | What::Stopped | What::Failed) {
            rest = Some(b.at);
        }
        let alike = matches!(b.what, What::Read | What::Edit | What::Web) && !b.bad;
        match v.last_mut().filter(|r| alike && r.what == Some(b.what) && !r.bad) {
            Some(r) => {
                r.end = if b.open() { 0.0 } else { b.end };
                r.n += 1;
                if !names.contains(&b.text) {
                    names.push(b.text.clone());
                }
                r.text = names.join(", ");
            }
            None => {
                names = vec![b.text.clone()];
                v.push(Row { at: b.at, end: if b.open() { 0.0 } else { b.end }, what: Some(b.what), text: b.text.clone(), n: 1, bad: b.bad });
            }
        }
    }
    v.reverse();
    v
}

/// The stretch of time the tapestry shows: (from, to). All that is told, an hour and a half at most
/// and ten minutes at least.
pub fn span(st: &Story, now: f64) -> (f64, f64) {
    let first = st.beats.first().map_or(now, |b| b.at);
    ((first - 5.0).clamp(now - 5400.0, now - 600.0), now)
}

/// When it was at work: (from, to) of each stretch, `till` the last one's end while it is on it.
/// Between them it waited for you: for your next prompt, or for the answer to a question.
pub fn turns(st: &Story, till: f64) -> Vec<(f64, f64)> {
    let mut v = vec![];
    let mut on: Option<f64> = None;
    for b in &st.beats {
        match b.what {
            // (a prompt while it works belongs to the same turn)
            What::You => {
                on.get_or_insert(b.at);
            }
            What::Done | What::Stopped | What::Failed => v.push((on.take().unwrap_or(st.beats[0].at), b.at)),
            What::Asks if b.end > 0.0 => {
                v.push((on.unwrap_or(st.beats[0].at), b.at));
                on = Some(b.end);
            }
            _ => {}
        }
    }
    if let Some(t) = on.or((v.is_empty() && !st.beats.is_empty()).then(|| st.beats[0].at)) {
        v.push((t, till.max(t)));
    }
    v
}

// ------------------------------------------------------------------ the words of the "now" board

/// What stands at the top: the state, and how long.
pub fn headline(f: &Facts) -> (String, String) {
    let a = f.a;
    if let Some(s) = a.put_off {
        return ("put off by you".into(), format!("{} more", board::age(s)));
    }
    let age = board::age(board::now_for(a, f.now));
    let s = match (a.waiting(), &a.prob) {
        (Some(Wait::Ask), _) => "asks you",
        (_, Prob::Crashed(_)) => "its last turn crashed",
        (_, Prob::Limited(_)) => "rate limited",
        (Some(Wait::Done), _) => "your turn",
        (_, Prob::Stalled(_)) => "gone quiet",
        _ => {
            return (
                board::now_at(a),
                board::age(if matches!(a.doing, Doing::Work(_)) && a.act_since > a.since { f.now - a.act_since } else { f.now - a.since }),
            );
        }
    };
    (s.into(), age)
}

/// The thing itself: the command, the question, the file; what it said last where nothing is
/// open. With a word before it, and a line why.
pub struct Matter {
    pub verb: String,
    pub what: String,
    pub why: Option<String>,
    pub options: Vec<String>,
}

pub fn matter(f: &Facts) -> Matter {
    let a = f.a;
    let plain = |verb: &str, what: &str| Matter { verb: verb.into(), what: what.into(), why: None, options: vec![] };
    let ask = f.story.and_then(|s| s.ask.as_ref());
    // (put off: it is out of the line, but still asks what it asked)
    let late = a.put_off.is_some() && (ask.is_some() || a.ask.is_some());
    match (a.waiting().or(late.then_some(Wait::Ask)), &a.prob) {
        (Some(Wait::Ask), _) => match (ask, &a.ask) {
            (Some(k), _) => Matter {
                verb: if k.verb == "asks" { String::new() } else { k.verb.clone() },
                what: k.what.clone(),
                why: k.why.clone(),
                options: k.options.clone(),
            },
            // (the peek's line says it with its verb)
            (None, Some(s)) => plain("", s.trim_start_matches("asks: ")),
            (None, None) => plain("", &format!("{}: its log doesn't say what", board::now_at(a))),
        },
        (_, Prob::Crashed(_)) => {
            let last = f.story.and_then(|s| s.beats.iter().rev().find(|b| b.what == What::Failed)).map(|b| b.text.as_str());
            Matter { why: Some("Nothing runs now; a new prompt starts it again.".into()), ..plain("", last.unwrap_or("The last turn ended in an API error.")) }
        }
        (_, Prob::Limited(r)) if r.is_empty() => plain("", "Held by its plan's limit; the log doesn't say until when."),
        (_, Prob::Limited(r)) => plain("", &format!("Held by its plan's limit until {r}.")),
        (Some(Wait::Done), _) => plain("", said(f).unwrap_or("It finished its turn and waits for your next prompt.")),
        // (what it hangs on, where the log says)
        (_, Prob::Stalled(s)) => {
            let quiet = format!("Nothing new in its log for {}.", board::age(*s));
            match ask {
                Some(k) => Matter { why: Some(quiet), ..plain(&k.verb, &k.what) },
                None => plain("", &quiet),
            }
        }
        _ => match (ask, a.doing) {
            (Some(k), Doing::Work(_)) => Matter { verb: k.verb.clone(), what: k.what.clone(), why: k.why.clone(), options: vec![] },
            (None, Doing::Work(_)) => plain("", said(f).unwrap_or("Its log doesn't say on what.")),
            _ => plain("", said(f).unwrap_or("Nothing to do.")),
        },
    }
}

/// Its last words.
pub fn said<'a>(f: &Facts<'a>) -> Option<&'a str> {
    f.story.and_then(|s| s.said.as_deref()).or(f.a.last_msg.as_deref())
}

/// To-dos: (done, all, the one it is on or the next).
pub fn tasks(st: &Story) -> Option<(usize, usize, Option<&str>)> {
    use crate::tokens::story::Mark;
    if st.todos.is_empty() {
        return None;
    }
    let done = st.todos.iter().filter(|t| t.mark == Mark::Done).count();
    let on = st.todos.iter().find(|t| t.mark == Mark::Now).or_else(|| st.todos.iter().find(|t| t.mark == Mark::Open));
    Some((done, st.todos.len(), on.map(|t| t.text.as_str())))
}

/// Whose agent it is, by its name: "Claude", "ChatGPT".
pub fn brand(provider: &str) -> String {
    match provider {
        "chatgpt" => "ChatGPT".into(),
        "" => "unknown agent".into(),
        p => crate::tokens::peek::capital(p),
    }
}

/// "1.2G", "340M".
pub fn bytes(n: u64) -> String {
    let m = n as f64 / (1 << 20) as f64;
    if m >= 1000.0 { format!("{:.1}G", m / 1024.0) } else { format!("{m:.0}M") }
}

/// "48s", "2m 10s", "1h 5m".
pub fn long(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    match s {
        0..60 => format!("{s}s"),
        60..600 => format!("{}m {:02}s", s / 60, s % 60),
        600..3600 => format!("{}m", s / 60),
        _ => format!("{}h {:02}m", s / 3600, s / 60 % 60),
    }
}

/// "14:02", the local time.
pub fn clock(t: f64) -> String {
    let s = (t as i64 + crate::tokens::util::utc_offset(t as i64)).rem_euclid(86400);
    format!("{:02}:{:02}", s / 3600, s / 60 % 60)
}
