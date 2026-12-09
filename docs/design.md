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

- The tick is **16 readings a second** (`--hz 16`, about 63 ms) by default, adjustable from 60 Hz to 10 s with `+` and `-`; the header shows it ("16hz", or "2s" from a second up). Only the machine-wide readings (CPU, memory, disk I/O) are taken at that rate: the per-process scan and the progress files are read at most twice a second (`FULL_EVERY`). At ticks under 1.5 s each rate (CPU, disk I/O) is blended with the previous tick's (`x = prev + (x − prev)·dt/2`), so the digits are as steady as 2 s windows. In calm mode readings are taken at most once a second (calm draws a frame per reading).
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
There are eight views, each answering a different question (the seventh puts two of them together). `Tab` and `Shift-Tab` cycle through them, `1`–`8` jump straight to one (in view 8, the digits pick tickets instead), and the last view used is remembered. Every view has the same header: tab bar, heartbeat dot, and refresh rate. rootop only collects the data the current view needs. For example, thread counts and disk I/O are only gathered for rows that are on screen.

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
- **≈$ value** is offline, from a local price table (API list prices; subscriptions don't pay them), labelled `≈$ … value`, never a bill.
  - It is on by default on the Tokens page (`$` there toggles it, `[tokens] value`) and off by default in Ops and Machine (`$`, `[tokens] cost`).
  - Unknown models show `—`.
  - Rows can start on a date, so a price change never rewrites past days.
  - Requests over a model's long-prompt size (Haiku 5.5: 100k, OpenAI: 272k, Gemini: 200k) are counted apart in each day bucket (`Agg::long`) and priced at the long rate.
  - `[tokens.prices."prefix"]` rows add to or replace built-in rows.
- **Cost of reading:**
  - The first scan is paced (≤ 4 ms slices, about 15% of one core) with a reused 1 MB line buffer.
  - After that it re-reads only appended bytes (byte offset + a fingerprint of the file's first 4 KB). Recently active files are stat'ed every 2 s, changed folders re-read every 10 s, and everything stat'ed every 5 min.
  - State lives in `~/.cache/rootop/tokens-v3.json` (mode 0600). It holds numbers, project, model and tool-kind counts, session ids and log paths, never message text, and is safe to delete. A v2 cache (`tokens.json`, still used by older builds) is left alone; its day buckets fill in the days the logs no longer reach after the one-time re-read.
  - The token page's detail is bounded: hourly totals for 35 days, per-session logs for 31 days (≤ 3,000 sessions, timelines ≤ 48 slots for the last week only), about 0.5 MB for a month of heavy use.
  - `ROOTOP_TOKENS=0` turns the reader off.

### 6 · Tokens: "where do my AI tokens go, and how well are they used"
Also opened with `⏎` from the Machine view. One page for a window of today, 7 or 30 days (`←` `→`), in the Machine view's style (a label column, no boxes):
- **The agent lab** (graphics terminals, when the page has 28 rows or more and 40 columns): a band across the top, 12 rows (9 under 36 rows), with two label rows under it; the rest of the page sits below it. Text-only and 256-colour terminals keep the page as it is. Code: `src/ui/lab/` (the scientists, the band) and `src/ui/lab/room.rs` (the room).
  - **The room:** the tank hall of a token refinery. A riveted plate wall, in 80k-px modules from the left: domed storage tanks with hoops, a ladder, a hatch, a porthole of stored gold and a gauge; copper and steel risers with a valve wheel; a distillation column with trays and stub pipes; a caged bulkhead lamp; a gantry (12 rows). A roof beam, a kick plate, and a grated walkway with a hazard edge. Its tones step two darker behind the characters, so they and the gold carry the picture. It is a cached layer, redrawn only when the size, the benches or their working state change.
  - **On the left, the day's flask** (today's work against the shelf's brim, max(2 × usual, the week's biggest day) × 1.08, so it agrees with today's vial and only nears the top on the week's biggest day), **then the week's shelf** of seven small vials (the shelf's brim; the best day has a pink band), dropped when the benches need the room. Under it a little chalk slate in a wooden frame: each day's letter chalked under its vial in calendar order, S M T W T F S (today in its weekday's place; the days after it are last week's, their vials and letters fainter), today's circled in honey chalk, a pink chalk star over the best day's.
  - **The benches:** one per live session (`page.live`, in the order they started), 16 cells each, then up to two free benches (lamps off), the hall running on past them; more sessions than benches: `+N more` under the last. Each bench: a steel workbench with a two-drawer cabinet and an LED (lit while its agent works), a leather swivel stool, an enamel pendant lamp (a stepped cone of light while its agent works), the session's vial (its tokens against the biggest live session's × 1.15, a band in the agent's colour), a side arm and a glass riser with a sight bulb and brass clamps up to the main.
  - **The scientists:** a species per agent, in round gold glasses (leaflings are the garden's processes): Claude a marigold (a ruff of rounded petals), Codex a Venus flytrap (a trap for a head: it catches bugs), Gemini a star-cap mushroom (four-point sparkles on a violet cap), a ChatGPT work chat a sundew (a crown of red tentacles, each tipped with a glistening drop; lilac vial band). Each pose is painted once per density and cached.
    - **The context gauge** (a session whose context window is known): a round brass gauge on the bench, in place of the green beaker. Its needle (thick at the base) shows how full the context is, on a dial banded violet, amber from 60% and red from 85%, and trembles past 85%. Smoke clouds puff from its relief valve from 75% (a cloud now and then) and stream past 85%, each rising, swelling, drifting and fading. Under it, on the bench's front, an engraved plate counts the session's compactions in Roman numerals, its metal worse as they add up: I gold, II silver, III bronze, IV and on tarnished bronze gone green with verdigris (no plate before the first). The sundew's gauge hangs on a pipe from the main over its lectern, its plate beside it.
    - **The sundew's bench is a scribe's lectern:** a slanted wooden lectern on a turned post, a tray at its far foot, and the ink well, its token vial in a brass holder. Working, it writes on a long sheet with a quill: gold lines (the tokens, in ink) on the page, the written part sliding over the far edge and folding into the tray. Waiting on you, the amber card as the others. Otherwise (it has one idle) it dozes on its stool under an open blue book tented over its head, z's rising, the quill standing in the ink well and the sheet rolled and tied with a lilac ribbon; it yawns first.
    - **Working:** a pour on a 2.6 s loop. On its stool it holds a little flask of gold low at its side (clear glass over the gold, outlined so it reads against any species), lifts it with a small hop, tips it over the glass funnel at its vial's side, and two drops fall in, run down the funnel's stem and along the inlet, and ripple the vial's gold; then it lowers the flask. Gold beads climb its riser, faster with its rate; the beaker bubbles.
    - **Waiting on you** (a question or an approval): on its stool holding up an amber `!` card, so it never reads as play.
    - **Its turn done** (or quiet: a log no longer tailed reads idle) **within 5 minutes:** it hops off its stool to the floor in front of it (0.7 s, arms up; any change of spot hops, never jumps) and plays, chosen by its id: juggling three flasks with a bob (each tossed from one hand high over its head into the other, and back lower), throwing a paper plane, held in its raised hand, that loops out to the left and back to be caught by the same hand and thrown again (3.2 s), or solving a Rubik's cube held in both hands in front of its belly, its hands wrapping the sides (about 6.4 s a loop): a flurry of turns scrambles it (1 s), then it undoes them on a rhythm: it studies the cube (0.8 s), makes a couple of deliberate turns, rips through a burst of five at superspeed (0.07 s each, streaks whipping off the cube's sides), pauses to look, bursts through four more and finishes with a last turn; each layer slides a pixel mid-turn before its stickers land, and it bobs with each twist; solved (white top, green front, red right), sparkles twinkle either side of it, and it tosses the cube up over its head, arms up, sparkles round it at the top, and catches it. The cube is a real one turned in 3-D, so every twist moves the right stickers; 3×3 stickers on black plastic in HD (about 10 px, a thin top and side), a pixel a sticker at normal size. **Later, or of unknown state:** it settles into a nap: a stretch and a yawn standing (0.9 s), then asleep on the floor, breathing, with z's.
  - **The gold route:** the main along the ceiling is copper with brass flanges and 15k glass windows. Gold slugs run left through the windows downstream of the farthest working bench, so the pipe shows which benches feed the flask, and down a copper downpipe; each piece then falls into the flask as its own droplet, speeding up, and plops into the gold: a little crown splashes up and a ripple runs out across the surface (a droplet every 1.4 s ÷ the working benches, at least 0.45 s apart).
  - **Labels:** under each bench its session (`◆a3f9c1`, the diamond in its state colour), its rate (`16k/m`), `! 2m` while waiting on you, or `z 4m` while idle, and its project; under the shelf the week's tokens and `≈$`.
  - **Motion and cost:** time-based; drawn at 8 frames a second while anyone is at a bench (the garden's and the numbers' own frames still run at the configured rate), none in calm mode. Per frame only the gold, the drips and the gags are drawn over the cached room.
- **Headline:**
  - work tokens, total tokens (cache reads included), `≈$` value (on by default here) and responses;
  - a split bar of output, input and cache writes, to an eighth of a cell, with the cache meter beside it: the share of input-side tokens served from the cache (reads ÷ input + writes + reads) and what it saved;
  - its legend.
- **The day line:**
  - **Today:** progress against yesterday and your usual day (the median of the last 30 active days before today), with each one's tokens and `≈$`; past 100% the share turns honey. Then today's rank among the days remembered, and the streak (days in a row with work, counted up to yesterday while today has none yet).
  - **7 and 30 days:** the window against the one before it, the days with work, and the streak.
  - **Narrow windows** give its parts rows of their own. The last parts shorten first, then drop.
  - **Spacing:** when TODAY has a row to spare, it goes between the bar's legend and the day line, so the text reads as two groups.
- **The honey jar** (today), in the label column under TODAY:
  - **Scale:** the brim is max(2 × your usual day, today) × 1.08, so a usual day fills it halfway and it rescales only on a big day. The brim glides too. The surface row blends, so a gliding fill rises smoothly.
  - **Mark:** a solid leaf line across the glass and its walls, with a tick outside it, at your usual day. The day line names it in the same colour. (Yesterday has no line: the day line's "% of yesterday" says it, and the jar's brim follows only today and your usual.)
  - **Art:** 12 × 18 px in 5 rows, 2 px under the TODAY label (TODAY gets a sixth row when the window has room), 12 × 16 with 4 (8 or 6 px wide with fewer). A ridged screw lid (lit top, grip ridges, shaded right end) narrower than the jar, a glass neck, shoulders, a glass body lit from the left with a glint, bubbles in the honey.
  - **A pink lid:** today is the best day remembered.
- **Pictures** (with no lab band: graphics terminals under 28 rows or 40 columns): in graphics terminals the jars are scene pixels (2×4 per cell) sent as kitty images (ids 7312 and 7313, like the Disk view's tree). Elsewhere they are text cells: a `▗▄▄▖` lid, glass-tinted cells, honey in eighth-blocks, and the usual mark as `▔` `─` `▁` right of the glass.
- **HD: the alchemy bench.** With HD on (see "HD: the Sky Garden"), the pictures are drawn at 4×8 px a cell in the Sky Garden's sprite style (one outline round each silhouette, light in stepped tones from the top left, glints after the outline), in the same cells; the text is unchanged.
  - **Today: a round-bottomed flask**, 28 × 40 px in 5 rows (4 px of air under TODAY; 28 × 32 in 4 rows, and the standard jar with fewer): a cork, a glass lip and neck, and a round bulb of gold shaded left to right, its surface catching the light, with bubbles. The scale is the jar's, by height: a usual day fills the bulb and bigger days climb the neck. The usual line crosses the glass with a tick outside it; the best day's cork is pink wax.
  - **The week: corked vials in a wooden test-tube rack** (a front rail at the necks, a base board, posts at the ends), 8 px a vial in the shelf's slots. Same brim and usual line as the shelf; today's glass is brighter and the best day's cork is pink wax. The vials glide one place left at midnight like the jars.
- **Midnight:**
  - The day line reads yesterday back once (its tokens, `≈$`, rank and cache saved) for 5 minutes or until a key; only within 5 minutes of midnight (a page first looked at later shows today).
  - The week's jars glide one place left, the oldest fading out at the edge.
- **NOW:** one row per working session (in the order they started; when there are more than rows, the hottest are shown, and a shown one keeps its row unless another burns twice as fast): state-coloured `◆id`, project, model, a 10-minute sparkline (30 s bins), tokens/min (the hottest in honey), the context gauge (prompt size of the main transcript's latest response ÷ the model's window; Codex logs its own window), waiting / your turn / compactions.
- **PROJECTS · AGENTS · MODELS:** a short stacked bar (10 cells, 16 from 100 columns, 20 from 160) and the shares beside it, each `name %` and its `≈$`; a name longer than 18 is trimmed with `…`, and when the rest don't fit the row ends with `+N more`. Full screen shows them as tables instead (the name column fits the longest name, up to 32).
- **WHEN:** a half-block heatmap: x = local hour, each half row a day (today at the bottom, `▲` = now). Beside it, by window:
  - **today:** the week's seven jars on a shelf. Each day fills against one brim, max(2 × usual, the week's biggest day) × 1.08. Your usual day is a leaf line through every jar at the same height. Today is brighter, and the best day remembered has a pink lid. Day initials sit under the jars. Over today's jar are its tokens, and over the week's biggest day its own. The week's tokens, `≈$` and `─ usual` are above. Jars are 6 px wide in 4-cell slots (4 px in 3 cells when narrow) and 4 rows tall when there are 7 rows.
  - **7 days:** work tokens per day for 30 days.
  - **30 days:** the year garden. A column per week (Monday on top), a half-cell square per day. Days grow seed, sprout, leaf, lush by quartile of the active days shown; the top 5% bloom; today is honey; days before rootop's memory are faint ground. Month names above; the legend, the streak and your best day below.
- **Full screen** (two columns and 38 rows or more under the lab band): the left column spaced out (two-row gaps, NOW 3 to 7 rows so more live sessions show, PER DAY 8 to 12 rows); WHEN with **TOOLS** under it (what the window's sessions spent their tool calls on: read, edit, run, web, agents, other, as a stacked bar, the count and a legend); then, under the taller column, a strip of three tables side by side across the page (PROJECTS, AGENTS, MODELS, 4 rows each, 3 under 44 rows: the name, a share bar, work tokens, the share, `≈$`; `+N more · tokens` beside the title; the name column fits the longest name, up to 40% of the table). SESSIONS takes the rest.
- **Two-column layout** (wide windows): the shelf, the per-day bars or the year sit in the left column's `WEEK` / `PER DAY` / `YEAR` slot.
- **SESSIONS:** the window's heaviest sessions (by total work): project, model, last active, span, work with a bar, cache share, busiest minute, `≈ value`, `↳ N runs` started (process tags, the silk-thread rule without its cap). `↑` `↓` select across NOW and SESSIONS, `⏎` opens the **session detail**: totals, the runs it started, tokens over time, context over time (scaled to a round number, or to the window when it came near it), cache share over time, tool calls by kind and the share in sub-agents.
- **Layout** depends on the size only: block heights are fixed per size (wide windows get a top band with WHEN on the right and SESSIONS across), numbers are padded, list rows are reserved. A unit test renders very different data at six sizes and checks every section starts on the same row.
- **Cost:**
  - The page is built on the reader thread when it publishes and shared behind an `Arc`, so the data tick's copy of the summary stays cheap.
  - The day stats (yesterday, usual, best, rank, streak, the week, the year of 371 days) and the `≈$` per name come from the day buckets the store already keeps, in the same pass that builds the windows.
  - No new files are read: tool names and prompt sizes come from the lines already parsed.
  - It draws on the data tick or a key. After a publish it also draws while its numbers glide: `motion::Values`, a time constant of 0.25 s. Frames run while any value is still moving (`Values::moving`), about a second for a typical change, then stop.

Projects with no processes are hidden in views 1–3 unless you press `a` (all). Global keys: `q` quit · `$` token cost estimates · `p` pause · `+`/`-` refresh rate · `z` calm mode (animations off) · `g` compact or expanded garden. Garden views: `[` / `]` rewind through the last 6 h, `\` or Esc back to live, `R` replay the last half hour (see Rewind below).

### 7 · Both: the machine and the tokens at a glance
- The Machine view (garden strip, cores, WHO, AI, memory, the CPU graph) on top and the Tokens page under it, each drawn by its own view into its share of the height with a rule between: the Machine half gets 45% (at least 22 rows when the window has 44 or more), the Tokens page lays itself out for the rest. Both pictures show at once (the garden and the lab band); the Tokens page's keys (`←→` range, `↑↓` sessions, `$` value) work here too.

### 8 · Works: "which agent needs me, and what is each one doing"
The Rootworks board: every agent session that is running or ran in the last hour, on one screen.
- **Top line:** agents · need you · oldest wait · asking · quiet problems (stalled for 5 minutes or more), then ≈$ today and ≈$/h (the last 60 minutes at today's price per token).
- **Ticket rail:** everyone waiting on you, asking first (a tool call to approve or a question), then finished turns, oldest first within each. Each ticket: number, glyph (`?` asks, `✉` done, `✗` crashed), name, project, the ask line, age. The age goes amber, then orange at 5 minutes, then red at 10.
- **Cabinet:** a drawer per agent, grouped by project. Projects and drawers keep the order they first appeared in and are never re-sorted, so a drawer stays where your eye left it; newcomers are added at the end. Each drawer has a lamp (asking blinks, done breathes, working green, idle blue, napping off after 20 minutes without output) and a vial of context fill (yellow from 75%, a red top from 90%). Only waiting is warm and blinking.
- `1`–`9` pick a ticket, `↑↓` step through the drawers, a click picks a drawer, `⏎` opens its details on the Tokens page, `Esc` clears. The picked agent gets a focus card: branch, ask, last message, spend, running time. Fields a provider doesn't report say "needs data".
- Sizes: two-line drawers from 180x50, one-line drawers from 120x38, and a text board below that.
- **Rooms** (graphics, 180x50 and up): the board moves to a 60-column right-hand column and a cutaway carved from the earth fills the rest, three tiers of three rooms. Each present agent is parked in the room for what it is doing: waiting on the bell porch in ticket order (with its ticket number and wait over its head, holding an amber card when it asks), web work in the periscope, reading in the study, writing at the press, commands in the engine room, helpers in the hive, thinking in the workshop, idle at the hot spring, napping in the dorm; a crashed agent is gone. Agents keep their seat while they stay in a room, and crossfade over 0.5 s when they move (walking comes later).
  - Light is status: a cool, dark ambient, a lamp and a pool of light over each taken seat, empty rooms darker, the porch amber while anyone waits. The rooms are painted once and lit into a cached layer, rebuilt only when the seats taken change; lamplight is kept from ever making a saturated warm, which is reserved for waiting.
  - Agents (the lab's scientists) are drawn after the light, never dimmed; everyone but the waiters is desaturated, resting agents more, nappers most.
- **The machine** (with the rooms): the Sky Garden runs across the top, as in views 1 and 2. A memory vein bends through the soil over the rooms (apps, wired, compressed, cached, free; thinner and redder under pressure). Under the rooms, one stone kiln per core (performance cores wider) burns as hard as the core works: an ember bed when idle, light spilling onto the stones past 70%, sparks past 92%; the flames are yellow over a dim red bed, never orange. A cistern holds swap. Under the board, a flask fills with today's tokens (against the busiest recent day) beside today's spend by project.

## Visual system
- **Terminal:** Ghostty is recommended (free, GPU-rendered, 24-bit color, can show images). The Claude app's Terminal panel also works. macOS 15's Terminal.app only gets a 256-color fallback that looks flatter. rootop detects support through `COLORTERM=truecolor` and the terminal name.
- **24-bit color everywhere.** Colors change smoothly from cell to cell (the sky shades row by row, bars grow from soil brown to leaf green). Event effects fade between colors rather than blinking.
- **Pixel art** uses half-block cells (`▀`/`▄` with separate foreground and background colors), so each cell holds 2 colored pixels and an 11×9-pixel sprout body is 11 cells × 5 rows.
- **Higher resolution in graphics terminals.** When the terminal answers a kitty graphics query (Ghostty, kitty, WezTerm), the garden and the Disk view's tree close-up are rendered at 2× density (2×4 scene pixels per cell), upscaled nearest-neighbour to the terminal's real pixel size, and sent as an image through POSIX shared memory (`t=s`, about 100 bytes of escape sequence per frame; the terminal unlinks the memory after reading). Unchanged frames are not sent. Pictures of at least 1 MP (a Retina-sized garden) switch to tiles of about a quarter of the width by 6 rows while under 85% of the picture changes per frame, and back to one image above 95% (eased, at least 1.5 s apart; old placements are removed after the new ones are up): 200×55 at 14×34-px cells went from 2.43% to 2.20% of a core at rest. The image sits under the text (`z=-1`), so labels and pills stay crisp text. `graphics = "off"` in config (or `ROOTOP_GRAPHICS=0`) keeps half blocks. The startup probe (background colour, graphics support, cell size) waits for the device-attributes reply so no reply ever leaks into the key handler. With big cells, the default HD look doubles the density again (4×8 scene pixels per cell; see "HD: the Sky Garden").
- **Braille graphs** (2×4 dots per cell), like btop, for CPU and per-run speed. The CPU graph is the history (`history_mins`, a column every few seconds) on its left third and the latest readings on the right two thirds after a dotted divider: one dot column per reading, so each reading slides it exactly one column, as smooth as the data rate. Its label names both spans, "CPU 10m┊15s": the fast part's span is its dot columns times the data interval (about 15 s for 240 columns at 16 Hz, 4 min at 1 s), so it changes with `--hz` and the graph's width.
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
| **Floating thermometer** ("the dock") | CPU % | a chunky glass with a round bulb and a dark outline (it reads on every sky), floating in the top-left corner of the sky with a slow 1-px bob. It leaves only for what would sit on it: the sun or moon with its glow, the HUD pills, or whatever is drawn there (tall terraces, the crown in a narrow garden), and it avoids the Seedwyrm's lane when the sky has room (in short gardens the serpent passes behind the glass). It goes to the nearest clear spot along the top (then under the pills), gliding at most 1 px a frame, eased in and out. A spot in the sun's path needs more room, and it comes home only after home has stayed clear by a wider margin for 2 s, so it leaves once and comes back once, never flipping. A new window size places it at once. The liquid eases to the reading, green → amber → red. **Chill (<30%):** still · **busy (30–75%):** a bubble rises · **sweaty (75–92%):** beads form on the glass and drip · **on fire (>92%):** the glass gives way, in step with the garden's eased strain level: from sweaty a hairline crack shows near the top; on fire (from 2.5) the cap blows off, the crack runs down the tube and glows, the liquid spurts out of the open top in arcs both ways and seeps from the crack, and the top catches fire (a small flame flickering in held 0.25 s poses), with a red halo. Each stage fades in (both looks; in HD the crack glows where it crosses the column) |
| **The Guardian Tree** | disk, swap, memory, AI tokens | the garden's landmark at the right edge, standing on a low knoll, the highest point of the meadow (the knoll rises right of the beds, which stay flat): a **Cloud Pine**, a windswept pine on a twisting trunk with six flat cloud pads in tiers and one long sweeping bough low on the left that carries a swing (`ui/pine.rs`, shared by both looks). It is **lit as a 3D object**: each pad has a bumpy top of needle tufts that catches the sun on its upper-left tips, a body of short needle strokes in five tones, a flatter underside in shade with a warm bounce rim from the ground (cool at night, the moon on the top edges), the shadows the higher pads cast down and to the right onto the lower ones and across the trunk and boughs, and a touch of sky haze on the high, far pads. In the standard garden the needles are drawn in 2-px art blocks when drawn as an image (1 px in half blocks); HD draws them at 1-px detail. Round it: a soft crown shadow on the grass, slow shafts of sunlight slanting down through the gaps between the tiers by day (they breathe on a 12 s sine), fireflies among the pads at night, and in HD low mist round its foot. Lichen on the bark glows at night. **The swing** hangs from the bough: each rope wraps it 2× (standard) or 3× (HD) and ends in a knot nub; the ropes stay parallel to a plank with a lit top, a dark underside and knotted rope ends. It hangs still in the standard garden; in HD it is the finished sprouts' play spot (tied at the nearest clear stretch of the bough past the other spots, taking the tower's place on a short meadow). Swap beads travel at most ~11 px/s along continuous paths. The wind's sheen: a soft brightening runs along the pads' tufted tops from left to right every 7 s, eased in and out per column (still in calm mode and under snow). Each kind of information owns one place, one kind of motion and one colour, and nothing else moves there (below). The tree fills the garden's height with a 3-px margin above the crown. Taller gardens grow it, up to 1.5× as wide (less in narrow or portrait windows), so it stays at the sprouts' scale and never dwarfs them; the crown and trunk stretch a little more than the width. Once the width stops growing, the trunk keeps lengthening. The crown either reaches that 3-px margin or clears the HUD pills by at least 14 px, never sitting just under them. Short gardens keep only the four middle pads and the bough's root (no swing) |
| · **Sap gauge** | disk | the leaves stay only leaves: the disk is a glass vial set in a carved window low in the trunk (the trunk swells round it). Amber sap rises in bands of the categories' colours, bottom up in fill order (system, apps, other, VMs, projects, caches, so the reclaimable caches sit just under the free glass), with a meniscus glint and a slow bubble rising through it (about 2 px a second). Near full (> 92%) the sap turns ruby, breathes, and a bead swells on the lip every 3 s and runs down the bark; at night the vial glows like a lamp in the bark. **Low (<10%):** the needles rust at their lit tips (a dry pine; the shade stays green) and fallen needles lie on the grass under it. Each recent file ≥ 500 MB hangs as a pine cone under the bough, clear of the swing's ropes (up to 3) |
| · **Trunk** | swap | two vessels in the bark grooves either side of the sap gauge (running together up the trunk's middle where it thins, and ending under the pads): the left one fills with sap as swap is used; beads climb it (mint, swap-out) or descend the right one (cream, swap-in), more and faster by rate tier (idle < 0.05 MB/s, trickle, stream, flood) |
| · **Roots** | memory | the roots fan out from the trunk's foot through the knoll's soil (deep soil in tall gardens lets them dive); the sap reaches as far along them as RAM is used; its colour is the pressure (mint ok, amber warn, rust critical), with cracks in the soil on warn and critical, and up to 4 knots pulsing as the compressor works harder |
| · **Rim + bees** | today's AI tokens | see "AI token usage" |
| **Bees** | agent sessions | buzz over their project's bed while active, and rest on the bed post when idle |
| **Weeds** | the top 3 other apps | height is proportional to CPU, so ffmpeg at 119% is a tall weed shading the beds |
| **Sky color, sun, and moon** | your real local time | dawn, day, dusk, and night. At night there are stars, and fireflies over the meadow (more in a bigger meadow), and the moon tracks the time |
| **The land** | your local date (season) | see "Background" below. The calendar season tints only the land: snow on the grass lip, the hills and the pads' top edges in winter, golden hills in autumn, pink in the far trees in spring. It never changes the crown's colours, which belong to the data |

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
7. **The Guardian Tree burns without burning down:** charred bark whose grooves glow and pulse like embers, charred needles with clustered embers glowing and flickering in them, the pads' undersides lit red (no light shafts, mist or fireflies), rust-red sap in the roots, and sparks lifting off the crown. The thermometer gets a red halo.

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
- **The soil dive** (`ui/dive.rs`): about once every 45–60 s per bed by day (each bed's cycle length and phase come from its name; an act may start in the first 6 s of a cycle while no other animation plays; never at night, in calm, in Rewind, on fire or on the thin ledge), when a bed has 2 or 3 finished runs, 36 px of flat free meadow past its end (not the next bed, the tree's knoll or the window's edge) and sky for the stack (3 need about 54 px above the ground, else 2; below the HUD pills where they're over it). Its rightmost finished runs hop out of their slots in 2-px hops to the meadow, leaving the slots empty but for their fallen petals, queue, and climb onto each other's heads (10 px a step). The top one teeters (a 1-px sway held 0.3 s), crouches as a little "!" fades in over it, and flips head first into the soil: held quarter turns that crossfade over 0.35 s, cut at the ground line, then a crown of dirt that rises and falls a row at a time, flecks thrown out and falling back, and a dark dimple that closes. It burrows home as a mound of turned soil with its flower poking out like a periscope (a 1-px bob), and pops up in its slot with a few crumbs and two slow twinkles; the others hop down and home. Finished runs keep their happy face throughout. The act is planned as segments over real time when it starts, so it plays the same at any frame rate, everything under 15 px/s (a pixel a frame at 16 fps). The actors are drawn by the sprouts' own drawing, lifted or sunk; only the diver's turns go through a scratch canvas (drawn on black and on white for its true colour and coverage). A change mid-act (a run stops being finished or leaves, a re-layout, a resize, night, calm, Rewind, the batch completing) plans everyone home from where they are: the diver in the air finishes its dive and burrows home, the others climb down and hop home; a frame gap (calm's one frame a tick, off screen) puts them home at once.
- **Background: Hearth Hill, filled at every window size.** The land grows with the window instead of leaving a big garden mostly empty sky. The height is shared out by rule: soil about 15% (22% in portrait), never under 8 px; the horizon about halfway down the air above the beds (46% in portrait); between them one hill per ~24 px of land, at most 4. Back to front:
  - A rounded **far range** with snow on its peaks (its height at most 40 px and half the sky, so the upper sky stays open for the Seedwyrm, the sun and the clouds) and a **forested ridge** before it.
  - A few big **overlapping hills**, each rising on one side (alternating) over the one behind, lit on its sun-facing slope and shaded on the other; the light fades out right under the sun, so no seam forms there. **Groves** of 3–7 round trees (the Guardian's own species, far off) sit on each, bigger on nearer hills.
  - Each piece only where there is room: with 2 or more hills a **footpath** leaves the garden between the last bed and the tree and winds back to the horizon, narrowing with distance, and a **lone tree** stands on the nearest crest; with 3 or more, a **far lake** catches the sky's colour and **meadow flowers** dot the nearest hill (not in winter).
  - Every plane is mixed toward the sky's horizon colour, farther ones more, so the land follows the clock (lavender at dawn, plum at dusk, indigo at night) and the weather (warmer when busy or sweaty, yellower in the desert) for free.
  - Clouds follow the sky's area: flat far streaks near the horizon and a few cumulus drifting higher up (behind the hills). The sun and moon arc through the sky above the land and set behind the far range.
  - **256 colours:** each hill is one flat colour (smooth slope light would band into patches) and the soil is pinned to the palette's warm browns rather than quantizing to grey.
  - **Scene density:** the land, the ground and the tree are written in today's scene pixels times one density factor (`kitty::Caps::density`, 1 for now), so a denser opt-in look can draw them at 2.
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
  - pine needles `#0F2A2A` `#1A4438` `#2A6448` `#468656` `#86BC78` (sweaty: toward straw `#2E2614` … `#C8B868`; charred `#0E0A0A` … `#524038`)
  - land planes: far `#5a78a8`, ridge `#3f6a5a`, hills `#5e8a58` `#6a9a50` `#587f4c` `#72a052`, groves `#3e6c44`, hazed toward the sky
  - background `#151a12`
- **Progress bars** are segmented and grow from soil brown to leaf green, shifting toward teal in L-BFGS. A finished bar ends in a small pink flower cap.
- **Garden placement:** the garden strip sits on top of the Runs view (3) and the Machine view (2). The Ops view (1) shows one compact 2-row bed per project. The Disk view (5) shows the whole Guardian Tree in its "tree" panel next to the capacity bar: crown, trunk and roots, built at the panel's size (crisp pixels, never a crop or a blurred scale-up) and centred with a small margin (the long roots may run off the panel's edge in the soil). **Elder Moss** lives only here (`ui/elder.rs`, both looks): an elder leafling who swings on the pine's swing. He is a garden sprout grown old and wizardy (the sprouts' own bulb, 11×9 standard and 20×17 HD, stepped light, one crisp outline and their face grammar): closed smiling eyes, blush, snowdrift brows drooping past his cheeks, a pointed hat folded from an autumn leaf with his own sprout curling out of the tip, a jade leaf robe with its midrib across, a long flowing beard with a curled tip (it sways with the swing and drifts on its own slow wave) under a handlebar mustache, and a crooked wooden wand with a glowing seed in its curl, sparks curling up off it. Five runes orbit him on a tilted ring, passing in front and behind; a third eye breathes on his brow; a warm aura breathes behind him on a 4 s period; four pollen motes drift round him. His loop runs every 12 s on wall-clock time: he meditates as he swings (0–4 s), strokes his beard twice (4–6.5 s, his hand running down it and back), peeks at you with one eye (6.9–7.9 s) and floats 2 px above the seat (8.2–11.6 s) while the aura and runes brighten and the swing calms by half; the swing is a pendulum on a 4 s period. Night makes the seed his lantern and the aura gold; sweaty gives him a bead on his brow; on fire he is unbothered, his aura and runes turned cool teal; calm holds him still, meditating. The panel's swing hangs lower than the garden's to give him room; a panel too small for him leaves the swing empty. His body is painted once per pose and mood and cached; each frame blits it and draws the beard, aura, runes, motes and sparks. In landscape the panel takes about a third of the width (up to 84 cells) and the height the whole tree needs there, and the lists below keep at least 8 rows. In portrait it takes half the width, beside the biggest folders, with the two short lists under it. A taller box lets the tree stand taller (crown up to 1.2×, trunk up to 1.45× its width scale). With HD on, the panel draws the Sky Garden's Guardian at 4×8 px a cell instead: the same tree fitted the same way, on its island over the cloud sea, its sap gauge filling with the disk, its roots carrying the memory and Elder Moss on its swing, with its own world cached apart from the garden strip's (it redraws at the ambient rate, since its water, sap and clouds move). The capacity bar gives every category that holds anything at least one cell. Its legend lists each of those plus the free space, in the bar's colours. It uses as few columns as the rows allow, and drops the sizes, then the 24 h line and the status line, rather than clip an entry.

## Animations
Rule: **frames are only drawn when something changes.** There is no always-running render loop. ratatui only rewrites changed cells, so a burst frame sends a few hundred bytes to the terminal. Note that the terminal app drawing those bytes usually costs more than rootop itself, which is the reason for the hard caps.

| Tier | Cost | When it draws |
|---|---|---|
| 0 · Free | rides on the data refresh | never adds a frame |
| A · Ambient | **24 fps (`fps`), garden strip and CPU graph only** (about 10 rows), with no new data collected | always (frozen in calm mode) |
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
- **The terminal is only sent the cells that changed.** The land adds nothing per frame; the crown's wind sheen changes only the pads' top edges it passes.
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
| Free disk drops below 10% | the pine's needles rust at their tips and the sap gauge nears the lip; needles start to fall | eased |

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
| Swap-out burst (> 50 MB/s in a tick, or swap grows 256 MB within 4 s) | B · trunk | a mint ring spreads from the trunk's foot, beads climb the left vessel from the roots, light the limbs and glint at their tips | 1.2 s · 20 s |
| Swap-in burst (> 5 MB/s and ≥ 3× its 1-min mean) | B · trunk | a cream flash at the top of the trunk and at the limbs' tips, then beads run down the right vessel into the roots | 1.2 s · 20 s |
| A file ≥ 500 MB lands | B · crown | a white glint on the bough, then a pine cone grows in under it and a few needles drift down | 1 s · 30 s |

The five-triggers-in-3-seconds example (swap-out 0.0 s, milestone 0.5, big file 1.1, pressure 1.6, run finished 2.4, a second big file 2.8) is a unit test: the pressure spike waits until 2.3 s, the Seedwyrm until 4.1 s, the second big file is absorbed, and it uses 156 burst frames. Storms, space freed with birds, session start and end, checkpoints, the owl in the hollow, the comet and the midnight aurora are planned for later versions. `rootop --scene out.png --event swap_out|swap_in|pressure|bigfile|milestone|wyrm --at 0.6` renders an event that many seconds in (the Seedwyrm is out of the crown from about 3 s; `ROOTOP_WYRM=mochi|noodle|acorn|kite|puff` makes it wear one look every flight), and `--demo` plays every one of them within its 96 s cycle.

### Tier 2: once
- **Startup:** the sky fades in to the current time of day, then each running sprout pops out of the soil one after another from left to right, then the panels fade in.
- **Tab switch:** a 6-frame horizontal slide with ease-out, with the tab highlight moving under the new tab label.

## HD: the Sky Garden
The default look in graphics terminals with big cells. The standard look is the lighter option: `--sd` (also `--lowres` or `--standard`), or `garden_density = "sd"` (`"lowres"`, `"standard"`) in config; `--hd` picks HD over the config. Half blocks and 256 colours always keep the standard look. Measured with `tools/ptyrun.py` at 200×55, 14×34-px cells (2026-11-28, a busy machine): the standard look used about 23% less CPU on the demo (2.0% vs 2.6% of a core) and about 35% less on live data (2.8% vs 4.3%).

- **When it applies.** Only in kitty-graphics mode, and only when a cell is at least 12×24 device px (a Retina Ghostty cell is about 14×34). Otherwise the standard garden is drawn. HD draws the garden at **4×8 scene px per cell**, twice the standard graphics density, so every edge, leaf and face gets twice the detail while on-screen sizes stay the same. The layout (beds, labels, HUD pills, the run table) stays in standard px; the scene maps it at 2×, and the Guardian Tree is the standard tree's own geometry (trunk, limbs, cloud pads, the gauge's window and the swing's ties) drawn at 2× with 1-px needle detail.
- **The world.** The garden is a floating island over a sea of clouds (its banks fill the window down to its bottom edge, under the island too). A quarter of the height is kept under the grass for the island's underside: strata with 1-px seams, chunky lit stones, rounded drips, moss and vines, warm bounce light from the clouds below. The memory roots dangle from it into the air, with sap running down them as far as RAM is used (mint, amber, rust by pressure) and a crisp leading bead. A pond scooped into the meadow spills into a waterfall past the island's face. The pond stays where it was dug: it's dug with room for two more runs past the beds, beds that shrink leave it be, and it moves only when the beds grow into it or the window has no room for it there (the play spots past it stay put with it); small islets with their own leaf-stroke trees and thread waterfalls float in the distance.
- **The light.** One rig per time of day (night, dawn, day, dusk), blended over the same 20 minutes around each boundary as the standard sky: a key light (sun or moon), an ambient sky light, haze, bloom and backlight. Every surface is lit as `albedo × (ambient × occlusion + key × facing)`, so light is warm and shadows cool. Dawn and dusk are graded through Two-Tone's indigo → rose → amber gradient map at 30%; the crown keeps 70% of its green, and data and characters are drawn after the grade in true colour.
- **The CPU weather is the sky's subject.** Calm: a clear sky with a few small clouds. Busy: cumulus building. Sweaty: a towering thunderhead lit hot, the light leaning to heat haze and straw grass, and from 2.2 the pond simmers (steam wisps, small bubbles popping). On fire: the Sky Garden's hellscape (below).
- **On fire (HD).** The fire layer (built and crossfaded like any layer) and what moves over it, eased in from strain 2.5 and out again (nothing pops):
  - *Sky and sea.* A plum-black to crimson sky under the black sun. The thunderhead goes; the cloud sea stays, lit red from below: the lobes' tops go dark ash, their undersides glow, and glowing seams show the fire under the clouds (they pulse in a slow travelling wave, colour only). Fire light glows up behind the cloud skyline in soft tongues (no flame wall: the fire is under the clouds).
  - *The volcano.* A big, distant volcano pokes up out of the cloud sea behind the islets and the Guardian: its peak near the top of the sky (about 0.93 of its height), placed between the sun and the crown so its silhouette never covers the sun. Its cone fades in with the fire layer; then it wakes over 4 s: lava rills come in down its flanks (pulses sliding down, colour only), the crater breathes and lights the sky round it, a small fountain glows over it and lava bombs arc out, and an ash plume, lit from below, grows out of the crater at 14 px/s and drifts downwind across the sun's lower half, thinning out as it goes.
  - *The pond turns into a lava lake* over 3.5 s: it fills with glow from the bottom up, a crust of dark plates drifts toward the fall with glowing cracks between, bubbles swell and pop, and the banks and the air over it are lit. Its waterfall, and the islets' falls, run lava. The floater hops out to the bank (2.6 s), backs away from the heat (36 px at 12 px/s) and fans itself with a big leaf, still in its ring; when the lake cools it walks back and hops in. Nobody wades in lava, and the dive tower never dives into it (a dive cycle that hasn't reached its crouch plays as a plain stack).
  - *The lava jump.* A finished run that has to cross the lake leaps it: it walks up to the edge, looks down at the lava (a gulp), backs up, crouches, runs at it and leaps, its legs still running in the air; over the middle the heat gets its bottom ("pff!", then it smokes); it lands with a squash and a wobble, turns and pats the smoking spot out. One crossing in three is a tumbling cannonball or a scared tiptoe to the edge and a sudden leap. The leap is the dive's own arc and pace (one shared arc at 15.5 px/s, measured as the larger of the x and y moves), so its air time follows from its rise and run like a dive's; nothing of it is ever over the lava except in the air.
  - *The island and the Guardian char:* charred grass with an ember lip and coals, the underside lit from below, charcoal bark with glowing cracks down the trunk, darkened leaves with coals, a lava field at its foot; embers rise off the sea and the meadow, and sparks off the crown.
  - *The characters.* A running sprout's head fire is one flame with three tongues growing out of its stem top (four poses held 0.25 s, the sprites' outline in a warm ink, a white-hot core), its leaves charred, and its light on the sprout (the outline of its head lit, a warm cast on its upper body and face), a soft glow, smoke and tears; it grows in over 2.5 s and dies down on a sweaty face. A napper's nightcap smoulders. The working bees ferry water drops to the fires (steam where they land). Peekers and calm keep their usual look.
- **One pixel style.** Crisp shapes, stepped light, hand-placed anti-aliasing (one 50% pixel on a silhouette's stair steps); no blur and no alpha-faded edges. Clouds are lobe fields with four stepped tones and a lit rim; the pine's pads are lit as volumes in the same cells as the standard tree's, at 1-px detail (needle strokes 2 px apart).
- **The characters.** Every character is painted into a sprite buffer and gets one 1-px outline round its whole silhouette (darker on the shadow side), lit by the scene's rig in four stepped tones; the face is painted after the outline. Sprouts keep their stages (0 peeks out of the soil … 4 a bud, then a five-petal flower) and wear the CPU mood (chill: sunglasses and a slow sway; busy: a hum and a 1-px bob; sweaty: fanning, a sweat drop; on fire: flailing, tiny hops, leaves aflame). Stalled runs nap in a nightcap with z's (and wake with a stretch, cap off, when progress resumes); crashed ones sulk under their own raincloud as a puddle forms, and a re-run clears it with a sun peek. A stable hash of the run's id picks a body hue (5), leaf shape (5), accessory (none, acorn cap, bow, freckles, cowlick), petal colour and the phase of every idle loop. Bees are round and big-eyed with pollen in their agent's colour. The Seedwyrm's five looks are redrawn the same way (round 6), with a compact form for short gardens.
- **Finished runs have free time,** and every behaviour means something. The newest finish rides the rope swing on the pine's bough; the oldest floats in the pond in a striped ring; a bed whose batch is mostly done stacks its finished runs into a tower (as tall as they are, up to 3); a pair plays leapfrog; the run that just finished (one per bed; the rest of a batch that finishes together goes off to play) stays in its slot and waves at the Seedwyrm bringing its seed (the seed drifts down under a leaf parachute and lands beside it). A run away from its slot leaves a flower stake there, so each bed still shows every run in order. **Stack and dive:** when the pond's near bank has room (the pond is dug with room for two more runs past the beds), the tower stands on the bank instead, and while it plays nobody floats in the pond. Its cycles alternate: a dive (about 34 s), then a plain stack (23 s). In a dive cycle the top one finds its feet (arms out, the stack swaying a pixel under it), crouches with its eyes on the water, stretches and dives: a slow-motion arc of about 3.6 s at the 1-px pace (a small hop, a tucked forward roll in held quarter turns, head first), cut off at the waterline as it goes in. A splash: a crown of water with two horns rises and falls in held steps, drops fly out and fall back, rings widen; the stack cheers. Bubbles; then it comes up (its flower first) to chest-deep, swims back with the wake, climbs out and walks round to its place. Told to stop from the crouch on, the dive plays out first. Nobody else goes in the water. Nobody walks on water: a run whose way crosses the pond (to play, to the night seats, home, or gliding to a new slot after a re-layout) steps down off the bank stones and wades in, swims across chest-deep (the waterline under its mouth, the water lapping at it, a small wake either side, a slow bob) and climbs out on the far bank. At night the players walk to the island's edge and sit, feet dangling, one pointing at a star; the swinger rocks gently, the floater sleeps, finished runs in their slots sleep, running ones work by headlamp, the bees rest and the mailbox lanterns glow. A mailbox at each bed's end raises its flag (on a spring) while one of its runs finished in the last ten minutes. When a bed grows or shrinks, its mailbox and the bees resting on its posts wait until the beds have held still for 2.5 s, then move: the mailbox glides behind the sprouts, and a perched bee lifts off and hovers above its old place meanwhile, then flies over and lands. Resting bees fly in to land and fly up and away when they leave (fading only at the end), never popping in or out on the post. **A resting bee is alive** (an idle agent session waiting to work again; both looks, `ui/bee_life.rs`): by day it breathes (a pixel up and down), blinks, flicks its antennae, flutters now and then and glances down at the run beside it; the bees on show take turns at a little action, one at a time, once every 30 s each (a hop and resettle, cleaning its face with a foreleg, a big wing stretch and a yawn); when a run in its bed finishes it squints with joy, hops and a tiny heart floats up. By night it sleeps (eyes closed, a slow breath, z's drifting up). In calm it holds still. Every change of its face and wings falls on a 0.2 s grid of wall-clock time (each pose holds at least that long; the same at any frame rate). In the standard garden a resting bee is a little rounder than a flying one (5×3 px: a folded pale wing, a striped body and an eye, blush when happy), facing into its bed.
- **Bees** are the project's agent sessions: a working one hums over its bed (more hum along the crown's blossoms, pollen in their agent's colour); idle ones play tag around the crown in pairs (the chase gap breathes, so the chaser catches up and the other gives chase); a leftover one perches on its bed's post. They fade in and out by identity as sessions come and go, and the flyers rest at night.
- **Borrowed signals.** The Lantern (what needs you), bees that wait for you or fly their work, their trails and the bees flying home keep the standard look's logic: it places and moves them over a half-size scratch and describes each one (a bee, a lantern, a speck of light) instead of painting it. HD draws each the HD way, at 2× of where the standard look put it: the HD bee (the waiting one holding up a little lamp, the sister bee a smaller bee), the Lantern as an outlined paper lantern with ribs, a tassel and a breathing halo. Each moves at most 1 HD px a frame (it eases after its standard-look place) and faces the way it goes. A test fails if any standard-look pixel is painted while they're collected. The sky clock's marks, weeds and the butterfly are not shown in HD.
- **Entry and exit.** Players walk out to their play and back. When the data changes mid-play (a run is cleared, the batch ends, the window is resized, a new run finishes), the group finishes its current pose at a safe point (a vault lands, the tower climbs down top first, the swing slows and its rider hops off, the floater drifts to the bank) and then they walk on. A cleared run sinks into the ground where it stands. Calm mode (`z`) settles every group on a still pose (never mid-air) and they carry on from it afterwards.
- **Small windows** (under 16 rows of garden; a landscape garden is at most 24 rows, so the concept's taller threshold would have kept every window small): the island is a thin ledge; finished runs stay in their slots and hop and cheer in place. Moods, naps, rain, bees and the Seedwyrm work at every size. Resizing re-picks the layout; roaming sprouts walk to the new spots, and the fallback switches gracefully both ways.
- **Motion rules.** As everywhere: time-based and eased, poses held at least 0.2 s, nothing random frame to frame, nothing pops (z's, sweat, blossoms, lamps and stakes fade; rain starts inside its cloud; a seed lands once). Every speed is in px per second, the same at any frame rate and data rate: it was authored at the default 16 fps (up to a pixel a frame there), so a leapfrog vault takes 3.6 s at 4, 16 or 60 fps; more frames only make a move smoother, and state steps by the real time elapsed, so the burst frames of a fast data tick (`--hz`) change nothing. Below 16 fps a step may be more than a pixel. The Seedwyrm and its falling seed keep the same pace in both looks. Play adds no frames of its own.
- **Cost.** The lit background (sky, clouds, the island, the pine, its sap gauge) is a cached 8-bit layer (3 bytes a pixel). It is rebuilt only when its inputs change (the light every two minutes of the clock, the strain level, the beds, the disk in 1% steps, the window), a few milliseconds of work at a time on ordinary frames, and crossfaded in over 1.5 s; during a resize the old layer shows stretched until the new one is ready. Each sprout pose and Seedwyrm pose is painted once and blitted after (sprouts: 0.43 → 0.13 ms a frame at 240×24 rows). Per frame only what moves is drawn.
  - Measured at 240×60 cells with a 14×34-px cell, `--demo`, Runs view, paired with standard, two rounds of 60 s: standard 2.49% and 2.51% of a core (max 4% in any second), HD 3.18% and 3.19% (max 5%), so about +0.7 points; RSS standard 33–37 MB, HD 27–29 MB (the HD layer is 8-bit, about 0.6 MB at this size). In-process per frame (`golden::profile`): the view with the garden 361 → 509 µs, the kitty send 650 → 765 µs (four times the pixels to convert and hash; the upscale to device pixels is the same). Most of the remaining HD cost in the demo is the layer rebuilding as the demo cycles its strain level through all four states each minute; in ordinary use the light changes every two minutes and the strain level rarely.
- **Proof.** `cargo test --release hd_` runs one motion scenario per behaviour (roaming out and back with the Seedwyrm's flights and seeds, moods, naps/rain/peeking, dusk to night, night to dawn, calm, resize and the small-window switch, bees, a busy showcase, and on fire: the ramp up and back down, small and portrait windows, the floater hopping out of the lava, and finished runs leaping the lava lake), each at 16, 30 and 60 fps, checking that no sprout steps more than 1 px a frame, nothing pops, nothing vanishes and nobody stands on the water (on fire: nobody wades in the lava, and nothing of a jumper is over it except in the air, clear of its surface). `the_lava_jump_flies_like_the_dive` checks the jump and the dive share one arc and pace. `hd_movers_keep_the_same_pace_at_any_frame_rate` (HD) and `the_garden_keeps_the_same_pace_at_any_frame_rate` (the standard garden) check every mover is in the same place at the same moment at 8, 16, 30 and 60 fps and with an 8-Hz data tick's extra frames. `HD_DUMP=dir` writes the frames.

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
garden_density = "hd"  # the Sky Garden in graphics terminals with big cells; "sd" / "lowres" / "standard": the lighter standard look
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
- **Frame rate** (paired live runs at the same moment, 2026-11-23, machine load 20–50, busy garden): against 12 fps with the old uncached garden, 16 fps with the caches costs +11–14% (half-block and graphics, 120×40 and 80×60) and 15 fps +6–10%, while 20 fps costs about +47%. Default 24 since 2026-11-28 (was 16), with 16 Hz data (was 1 s); see "Defaults (2026-11-28)" below; `fps`, `fps_unfocused` and `ROOTOP_FPS` still override it. `--fps` accepts 4–60 (2026-11-24, demo, Machine view, 120×40 half-block, run side by side: 16 fps 0.73%, 30 fps 1.00%, 60 fps 1.70% of one core).
- **Defaults (2026-11-28):** 24 fps and 16 Hz data (were 16 fps and 1 s). `tools/ptyrun.py`, 200×55 at 14×34-px cells, live data, 30 s each, a heavily loaded machine (load 12–15), alternating runs: HD 24 fps / 16 Hz 5.9–6.9% of a core against 16 fps / 1 s 3.6–4.6% (about +55%); the standard look (`--sd`) 2.7% against 2.4%. `--fps 16 --hz 1` (or `fps`, `tick_secs` in config) gives the old rates back.
- **Token page "today" view** (paired live runs, 2026-11-25: the old and new builds side by side, 120×34 pty, Tokens view, real logs, 150 s; the last 90 s):
  - **text:** 0.50% → 0.56% of a core;
  - **graphics:** 0.53% → 0.59%;
  - **terminal output:** 308 → 420 B/s, with the jars re-sent only when they change (9 images in 150 s).
- **Token page golden frames:**
  - `cargo test tokens_view` compares the page with stored frames in `tests/golden/tokens/`: text, a colour digest per row, and the jars' pixels.
  - The demo page is pinned to a fixed instant. The frames cover today at 120×40, 80×24 and 60×50 (text and graphics), 200×50 graphics, 256 colours, the midnight read-back, and the 7- and 30-day windows.
  - `GOLDEN_UPDATE=1` re-records them after an intended change.
  - `golden_frames` also hashes the page over a 100 s demo at 120×40 and 60×50.
- **Gliding numbers:** bars and percentages in the Machine view (WHO, MEMORY, GPU, TOP) and run progress bars ease toward each new reading on every frame (`motion::Values`, time constant 0.25 s), drawn to an eighth of a cell, so a data tick reads as a glide, not a jump. They snap in calm mode and in views that draw only on ticks.
- Animations stay within budget. With 10 events forced in one minute, rootop draws ≤ 300 burst frames, and its average CPU stays at most 1%. In calm mode with nothing happening, it draws exactly 1 frame per tick.
- **Guardian Tree** (measured 2026-11-23, 120×34 terminal, Runs view, 60–180 s per run): `--demo` costs 0.83% of a core averaged over the last 60 s with the tree, its events and the dock, against 0.77% with the old water tower (+0.06%). Calm mode measures 0.21–0.32%. On real data the difference is lost in the background scans: 1.1% with the tree, 1.0–1.8% without, in back-to-back runs. The tree's static layers (bark, leaves, fruit, blossoms, root glow) are cached and repainted only when the data or the mood changes, or while one of its events plays. Each frame re-applies the cache and draws only the ambient motion. The taller, fuller tree (same day) measured the same 0.58% under `--demo`, against 0.58% before it. At a 200-column graphics garden (400×80 px) the tree costs 16 µs a frame at rest, and its geometry rebuilds in about 1 ms, only on a resize. `cargo test` covers the choreographer's five-triggers example and the data feed's triggers; `--demo` plays all six v1 events within a 96 s cycle.
- **Cloud Pine and Elder Moss** (measured 2026-11-29, 120×34, live data, 45 s after a 10 s warm-up, the old tree and the pine run side by side on the same loaded machine): standard garden 2.09% → 2.22% of a core, standard Disk view (Elder Moss every frame) 2.29% → 2.42%, HD garden 3.02% → 2.98%, HD Disk view 3.15% → 3.31%; under `--demo` the standard garden measured 2.92% → 2.90%. The pads' light and cast shadows are worked out once per geometry; the static layer holds the pads, shadows, haze, trunk, gauge, cones and the still swing. Per frame: the gauge's bubble, the wind's sheen on the pads' top edges, the light shafts or fireflies, HD mist, the swing while ridden, and Elder Moss as one cached pose blit plus his beard, aura, runes, motes and sparks.
- AI token usage (measured 2026-11-23 on about 8.4 GB / 2.8k agent log files):
  - **First scan:** never above 15% of one core in any 1 s window (measured peak 10%). It finished in about 2 min at about 6%, and the unpaced CPU is 5.2 s.
  - **Steady state:** the reader adds at most 0.05% of a core while agents are writing logs (measured 0.050%: hot-file stats, appended reads, folder checks, publishing). End to end it is within noise of `ROOTOP_TOKENS=0`. Check with `cargo test --release tokens::bench -- --ignored --nocapture`.
  - **Restart:** with the cache present, there is no rescan.
  - **Totals:** never go down when a log is rewritten. Unit tests use synthetic logs.
  - **Memory:** target is under 1 MB extra RSS. It currently measures about +2.4 MB (the per-file table for 2.8k files): open, to trim.
