# The garden

The garden is the picture in the Machine and Runs views (and in Both), and the sky of the Works. Everything in it stands for something on your machine.

| In the garden | Means |
|---|---|
| a sprout | a training run, growing with its progress. In a project that reports no progress, any process that has used 20% CPU for 10 seconds gets one too |
| the weather | CPU |
| a bee | an agent session |
| a weed | a heavy app outside your projects |
| the Guardian Tree | disk in its crown, swap in its trunk, memory at its roots, today's AI tokens as blossoms |
| the sun or moon | the local time |
| a star on the sun's path | when a run should finish |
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

## The land

The garden fills whatever height it has (`src/ui/land.rs`): soil, hills and sky share it by rule, and a footpath, a lake or meadow flowers appear only where there is room. The season tints the land but never the tree's crown, because the crown's colours are data.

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
