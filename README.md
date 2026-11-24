<p align="center"><img src="assets/brand/wordmark.png" alt="rootop" width="488"></p>

<h3 align="center">See what your AI agents are running. As a garden.</h3>

<p align="center"><img src="assets/hero.gif" alt="training runs as sprouts in a pixel-art garden" width="100%"></p>

<p align="center">Every job your coding agents start becomes a sprout that grows with its progress.<br>Above them stands the Guardian Tree — its crown is your disk, its trunk is swap, its roots are memory,<br>its blossoms are today's AI tokens. Bees are agent sessions, the weather is CPU.</p>

<table>
<tr>
<td align="center"><img src="assets/calm.gif" alt="calm"><br><sub><b>Calm</b> &nbsp;&lt;30% cpu</sub></td>
<td align="center"><img src="assets/busy.gif" alt="busy"><br><sub><b>Busy</b> &nbsp;30–75%</sub></td>
</tr>
<tr>
<td align="center"><img src="assets/sweaty.gif" alt="sweaty"><br><sub><b>Sweaty</b> &nbsp;75–92%</sub></td>
<td align="center"><img src="assets/onfire.gif" alt="on fire"><br><sub><b>On fire</b> &nbsp;&gt;92% or throttling</sub></td>
</tr>
</table>

<p align="center"><img src="assets/day.gif" alt="the sky follows your local time" width="100%"><br><sub>The sky follows your clock</sub></p>

## Which agent started that?

<p align="center"><img src="assets/ops.png" alt="ops view with agent session tags" width="100%"></p>

`◆a3f9c1` is the agent session that launched each process — even a render or training job the process tree has lost track of.

## Where the tokens go

<p align="center"><img src="assets/tokens.png" alt="tokens page: live burn per session, totals, splits and an hour-of-day heatmap" width="100%"></p>

Live burn per agent session, today / 7 d / 30 d, split by project, agent and model — read from local agent logs, never message text. [More →](docs/tokens.md)

## Install

macOS or Linux, Rust 1.88+.

```bash
cargo install --git https://github.com/rzcheng/rootop
```

```bash
rootop --demo
```

`--demo` plays a scripted garden: every mood, event and strain level. Then run `rootop` for the real thing.

Ghostty, kitty and WezTerm get the hi-res garden; other terminals get a half-block version.

`tab` / `1`–`6` views (ops, machine, runs, timeline, disk, tokens) · `!` what needs you · `l` look closer · `[` `]` rewind · `R` replay · `g` garden size · `z` calm · `q` quit

`--hz N` data updates per second (default 1) · `--fps N` animation frames (default 16) · `rootop --postcard` writes an animated GIF of your garden

Projects are folders under `~/code`, `~/projects`, `~/src` or `~/dev`. To change that, or to track another agent by the session variable it exports, edit `~/.config/rootop/config.toml`:

```toml
roots = ["~/work"]

[[agent]]
session = "MY_AGENT_SESSION_ID"   # pid = "MY_AGENT_PID", name = "my-agent" are optional
```

Report progress from any training loop (copy [`examples/rootop_progress.py`](examples/rootop_progress.py)):

```python
from rootop_progress import report
report("lr 3e-4", step, total_steps, phase="adam", loss=float(loss))
```

## How it works

- **Agent attribution without the process tree.** Agents export their session to every child (`CLAUDE_CODE_SESSION_ID`, `CLAUDE_PID`, `AI_AGENT`, or any `[[agent]]` you add). rootop reads each new process's environment once — `sysctl(KERN_PROCARGS2)` on macOS, `/proc/<pid>/environ` on Linux — and keeps only those keys; no tokens or paths are copied. This works where tree-walking fails: jobs end up parented under app helpers, `launchd` or `init`, and an agent's wrapper shell exports the variables *after* exec, so only the jobs it launches carry them. [More →](docs/agent-attribution.md)
- **No subprocesses, no sudo.** libproc, Mach and IOKit on macOS; `/proc` and `/sys` on Linux. Each process's static info is read once and cached on `(pid, start time)`.
- **A living scene at ~1% of one core.** Static layers are cached and all motion is a function of elapsed time, never frame count. Half-block mode sends only the cells that changed; graphics mode hands frames to the terminal through shared memory (~100 bytes per frame) and skips unchanged ones. Event animations are capped at 300 burst frames a minute.
- **Nothing pops.** Every actor enters, moves and leaves on an eased path, even through a window resize, and `tools/popscan.py` checks recordings for anything that appears or vanishes in one frame. [More →](docs/motion.md)
- **Disk without rescans.** One paced pass over `~` (allocated blocks, low CPU and I/O priority), cached. On macOS, FSEvents names the folders that changed and a live Spotlight query finds big new files; on Linux, top-level folders are re-walked every 30 minutes.

<sub>MIT · the Sprouts are original characters</sub>
