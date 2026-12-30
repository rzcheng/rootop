# Changelog

## Unreleased

- **The turning year:** the garden wears the season. White bells and clover in spring, seed heads in summer, russet leaves in autumn and snow in winter lie on the grass, a little at first and most at the season's end. The far trees follow, and a few petals, seeds, leaves or flakes drift by. The leaves of the Guardian Tree keep their own colours, because they are data. South of the equator the year is half a year away: rootop reads that off your time zone's summer time, or set `hemisphere` under `[garden]`. `seasons = false` there turns this off. See [docs/garden.md](docs/garden.md#the-land).
- **The heirloom border:** six perennials grow beside the Guardian Tree, one each for 3, 10, 30, 75, 150 and 300 days with agent tokens that rootop remembers. The days need not be in a row. A seedling right of the trunk shows how near the next plant is, and a plant that opens while you watch rises out of the soil. The count is the "days grown" on the Tokens page; nothing more is kept. `border = false` under `[garden]` turns this off. See [docs/garden.md](docs/garden.md#the-heirloom-border).
- **Queue rain:** when more work waits than the cores can take, a shower falls left of the Guardian Tree. It starts at a load of 1.25 per core, while the CPU is busy, and is a downpour at 2.5. The footer names the load, at most once in 10 minutes. When the garden is on fire the rain turns to steam. `rain = false` under `[garden]` turns this off. See [docs/garden.md](docs/garden.md#rain-is-the-queue).

## 0.7.1

- **Any number of cores:** machines with more cores than fit show them all. Neighbours share a kiln in the Works or a meter in the Machine view, which burns with their mean. It says how many share it where there is room, and pointing at a kiln tells which cores. Before, the ones that didn't fit were left out.
- **Fix:** performance and efficiency cores were the wrong way round on hybrid Intel Linux machines, which list the fast ones first. Each core's kind is now asked of the system. ARM Linux boards with two sizes of core have them told apart too.
- Machines with one kind of core no longer show an empty E-CORES label.

## 0.7.0

- **View 8, the Works:** which agent needs you, and what each one is doing. In graphics terminals of 120x38 or more it is a cutaway under the garden, with every agent in the room of what it does and those waiting on you in line on the porch. Other terminals get a board. `1`–`9`, the arrows or a click pick an agent, `o` lists them all, `⏎` zooms in on its own page: what it asks or is on, its time as a tapestry, every step, its files, processes, helpers and context. See [docs/works.md](docs/works.md).
- **An island for each project** floats over the rooms, with its name, its ≈$ today and who is at work. It grows with the turns finished there: each one comes home under a balloon, and flowers become a village. An amber lantern at its rim is an agent waiting on you. `i` swaps the islands for the plain garden.
- **In its rooms:** agents toddle between rooms, sleepers have a berth each, and idle neighbours chat, share a drink or splash each other until there is work. A clay kiln per CPU core glows as high as that core's load.
- **The Works answers you:** `/` finds an agent, `s` puts a waiting one off for a while, `w` lights only those who need you, `t` is a tour for a second screen, `h` hides the words, and `c` saves the scene as a picture (`C` as a short film). Point at a kiln, a vial, the memory vein or a room's name and it says what is behind it. There is also a bell to ring. `?` lists every key.
- **One colour per project** in the Works, and a name for every session: one without a title is called by its project and agent, such as "web-app Codex 2".
- **Lighter and steadier:** the Works sends the terminal only the parts of its picture that changed, and does about a quarter less work a frame. The process scan, progress files and free space are read on a thread of their own, so a slow read never holds up the picture.
- **Finished turns** are counted per project and day, for Claude Code and Codex.
- **The Seedwyrm** has one size for the garden it is in, beats its wings most of the time, and flies at the same speed at any frame rate.
- **Fix:** Claude Code and Codex logs kept outside `~/.claude` and `~/.codex` are found: under `CLAUDE_CONFIG_DIR` and `CODEX_HOME`, and in `~/.config/claude`, where newer Claude Code keeps them on Linux. Before, the Works stayed empty and the token counts were missing for anyone set up that way. With nobody there, the Works now says why.
- **Fix:** disk sizes no longer creep up as folders come and go. Everything is also counted again once a week, quietly in the background.
- **Docs:** the README is mostly pictures, and [docs/](docs/README.md) has a page per subject.

## 0.6.0

- HD, the Sky Garden, is the default look in graphics terminals with big cells (a Retina Ghostty cell qualifies). The garden is drawn at twice the detail, on a floating island over a sea of clouds, under a real light rig that follows the clock (dawn and dusk graded rose and amber) and the CPU weather (a few clouds when calm, building cumulus, a towering thunderhead, the hellscape). Memory runs down roots dangling from the island; a pond spills into a waterfall. The characters are redrawn in one crisp pixel style with personality: each run gets its own body hue, leaf, accessory and flower, wears the CPU mood, naps in a nightcap when stalled and sulks under a raincloud when it crashed. Finished runs have free time: the newest rides a rope swing on the Guardian's limb, the oldest floats in the pond, a finished batch stacks into a tower, a pair plays leapfrog, and the one that just finished waves at the Seedwyrm bringing its seed; a flower stake keeps each one's place in its bed. At night they sit on the island's edge and watch the sky. The five Seedwyrm looks fly at HD too. `--sd` (also `--lowres`, `--standard`, or `garden_density = "sd"`) picks the lighter standard look, about 25–35% less CPU; half blocks and 256 colours are unchanged.
- Hearth Hill: the garden's land grows with the window instead of leaving a big one mostly sky. The height is shared out by rule (soil about 15%, 22% in portrait, gaining gravel and bedrock when deep; the horizon halfway up the air; one rolling hill per ~24 px, up to four). A snowy far range and a forested ridge, overlapping hills lit on their sunny slopes, groves of round trees, and where there is room a footpath winding from the garden to the horizon, a far lake and meadow flowers; every plane hazes toward the sky, so the land follows the clock and the weather. The Guardian Tree stands on a knoll with a crisp grass lip and its roots fan through the soil. Its crown is a few round leaf balls: fruit hangs in arcs under the ripe ones, filling bottom-up by category, low disk thins the crown and leaves lie on the grass, and a soft wind wave crosses it every 7 s. The calendar season tints the land (snow, golden hills, spring blossom), never the crown. On fire, the land turns to black ridges lit crimson with the volcano on the second hill. In 256 colours each hill is one flat colour and the soil stays brown.
- The Seedwyrm, redesigned: five original looks it takes turns with, one per flight (Mochi, a round jade hatchling with leaf wings; Noodle, a peach ribbon dragon; Acornling, an acorn with maple-key wings; Ginkgo Kite, a paper-kite dragon that glows like a lantern at night; Puffwisp, a dandelion-fluff spirit whose seed floats down on a parachute). Each has a face that blinks, glances down at the bed it is about to seed and squints happily once the seed lands; in the heat it squints and sweats. It glides at under a pixel a frame, so a flight lasts as long as the sky is wide, and it holds the stage only while it leaves the crown. Short gardens get a 6-px form that flies in front of the sprouts.
- The Cloud Pine: the Guardian Tree is now a windswept pine lit like a 3D object (cloud pads with sunlit tips and shaded undersides, cast shadows, haze, light shafts by day and fireflies at night). A sap gauge in its trunk shows the disk, and on the Disk view Elder Moss, an elder leafling in a wizard's hat, swings from its bough.
- The Tokens page: today as a honey jar with its `≈$` value, the week on a shelf and the year as a garden. In graphics terminals an agent lab runs across the top: each live agent session is a scientist at a bench (Claude a marigold, Codex a Venus flytrap, Gemini a star-cap mushroom, a ChatGPT work chat a sundew at a lectern) pouring gold into the day's flask, with a context gauge per bench; idle ones juggle, throw paper planes, solve a Rubik's cube or nap.
- View 7, both: the Machine view on top and the Tokens page under it, garden and lab together.
- Defaults: 24 fps and 16 data readings a second (were 16 fps and 1 s). Motion runs at the same real speed at any `--fps` or `--hz`.
- Livelier garden: perched bees breathe, blink and glance at their run; finished runs stack into a tower and dive into the pond; the on-fire sky lights the cloud sea from below.
- Fixes: no more one-frame pops in the garden, on resize or when the fire comes and goes; progress files with a byte order mark, NaN or rewritten labels; batch durations across idle hours; Codex token counts; price overrides by date; NaN or non-finite config values; disk sizes counted twice after a burst of file events; a panic in short HD gardens when the Seedwyrm flies.

## 0.5.0

First public release.

- Agent attribution: every process is tagged with the AI-agent session that started it, read from its inherited environment (macOS `KERN_PROCARGS2`, Linux `/proc/<pid>/environ`). Extra agents via `[[agent]]` in the config.
- The Sprouts garden: runs as sprouts that grow with progress; CPU as weather (calm, busy, sweaty, on fire); agent sessions as bees; heavy apps as weeds; the sky follows local time. Every actor enters and leaves on an eased path, including through window resizes.
- Vital signs: sprouts read their run's loss. A plateau droops, a spike startles, NaN turns violet with a fever.
- Bees that know: an agent waiting on you hovers with a lantern, a finished turn lands with a glint, and each bee's flight shows whether it is reading, editing or running, with a silk thread to the run it started.
- The Lantern: one calm signal for what needs you (stall, crash, NaN, an agent waiting), in the header and tab title; `!` jumps to it.
- Sky clock: each run's predicted finish is a star on the sun's (or moon's) arc.
- Rewind: `[` `]` scrub the day's garden, `\` returns to live, `R` replays the last 30 minutes.
- Look closer: `l` zooms into one sprout, whose stem is its loss curve.
- Postcards: `rootop --postcard` writes an animated GIF of your garden.
- The Guardian Tree: disk as the crown (fruit by category, free space as green leaves, autumn under 10% free, big new files as heavy fruit), swap as beads in the trunk, memory as the roots, today's AI tokens as blossoms. The Disk view shows the whole tree with the garden's backdrop for each state.
- Tokens page (view 6): live burn per session with context fill, today / 7 d / 30 d totals with cache share, splits by project, agent and model, an hour-of-day heatmap, and per-session detail. From local agent logs (Claude Code, Codex, Gemini CLI); usage fields only, never message text. Optional cost estimates. See [docs/tokens.md](docs/tokens.md).
- Six views: ops, machine, runs, timeline, disk, tokens. `--demo` mode.
- `--hz N` (0.1–60 data updates per second) and `--fps N` (4–30 frames per second); defaults 1 Hz and 16 fps. Layout only changes on resize.
- Hi-res garden through the kitty graphics protocol (Ghostty, kitty, WezTerm), half blocks elsewhere, 256-colour fallback.
- Progress reporting: one JSON file per run (`examples/rootop_progress.py`).
- macOS and Linux.
