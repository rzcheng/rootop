# Motion: how actors enter, move and leave

Nothing in the garden may pop: appear or vanish in one frame, jump, or stop mid-motion. This
note covers the lifecycle every actor goes through, what happens on a resize, and what it costs.
The code is `src/ui/motion.rs`. The tests are `src/ui/motion_tests.rs` and the Rewind test in
`src/ui/golden.rs`. `tools/popscan.py` checks recordings.

## The lifecycle: enter → live → exit

Every actor is drawn from a **path**: a pure function of scene time and layout, as before. Two
small pieces sit between the path and the pixel.

- **`Glide`** keeps the drawn point continuous. When the path's point jumps, the glide takes the
  jump up as an offset and eases it away while the actor keeps riding its new path. A jump can
  come from an anchor that moved, beds re-laid out by new data, a loop that changed with the
  strain level, or a slot index that shifted. Path and glide together move at most `TOP` =
  15 px/s, one pixel a frame at 16 fps. The glide eases in and out over 0.6 s. It knows a jump
  from the path's own motion because each caller passes its path's top speed.
- **`Fade` / `Life`** keep a presence level 0..1 per actor key. The level rises while the actor
  is drawn and falls once it is not. It is linear in time and eased on output, so an actor that
  comes back mid-exit turns around without a jump. An actor whose subject vanished from the
  data still finishes its exit, drawn from the last payload it was seen with.
- **A frame gap longer than `GAP` (0.75 s) snaps.** That covers the garden being off screen,
  calm mode's one frame per tick, a pause, or the first frame. Nobody watched the change, so
  there is nothing to animate, and a returning view never replays stale exits.

Each actor enters and leaves somewhere sensible:

| actor | enters | leaves | path switches |
|---|---|---|---|
| garden bees (per bed slot) | fly in from 14 px above, fading in (1 s) | fly up 14 px and fade (1.2 s) | strain loop changes and rest ↔ fly glide (take-off, landing) |
| working bees (trails) | from the bed post (as before) | **fly home** to the bed post, land, fold away | slot shifts, bed moves and resizes glide |
| tree rim bees (per slot) | fade in (0.8 s) | rise and fade | duck (home and back), rate or bed changes glide |
| sprouts | pop in out of the soil (no plant animation: over budget, calm, a job sprout); the plant animation rises the same way, over 1 s | **sink into the soil**, whole sprite (1.2 s) | a short re-layout glides; a long one (> 16 px) **burrows**: sinks here, rises there (0.9 + 0.9 s) |
| Seedwyrm | glides down out of the crown, fading in as its head clears the leaves (the crown counts as solid down to its underside, and parts still behind the tree are faint, so nothing flickers through the gaps) | over the left edge; **cut by a storm, it fades into the sky** while flying on | its path is recomputed from the layout each frame: a resize maps it like every actor, without restarting |
| its seeds | the carried seed is drawn the way it falls, so letting go changes only its motion | drifts down at under a pixel a frame, lands on the bed, fades into the soil | |
| tree acts | | every bead, band and flyer fades out before its window ends; a cut act eases to its end state over 0.5 s | |
| sun ↔ moon, stars, fireflies, clouds | crossfade over the sky's 20 minutes | | |
| thermometer effects, sun face | crossfade across the strain thresholds | | |
| dock (thermometer) | | | glides on resize (spots are measured from the top-left) |
| lantern | fade (as before) | fade | x and y glide; its breath phase is per id |
| sky-clock cluster | fades in | fades out | glides when its place moves |
| hell eclipse | | | glides to a new gap; it becomes "the sun" once hell is half in |
| weeds | grow out of the soil (≤ 4 px/s) | sink into it | height eases, never jumps |
| butterfly | as before | flies off when its sprout leaves | |

Sinks, burrows and pop-ins request burst frames (30 fps, inside the existing burst budget), so
20 px of sink stays under a pixel a frame.

Data-side rules that stop pops at the source:

- Beds keep their order: a CPU flip between two projects never swaps them.
- A job sprout (any process at 20% CPU or more) stays until it drops under 8%.
- New arrivals with no entrance of their own get a pop-in.

## Resize

Positions stay layout-relative: paths are computed from the new layout, and what a glide
remembers is rescaled to the new canvas (x by width, y by the ground line, `Frame::map`). An
in-flight actor therefore **finishes its path in the new coordinates**. Its offset relative to its
anchor is continuous. Nothing re-enters, and enter animations don't replay (presence persists),
so there are no restart storms.

The thermometer keeps its place and glides to its new spot; it is no longer re-placed at once.
The resize handler records the new size before laying out, so beds move once, not twice.

## Rewind, calm, scrubbing

- **Rewind**: every commit is already covered by a 0.4 s crossfade, so a commit tells the garden
  to snap its actors (`Garden::snap_motion`). No sprout sinks or pops in under the fade. Scrubbing
  may move things freely.
- **Leaving Rewind** crossfades back to live and snaps the eased strain, memory and CPU to their
  live values under the fade. Before, heat eased across a level boundary *after* the fade, and
  the looks keyed to that level switched with no fade of their own.
- **Calm** uses the same monotonic clock as live mode. Toggling calm, or pressing `+`/`-` while
  calm, used to move scene time by hundreds of seconds.

## Scenes that can be cut short

The Works' idle pairs play short scenes that real work may interrupt at any moment. Three rules
keep that clean:
- A scene is a pose and some props on top of two seated workers, never a change of place. Its
  `level` (0 to 1) scales the lean and fades the props; cutting it short starts the way out from
  wherever it had got to.
- Who takes part is checked in every frame against the same state the scene is drawn from, so the
  scene ends in the frame the new state shows. It never holds anyone back.
- The pair is kept by session id from start to end, not chosen again as data arrives.

`a_scene_can_be_left_at_any_moment` cuts each of the five short at twelve moments, from either
side (a question, new work, or the session ending), and follows both workers frame by frame.

## Cost

Per actor and frame, a few float ops. `Life` lists are small `Vec`s (one entry per actor,
reused). A sprout copy is made only when the set of sprouts changes, at most once a tick. No
new subprocesses, and no allocation per frame once actors exist.

Paired runs (two or four instances at once, same load, 45 s, 120×40, 16 fps), as % of one core:

| | base `9c54d3b` | this branch |
|---|---|---|
| live, half-block | 0.71 | 0.73 |
| live, kitty | 0.84 | 0.89 |
| `--demo`, half-block | 0.76 | 0.76 |
| `--demo`, kitty | 0.91 | 0.93 |

The machine was busy with model training, so absolute numbers are inflated. The differences are
within run-to-run noise (±0.05).

## Data rate (`--hz`)

`--hz N` (or `ROOTOP_HZ`, or `tick_secs` in the config) takes 0.1–60 updates a second.
`--fps N` sets the frame rate. The header shows the rate (`60hz`, or `1s` from a second up), and
`+`/`-` walk 10s … 1s, 2hz, 4hz, 8hz, 12hz, 24hz, 30hz, 60hz.

A tick only forces a frame when nothing animates. While the garden's frames run, the next frame
(at most 1/fps away) carries the new data, so a 60 Hz tick under 16 fps still draws 16 frames a
second. Views without the garden redraw on every tick: that is what a fast rate is for there.

The header's live light is the usual live dot, with its colour carrying the state. It used to
flip colour on every tick, which strobed at fast rates.
- **Green `●`**: data is arriving. It breathes softly (3.2 s, brightness only, the same at any
  rate) and holds still where a fade can't be smooth: 256 colours, or a view with no animation
  at a tick slower than 4 Hz.
- **Amber `●`**: data is late (no tick for 3 ticks and at least 2 s). It eases over from green.
- **Grey `○`**: paused.

The Machine view's P-CORES and MEMORY labels, which blinked with the tick when pinned or under
pressure, now glow and dim the same way (1.6 s).

Everything that depends on the tick is expressed in seconds:

- CPU readings are blended with the previous tick's: halfway at 1 s (as before), and an
  average over about half a second at fast ticks (`model::blend_k`).
- The CPU graph has two parts, on one scale, split by a dotted divider and labelled
  `CPU 10m┊30s`:
  - **The history**, on the left third: `history_mins`, default 10, or 30 for half an hour.
    It keeps one sample a second, so it steps a column every few seconds. Its newest column
    is the live reading.
  - **The fast part**, on the right two thirds: the last 30 s, sampled every 0.125 s. Each
    column is a fixed slice of time showing its peak (about 0.25 s a column at 120 columns),
    so it slides a whole column at a time, about 4 a second, never wobbling. Graphs narrower
    than 24 cells show the history only.
- History and sparklines keep one sample per second at most.
- Loss slots (2 s), Rewind keyframes (10 s), the swap window (4 s), agent states and the token
  tailer (its own 2 s thread) were already time-based.
- The trails' burn eases per second.

The per-process scan is the expensive part of a tick, about 2.3 ms of 2.8 ms. It runs at most
every 0.5 s (`model::FULL_EVERY`), as does the reading of progress files. The ticks in between
are light: cores, memory, GPU, thermal and load, about 0.3 ms. Per-process rates stay exact,
because their deltas run between full scans.

| | 1 Hz | 2 Hz | 4 Hz | 8 Hz | 24 Hz | 60 Hz |
|---|---|---|---|---|---|---|
| % of one core (half-block, 16 fps, 120×40, Runs view, live) | 0.80 | 1.02 | 1.11 | 1.27 | 1.82 | 2.07 |
| tick, thread CPU (µs, average) | 3200 | 2850 | 1660 | 990 | 540 | 265 |
| kitty | 0.91 | | | 1.36 | 1.85 | 2.12 |
| Timeline view (no garden: a frame per tick) | 0.40 | | | | 1.63 | 2.65 |

(Separate paired runs: in the 24 Hz run, 1 Hz read 0.82 and 8 Hz 1.35; in the 60 Hz run, 1 Hz
read 0.70 and 24 Hz 1.55. At 60 Hz the light ticks, about 0.2 ms each, are most of the cost;
the per-process scan still runs twice a second.) From 1
to 2 Hz the cost rises by about 0.2% of a core, because the full scans double. Above 2 Hz each
extra Hz costs about 0.03–0.04%. Before the split, 8 Hz cost 2.8%.

`ROOTOP_STATS=file` logs `tick_us`, `sample_us` and `frame_us` (thread CPU, which the machine's
load doesn't change) every 10 s.

## Pops: before and after

The evidence is `rootop --demo --record DIR --size 120x40 --view 3 --fps 16 --skip S --secs N`
checked with `tools/popscan.py DIR --cols 120 --rows 40 --y0 1 --y1 16 --mask 55,1,120,3`. The
tool flags clusters of 2 or more px that appear or vanish with nothing alike within 2 px in the
neighbouring frame. The garden is rows 1–15; the HUD pills are masked.

**Scenario tests** (`src/ui/motion_tests.rs`, frame by frame at the app's rates: 16 fps,
and 30 fps while a burst runs). The same scenes were run on the base code (`9c54d3b`). Each
entry is the moment of the pop, in scene seconds, and the size of its largest cluster:

| case | base: pops (scene t, cluster px) | this branch |
|---|---|---|
| a bee's session ends (2 → 1 flying) | t 11.000: 4 px vanish | 0: it flies up and fades |
| strain 1 → 2 (bee loops switch) | t 13.000: three clusters, 2–3 px | 0: they glide to the new loop |
| a resting bee arrives | t 14.500: 3 px | 0: it flies in from above |
| a run is removed, its neighbour re-laid out | t 11.000: 72 px, 12 px, 2 px | 0: it sinks; the neighbour waits, then glides |
| a new run at the front (everyone moves 45 px) | t 13.000: nine clusters up to 75 px | 0: they burrow, the newcomer pops in |
| a storm cuts the Seedwyrm | t 12.267: 211 px (it jumps off screen), then the seed glow at 12.433 and 12.833 | 0: it fades into the sky |
| Milestone act starts | t 10.033: the ten small blossoms and the bloom swap, 3 px each | 0 |
| Pressure act starts | t 10.033: the root band, 4 × 2 px | 0 |
| resize 170 → 230 px | (no glides: actors are re-placed) | actors land within 2 px of their old place, mapped; presence unchanged; the dock stays |
| Rewind enter / exit | | at most 93 px change hard in a frame, against 97 from the live garden's own motion |

**Demo recordings** (popscan, 120×40 half-block, 16 fps) around the demo's strain changes
(t 18 s, 36 s), a Seedwyrm flight (35–44 s) and the round wrap (95–99 s):

| moment | base | this branch |
|---|---|---|
| strain 0 → 1 | 12 | 12 |
| strain 1 → 2 | 10 | 10 |
| Seedwyrm flight | 21 | 17 |
| round wrap (at 30 fps) | 99 | 135 |

At this size a scene pixel is half a cell, and most of what these runs flag are the sprouts'
pose switches at a strain level (faces, and flames on and off at "on fire"). Those are listed
under "Not changed" and are the same in both builds. The wrap also catches the demo leaving "on
fire" at a different moment in each run, so its two counts compare different scenes. The
scenario tests above are the controlled before/after. The recordings serve to look at frames:
the commands are above.

The scenario tests assert **zero** pops, frame by frame, across each of these:

- an event's start and end (every tree act, the Seedwyrm's end, a storm cutting it);
- a data change removing the subject (a session leaving, a run removed, a re-layout);
- a strain change (loops switching);
- a resize (actors land within 2 px of their old place, mapped; presence unchanged; the dock
  stays);
- Rewind enter and exit. Here the check is "no more hard-changed pixels than the live garden's
  own motion" rather than clusters, because a crossfade over a sprout's glance blends two poses.

## The Seedwyrm

Its flight is paced by the width and the app's frame rate: 0.85 px a frame at full speed
(`sky::Flight`), eased out of the crown over 0.9 s. So it takes about 8 s at 80 columns and
15–25 s on wide graphics-mode windows. It holds the stage only for its first 2.5 s, its exit from
the crown (`choreo::RELEASE`), then glides on beside other acts, so they neither wait nor
downgrade behind it. Wings are drawn at a continuous angle; ribbons, strings and plumes keep each
column's thickness and only shift whole pixels; blinks, glances and squints change at most a
3-px eye; its seed falls at a terminal speed under a pixel a frame.

`every_seedwyrm_look_flies_a_whole_flight_without_a_pop` (`src/ui/motion_tests.rs`) flies every
look frame by frame at 16 fps: by day, at night, at night in the hellscape, at dusk on a wide
canvas, in a short garden by day and in the hellscape, and in a narrow portrait garden. It runs
a twin garden with the same flight undrawn, and counts a pop only on pixels the wyrm drew,
where the garden itself held still: background it covers or uncovers, a bee crossing it, the
sprouts' flame hats are not its pops. Three things are occlusion and excused: slipping behind
the thermometer's glass, behind the sun's disc in a short garden (no sky under it there), and
out past the left edge. Zero pops in all 35 flights. `the_seedwyrm_keeps_flying_through_a_resize`
widens the window mid-flight.

Demo recording, 120×40 half-block, truecolor, 16 fps, 24 s around the flight (popscan as above):
66 flags in this build and 66 in the base, all of the garden's own motion (sprout faces, the
strain change) except, from the wyrm, 3 two-pixel face changes under the HUD pill's shading
plus 8 where it slips behind the thermometer and off the left edge. The base wyrm's 5 s flight
had about 14.

The postcard's 12-fps GIF loop keeps a 6-s crossing (`Garden::wyrm_secs`) so its loop closes
once the wyrm is gone.

## Not changed (known)

- Sprout faces, arms, blush and sway switch at strain levels under the existing 0.22 s blink.
  The vitals faces switch halfway through their 1.5 s colour fade. Both are pose changes, kept.
- Sky-clock marks still jump at the dusk and dawn formula switch, twice a day. Mountains change
  tint at phase boundaries (rebuilt every 10 min).
- The closeup's HUD pill text and the label row switch at once.
- A sprout's flames at "on fire" switch on and off at heat 2.5 (with its face).
- The garden's height can change between views (Machine vs Runs), which re-lays out everything.
