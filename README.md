<p align="center"><img src="assets/brand/wordmark.png" alt="rootop" width="488"></p>

<h3 align="center">See what your AI agents are doing. As a garden.</h3>

<p align="center"><img src="assets/works.gif" alt="the Works: coding agents as small plant people, each in the room of what it is doing, under the garden; an island for each project and a list of the sessions in the sky" width="100%"><br><sub><b>Works</b> · every agent in the room of what it's doing. The porch is who needs you.</sub></p>

<p align="center"><img src="assets/hero.gif" alt="the garden: training runs as sprouts on a floating island, bees for agent sessions, the Cloud Pine on the right, the runs table below" width="100%"><br><sub><b>Runs</b> · every job they start grows as a sprout</sub></p>

<table>
<tr>
<td align="center" width="50%"><img src="assets/tokens.gif" alt="the tokens page: an agent lab filling today's flask, with the day's tokens split by project, agent and model"><br><sub><b>Tokens</b> · what they cost</sub></td>
<td align="center" width="50%"><img src="assets/disk.gif" alt="the disk page: the Cloud Pine with Elder Moss on his swing, capacity by category, the biggest folders"><br><sub><b>Disk</b> · what they fill</sub></td>
</tr>
</table>

<p align="center"><img src="assets/ops.png" alt="the ops page: processes tagged with the agent session that started each" width="100%"><br><sub><b>Ops</b> · <code>◆a3f9c1</code> is the agent that started it</sub></p>

<table>
<tr>
<td align="center"><img src="assets/calm.gif" alt="calm"><br><sub><b>Calm</b> &nbsp;&lt;30% cpu</sub></td>
<td align="center"><img src="assets/busy.gif" alt="busy"><br><sub><b>Busy</b> &nbsp;30–75%</sub></td>
</tr>
<tr>
<td align="center"><img src="assets/sweaty.gif" alt="sweaty"><br><sub><b>Sweaty</b> &nbsp;75–92%</sub></td>
<td align="center"><img src="assets/onfire.gif" alt="on fire"><br><sub><b>On fire</b> &nbsp;&gt;92%</sub></td>
</tr>
</table>

<p align="center"><img src="assets/day.gif" alt="the sky from dawn to night" width="100%"><br><sub>The sky follows your clock</sub></p>

<table>
<tr>
<td align="center" width="33%"><img src="assets/works-hd.png" alt="the Works in HD"><br><sub><b>HD</b></sub></td>
<td align="center" width="33%"><img src="assets/works-night.png" alt="the Works at night"><br><sub><b>Night</b></sub></td>
<td align="center" width="33%"><img src="assets/works-sd.png" alt="the Works in the standard look"><br><sub><b>Standard</b> <code>--sd</code></sub></td>
</tr>
</table>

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

`tab` / `1`–`8` views (ops, machine, runs, timeline, disk, tokens, both, works) · in Works: arrows or a click pick an agent, `⏎` opens its own page, `n` the next who needs you, `y` copies its resume command, `/` finds, `s` snoozes, `f` one project, `o` lists them all, `?` every key · `!` what needs you · `l` look closer · `v` the week · `[` `]` rewind · `R` replay · `g` garden size · `z` calm · `q` quit

`--hz N` data updates per second (default 16) · `--fps N` animation frames (default 24) · `rootop --postcard` writes an animated GIF of your garden

Projects are folders under `~/code`, `~/projects`, `~/src` or `~/dev`. To change that, or to track another agent by the session variable it exports, edit `~/.config/rootop/config.toml`:

```toml
roots = ["~/work"]

[[agent]]
session = "MY_AGENT_SESSION_ID"   # pid = "MY_AGENT_PID", name = "my-agent" are optional
```

Report progress from any training loop (copy [`examples/rootop_progress.py`](examples/rootop_progress.py); [more](docs/progress.md)):

```python
from rootop_progress import report
report("lr 3e-4", step, total_steps, phase="adam", loss=float(loss))
```

The plain views use about 1% of one core. The pictures take a few percent, and the Works 10 to 25%: [what it costs](docs/how-it-works.md#what-it-costs).

<sub>[All the docs](docs/README.md) · [How it works](docs/how-it-works.md) · [Views and keys](docs/views.md) · [Tokens](docs/tokens.md) · [Design](docs/design.md) · [Contributing](CONTRIBUTING.md) · rootop never deletes anything and never saves message text · MIT · the Sprouts are original characters</sub>
