# The garden

The garden is the picture in the Machine and Runs views (and in Both), and the sky of the Works. Everything in it stands for something on your machine.

| In the garden | Means |
|---|---|
| a sprout | a training run, growing with its progress. In a project that reports no progress, any process that has used 20% CPU for 10 seconds gets one too |
| the weather | CPU |
| rain | work waiting for a free core |
| a bee | an agent session |
| a weed | a heavy app outside your projects |
| the Guardian Tree | disk in its crown, swap in its trunk, memory at its roots, today's AI tokens as blossoms |
| the heirloom border by the tree | how many days with agent tokens rootop remembers |
| the sun or moon | the local time |
| a star on the sun's path | when a run should finish |
| what lies on the grass | the season, and how far through it you are |
| a giant on the horizon | a record day of tokens, or a run over 24 hours old |

The code is `src/ui/garden.rs` and its neighbours. How things are allowed to move is in [motion.md](motion.md).

## The weather is the CPU

The strain level comes from the CPU of the whole machine:

| Level | CPU | Looks like |
|---|---|---|
| calm | under 30% | clear sky |
| busy | 30 to 75% | clouds building |
| sweaty | 75 to 92% | a thunderhead, sprouts sweat |
| on fire | over 92%, or heavy thermal throttling | black hills lit red, flames, embers |

A level changes 2.5 points past its threshold, so it never flickers at the edge.

### Rain is the queue

CPU stops at 100%, but the queue behind it can keep growing. A shower falls left of the tree when there is clearly more work than the cores can take: the 1-minute load average divided by the number of cores.

| Load per core | Rain |
|---|---|
| under 1 | none |
| over 1.25 | a thin shower; the footer says "rain: load 20.4 on 12 cores", at most once in 10 minutes |
| 2.5 and more | a downpour |

Between 1 and 1.25 it stays as it was. The CPU has to be busy too (at least half), because on Linux the load also counts work that waits for the disk. The average lags behind by about a minute, so rain starts late. When the garden is on fire the rain keeps falling and turns to steam.

This slate cloud hangs beside the tree. The small blue one over a single sprout is something else: that run crashed.

In a container the load is usually the whole host's, like the CPU. In a window too small for a shower only the footer line comes. In half blocks and in HD that takes more height, because the cloud must clear the sprouts' heads. In Runs that is about 25 rows in a wide window and 34 in a narrow one for HD, and 35 to 51 for half blocks. In Both it takes a wide window with 56 rows for HD and 76 for half blocks. There is none at all, and no line, in the rewind (the load isn't kept), on postcards or over the Works. In calm mode the rain stands still. The code is `src/ui/extras/rain.rs`.

## Sprouts

A run gets its sprout from a [progress file](progress.md). Its face and leaves show the run's health, read from its loss (`src/ui/vitals.rs`):

| Health | Looks like |
|---|---|
| plateau | pale, drooping, bored |
| spike | one startled hop, then a worried brow |
| NaN or infinite | violet-grey, with a thermometer |
| stalled | napping |
| exited early | wilted |

The thresholds are in [progress.md](progress.md#what-rootop-works-out).

## Bees

Each live agent session is a bee that belongs to its project's bed.

- **Waiting on you** (an approval or a question): it hovers in front of the bed, facing you, and holds up a small amber lantern.
- **Its turn is done:** it lands on the bed's corner post, wings folded.
- **Idle:** it rests on the post. It sleeps at night.
- **Working:** its flight shows what the session is doing (`src/ui/trails.rs`):

| Tool call | Flight |
|---|---|
| reading, searching files | hovers at the near leaves, bobbing |
| editing, writing | goes back and forth between the leaves and the bed |
| running commands | circles low around the bed |
| web | flies to the top of the sky and back |
| sub-agents | a smaller sister bee flies alongside until the sub-agent is back |
| none | a slow figure of eight over the bed |

A finished tool keeps its flight for 12 seconds, so quick calls can be seen. The pollen basket fills with the session's tokens per minute. At most four bees work per bed.

Agents whose logs give no tool calls fly a plain commute between the bed and the tree.

**Silk threads** tie a session's post to the runs it started, at most three at a time. They come from the [agent tag](agent-attribution.md) on the run's process.

## The Guardian Tree

Each kind of machine state has one place on the tree, one kind of motion and one colour, so they can't be confused (`src/ui/tree.rs`).

| Place | Shows | Motion |
|---|---|---|
| crown | disk: fruit by category, filling from the bottom; leaves thin out as free space runs low | swells, glints |
| trunk | swap | beads moving up or down |
| roots | memory and its pressure | surges outward, cracks |
| rim of the crown | today's AI tokens: a small blossom per 100k, a honey bloom per million | blossoms open |

It is drawn as a windswept pine, the Cloud Pine (`src/ui/pine.rs`). On the Disk view you see the whole tree, with a sap gauge for the disk in its trunk and Elder Moss on the swing.

## The heirloom border

A row of perennials beside the tree, one for each milestone in days with any agent tokens:

| Days | Plant |
|---|---|
| 3 | moss cushion |
| 10 | curl fern |
| 30 | bell stalk |
| 75 | papery pod bush |
| 150 | spiral succulent |
| 300 | moon tree |

The seedling right of the trunk, in its own patch between two stones, grows in four steps toward the next one. A smaller window shows as many of the newest as fit. Where there is no room between the beds (or HD's pond) and the tree, the newest one stands in the seedling's place.

It counts days rootop remembers, not tokens, and not days in a row, so a holiday costs nothing. The count is the "days grown" on the Tokens page, from the token totals rootop already keeps. Changing `roots` or deleting the token cache starts it again from the logs that are left. While the logs are being read for the first time, the border stays empty.

When a plant opens while you watch, the footer says which. A long bed hides the plants it reaches, until it shrinks. The code is `src/ui/extras/border.rs`.

## Events, one at a time

Several things can happen at once on a machine. The choreographer (`src/ui/choreo.rs`) keeps the picture readable:

- One big event plays at a time. Others wait their turn, and repeats of the same kind merge.
- A storm (memory or disk trouble) cuts in.
- Anything that has waited 4 seconds is dropped to its end state, so the picture never lags the data by more.
- Other motion slows to 35% while a big event plays.

The **Seedwyrm** is one of these events. It flies out of the crown to bring a seed to a bed whose run finished. It wears one of five looks per flight (`src/ui/wyrm_art.rs`).

## Rare visitors

Two old giants pass along the horizon, each for one true thing (`src/ui/extras/visitors.rs`). They never come by chance.

| Visitor | Comes when |
|---|---|
| **Cloudback**, a whale of cloud with moss on its back | today became your biggest day of agent tokens. rootop has to remember at least 8 days with tokens |
| **The Old Tortoise**, with a pine on its shell | a run's process has been going for over 24 hours. It needs the run's start time (`t0`) in its [progress file](progress.md) |

A visit lasts 11 seconds. It comes when the fact begins, and again at each full hour while it is true. The footer says why, and the timeline keeps the first one. If it was already true when rootop started, the first visit is at the next full hour. A visitor waits up to ten minutes for a clear sky: not on fire, and no Seedwyrm in the air. In calm mode, and in a garden too low for them, nobody passes: the footer tells you once, when the fact begins, and not each hour. Half blocks need a window of about 160x44 and HD about 120x36; the bigger garden (`g`) can make room, but not at 80x24. A shower that reaches their part of the sky keeps them away too.

## The Lantern: what needs you

The Lantern (`src/attention.rs`) is one calm signal for anything that needs you. It shows as a pill in the header, a count in the window title and a light in the garden. `!` jumps to it.

| Alerts | Gentle (no count) |
|---|---|
| loss is NaN; an agent waits on you; a run exited early (last 30 minutes); a run stalled; disk under 10% free; memory pressure critical | a loss spike; an agent finished its turn (last 30 minutes) |

With `notify_terminal = true` it also sends a desktop notification through the terminal while the window is unfocused, at most one a minute. It is off by default, because notifications put project names on lock screens and into screen shares.

## Looking closer, and back in time

- **`l` looks closer** at one run: its sprout stands large and its stem traces the whole loss curve. `←` `→` go to the next run, `Esc` leaves. Code: `src/ui/closeup.rs`.
- **`[` and `]` rewind** through the last six hours. `\` or `Esc` returns to live. `R` replays the last half hour in 8 seconds. A keyframe is kept every 10 seconds, in memory only. Code: `src/ui/rewind.rs`, `src/journal.rs`.
- After 10 minutes away (`replay_after_mins`), the footer offers the replay. It doesn't start by itself unless `replay_auto = true`, because you may have come back to look at something else.
- **`rootop --postcard`** writes an animated GIF of the garden. Its caption has counts only, no names, unless you add `--names`. Code: `src/postcard/`, `src/ui/postcard.rs`.

## The week in the garden

`v` shows the last seven days in place of the garden, and `v` or `Esc` brings the garden back. It works from every view.

Each plot is a day, with today on the right. The flower's stem is that day's AI tokens, measured from the soil, and the pale stem behind it is the same weekday a week before (a narrow window leaves the pale ones out). The biggest day wears a ribbon. Today is still a bud. Bare soil is a day without tokens, and an empty stake is a day before the first one rootop knows.

The line on top has the total of the days rootop knows, how it compares with the week before, the project that used most and the busiest three hours. The comparison stops last week at the same time of day, so a morning doesn't look like a drop. It needs 14 known days and is left out until then.

It counts tokens, not work: rootop doesn't keep runs or turns per day. While the finished picture stands still, rootop draws only when new data comes, so the numbers around it change in steps. In `--demo` the scene opens by itself near the end of each round. Code: `src/ui/extras/week.rs`.

## The land

The garden fills whatever height it has (`src/ui/land.rs`): soil, hills and sky share it by rule, and a footpath, a lake or meadow flowers appear only where there is room.

**The season is the calendar's** (`src/ui/extras/year.rs`). White bells and clover lie on the grass in spring, seed heads in summer, russet leaves in autumn and snow in winter. There is a little at the start of a season and most at its end, in four steps. The far trees blossom, turn and go bare with it, and a few petals, seeds, leaves or flakes drift by. The Cloud Pine keeps its own colours, because they are data; leaves under its crown mean the disk is nearly full.

Whose season it is comes from your time zone's summer time. Where there is none, rootop assumes the north; set `hemisphere = "south"` under `[garden]` in the config.

In half blocks a window under about 160x44 has little grass: there the season shows in the far trees, the edge of the grass and the flecks.

### Settings

```toml
# ~/.config/rootop/config.toml
[garden]
seasons = true
border = true
rain = true
visitors = true
week = true
hemisphere = "auto"
```

| Key | Values | Does |
|---|---|---|
| `seasons` | `true`, `false` | what lies on the grass, the far trees' coats and the flecks. The hills keep their tint either way |
| `border` | `true`, `false` | the heirloom border and its footer line |
| `rain` | `true`, `false` | the shower and its footer line |
| `visitors` | `true`, `false` | the whale, the tortoise, and their lines in the footer and the timeline |
| `week` | `true`, `false` | the week scene and its key, `v` |
| `hemisphere` | `"auto"`, `"north"`, `"south"` | whose seasons they are |

## Three ways to draw it

| Look | Where | Scene pixels per cell |
|---|---|---|
| half blocks | any terminal | 1 × 2 |
| standard | graphics terminals | 2 × 4 |
| HD, the Sky Garden | graphics terminals with cells of at least 12 × 24 device pixels | 4 × 8 |

Graphics terminals are those with the kitty graphics protocol, such as Ghostty, kitty and WezTerm. HD is the default there when the cells are big enough (a Retina screen). `--sd`, or `garden_density = "sd"` in the config, picks the standard look, which is lighter on the CPU.

## HD: the Sky Garden

HD is a scene of its own (`src/ui/hd/`), not the standard one scaled up. The garden sits on a floating island over a sea of clouds. Layout is shared with the standard look, so switching moves nothing.

**The style is strict**, so it reads as one picture:

- Crisp pixel shapes, light in steps, no blur and no soft edges.
- One outline round each character's whole silhouette. The face goes on after it.
- One light for everything (`rig.rs`): night, dawn, day or dusk, with the CPU's weather on top.

**The frame has two layers:**

- The world (`world.rs`): sky, clouds, island, tree. It is rebuilt only when the sky, the weather or the data change, in small slices on idle frames, and then crossfaded in over 1.5 seconds.
- What moves (`scene.rs`, `play.rs`): sprouts, bees, water, lanterns.

**What the characters do has a reason** (`play.rs`). A running sprout stays in its slot and works. A stalled one naps in a nightcap, and a crashed one sulks under its own raincloud. Finished ones have free time: the newest rides the swing, the oldest floats in the pond, a finished batch stacks into a tower. A flower stake keeps the place of anyone away from their slot.

Every behaviour is a pure function of time and of the run's id, so nothing is random from frame to frame.
