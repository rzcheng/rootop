# The views

There are eight views, each for a different question. `Tab` and `Shift-Tab` cycle through them and `1`–`8` go straight to one. rootop opens on the view you used last.

| | View | Answers |
|---|---|---|
| 1 | Ops | which process is doing what |
| 2 | Machine | is the machine overloaded, and by whom |
| 3 | Runs | when will my runs be done |
| 4 | Timeline | what happened while I was away |
| 5 | Disk | where did my space go |
| 6 | Tokens | where do my AI tokens go |
| 7 | Both | Machine on top, Tokens below |
| 8 | Works | which agent needs me, and what is each one doing |

Every view has the same header: the tabs, a live dot and the data rate. The dot is green while data arrives, amber when it is late and a grey ring when paused.

## Keys that work everywhere

| Key | Does |
|---|---|
| `q` | quit |
| `!` | go to what needs you |
| `p` | pause |
| `+` `-` | data rate, from 60 a second to one in 10 seconds |
| `z` | calm mode: no animation |
| `a` | show projects with nothing running |
| `g` | garden bigger or smaller |
| `$` | ≈$ estimates for AI tokens |
| `v` | the last seven days, in the garden |

Where the garden shows (views 2, 3, 7 and the Works in a graphics terminal), `l`, `[`, `]` and `R` look closer and rewind: see [garden.md](garden.md#looking-closer-and-back-in-time). On the Tokens page, `l` and `h` change the window instead.

## 1 · Ops

A table of projects, each of which opens to its processes: pid, command, CPU, memory, threads, disk reads and writes, CPU time, uptime, and today's AI tokens with a 7-day sparkline. `◆a3f9c1` marks a process with the [agent session that started it](agent-attribution.md).

A project's agents share one `agents ×N` row. A line at the bottom names the busiest apps outside your projects.

`↑` `↓` pick a project, `⏎` opens or closes it, `s` sorts (CPU, memory, disk, name), `/` filters by name.

## 2 · Machine

The garden, then a meter per core, with performance and efficiency cores apart where the machine has both, and the **headroom**: how many cores' worth of CPU is idle. With more cores than fit, neighbours share a meter that shows their mean, and it says how many.

- **WHO** splits the CPU between projects, other apps and the system.
- **AI** has today's tokens, the week and the models. `⏎` opens the Tokens page.
- **MEMORY** splits it into apps, wired, compressed and free, with pressure, swap, heat and GPU.
- **CPU graph:** the left third is the last 10 minutes (`history_mins`), the rest is the last few seconds at one reading per column. Its label gives both spans, such as `CPU 10m┊6s`.

## 3 · Runs

The garden, then one block per project that [reports progress](progress.md): a row per run with its phase, a bar, speed, loss and ETA. Each batch has its own ETA as a clock time. Finished runs and how long they took are listed below.

`n` turns on a notification for when the batch finishes.

## 4 · Timeline

The last 12 hours, one sample a minute: a lane per project and one for memory pressure, darker where the CPU was busier, with marks for runs that finished, exited or stalled, and an event log below.

`←` `→` move a cursor through time and `⏎` shows the details there. It covers only the time rootop has been open, because it lives in memory.

## 5 · Disk

- **The tree:** the Cloud Pine, with the disk as its sap gauge.
- **Capacity:** the disk split into projects, apps, caches, VMs and containers, other, system and free, with the free space over 24 hours.
- **Biggest folders:** with today's growth. One that grew by more than 2 GB in the last half hour says so, such as `+19G in 20m`.
- **Recently added:** files over 500 MB from the last 7 days.
- **Reclaimable:** caches that are safe to clear: `~/Library/Caches`, pip, uv and Hugging Face, Xcode's DerivedData, and project virtualenvs. rootop shows them and never deletes anything.

Free space turns orange when it falls by more than 10 GB in half an hour, or below 10%.

How sizes are kept up to date cheaply is in [data.md](data.md#disk-sizes).

## 6 · Tokens

See [tokens-page.md](tokens-page.md), and [tokens.md](tokens.md) for what the numbers mean.

## 7 · Both

The Machine view on top, with 45% of the height (at least 22 rows when the window has the room), and the Tokens page below. The Tokens page's keys work here.

## 8 · Works

See [works.md](works.md).

## Notifications

All notifications are off until you ask for them.

- `n` in Runs sends one desktop notification when that batch finishes.
- `notify = true` in the config sends one for every run that finishes or stalls, and for every batch.

These are the one case where rootop starts another program: `osascript` on macOS, `notify-send` on Linux, once per event.

`notify_terminal = true` uses the terminal itself instead, for anything [the Lantern](garden.md#the-lantern-what-needs-you) counts as an alert.
