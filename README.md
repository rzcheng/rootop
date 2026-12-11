<p align="center"><img src="assets/brand/wordmark.png" alt="rootop" width="488"></p>

<h3 align="center">See what your AI agents are running. As a garden.</h3>

<p align="center"><img src="assets/hero.gif" alt="the Sky Garden: training runs as sprouts on a floating island, bees for agent sessions, the Cloud Pine on the right, the runs table below" width="100%"></p>

<p align="center">Every job your coding agents start becomes a sprout that grows with its progress.<br>Beside them stands the Guardian Tree, a Cloud Pine: a sap gauge in its trunk is your disk, its vessels are swap, its roots are memory,<br>its blossoms are today's AI tokens. Bees are agent sessions, the weather is CPU.</p>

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

<p align="center"><img src="assets/day.gif" alt="the sky from dawn to night" width="100%"><br><sub>The sky follows your clock</sub></p>

<p align="center"><img src="assets/night.gif" alt="the garden at night under the moon" width="100%"><br><sub>At night: the moon, stars and fireflies</sub></p>

## Your machine

<p align="center"><img src="assets/machine.png" alt="machine view: cores, who is using the cpu, AI tokens, memory, the cpu graph and the top processes" width="100%"></p>

Cores, who is using the CPU, today's AI tokens, memory and swap, a 10-minute CPU graph and the top processes, under the garden.

## Which agent started that?

<p align="center"><img src="assets/ops.png" alt="ops view with agent session tags" width="100%"></p>

`◆a3f9c1` is the agent session that launched each process — even a render or training job the process tree has lost track of.

## Where the tokens go

<p align="center"><img src="assets/tokens.gif" alt="tokens page: the agent lab, today as a flask of gold, live burn per session, splits and sessions" width="100%"></p>

In the agent lab, each live agent session is a scientist at a bench, pouring gold into today's flask: Claude a marigold, Codex a Venus flytrap, Gemini a star-cap mushroom. Below: live burn per session, today / 7 d / 30 d, split by project, agent and model, read from local agent logs. Message text is never stored; the agent board shows a live session's title and last line from memory only. [More →](docs/tokens.md)

## Your disk

<p align="center"><img src="assets/disk.gif" alt="disk view: the Cloud Pine with Elder Moss on his swing, capacity by category, the biggest folders and recent big files" width="100%"></p>

The whole Cloud Pine, with Elder Moss on his swing, beside the capacity by category, the biggest folders, big new files and what is safe to reclaim. rootop never deletes anything.

## Both at once

<p align="center"><img src="assets/both.png" alt="view 7: the machine view on top and the tokens page below" width="100%"></p>

View 7 puts the Machine view and the Tokens page on one screen, garden and lab together. Made for a big window.

## Two looks

<p align="center"><img src="assets/hd.png" alt="HD: the Sky Garden" width="100%"><br><sub><b>HD</b>, the Sky Garden (the default in graphics terminals with big cells)</sub></p>

<p align="center"><img src="assets/sd.png" alt="the standard look" width="100%"><br><sub><b>Standard</b> (<code>--sd</code>), lighter on CPU</sub></p>

## Install

macOS or Linux, Rust 1.88+.

```bash
cargo install --git https://github.com/rzcheng/rootop
```

```bash
rootop --demo
```

`--demo` plays a scripted garden: every mood, event and strain level. Then run `rootop` for the real thing.

Ghostty, kitty and WezTerm get the pixel-art garden: HD, the Sky Garden, when the cells are big (a Retina screen), and `--sd` (also `--lowres` or `--standard`) for the lighter standard look. Other terminals get a half-block version.

`tab` / `1`–`8` views (ops, machine, runs, timeline, disk, tokens, both, works) · `!` what needs you · `l` look closer · `[` `]` rewind · `R` replay · `g` garden size · `z` calm · `q` quit

`--hz N` data updates per second (default 16) · `--fps N` animation frames (default 24) · `rootop --postcard` writes an animated GIF of your garden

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
- **A living scene for a few percent of one core.** Static layers are cached and all motion is a function of elapsed time, never frame count. Half-block mode sends only the cells that changed; graphics mode hands frames to the terminal through shared memory (~100 bytes per frame) and skips unchanged ones. Event animations are capped at 300 burst frames a minute.
- **Nothing pops.** Every actor enters, moves and leaves on an eased path, even through a window resize, and `tools/popscan.py` checks recordings for anything that appears or vanishes in one frame. [More →](docs/motion.md)
- **Disk without rescans.** One paced pass over `~` (allocated blocks, low CPU and I/O priority), cached. On macOS, FSEvents names the folders that changed and a live Spotlight query finds big new files; on Linux, top-level folders are re-walked every 30 minutes.

<sub>MIT · the Sprouts are original characters</sub>
