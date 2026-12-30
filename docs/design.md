# Design

rootop is a terminal monitor for the work your AI coding agents do on your machine. This page is the overview: what it is for, what it won't do, and where things are. [The index](README.md) lists the other pages.

## Goals

- **See at a glance what each project is doing:** CPU, memory, GPU, how long it has run, and its progress when it reports any.
- **Notice what needs you:** an agent waiting for an answer, a job that finished, stalled or died.
- **Know who started what:** every process is tied to the agent session that launched it.
- **Be cheap enough to leave open.** The plain views use about 1% of one core and 6 MB of memory. The pictures cost more, and the Works costs most: [what it costs](how-it-works.md#what-it-costs).
- **Use no AI tokens.** rootop is one binary. It calls no model and makes no network requests.

## Not goals

- Killing processes, changing their priority or controlling them in any way.
- Deleting files. The Disk view only shows what could be cleared.
- A history database. Graphs, the timeline and the rewind live in memory and end with rootop. Only folder sizes, a day of free-space readings and token totals are [kept on disk](data.md#what-is-kept-on-disk), because reading them again is slow.
- Parsing the output of your jobs. A background job prints to a pipe that only its agent holds, so rootop asks jobs to [write a small file](progress.md) instead.
- Windows.

## Platforms

| | macOS | Linux |
|---|---|---|
| Built for releases | Apple Silicon | x86_64 and ARM64 |
| Tested in CI | yes | yes |
| Processes, agents, tokens, progress, pictures | yes | yes |
| GPU use | yes | only with a driver that reports it |
| Disk changes | as they happen | each top-level folder every 30 minutes |

[data.md](data.md#where-the-platforms-differ) has the details. rootop is developed on macOS. Any other system fails to compile, with a message that says so.

## How it is put together

rootop is one Rust program, drawn with `ratatui` and `crossterm`.

| Thread | Does |
|---|---|
| main | reads the machine, handles keys, draws |
| `rootop-scan` | folder sizes |
| `rootop-watch` | disk changes, big new files |
| `rootop-tokens` | the agents' logs, every 2 seconds |

Each tick of the main loop takes a reading, updates the model, and turns changes into events such as "a run finished". A view draws the model. Between ticks, only what animates is drawn again.

A picture goes out in one of two ways. Terminals with the kitty graphics protocol get images through shared memory. Others get half-block characters, and only the cells that changed.

## Where the code is

| Path | What |
|---|---|
| `src/main.rs` | command line, snapshots and recordings |
| `src/collect.rs`, `src/sys/` | reading and grouping processes; one file per platform |
| `src/model.rs` | the state every view draws, and its events |
| `src/progress.rs` | progress files, ETA, health of a run |
| `src/attention.rs` | what needs you |
| `src/disk/` | folder sizes and the Disk view |
| `src/tokens/` | reading the agents' logs |
| `src/journal.rs` | the six hours behind the rewind |
| `src/ui/mod.rs` | the main loop and the keys |
| `src/ui/views.rs`, `tokens_view.rs` | the other views' text and charts |
| `src/ui/garden.rs` and its neighbours, `src/ui/hd/` | the garden, standard and HD |
| `src/ui/extras/` | what can be switched off in the garden, one file each: `year.rs`, the seasons; `border.rs`, the heirloom border; `rain.rs`, queue rain; `visitors.rs`, rare visitors; `week.rs`, the week |
| `src/ui/works/`, `src/ui/lab/` | the Works; the lab folder also has the Tokens page's agent lab |
| `src/ui/kitty.rs`, `canvas.rs`, `color.rs` | images, pixels, 256-colour and light themes |
| `src/postcard/` | the GIF writer |
| `src/demo.rs` | the made-up machine behind `--demo` |

## Rules, and why

- **No subprocesses, no root.** A monitor that keeps starting `ps` or `top` is a load of its own. The one exception is a desktop notification, which is off until you [turn it on](views.md#notifications).
- **Every picture means something.** A bee is a session, a fruit is a kind of disk use. Decoration never uses the colours that carry data.
- **Layout depends on the window, never on the data.** Numbers are padded and rows reserved, so nothing shifts while you read.
- **Nothing pops.** Things enter, move and leave on eased paths. See [motion.md](motion.md).
- **Calm is always one key away.** `z` stops all animation and shows the same data.
- **Say "needs data", don't guess.** A run with no progress file, or an agent whose log lacks a field, says so.
- **Names stay on your machine.** Message text is never written to disk, and a postcard has no project names unless you ask for them.
- **The characters are original.** No art from existing games or franchises.

## The views

[views.md](views.md) describes all eight, with their keys. Two have pages of their own: [Tokens](tokens-page.md) and [the Works](works.md).

## The Rootworks

The Works' full name. See [works.md](works.md).
