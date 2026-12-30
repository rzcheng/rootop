# Contributing

Issues and pull requests are welcome. [docs/design.md](docs/design.md) says where the code is and which rules it keeps.

## Build and test

You need Rust 1.88 or later, on macOS or Linux.

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt
./target/release/rootop --demo
```

`--demo` plays made-up projects through every mood and event, so you can work without real data and share pictures safely. CI runs the same checks on both systems, and `rootop --once`, which prints one reading as text.

## Rules the code keeps

- **No subprocesses and no root.** Platform code is in `src/sys/` and `src/disk/` (`macos.rs`, `linux.rs`). Everything else is shared.
- **Stay cheap.** The plain views use about 1% of one core. The pictures cost more: compare with [what it costs](docs/how-it-works.md#what-it-costs) before and after a change.
- **Nothing pops.** Motion follows elapsed time, and things enter and leave on eased paths. See [docs/motion.md](docs/motion.md).
- **No message text** from agents' logs in a cache, a log or a test.
- **Characters are original.** Please don't add art from existing games or franchises.
- **Docs use plain words**, and made-up names in examples: demo-lab, web-app, api-server, docs-site.

## See a frame without a terminal

**One frame, as a PNG:**

```bash
ROOTOP_SNAP_GRAPHICS=hd rootop --demo --view 8 --size 200x53 --png works.png
```

It also writes the text on screen to `works.png.txt`. The PNG has the pixels without the text. For both together, write a vector file and convert it with ImageMagick:

```bash
rootop --demo --view 3 --size 120x40 --png runs.mvg
magick mvg:runs.mvg runs.png
```

**Many frames:**

```bash
rootop --demo --record frames/ --view 3 --size 120x40 --fps 16 --secs 4
```

This writes `f0000.mvg` and so on. `--skip S` starts S seconds in, and `--hires` draws the graphics look.

**Only the garden,** with the weather you choose:

```bash
rootop --scene garden.png --hour 20 --level 3 --event wyrm --at 0.4
```

Events are `storm_mem`, `storm_disk`, `pressure`, `wyrm`, `freed`, `milestone`, `swap_out`, `swap_in` and `bigfile`.

### Variables that fix the picture

| Variable | Does |
|---|---|
| `ROOTOP_DEMO_AT=30` | the Works' demo stands still at 30 seconds |
| `ROOTOP_DEMO_LEVEL=0..3` | with `--demo`: one strain level, from calm to on fire |
| `ROOTOP_DEMO_AGENTS=n`, `ROOTOP_DEMO_PROJECTS=n` | how many agents and projects the Works' demo has |
| `ROOTOP_DEMO_WAITERS=n` | how many of them wait on you |
| `ROOTOP_DEMO_CORES=8P4E` or `128` | with `--demo`: another machine's cores, in the Works and the Machine view |
| `ROOTOP_DEMO_SHOW=year:winter` | with `--demo`: holds one of the garden's extras at its best moment and rests the others. `year:` and a season, with a digit from 0 to 3 for how far through it (`year:winter1`); `border:` and a number of days (`border:110`); `rain:` and a load per core (`rain:2.4`); `visitors` or `visitors:tortoise`; `week` |
| `ROOTOP_SKY=islands` or `garden` | the sky over the Works |
| `ROOTOP_SKY_DONE=23,12,7` | how many turns each project of the Works' demo has finished today |
| `ROOTOP_HOUR=17.5` | the sky's time of day |
| `ROOTOP_SEASON=spring` | the season on the land: `spring`, `summer`, `autumn` or `winter`, in full |
| `ROOTOP_SNAP_GRAPHICS=1` or `hd` | with `--png`: the standard graphics look, or HD |
| `ROOTOP_SNAP_T=30` | with `--png`: the animation clock, in seconds |
| `ROOTOP_SNAP_LEVEL=0..3` | with `--png`: the strain |
| `ROOTOP_SNAP_BASE=1` | with `--png x.mvg`: the picture goes into `x.mvg.png`, so ImageMagick draws only the letters. The same frame, many times sooner |
| `ROOTOP_SNAP_CELL=12x24` | with `--png`: a cell's size in pixels (10x20 unless set). Multiples of 4x8 keep every HD pixel the same size |
| `ROOTOP_SNAP_WORKS=keys` | with `--png`: keys pressed in the Works first. Digits pick tickets, `d` `u` `l` `r` are the arrows, `t` Tab, `o` the list, `x` Esc. `:b` is the key `b` itself, `:/api;` finds "api", `@30,12;` clicks that cell, `^30,12;` points at it, and `~1.5;` first has what comes next begin 1.5 seconds ago |
| `ROOTOP_SNAP_TOKV=keys` | with `--png` and `--record`: the same for the Tokens page. `r` next window, `d` `u` down and up, `e` enter |

## Golden frames

Two views have recorded frames that the tests compare against, in `tests/golden/tokens` and `tests/golden/works`. After a change you meant to make, record them again and read the diff:

```bash
GOLDEN_UPDATE=1 cargo test --release tokens_view
GOLDEN_UPDATE=1 cargo test works
git diff tests/golden
```

The garden has no recorded files. To check that a change left it alone, print its hashes before and after, and compare:

```bash
GOLDEN_OUT=/tmp/before.txt cargo test --release golden -- --ignored --nocapture
# make the change
GOLDEN_OUT=/tmp/after.txt cargo test --release golden -- --ignored --nocapture
diff /tmp/before.txt /tmp/after.txt
```

For a contact sheet of every mood, view and size (needs ImageMagick):

```bash
SCENES_OUT=/tmp/scenes cargo test --release scene_sheet -- --ignored
tools/scene-sheet.sh /tmp/scenes
```

Frame dumps get large. Delete them when you are done.

## Measure

| Tool | Reports |
|---|---|
| `python3 tools/worksrun.py 120 40 20 --demo --view 8` | CPU, frames, bytes and key response over 20 seconds, as a graphics terminal sees them. macOS only |
| `python3 tools/ptyrun.py 120 40 60` | bytes written to the terminal in 60 seconds; watch the CPU with `top` meanwhile |
| `python3 tools/popscan.py DIR` | things that pop in a recording: see [docs/motion.md](docs/motion.md#how-it-is-tested) |
| `ROOTOP_STATS=FILE rootop` | CPU per reading and per frame, every 10 seconds |

The tools run `target/release/rootop`; set `PTY_BIN` for another binary. Both `*run.py` tools open a private terminal, so yours isn't involved.
