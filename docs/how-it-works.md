# How it works

The short version. [The index](README.md) has a page for each part.

## Who started that process

Agents export their session to every command they run (`CLAUDE_CODE_SESSION_ID`, `CLAUDE_PID`, `AI_AGENT`). rootop reads each new process's environment once and keeps only those keys.

This works where walking up the process tree fails, because jobs often end up under an app's helper, `launchd` or `init`. [More](agent-attribution.md)

## Reading the machine

There are no subprocesses and no root: `libproc`, Mach and IOKit on macOS, `/proc` and `/sys` on Linux. What never changes about a process is read once. The full list of processes is read at most twice a second, and the light readings in between can go up to 60 a second. They are taken on a thread of their own, so the picture and the keys never wait for a slow call. [More](data.md)

## Drawing

- What doesn't move is painted once and kept.
- What moves in steps, like the Works' kilns, water and flasks, is painted at each step (8 to 12 a second) and put back as it was in the frames between.
- Text and half blocks send only the cells that changed.
- Graphics terminals take whole pictures through shared memory, so a garden frame is about 100 bytes of terminal output. The Works sends only the parts that changed.
- All motion follows elapsed time, and everything enters and leaves on an eased path. [More](motion.md)

## Disk sizes without rescans

rootop walks your home folder once, slowly, and keeps the sizes. After that it reads only what changed. macOS names the changed folders. On Linux, each top-level folder is walked again every 30 minutes.

Once a week everything is counted again in the background, so small errors can't add up. [More](data.md#disk-sizes)

## AI tokens

Token counts come from the logs the agents already write on your machine. Only the new end of each log is read. [More](tokens.md)

## What it costs

| View | Window | CPU, % of one core | Memory |
|---|---|---|---|
| Ops, Timeline | 120x40 | about 1 | 6 MB |
| Machine, half blocks | 120x40 | 1.6 | 7 MB |
| Runs, half blocks, demo | 120x40 | 2.4 | 7 MB |
| Disk, HD | 200x53 | 3 | 14 MB |
| Tokens, HD, demo | 200x53 | 4 | 10 MB |
| Runs, HD, demo | 200x53 | 6 | 16 MB |
| Works, standard look, demo with 30 agents | 200x53 | 10 * | 26 MB |
| Works, HD, demo with 30 agents | 120x38 | 10 * | 28 MB |
| Works, HD, demo with 30 agents | 200x53 | 15 * | 56 MB |

\* Timed on a much busier Mac than the rest: the mean of three runs, which were up to 7 points apart. Compare builds in turns, and by instructions per frame, which hardly change with the load:

| Works, demo | This build | The one before it | Before the project islands |
|---|---|---|---|
| HD, 200x53 | 41 M, 15% | 54 M, 16% | 32 M, 10% |
| standard, 200x53 | 24 M, 10% | 31 M, 12% | 18 M, 6% |
| HD, 120x38 | 24 M, 10% | 31 M, 14% | 20 M, 8% |

Measured with `tools/worksrun.py` on an Apple M4 Pro, for 20 seconds each, at the default 24 frames and 16 readings a second, with other programs running. Take them as a guide: your numbers depend on the window, the machine and how much is going on. They are rootop's own CPU, not your terminal's.

To spend less:

| Do | Effect |
|---|---|
| `z`, or `--calm` | no animation |
| `--sd` | the lighter standard look |
| `--fps 12` | half the frames |
| `--hz 1` | one reading a second: Ops drops to 0.3% |
| `graphics = "off"` in the config | half blocks instead of images |
| `fps_unfocused = 5` in the config | fewer frames while you work in another window |
