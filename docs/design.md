# rootop — design

A terminal monitor for the project jobs your AI coding agents run, built to cost as close to nothing as possible.

## Goals
- See at a glance what each project is doing: CPU, memory, GPU, how long it's been running, and training progress where it's available.
- Notice when a job finishes, stalls, or gets crowded out by something else (ffmpeg, Chrome).
- Keep the cost at **about 1% of one core or less, and about 6 MB of RAM** (a little more CPU is OK for the visuals, but it has to stay negligible), and use **zero AI tokens**. rootop is a standalone binary; no agent or model is involved while it runs.

## Non-goals (for now)
- Killing or renicing processes, or any other control actions.
- Writing history to disk. History lives in memory only and is gone when rootop closes.
- Parsing arbitrary stdout, because your background jobs print to a pipe that only the Claude app holds.
- Linux or Windows support.

## Platform and stack
- macOS on Apple Silicon (performance and efficiency cores). Rust, with `ratatui` and `crossterm` for the screen. Process stats come from direct `libproc` calls through `libc`, and system stats from Mach/IOKit.
- It never runs subprocesses like `ps`, `top`, or `ioreg`, and needs no sudo.

## What it collects

| Data | Source | How often |
|---|---|---|
| PID list | `proc_listallpids` | every tick |
| CPU time, memory (matches Activity Monitor's "Memory" column), disk read/write bytes per process | `proc_pid_rusage(RUSAGE_INFO_V4)`: one call returns all three | every tick |
| Thread count | `proc_pidinfo(PROC_PIDTASKINFO)` | Ops view only, for expanded rows |
| Working directory, program path, start time, arguments | `proc_pidinfo(VNODEPATHINFO)`, `proc_pidpath`, `KERN_PROCARGS2` | **once per new process**, then cached |
| System CPU per core | `host_processor_info` | every tick |
| Memory, swap, memory pressure | `host_statistics64`, `vm.swapusage`, `kern.memorystatus_vm_pressure_level` | every tick |
| GPU use | IOKit `IOAccelerator` → `PerformanceStatistics["Device Utilization %"]` | every tick |
| Thermal state | `notify_get_state("com.apple.system.thermalpressurelevel")` | every tick |
| Training progress | progress files (see below) | `stat` every tick; the file is only read when it has changed |

- The tick is **1 second** by default, adjustable from 1 to 10s with `+` and `-`. A tick costs about 1.5 ms (collection over every process plus the model), so 1 s instead of 2 s adds about 0.07% of one core. At ticks under 1.5 s each rate (CPU, disk I/O) is blended with the previous tick's (`x = prev + (x − prev)·dt/2`), so the digits are as steady as 2 s windows.
- CPU% is the change in CPU time divided by the change in wall time, so 100% means one full core.

## Grouping processes
1. **Project.** A process belongs to project `X` if its working directory or program path is inside a project root. Roots default to `~/code`, `~/projects`, `~/src` and `~/dev` (set `roots` in config for your own layout). This catches multiprocessing training workers through their `.venv/bin/python` path. Tracing the process tree doesn't work here: the training job's parent is a shell inside the Claude app, not the `claude` CLI process.
2. **Agent sessions.** An agent CLI process (e.g. `claude`) is counted under the project of its working directory and shown as the `agents ×N` row. Sessions in the app's temporary scratch folders are grouped as `scratch`.
3. **Other.** Everything else goes here. The "OTHER" strip shows the top 3 by CPU.

Child processes, such as multiprocessing workers, belong to the same project. The cache is keyed on (pid, start time), so a reused PID never inherits stale data.

## Progress hookup (the one-step part)
rootop defines **one tiny progress format**, and jobs write it. rootop does not parse each project's own logs or formats. A standard format the project writes is simpler and more robust than adapting rootop to every project.

### The format
One JSON file per run in `.rootop/` (relative to the job's working directory, or the project root):

```json
{"label": "lr5 s2", "done": 1650, "total": 5000, "phase": "adam", "status": "running", "loss": 0.013}
```

- `done`, `total`: required numbers.
- `label`: optional short name (defaults to the file name).
- `phase`: optional; a phase containing `lbfgs` turns the sprout's leaves teal.
- `status`: optional, one of `running` / `done` / `failed`. Writing `done` or `failed` at the end makes finished and crashed **explicit**, with no guessing.
- `now`, `pid`: optional (the helper adds them). Any other numeric field, such as `loss`, is shown as an extra column.
- `loss` (else `train_loss`): optional; rootop keeps the last 64 values (one per 2 s of file updates: a newer reading within 2 s replaces the newest, so the windows below span the same time at any tick or write rate) and reads the run's **vital signs** from them: NaN/inf (`NaN`, `Infinity` as Python's `json.dump` writes them, or the strings `"nan"`/`"inf"`), a spike (latest ≥ 3× the lower quartile of the 16 before it), or a plateau (≥ 20 samples, past 5% of the run, and the best of the last 12 beats the best of the 12 before by < 1%). The sprout shows it (pale, drooping and bored on a plateau; a startled hop and a worried brow on a spike; sick violet-grey with a thermometer on NaN), the run table shows a loss sparkline, and NaN / spike transitions go to the event log.

rootop looks for `.rootop/` in the project root and in the working directory (and its parents up to the project root) of each live process in the project. There is nothing to configure.

### The helper: copy one file (`examples/rootop_progress.py`), call one function
```python
from rootop_progress import report
report("lr5 s2", step, total_steps, phase="adam", loss=float(loss))   # in the loop (self-throttled to 1 write / 2 s)
report("lr5 s2", total_steps, total_steps, status="done")             # at the end
report("lr5 s2", step, total_steps, status="failed")                  # in an except block
```
It writes at most once every 2 seconds and swaps the file in atomically, so it costs nothing measurable. `examples/fake_train.py` is a runnable demo batch (one run finishes, one is slower, one fails at 40%).

### Fallback for files you can't change
For a job that already writes its own JSON and can't be edited, a `[[progress]]` entry (in the project's `.rootop.toml`, or in `~/.config/rootop/config.toml` with `project = "~/code/…"`) maps its field names onto the format:
```toml
[[progress]]
project = "~/code/my-sim"
glob  = "runs/progress/*.json"
total = ["stage1_steps", "stage2_steps"]   # summed
label = '_(lr\d+)_.*_(s\d+)$'             # run_lr3_..._s2  ->  "lr3 s2"
```
This is an escape hatch, not the main path. The standard `.rootop/` files are always read too; if a run shows up in both (same file name), only the standard file is used.

### What rootop works out from the files
- **Percent done and phase**, straight from the file.
- **it/s:** the change in `done` over the change in `now` across recent updates, smoothed (EMA).
- **ETA** = steps remaining ÷ it/s.
- **Stalled?** is flagged when the project still has live processes but the file hasn't changed in more than the larger of 60s or 10× its usual update interval.
- **Finished / failed** come from `status` when the job writes it. Without it: finished when the file disappears, or when `done ≥ total`; failed when the file stops updating and its process has exited. This shows as "✓ finished after Xm" for 10 minutes.

### Cost
For each progress-enabled project, every tick does one directory read plus one `stat` per file, which is a few microseconds. A file is only opened when its modification time changes, and these files are about 100 bytes.

## Views
There are six views, each answering a different question. `Tab` and `Shift-Tab` cycle through them, `1`–`6` jump straight to one, and the last view used is remembered. Every view has the same header: tab bar, heartbeat dot, and refresh rate. rootop only collects the data the current view needs. For example, thread counts and disk I/O are only gathered for rows that are on screen.

### 1 · Ops: "which process is doing what"
- Dense table of projects, each expandable to its processes. Columns: PID, command (with a run label if one is known), CPU, memory, threads, disk read/write per second, total CPU time, uptime.
- The agent sessions of each project are folded into one `agents ×N` row.
- OTHER strip with the top 3 non-project processes.
- `s` cycles the sort (CPU, memory, disk, name), `/` filters by name, and `⏎` expands or collapses a project.

### 2 · Machine: "is the Mac overloaded, and by whom"
- A heat cell per core, split into P-cores and E-cores, plus **headroom** (how many cores sit idle).
- **WHO bar:** total CPU split by owner (each project, the top other apps, system, idle).
- **Memory bar:** apps, wired, compressed, and free, plus a memory pressure sparkline, swap, thermal state, and GPU.
- 10-minute machine CPU sparkline, load average, and process count.

### 3 · Runs: "when will my stuff be done"
- One block per project that has progress files: batch label, then one row per run with phase, a smooth bar (to 1/8 of a cell, using `▏▎▍▌▋▊▉█`), %, it/s with a 6-sample sparkline, and ETA.
- **Batch ETA** = the remaining steps of all runs ÷ the combined rate, shown as a clock time.
- A DONE row lists finished runs and how long each took, plus the average per run.
- `n` turns on a notification for when this batch finishes.

### 4 · Timeline: "what happened while I was away"
- One lane per project, plus the top other apps and memory pressure, covering the last 12 hours at 1 sample per minute. Glyphs ` ░▒▓█` show CPU intensity.
- Event markers: `✓` finished, `✗` exited early, `⚠` stalled or memory pressure warning. Event log below.
- `←→` moves a cursor through time and `⏎` shows the details at the cursor.
- It only covers the time rootop has been open, since there's no disk log yet.

### 5 · Disk: "where did my space go"
- **Capacity bar** for the data volume (statfs, every 10s), split into projects, apps, caches, Docker/VMs, system, other, and free. Plus a **24-hour free-space sparkline** and the change over that window.
- **Biggest folders:** the top 7 under `~`, each with a mini bar and growth today. Project folders link to their row in the Ops view, so you can see, for example, that `results/` grew 1.2 GB during the sweep batch.
- **Recently added:** files over 500 MB changed in the last 7 days. This comes from a **live Spotlight query** (the `MDQuery` API, no subprocess). macOS already keeps that index up to date, so the query costs about 0.2s once and then only sends updates when something matches.
- **Reclaimable:** sizes of known safe-to-clear places (`~/Library/Caches`, pip/uv/Hugging Face caches, Xcode DerivedData, Trash, old `.venv`s). rootop only shows them and **never deletes anything**.
- **Sizes are space actually used on disk**, not the size files report about themselves, so sparse files like `Docker.raw` (64 GB on paper, about 10 MB actually used) aren't inflated.

How folder sizes stay cheap (light on memory and disk; CPU may be a little higher but must never spike):
1. **One initial scan** of `~` uses `getattrlistbulk` on a background-QoS thread with throttled disk I/O. It is **paced**: work in slices of at most 4 ms, then sleep, so it uses about 15% of one core while it runs (≈4 minutes here, once) instead of bursting. The Disk view shows "scanning…" with sizes filling in.
2. **The results are saved** in `~/.cache/rootop/`: `disk.json` (≈250 KB, folder sizes to depth 3, paths relative to `~`) and `dirs.bin` (≈1.6 MB, 12 bytes per folder: the bytes of the files directly inside each folder). Their size follows the number of folders in `~`; they never accumulate. `dirs.bin` is memory-mapped read-only and updated in place, so it lives in the OS file cache, not in rootop's memory.
3. **After that, macOS reports which folders changed** (FSEvents, 30 s latency). Each changed folder costs **one paced directory read** (capped at about 2% of one core while it works); the change in its own bytes is added to its tracked ancestors. Folders never seen before (moved in, unpacked) are walked once. A folder whose read cost N ms is not read again for N seconds, so huge churny caches (a browser's `Cache_Data` with 50k files) cost about 0.1% of a core.
4. **Spotlight skips hidden folders** like `.venv` and `.cache`, but FSEvents covers them, so big growth there still shows up in Biggest folders.

Events in the Disk view:
- **New big file:** the row slides in at the top of Recently added and the capacity bar eases to its new split.
- **Fast drop:** if free space falls more than 10 GB in 30 minutes, or below 10%, the free-space number and the end of the sparkline turn amber, and the folder responsible is tagged with how much it grew (`+19.2G in 20m`).

### AI token usage (all views)
How many AI tokens each project used, read from the coding agents' own local logs. Design, survey and measurements: `docs/research/token-usage.md`.
- **Sources** are pluggable, one small module per agent in `src/tokens/`, each detected automatically (an agent that isn't installed costs nothing):
  - **Claude Code** (`~/.claude/projects/**/*.jsonl`, including sub-agents and the desktop app's Code tab)
  - **Codex CLI** (`~/.codex/sessions` and `archived_sessions`, `rollout-*.jsonl`)
  - **Gemini CLI** (`~/.gemini/tmp/<hash>/chats/*.json`)
- **Attribution:** each response is credited to the project its own working directory belongs to, using the same roots as processes. It is split per agent and per model.
- **Counting rules:**
  - Streamed copies of one response are merged (per-field max).
  - History copied into a resumed session is dropped (rows older than the file).
  - A file rewritten in place only adds rows newer than what was already counted, so totals never go down.
  - `<synthetic>` and `cost-state` lines are ignored.
- **The headline number is work tokens** (input + output + cache writes). Cache reads are over 90% of raw volume and are left out of it.
- **Where it shows:**
  - **Ops:** an `AI tok · 7d` column (today plus a 7-day sparkline). Expanded rows add each agent session's tokens and live rate, and the per-agent / per-model split.
  - **Machine:** an `AI` line with today, the week, the model split and the live rate.
  - **Garden:** the Guardian Tree's crown rim. Today's work tokens bloom along it: one small blossom per 100k, tinted by agent, and a honey bloom per 1M. The ten small blossoms fold into a honey bloom at each new million (the token milestone event). Each live agent session is a bee commuting between its project's bed and the rim with a pollen basket in its agent's tint.
  - **v2 trails (bees show the work):** a working Claude Code session's bee flies what its current / last tool call is, read from the log tail already parsed for its state: Read/Grep/Glob/LS hover at the crown's near leaves, bobbing (a page glint now and then); Edit/Write/MultiEdit/NotebookEdit shuttle between the crown and the bed, dropping a pollen speck on the soil; Bash circles low around the bed with a faint motion trail; WebFetch/WebSearch fly to the top of the sky and back; Task/Agent hatch a smaller sister bee that flies alongside until the sub-agent's result arrives, then fades; no tool pending is a slow figure-8 over the bed with a soft glow. A finished tool keeps its flight 12 s. Kinds glide into each other (eased, ≤1 px a frame at 16 fps); waiting / your-turn bees take over from where the bee was. The basket fills and glints a little with the session's tokens per minute. When the crown is far from the bed (wide or kitty-sized gardens), reading and writing use the bed's own leaves and web flights climb at most 34 px, so every flight reads within seconds; working bees slow to 35% while a stage event plays. Agents without tool data (Codex, Gemini) keep the commute.
  - **Silk threads:** when a run's process (`Run.pid`, or the only agent session with processes in that project) carries a session's tag, a faint 1-px catenary thread (a shade darker than a bright sky behind it, paler than a dark one) hangs from that session's bed post to the run's stem tip, catching the light now and then (at most 3).
  - Token visuals change only on the data tick, never add frames, and stay still in calm mode.
- **Cost estimates** are offline, from a local price table, **off by default**. `$` toggles them, labelled `≈$` (API-equivalent; subscriptions don't pay this). Unknown models show `—`.
- **Cost of reading:**
  - The first scan is paced (≤ 4 ms slices, about 15% of one core) with a reused 1 MB line buffer.
  - After that it re-reads only appended bytes (byte offset + a fingerprint of the file's first 4 KB). Recently active files are stat'ed every 2 s, changed folders re-read every 10 s, and everything stat'ed every 5 min.
  - State lives in `~/.cache/rootop/tokens-v3.json` (mode 0600). It holds numbers, project, model and tool-kind counts, session ids and log paths, never message text, and is safe to delete. A v2 cache (`tokens.json`, still used by older builds) is left alone; its day buckets fill in the days the logs no longer reach after the one-time re-read.
  - The token page's detail is bounded: hourly totals for 35 days, per-session logs for 31 days (≤ 3,000 sessions, timelines ≤ 48 slots for the last week only), about 0.5 MB for a month of heavy use.
  - `ROOTOP_TOKENS=0` turns the reader off.

### 6 · Tokens: "where do my AI tokens go, and how well are they used"
Also opened with `⏎` from the Machine view. One page for a window of today, 7 or 30 days (`←` `→`), in the Machine view's style (a label column, no boxes):
- **Headline:** work tokens, the share of input-side tokens served from the cache (reads ÷ input + writes + reads), responses, `≈$` when on. A split bar of output, input, cache writes and cache reads.
- **NOW:** one row per working session (in the order they started; when there are more than rows, the hottest are shown, and a shown one keeps its row unless another burns twice as fast): state-coloured `◆id`, project, model, a 10-minute sparkline (30 s bins), tokens/min (the hottest in honey), the context gauge (prompt size of the main transcript's latest response ÷ the model's window; Codex logs its own window), waiting / your turn / compactions.
- **PROJECTS · AGENTS · MODELS:** a stacked bar and shares.
- **WHEN:** half-block heatmap, x = local hour, each half row a day (today at the bottom, `▲` = now), plus work tokens per day for 30 days.
- **SESSIONS:** the window's heaviest sessions (by total work): project, model, last active, span, work with a bar, cache share, busiest minute, `↳ N runs` started (process tags, the silk-thread rule without its cap). `↑` `↓` select across NOW and SESSIONS, `⏎` opens the **session detail**: totals, the runs it started, tokens over time, context over time (scaled to a round number, or to the window when it came near it), cache share over time, tool calls by kind and the share in sub-agents.
- **Layout** depends on the size only: block heights are fixed per size (wide windows get a top band with WHEN on the right and SESSIONS across), numbers are padded, list rows are reserved. A unit test renders very different data at six sizes and checks every section starts on the same row.
- **Cost:** the page is built on the reader thread when it publishes, shared behind an `Arc` (the data tick's copy of the summary stays cheap), and drawn on the data tick or a key only. No new files are read: tool names and prompt sizes come from the lines already parsed.

Projects with no processes are hidden in views 1–3 unless you press `a` (all). Global keys: `q` quit · `$` token cost estimates · `p` pause · `+`/`-` refresh rate · `z` calm mode (animations off) · `g` compact or expanded garden. Garden views: `[` / `]` rewind through the last 6 h, `\` or Esc back to live, `R` replay the last half hour (see Rewind below).

## Visual system
- **Terminal:** Ghostty is recommended (free, GPU-rendered, 24-bit color, can show images). The Claude app's Terminal panel also works. macOS 15's Terminal.app only gets a 256-color fallback that looks flatter. rootop detects support through `COLORTERM=truecolor` and the terminal name.
- **24-bit color everywhere.** Colors change smoothly from cell to cell (the sky shades row by row, bars grow from soil brown to leaf green). Event effects fade between colors rather than blinking.
- **Pixel art** uses half-block cells (`▀`/`▄` with separate foreground and background colors), so each cell holds 2 colored pixels and an 11×9-pixel sprout body is 11 cells × 5 rows.
- **Higher resolution in graphics terminals.** When the terminal answers a kitty graphics query (Ghostty, kitty, WezTerm), the garden and the Disk view's tree close-up are rendered at 2× density (2×4 scene pixels per cell), upscaled nearest-neighbour to the terminal's real pixel size, and sent as an image through POSIX shared memory (`t=s`, about 100 bytes of escape sequence per frame; the terminal unlinks the memory after reading). Unchanged frames are not sent. Pictures of at least 1 MP (a Retina-sized garden) switch to tiles of about a quarter of the width by 6 rows while under 85% of the picture changes per frame, and back to one image above 95% (eased, at least 1.5 s apart; old placements are removed after the new ones are up): 200×55 at 14×34-px cells went from 2.43% to 2.20% of a core at rest. The image sits under the text (`z=-1`), so labels and pills stay crisp text. `graphics = "off"` in config (or `ROOTOP_GRAPHICS=0`) keeps half blocks. The startup probe (background colour, graphics support, cell size) waits for the device-attributes reply so no reply ever leaks into the key handler.
- **Braille graphs** (2×4 dots per cell), like btop, for CPU and per-run speed.
- **Rounded panels** (`╭╮╰╯`), one accent color (sprout green `#C0DD97`), and dim grey for secondary text. Amber and red are only used for status, and petal pink only for "finished".
- **Dark-first**, with a light variant chosen automatically from the terminal background (an OSC 11 query).

## Theme: the Sprouts garden
Your machine is a garden. Each part of the scene is a live reading, so the scene itself is the dashboard.

| In the garden | Shows | How it changes |
|---|---|---|
| **Sprout**, one per run | that run's progress | grows through 6 stages: nub (<5%), 1 leaf (<30%), 2 leaves (<60%), tall with 4 leaves (<90%), bud, then **bloom** when it's done |
| **Garden bed** with a label | a project | one bed per active project. Idle projects get an empty bed |
| **Whole scene** | CPU load, in 4 levels | see "Strain levels" below |
| **Soil** | memory pressure | a crisp grass lip over soil bands (topsoil, loam, a darker base; from 20 px deep, gravel and bedrock). Dark and damp when OK · dry and pale on warn, the grass lip going to straw, with a tumbleweed rolling through · sand-colored desert when critical, with vultures circling. **The state shows in color only, never as lines drawn in the soil** |
| **Floating thermometer** ("the dock") | CPU % | a chunky glass with a round bulb and a dark outline (it reads on every sky), floating in the top-left corner of the sky with a slow 1-px bob. It leaves only for what would sit on it: the sun or moon with its glow, the HUD pills, or whatever is drawn there (tall terraces, the crown in a narrow garden), and it avoids the Seedwyrm's lane when the sky has room (in short gardens the serpent passes behind the glass). It goes to the nearest clear spot along the top (then under the pills), gliding at most 1 px a frame, eased in and out. A spot in the sun's path needs more room, and it comes home only after home has stayed clear by a wider margin for 2 s, so it leaves once and comes back once, never flipping. A new window size places it at once. The liquid eases to the reading, green → amber → red. **Chill (<30%):** still · **busy (30–75%):** a bubble rises · **sweaty (75–92%):** beads form on the glass and drip · **on fire (>92%):** it boils over and steams, with a red halo |
| **The Guardian Tree** | disk, swap, memory, AI tokens | the garden's landmark at the right edge, standing on a low knoll, the highest point of the meadow (the knoll rises right of the beds, which stay flat): a big tree (a head pad, a long limb reaching over the next bed, a tip pad and a low pad), a twisting trunk with a hollow, aerial roots and moss, and lichen that glows at night. The crown is a few round leaf balls filling the pads, each shaded like a small sphere on a 5-tone ramp (lit at the top left, a dark crease at the bottom right), over a cooler back layer; bigger trees get more balls, never a thinner crown. Swap beads travel at most ~11 px/s along continuous paths. A soft wind wave crosses the crown every 7 s: each ball steps 1 px up and right, holds 0.45 s and steps back, the next column 0.15 s later, its fruit riding with it (a dozen grass blades on the lip lean as it passes; still in calm mode). Each kind of information owns one place, one kind of motion and one colour, and nothing else moves there (below). The tree fills the garden's height with a 3-px margin above the crown. Taller gardens grow it, up to 1.5× as wide (less in narrow or portrait windows), so it stays at the sprouts' scale and never dwarfs them; the crown and trunk stretch a little more than the width. Once the width stops growing, the trunk keeps lengthening. The crown either reaches that 3-px margin or clears the HUD pills by at least 14 px, never sitting just under them. Short gardens keep only the head and low pads |
| · **Crown** | disk | the leaf balls ripen from the bottom up, by the area each shows, until the used share of the disk is covered: a ripe ball carries an arc of fruit along its underside in its category's colour (fill order: system, apps, other, VMs, projects, caches, so the reclaimable caches end up next to the free green), and the last one only part of its arc. Green balls with no fruit are the free space, so a full disk looks heavy with fruit and an empty one looks lush. At night the fruit keeps a faint glow. **Low (<10%):** the crown thins by shape, not just colour: about a third of the upper (free) balls fall away and the bare limbs show, the rest turn autumn, a pale scar shows on the limb, and leaves lie on the grass under it. Each recent file ≥ 500 MB hangs as a heavy fruit on the long limb (up to 3) |
| · **Trunk** | swap | two vessels: the left one fills with sap as swap is used; beads climb it (mint, swap-out) or descend the right one (cream, swap-in), more and faster by rate tier (idle < 0.05 MB/s, trickle, stream, flood) |
| · **Roots** | memory | the roots fan out from the trunk's foot through the knoll's soil (deep soil in tall gardens lets them dive); the sap reaches as far along them as RAM is used; its colour is the pressure (mint ok, amber warn, rust critical), with cracks in the soil on warn and critical, and up to 4 knots pulsing as the compressor works harder |
| · **Rim + bees** | today's AI tokens | see "AI token usage" |
| **Bees** | agent sessions | buzz over their project's bed while active, and rest on the bed post when idle |
| **Weeds** | the top 3 other apps | height is proportional to CPU, so ffmpeg at 119% is a tall weed shading the beds |
| **Sky color, sun, and moon** | your real local time | dawn, day, dusk, and night. At night there are stars, and fireflies over the meadow (more in a bigger meadow), and the moon tracks the time |
| **The land** | your local date (season) | see "Background" below. The calendar season tints only the land: snow on the grass lip, the hills and the leaf balls' top edges in winter, golden hills in autumn, pink in the far trees in spring. It never changes the crown's colours, which belong to the data |

### Strain levels (CPU)
The level eases toward the current reading over about 1.5 s. The background crossfades between levels, and the faces switch at the halfway point, with a blink to cover the change.

| Level | Background | Sprouts |
|---|---|---|
| **Chill** (<30%) | clear sky, drifting clouds and pollen. The sun wears sunglasses | sunglasses, smirk, arms behind their heads. One hums `♪` |
| **Busy** (30–75%) | normal sky | open glossy eyes that follow the sun, a small smile, arms working (switching every 0.6 s), a gentle sway |
| **Sweaty** (75–92%) | an orange heatwave sky with soft shimmer bands, a bloom around the sun, and an annoyed face on the sun | `>_<` squint, wavy mouth, a big anime sweat drop, flying sweat, one arm fanning, drooping leaves |
| **On fire** (>92%, or thermal throttling) | **the hellscape** (see below) | heads on fire with smoke, wide white eyes, a screaming `O` mouth with tears streaming, arms flailing (switching every 0.25 s). The bees carry water drops to put out the fires. A finished sprout keeps its sunglasses pushed up and stays happy. A stalled one sleeps right through it |

### Hellscape (On fire only)
From back to front:
1. A plum-black to crimson sky with a slow shimmer.
2. A **black-sun eclipse** with a soft corona that pulses gently, placed in the widest open sky between the beds, the volcano, the tree's crown and the thermometer's corner.
3. The land's planes turn into **black ridges lit crimson** along their tops, hazed toward the burning horizon.
4. A **wall of tall flames** burning behind the second hill (the volcano's; the only one in a short garden). Each column's height is a sum of slow sine waves, so the flames roll smoothly. The tips fade out so the wall stays in the background.
5. A **volcano** on the crest of the second hill, between the beds and the tree, with a glowing crater, lava flowing down both sides in moving color bands, an occasional arc of eruption sparks, and a soft smoke plume lit red from below.
6. Embers rising.
7. **The Guardian Tree burns without burning down:** charred bark whose grooves glow and pulse like embers, charred leaf balls with embers glowing and flickering in them, rust-red sap in the roots, and sparks lifting off the crown. The thermometer gets a red halo.

The knoll and the soil become obsidian with a smooth glow from below, and each burning sprout lights the soil around it. There are no lightning flashes and no random flicker.

### Sprout character (original)
A round seedling with an 11×9-pixel glossy body (highlight top-left, shading underneath) on two small feet, little leaf arms, big 2×3 eyes with a white catchlight, blush cheeks, and a stem with leaves growing from its head.
- **Moods:**
  - **Running:** follows the strain level above.
  - **Stalled:** eyes closed (`– –`), a sleep bubble that grows and shrinks, and `z`s floating up.
  - **Bloomed:** `^ ^` eyes, an open smile with tongue, strong blush, sunglasses pushed up on its head, and a little cheer with both arms up every few seconds.
  - **Wilted (crashed):** `x x` eyes, grey body, stem slumped onto the soil, and a fallen leaf.
- **Alive details** (all free, they ride on frames already being drawn):
  - Sprouts blink, each on its own schedule.
  - Their eyes follow the sun, or the moon at night.
  - When something happens, **every sprout turns to look at it** for about 2 seconds.
  - Leaves sway with an offset per sprout, so the bed ripples instead of moving in lockstep.
  - Bees fly looping paths.
  - Clouds drift, swap beads travel the tree's vessels, the root sap shimmers (stepped at 4 Hz), session bees commute to the rim, and fireflies pulse. While a stage event plays, this ambient motion drops to 35%.
- **Background: Hearth Hill, filled at every window size.** The land grows with the window instead of leaving a big garden mostly empty sky. The height is shared out by rule: soil about 15% (22% in portrait), never under 8 px; the horizon about halfway down the air above the beds (46% in portrait); between them one hill per ~24 px of land, at most 4. Back to front:
  - A rounded **far range** with snow on its peaks (its height at most 40 px and half the sky, so the upper sky stays open for the Seedwyrm, the sun and the clouds) and a **forested ridge** before it.
  - A few big **overlapping hills**, each rising on one side (alternating) over the one behind, lit on its sun-facing slope and shaded on the other; the light fades out right under the sun, so no seam forms there. **Groves** of 3–7 round trees (the Guardian's own species, far off) sit on each, bigger on nearer hills.
  - Each piece only where there is room: with 2 or more hills a **footpath** leaves the garden between the last bed and the tree and winds back to the horizon, narrowing with distance, and a **lone tree** stands on the nearest crest; with 3 or more, a **far lake** catches the sky's colour and **meadow flowers** dot the nearest hill (not in winter).
  - Every plane is mixed toward the sky's horizon colour, farther ones more, so the land follows the clock (lavender at dawn, plum at dusk, indigo at night) and the weather (warmer when busy or sweaty, yellower in the desert) for free.
  - Clouds follow the sky's area: flat far streaks near the horizon and a few cumulus drifting higher up (behind the hills). The sun and moon arc through the sky above the land and set behind the far range.
  - **256 colours:** each hill is one flat colour (smooth slope light would band into patches) and the soil is pinned to the palette's warm browns rather than quantizing to grey.
  - **Scene density:** the land, the ground and the leaf balls are written in today's scene pixels times one density factor (`kitty::Caps::density`, 1 for now), so a denser opt-in look can draw them at 2.
- **Resolution and size:** 1 scene pixel = half a cell (half blocks) or a quarter cell wide × a quarter cell tall (graphics terminals). The garden is **compact by default** (about a quarter to a third of the window) and `g` expands it; it always leaves room for the table below. Beds size to their run count; when a bed has more runs than fit across and the garden is tall enough, the overflow stands on a **raised terrace** behind the front row before falling back to "+N not shown".
- **Portrait panels** (rows × 2 > cols, or under 100 columns with 40+ rows) get their own compositions: a taller garden; Runs = garden, a compact table (the it/s column goes first), then the machine's pulse (CPU, memory) and recent events; Machine = core rows wrap; Disk = capacity, then the tree close-up beside the biggest folders, then recently added and reclaimable. The layout is re-picked on resize with the slide-in transition.
- **The garden is never empty while work runs.** A project process using ≥ 20% CPU for ≥ 10 s with no progress data gets a sprout whose stage follows how long it has run (a minute, ten, an hour, four hours); its table row shows CPU, memory and running time. It becomes a normal progress sprout as soon as progress data appears. Idle projects with Claude sessions get one or two sleeping seedlings.
- **`rootop --demo`** plays a scripted 96-second cycle of a made-up project (`demo-lab`, six runs): every mood and event (new run, stage, phase change, stall and resume, wilt, finish, batch complete with the butterfly) and all four strain levels, memory states and a low-disk spell. Real machine stats still drive the HUD; no real project, app or folder names are shown (the Disk view uses synthetic sizes).
- **Palette:**
  - body `#C0DD97`
  - leaves `#639922` / `#97C459`, turning teal `#1D9E75` in the L-BFGS phase
  - petals `#F4C0D1` / `#FBEAF0` with a `#FAC775` center
  - soil `#4a3324` topsoil, `#664630` loam, `#553a28` base (deep soil: `#7a6450` gravel, `#4c4a54` bedrock), pebbles `#8c7a66`
  - grass lip `#8cc063` / `#5f9a44` / `#3f6e30`
  - leaf balls `#1d3a22` `#2c5a2e` `#47803a` `#74a64c` `#a9cf6c` (back layer `#15292a` … `#5d8a66`)
  - land planes: far `#5a78a8`, ridge `#3f6a5a`, hills `#5e8a58` `#6a9a50` `#587f4c` `#72a052`, groves `#3e6c44`, hazed toward the sky
  - background `#151a12`
- **Progress bars** are segmented and grow from soil brown to leaf green, shifting toward teal in L-BFGS. A finished bar ends in a small pink flower cap.
- **Garden placement:** the garden strip sits on top of the Runs view (3) and the Machine view (2). The Ops view (1) shows one compact 2-row bed per project. The Disk view (5) shows the whole Guardian Tree in its "tree" panel next to the capacity bar: crown, trunk and roots, built at the panel's size (crisp pixels, never a crop or a blurred scale-up) and centred with a small margin. In landscape the panel takes about a third of the width (up to 84 cells) and the height the whole tree needs there, and the lists below keep at least 8 rows. In portrait it takes half the width, beside the biggest folders, with the two short lists under it. A taller box lets the tree stand taller (crown up to 1.2×, trunk up to 1.45× its width scale). The capacity bar gives every category that holds anything at least one cell. Its legend lists each of those plus the free space, in the bar's colours. It uses as few columns as the rows allow, and drops the sizes, then the 24 h line and the status line, rather than clip an entry.

## Animations
Rule: **frames are only drawn when something changes.** There is no always-running render loop. ratatui only rewrites changed cells, so a burst frame sends a few hundred bytes to the terminal. Note that the terminal app drawing those bytes usually costs more than rootop itself, which is the reason for the hard caps.

| Tier | Cost | When it draws |
|---|---|---|
| 0 · Free | rides on the normal 1 s data refresh | never adds a frame |
| A · Ambient | **16 fps (`fps`), garden strip and CPU graph only** (about 10 rows), with no new data collected | always (frozen in calm mode) |
| 1 · Burst | up to 30 fps (or the ambient rate, if higher) for **≤ 1.5 s**, then stops | only when an event happens |
| 2 · Once | a single burst | startup, view switch |

Strain changes **what the ambient strip draws, never how often it draws**, so rootop never costs more because the machine is busy. The ambient frames only redraw the strip; the data is still collected once per tick.

### Smoothness rules (no jank, ever)
1. **All motion is computed from real elapsed time, not frame counts.** Speeds stay steady even if a frame is late.
2. **Nothing moves more than 1 pixel per frame.** Speeds are chosen so motion steps one pixel at a time.
3. **Nothing shakes.** Characters never jitter in place. Panic shows through faces, arm poses, and color.
4. **Nothing random from frame to frame.** Flicker comes from sums of slow sine waves, and every particle follows a smooth path that loops.
5. **Intensity shows through color and glow, not position.** With 24-bit color, glows and pulses fade smoothly.
6. **Poses hold for at least 0.2 s** (arm swaps, wing flaps), and blinks go through a half-closed frame.
7. **Changes between levels crossfade** over about 1.5 s, and numbers ease to their new values instead of jumping.

### Visual hierarchy (characters first)
- **The background stays quiet:**
  - The land is a few flat value planes, each hazier the farther it is, with no outlines.
  - Clutter is kept to a minimum: no lines drawn in the soil, and only sparse pebbles and grass at the bed edges.
- **The sprouts are the most saturated and highest-contrast things on screen:**
  - Each sprout has a faint dark outline, stronger in hell, so it always stands out from the background.
  - Sprouts get a **rim light** on the side facing the sun (warm by day, golden at dusk and dawn, cool moonlight at night). In hell they're lit red from below.
  - A **contact shadow** falls on the soil away from the light, longer at dusk and dawn.
  - Edges are softened with half-transparent corner pixels.
  - Leaf tips trail slightly behind the stem as it sways.
- **Small extras:** damp soil around each healthy sprout, petals fallen under a bloomed one, mushrooms that glow teal at night, and the tree's lichen glimmering at night.

### What it costs
- **Static layers** (sky gradient, the land's planes with their groves, path, lake and flowers, the soil, knoll and grass lip, and the hellscape's sky, planes and volcano body) are cached as finished pixels and only rebuilt when their inputs change (time of day, heat, size, season, wetness). Each frame copies the cache and draws only what moves; things that pass behind a cached layer (stars and the sun behind the ranges, clouds, the flame wall and smoke) skip the pixels that layer covers, so the result is the same as painting back to front. `ROOTOP_NO_BGCACHE=1` turns the caches off for comparison.
- **Graphics mode** upscales the scene to the image size through precomputed row and column maps (rebuilt only on a resize), one image per frame. Splitting it into tiles was measured at several tile sizes and never lowered rootop's CPU at normal cell sizes, so it stays one image there; only pictures of at least 1 MP (a Retina-sized garden, see auto tiling below) switch to tiles while most of the scene is still; synchronized output (DEC 2026) already keeps frames from tearing.
- **The terminal is only sent the cells that changed.** The land adds nothing per frame; the crown's wind wave changes only the ball stepping at the time.
- **Moving parts in normal levels** (sprouts, bees, clouds, pollen): roughly 150–300 changed cells per frame at the ambient rate.
- **The hellscape** adds the flame wall and the volcano, roughly 300–600 changed cells per frame, **only while On fire**.
- **Measured per frame** (in-process, 120×40, busy garden, quiet machine): the garden scene went from 87 to 56 µs in graphics mode (sky 28→11, hellscape 17→12, ground 17→7) and the kitty send from 106 to about 66 µs. The rest of a frame is the text views (~55 µs) and ratatui's diff (~38 µs). In half-block mode the scene is small and most of the live cost is the terminal write itself: about 12.5 KB a frame at 120×40 while busy, 82% of it 24-bit colour codes for ~330 changed cells, which is inherent to the animation.
- **Live cost** depends heavily on CPU clocks (Apple Silicon runs these short bursts at low clocks, so a frame costs about 5–6× its back-to-back time), so compare paired runs, not absolute numbers from different moments.
- **Calm mode** (`z`) freezes the scene to one still frame per data refresh.

**Budget:** total cost **about 1% of one core or less**, with at most 300 burst frames per minute. Past that, bursts are skipped and the end state is drawn directly. `z` (calm mode) turns off tiers 1 and 2. When the terminal reports it has lost focus (crossterm `FocusLost`, if the terminal supports it), bursts are queued and played shortened once focus comes back.

### Tier 0: free, changes once per refresh
- **Heartbeat:** the header `●` alternates bright and dim each refresh, which shows rootop is alive and not frozen.
- **Smooth bars:** with 1/8-cell precision, each refresh visibly moves a bar, so there's no need to interpolate between refreshes.
- **Stall blink:** a stalled run's bar tip blinks amber, once per refresh.
- **Core heat:** core cells move from green to amber to red as load rises, and when every P-core is pinned the row label pulses every other refresh.
- **Pressure breathe:** under a memory pressure warning, the MEMORY label alternates normal and amber each refresh.

### Tier 1: event bursts
Rules: **one motion at a time, nothing random, rows never shift, and every animation ends on a still end state.** All motion uses ease-out curves, and colors change by fading.

| Event | Garden animation | Length |
|---|---|---|
| New run starts | a **seed drops** into its bed (falling faster as it goes), kicks up a small dust puff, then the sprout **pops out of the soil** with a slight overshoot. Every sprout turns to look | ~1.4 s |
| Run crosses a stage (5/30/60/90%) | the stem grows a pixel, the sprout does a tiny hop, and two sparkle pixels fly off its top | ~0.5 s |
| Phase change (adam → lbfgs) | leaves fade from green to teal, then a sparkle. In the run list, the old phase label slides up and out as the new one slides in | ~0.6 s |
| Run finishes | the sprout grows quickly through its remaining stages into a bud, then the **flower unfolds** in 3 frames (center plus top and bottom petals, then sides, then diagonals). It smiles and blushes, gives one happy hop, and 3 petals drift away on the breeze. The flower stays | ~2.5 s |
| Run stalls | the sprout's eyes close, its sway slows, and `z`s float up at the ambient rate. The bar tip pulses pale blue. It reads as "asleep · 3m" | stays until it updates again |
| Run exits before 100% | the sprout **wilts** in 3 poses (droop, bend, slump onto the soil) while fading to grey-brown. One leaf flutters down to the ground in a zigzag. The bar fades to grey with a red tip, and `✗ wilted · 13:10` appears | ~1.3 s |
| Batch complete | **one breeze** sweeps left to right, and each sprout blooms as it passes. Then a **butterfly** flies in on one smooth curve and lands on the middle flower, where it stays, flapping now and then. `✿ batch complete · 3h12m` fades in on the header row | ~4.5 s |
| Memory pressure changes level | the soil color fades to the new state (damp → dry → sand), and the tumbleweed or vultures fade in | ~1.5 s |
| Thermal throttling starts | the scene crossfades into the hellscape and stays there until the machine cools down | ~1.5 s |
| Free disk drops below 10% | the tree's crown thins and turns autumn; leaves start to fall | eased |

### Tree and sky events (choreographed)
Several things can happen at once on a busy machine, so the tree's and the sky's events go through a **choreographer** (`ui/choreo.rs`) instead of playing as they arrive:
1. **Stage:** at most one tier-A event plays at a time, then a 0.3 s breath. Waiting A events queue by priority, then age.
2. **Channels:** a tier-B event plays at once in its own channel (trunk, crown) if that channel is free, the stage isn't using it, and fewer than 2 B events are running.
3. **Merge and cooldown:** a second trigger of a waiting kind merges into it. A trigger inside its kind's cooldown is absorbed: the end state just appears.
4. **Downgrade:** anything still waiting after 4 s drops to its end state, so the picture never lags the data by more than 4 s.
5. **Alarms preempt** (storms, v2): the running stage event fast-forwards in 0.2 s.
6. **Duck:** under a stage event, ambient motion runs at 35%.
7. **Budget:** 30-fps events count against the 300 burst frames a minute; past that they play at the ambient rate. Nothing is dropped.
8. Every event opens with a 0.2 s **tell** in its own place and colour.

| Event (trigger) | Tier · channel | Animation | Length · cooldown |
|---|---|---|---|
| Memory pressure steps up (ok → warn → critical) | A · roots | an amber line flashes along the soil, the sap surges outward and turns amber, the cracks open one by one with puffs of dust, and the trunk shudders | 1.5 s · 30 s |
| A run finishes | A · sky, ambient rate | the **Seedwyrm**, an original creature of the Guardian Tree, comes in five looks and wears the next one on each flight: **Mochi** (a round jade hatchling with leaf wings and a fern-curl crest, the seed hugged to its tummy), **Noodle** (a peach ribbon dragon with leaf fins along its wavy back, the seed in its mouth), **Acornling** (an acorn with a face, maple-key wings and a curly tail that holds the seed), **Ginkgo Kite** (a paper-kite dragon cut from a ginkgo leaf, a string body with leaf bows and a coral whisker streaming behind, the seed on a short string; at night its paper glows like a lantern) and **Puffwisp** (a dandelion-fluff spirit with twig antlers and a feathery tail that sheds wisps; it holds moonlight at night, and its seed floats down on a little parachute). Each has a big-eyed face with blush, an outline that reads on any sky, a slow wing beat or a wave running down its body, and blinks now and then. It sets off up in the crown (a gust stirs the crown top) and glides down out of it, fading in as its head clears the leaves; it flies the lane at under a pixel a frame (eased out of the crown, then steady), under the pills and under (or behind) the thermometer, and dips under the sun or moon. Nearing a finished run's bed it glances down, swoops a little, and lets the seed go exactly over it: the seed drifts down at under a pixel a frame, lands on the bed with a ring, and fades into the soil, and the wyrm squints happily. It leaves over the left edge. In the heat it squints and a bead of sweat runs down its brow. Runs finishing together merge: one flight seeds each bed. Short gardens get a 6-px form that flies just under the pills, in front of the sprouts and behind the crown and the sun. A flight lasts as long as the sky is wide (about 8 s at 80 columns, 15 s at 120 in graphics mode); it holds the stage only while it leaves the crown (2.5 s), then glides on alongside other acts | width-paced · 90 s |
| Each 1M work tokens today | A · rim | a honey sparkle runs along the rim, the ten small blossoms fly together and open into a honey bloom | 1.5 s · 20 s |
| Swap-out burst (> 50 MB/s in a tick, or swap grows 256 MB within 4 s) | B · trunk | a mint ring spreads from the trunk's foot, beads climb the left vessel from the roots, light the limbs and glint on the fruit | 1.2 s · 20 s |
| Swap-in burst (> 5 MB/s and ≥ 3× its 1-min mean) | B · trunk | a cream flash at the top of the trunk and on the fruit, then beads run down the right vessel into the roots | 1.2 s · 20 s |
| A file ≥ 500 MB lands | B · crown | a white glint on the long limb, then a heavy fruit swells there and a few leaves drift down | 1 s · 30 s |

The five-triggers-in-3-seconds example (swap-out 0.0 s, milestone 0.5, big file 1.1, pressure 1.6, run finished 2.4, a second big file 2.8) is a unit test: the pressure spike waits until 2.3 s, the Seedwyrm until 4.1 s, the second big file is absorbed, and it uses 156 burst frames. Storms, space freed with birds, session start and end, checkpoints, the owl in the hollow, the comet and the midnight aurora are planned for later versions. `rootop --scene out.png --event swap_out|swap_in|pressure|bigfile|milestone|wyrm --at 0.6` renders an event that many seconds in (the Seedwyrm is out of the crown from about 3 s; `ROOTOP_WYRM=mochi|noodle|acorn|kite|puff` makes it wear one look every flight), and `--demo` plays every one of them within its 96 s cycle.

### Tier 2: once
- **Startup:** the sky fades in to the current time of day, then each running sprout pops out of the soil one after another from left to right, then the panels fade in.
- **Tab switch:** a 6-frame horizontal slide with ease-out, with the tab highlight moving under the new tab label.

## Time, focus and sharing

### Rewind
- **Journal** (`src/journal.rs`): on the data tick, one keyframe every 10 s of wall time (every 1 s in `--demo`): sky hour, strain level, CPU, memory pressure, and per run its project, progress, status and health, per agent session its state. Six hours in a ring with interned keys and flat pools (about 420 KB with 12 runs). Blooms, wilts, NaNs and stalls are kept with their times.
- **Scrub:** `[` / `]` step back and forward by 1/40 of the remembered span (at least 1 min; 3 s in the demo), `\` or Esc back to live. The garden draws the past: sprouts at their past stage, status and health (runs that are gone live come back into their old place: a hole in their bed, a terrace, or a small bed of their own), the strain and memory of then, the sky in 15-minute steps. The sun never sweeps: a changed past crossfades in 0.4 s, and only the rectangles that changed (the whole garden only for a sky, strain or memory step). The header reads `◀ 14:02 · −2h14m`; a scrubber row along the soil marks blooms (pink), wilts (grey), NaN (violet) and stalls (pale blue), its cursor gliding under 1 px a frame. Sky-clock marks and lanterns hide while rewound.
- **Replay:** `R` plays the last 30 min (the demo: its current cycle) in 8 s, then goes live with a 3 s caption `while you were away · 2 bloomed · 1 wilted`. Coming back to the terminal after `replay_after_mins` away (default 10; 0 = off) offers it in the footer for 8 s (`away 42m · 2 bloomed · R replays it`) rather than playing it: a returning glance is not interrupted. `replay_auto = true` plays it right away instead.
- Live, it costs one branch a frame.

### Look closer
- `l` turns the garden into a close-up of one run: the top "needs you" run, else the first running one (from a non-garden view it switches to Runs). `←` / `→` visit the neighbouring runs, `l` or Esc go back; `!` opens it when the need is a run.
- The run's own sprout (every vitals look) stands big on a soil strip; its stem grows into a vine tracing the whole loss curve: x = time since rootop first saw a loss, y = log loss (a healthy run climbs), leaves along it, a bud at the tip (a flower when done). A spike leaves a red-orange thorn, a plateau goes pale and flat, NaN snaps the vine into drooping violet pieces. Dotted trellis strings per decade, labelled once.
- `Run.loss_long`: up to 128 (time, loss) points over the whole run, merged in pairs when full (NaN and jumps survive, the start never moves).
- The tip grows at 14 px/s; scales hold between ticks and change in quarter-decade steps with a crossfade. About 15 µs a frame open, one check when closed.

### Bees show the work
- Each agent's latest tool call, from the log tail the bees already read, picks its bee's flight: reading (Read/Grep/Glob) bobs at the tree's crown, writing (Edit/Write) shuttles pollen to its bed, running (Bash) circles low with a faint trail, web (WebFetch/WebSearch) flies to the top of the sky, delegating (Task) hatches a small sister bee until the task returns, thinking is a slow figure of eight. Transitions glide; waiting and your-turn take precedence.
- A faint silk thread (a catenary, low alpha, a slow deterministic glint) ties an agent to the training run whose process carries its session tag.

### Postcards
- `rootop --postcard [out.gif] [--demo] [--size 120x34] [--names]` writes an animated GIF card: real engine frames of the garden's pixels only (no text cells), upscaled 2× nearest-neighbour onto a cream card with a scalloped edge, a stamp, a postmark with the date and time, and a counts-only caption in a built-in 3×5 pixel font (`6 runs · 2 agents · batch done ~21:37`; run labels only with `--names`). The loop is chosen where the end best matches the start, with a 0.5 s crossfade seam.
- Built-in GIF89a encoder (median-cut palette, LZW, changed-rectangle frames, looping); no crates, no subprocess. The demo card catches a bloom and the Seedwyrm (on the card it crosses in 6 s, so the loop closes once it is gone; ~170 KB); a live card takes two data ticks and writes nothing else.

## Notifications

- Events show on screen only by default.
- An optional `notify = true` in `~/.config/rootop/config.toml` sends a macOS notification when a run finishes or stalls. This calls `osascript` once per event, never on a timer.
- **The Lantern** (what needs you): a stalled run, a run that exited early (last 30 min), a run whose loss went NaN, an agent session waiting on you, disk under 10% free or critical memory pressure are alerts (amber), ranked NaN, waiting agent, exited early, stalled, disk, memory; a loss spike or an agent whose turn ended (last 30 min) are gentle (mint). Only alerts light the header pill (`● 2 need you · lr4 s1 · loss NaN`, shrinking to `● 2` on narrow panels) and the window title (`rootop · 2 need you`, OSC 2; the old title is restored on exit); gentle ones stay garden cues. Up to three small paper lanterns hover over the sprouts or bees concerned. `!` jumps to the most important one. When a new alert appears while the terminal is unfocused, the terminal itself shows a desktop notification (OSC 9: Ghostty, iTerm2, kitty; ignored elsewhere), merged, at most one a minute, when `notify_terminal = true` (off by default).

## Config
`~/.config/rootop/config.toml`, all optional:
```toml
roots = ["~/code", "~/projects", "~/src", "~/dev"]
tick_secs = 1
history_mins = 10
notify = false
notify_terminal = false   # desktop notices carry run names onto the lock screen: opt in
replay_after_mins = 10    # offer a replay after this long away (0 = off)
replay_auto = false       # play it right away instead of offering it
```

## Memory budget
- 600 samples × (CPU, memory) per project, stored as fixed ring buffers of `f32` (10 minutes at 1 s; the ring holds `history_mins × 60 / tick_secs`, so the graphs always span the same time). The memory-pressure sparkline shows 12 marks over the last ~24 s at any tick, each the worst reading in its slot.
- For Timeline: 720 one-minute samples per lane (12 hours), stored as `u8`, plus an event log capped at 500 entries. Under 50 KB in total.
- Process cache of about 1,000 entries × about 200 bytes.
- Total target is about 6 MB, most of it the binary itself.

## Acceptance checks
- With a multi-worker training batch running, rootop shows its project with every worker, the correct total CPU, and one progress row per run file.
- rootop's own CPU, averaged over 5 minutes with the ambient strip running, is at most 1% of one core (checked with `top -pid`), and under 0.3% in calm mode.
- Killing a worker produces an event line within one tick, and a progress file that stops updating gets the "stalled?" flag.
- Disk view: after the first scan, a restart shows sizes immediately from the cache. Adding a 1 GB file to `~/Downloads` shows up in Recently added and Biggest folders within about 30s. With no file changes, rootop does 0 disk reads per minute.
- **Drawing optimisations are pixel-identical.** `cargo test --release golden::golden_frames -- --ignored --nocapture` with `GOLDEN_OUT=file` hashes every frame (text buffer plus the 8-bit scene the graphics path sends) of a 100 s simulated `--demo` at 4 sizes × half-block/graphics × day/night, plus the Machine and Runs views: 24,000 frames. Record before a change, record after, and the two files must be equal. `golden::profile` prints the per-stage µs per frame.
- **Frame rate** (paired live runs at the same moment, 2026-11-23, machine load 20–50, busy garden): against 12 fps with the old uncached garden, 16 fps with the caches costs +11–14% (half-block and graphics, 120×40 and 80×60) and 15 fps +6–10%, while 20 fps costs about +47%. Default 16; `fps`, `fps_unfocused` and `ROOTOP_FPS` still override it. `--fps` accepts 4–60 (2026-11-24, demo, Machine view, 120×40 half-block, run side by side: 16 fps 0.73%, 30 fps 1.00%, 60 fps 1.70% of one core).
- **Gliding numbers:** bars and percentages in the Machine view (WHO, MEMORY, GPU, TOP) and run progress bars ease toward each new reading on every frame (`motion::Values`, time constant 0.25 s), drawn to an eighth of a cell, so a data tick reads as a glide, not a jump. They snap in calm mode and in views that draw only on ticks.
- Animations stay within budget. With 10 events forced in one minute, rootop draws ≤ 300 burst frames, and its average CPU stays at most 1%. In calm mode with nothing happening, it draws exactly 1 frame per tick.
- **Guardian Tree** (measured 2026-11-23, 120×34 terminal, Runs view, 60–180 s per run): `--demo` costs 0.83% of a core averaged over the last 60 s with the tree, its events and the dock, against 0.77% with the old water tower (+0.06%). Calm mode measures 0.21–0.32%. On real data the difference is lost in the background scans: 1.1% with the tree, 1.0–1.8% without, in back-to-back runs. The tree's static layers (bark, leaves, fruit, blossoms, root glow) are cached and repainted only when the data or the mood changes, or while one of its events plays. Each frame re-applies the cache and draws only the ambient motion. The taller, fuller tree (same day) measured the same 0.58% under `--demo`, against 0.58% before it. At a 200-column graphics garden (400×80 px) the tree costs 16 µs a frame at rest, and its geometry rebuilds in about 1 ms, only on a resize. `cargo test` covers the choreographer's five-triggers example and the data feed's triggers; `--demo` plays all six v1 events within a 96 s cycle.
- AI token usage (measured 2026-11-23 on about 8.4 GB / 2.8k agent log files):
  - **First scan:** never above 15% of one core in any 1 s window (measured peak 10%). It finished in about 2 min at about 6%, and the unpaced CPU is 5.2 s.
  - **Steady state:** the reader adds at most 0.05% of a core while agents are writing logs (measured 0.050%: hot-file stats, appended reads, folder checks, publishing). End to end it is within noise of `ROOTOP_TOKENS=0`. Check with `cargo test --release tokens::bench -- --ignored --nocapture`.
  - **Restart:** with the cache present, there is no rescan.
  - **Totals:** never go down when a log is rewritten. Unit tests use synthetic logs.
  - **Memory:** target is under 1 MB extra RSS. It currently measures about +2.4 MB (the per-file table for 2.8k files): open, to trim.
