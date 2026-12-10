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
- **The Rootworks scene** (graphics, 200x53 and up, or 120x38 and up for the smaller layout): the round-5 design's own renderer (`ui/lab/rw_*.rs`, from the mock kit) draws the whole window, fed with live agents and the machine. The Sky Garden runs across the top; under it a cutaway through the earth holds three tiers of rooms, the board sits in the root cage under the Cloud Pine (the vault), the memory vein and network pipe run through the crust, one kiln per core burns under the rooms (performance cores first), the cistern holds swap, and the flask under the board fills with today's tokens beside today's spend by project. Each agent goes to the room for what it is doing: waiting on the bell porch, web work in the periscope, reading and thinking in the study, writing at the press, commands in the engine room, helpers in the hive, other work in the workshop, idle at the hot spring, napping in the dorm. Warm colour is kept for waiting: the kilns burn crimson, the flask holds mint sap, the porch lamp is warm white, and the machine's alerts (hot CPU, swapping, memory pressure) are rose.
- **The agents** are alive wherever they are: every one breathes (a 1–2 px squash every 3 s, slower and deeper asleep), blinks, sways its sprout, now and then glances at a neighbour, at someone walking by or toward the porch when someone waits, and rarely stretches or scratches its head, all on its own phase (hashed from its id, so no two move in step). No room is a lineup: each is staged as small groups at two heights or more (stools, steps, ladders, catwalks, a dais), at most three feet at one height, and each body faces the way its seat does (turned, its face shifts toward where it faces and its far side shades) so pairs face each other across their work. Each seat is a station with one action, its loop's period jittered per seat so no two keep time, its face always clear of what it handles: at the periscope one stands on a crate at the eyepiece, panning (the periscope's head over the garden turns with it) while the pair at the wire catch capsules from the pneumatic tubes, read the page and pin it up; in the study, a lesson: one reads in the armchair facing the one chalking at the slate from a two-step stool, another sits on a cushion before it, chin in hand, looking up (a nod, now and then a hand up), one reads at the lectern, and one up the rolling ladder at the bookcase pulls a book, reads a page and puts it back; at the press two type facing each other across a partners' desk on tall stools (the carriage creeping and returning with a ding, the sheet flying to the press), one pulls the wall press's bar down (its platen comes down with it), one on a step picks letters from the type case, holding one up to its eye, and one up on the catwalk pegs sheets on the drying line; in the workshop one hammers at the anvil (sparks on each blow), a pair tinker across a short bench, one sorts bolts from a tray on its knees on a crate, one files at the vice on its post, and one up the step ladder rummages in the jars and hands a part down; in the hive the front pair conduct their bees (one per helper) and the pair on the dais behind the map table point at the map and talk it over, a bee landing on it now and then; in the engine three stokers shovel coal into their fireboxes (a crimson flash, a puff of smoke; two share one, face to face) and wipe their brow when the CPU runs hot, and one on the catwalk between the gauges reads them, writes on its clipboard and taps a dial; at the hot spring they soak with a towel on their head, kick their feet at the rim or juggle, throw paper planes or twist a cube on the rocks; in the dorm they lie down in bunks, two berths high, the head on the pillow with its eyes shut and its sprout flat along the pillow, under a blanket hump that rises with each breath (rolling over now and then; on a hot night the blanket kicked down, a foot out). At the hot spring the first idler takes a rock (a pastime you can see) and soakers come after; the spring falls down mossy rocks on the right wall into the pool. Raised arms are drawn in front of the body with a dark edge (over the shoulder, never over the face), and the props sit in the hand: the bell, the letter, the book, the hammer, the baton. In the engine's bottom tier, at level 2 and up, agents fan their faces now and then. Where the smaller layout shares a room, the activity picks the loop. Quiet problems stay cool: a stalled agent dozes at its station with grey dots and jerks awake every 10 s (a cobweb after ten minutes), a rate-limited one waits by a pale blue hourglass tapping its foot, a compacting one crumples a sheet and tosses it.
- **The porch:** those who ask ring a bronze hand bell (amber only on its rim) held up beside their head, hanging from the fist (raise, ring with blinking amber ticks, hold: every 2 s, every 4 s after five minutes, sitting every 6 s after ten); those whose turn it is hold a letter up over their head, bobbing, waving it now and then. The young hop on their toes, the five-minute-old lean toward the hatch. The porch is a line you can count: the front row on the floor, then the back bench along the back wall (on a riser), take the waiters in turn, left to right in ticket order (number 1 at the left), each back-row face in the gap between two front heads (9 places at full size, 5 at the smaller); a new waiter whose ticket comes before others' makes them shuffle along, nearest first. Each ticket number sits on the floor beam under its feet (the back row's on its riser); the rest of the line waits by the hatch, one at its foot and one up its ladder, and one "+N" on the floor under them says how many past the numbered ones. The porch's top beam says "N need you · oldest 4m" (every one waiting, drawn or not; the header's count is the same). The big bell hangs from a bracket at the porch's far end, dark bronze, swinging and ringing (amber rim, a small glow) while anyone asks. On the way to the porch the number rides over the head, and a white "!" when a wait starts. Answered, a green check shows over its head as it leaves.
- **Sizes:** the full layout from a 200x53 terminal, the smaller one from 120x38 (at those sizes the Sky Garden gives up two rows of the design's strip; the rooms never shrink). Either stretches to the window: extra rows go to the Sky Garden, and the crust follows the garden's ground line down (so the island's underside never shows between them); what is left becomes deeper soil over the rooms and a taller board, and every room keeps its height. Extra columns go to the board; when everyone fits in fewer drawer columns than the width allows, the drawers widen instead (longer titles), so no column stands empty. In HD the rooms, soil and kilns, drawn on the standard grid, get a finish at the device pixel: a lit rim on top and left edges, a contact shadow under ledges and a faint grain on flat colour, so they read at the garden's resolution. The board in the vault uses the design's drawers: about 17 cells wide with two rows each at full size (three columns in 54 cells), 21 cells with one row at the smaller size (two columns in 44), more columns as the board widens. Projects start a column of their own while everyone still fits; otherwise they pack tight and carry on into the next column under their header again. Project headers shorten the name, never the count. Picking an agent outlines its drawer, puts corner brackets round its sprite, runs a dotted leader between them, and opens the card in the rooms beside it (the scene's words under the card give way). The network pipe shows bytes per second in and out on the physical interfaces (`getifaddrs` on macOS, `/proc/net/dev` on Linux).
- **The ground:** a cutaway, layered: the turf's side carries on from the garden's grass and hangs over the soil in soft green drips with a dark edge and a shadow under it; then dark humus full of pale hair roots (grass fibres everywhere, longer forked roots under the plants), a warmer loam topped by a line of gravel, and cooler, stonier subsoil. Layer edges wave and dither at the device pixel. Stones are set in with a contact shadow, a dark rim and light on the upper left. The Cloud Pine sends no roots into the scene: its trunk stands on the turf. Thin roots wrap over the memory pipe to hold it in the soil. The ground shares the garden's sky: the turf takes the colour of the grass above it (so dawn, dusk, night and fire come down with it), the top of the soil takes the sky's tint (rose at dawn and dusk, blue at night) fading with depth, and the rooms' ambient, lamps and the light down the hatch ease from day to night as the garden crossfades its phases. Heat (the strain level, rising over 2.5 s and falling over 6 s) shows from across the room: the kilns act the level (ember beds at 0, tongues reaching into the flues on fire, a crimson rim on each arch from level 1, the air over the mouths shimmering in HD from level 2); a crimson underglow covers the boiler band and the bottom tier's floor from level 1 and climbs the bottom tier to its ceiling on fire; the bottom tier's ambient warms from level 1 to 2, every tier on fire (the top one most) while the porch keeps a cool counter-light; and when the garden burns, glowing cracks breathe down through the soil from the turf to the top tier's ceiling, embers sift down, and the soil turns violet. As it cools through 2.5 and 1.5 white steam puffs off every flue and the spring, and the cracks fade left to right. Night, likewise: the rooms' walls fall into blue shadow (ambient 0.15–0.30) and the lamps' pools become the key light, the ground between the rooms takes the sky's tint (blue at night, rose at dawn and dusk with a rose rim on the top tier's beams) fading with depth over the pipes and roots, a moon beam comes down the hatch, and the dorm's glow-worms brighten. Warm colour is the waiters' alone: the brass is an old greenish brass, the hive straw and wax, the bees cream, the gears steel, the memory vein's file cache teal. The kilns stand in one brick wall (running bond) with arched mouths, wide for performance cores and narrow for efficiency ones, their flues steel pipes with flanges through the engine floor; the net and mem labels sit on riveted plates in the soil, never on the turf.
- **Motion**, all on the wall clock: someone whose work changes room walks there along the floors and up and down the ladders (the design's pacing: at once when the work changes room, otherwise at most every 12 s toward the room used most in the last 30 s); someone new climbs down through the hatch, and someone gone climbs out. Every 30 s, when no one is walking, seats are tidied. Calm mode seats everyone with no walking (the porch straight in ticket order) and redraws only when what the scene shows changes. A resize that keeps the same set of rooms carries everyone with their rooms (nobody changes seat). The demo (`--demo`) is deterministic for renders: `ROOTOP_DEMO_AT=secs` fixes its clock, `ROOTOP_DEMO_WAITERS=n` makes n agents wait (asks and turns in turn), `ROOTOP_SNAP_T=secs` sets the scene clock of a `--png` snapshot, and the demo's machine acts the strain level rather than showing the real one. The still picture (the soil, the root cage, every room's walls and still things, the shafts, with the HD finish) is painted once per layout, and each room's light is kept as a multiplier per pixel, worked out again only when what it comes from changes (an agent nearing a seat, a room filling, the porch's wait, the CPU), in steps of a twelfth so nothing pops. A frame copies that picture, then draws and lights only what moves: an HD frame at 200x53 costs about 1.5 ms, 2.3 ms when every room's light changes at once.
