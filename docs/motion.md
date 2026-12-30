# Motion: how things enter, move and leave

Nothing in the picture may pop. That means nothing appears or vanishes in one frame, jumps, or stops in mid-motion. This page has the rules, what happens on a resize and in a rewind, how rates work, and how it is tested.

The code is `src/ui/motion.rs`. The garden's scenario tests are `src/ui/motion_tests.rs`.

## The rules

- Motion is a function of elapsed time, never of the number of frames. It runs at the same speed at any `--fps` and `--hz`.
- A correction never moves an actor faster than 15 px a second (`TOP`), about one pixel a frame at 16 fps.
- Nothing flickers at random. What looks random comes from the id of the thing drawn, so it is the same in every frame.
- Change is eased: colours, sizes and numbers glide to their new value.
- A new season crossfades: 0.4 seconds, in HD 1.5.

## Enter, live, exit

Every actor follows a **path**: a pure function of time and layout. Three small pieces sit between the path and the screen.

| Piece | Does |
|---|---|
| `Glide` | keeps the drawn point continuous. When the path jumps (a bed moved, a loop changed), it takes the jump as an offset and eases it away |
| `Fade`, `Life` | keep a presence from 0 to 1 per actor. An actor whose subject is gone from the data still finishes its exit |
| `Values` | lets numbers and bars glide to new values |

**A gap between frames longer than 0.75 seconds snaps** (`GAP`). That covers a garden that was off screen, a pause and calm mode. Nobody saw the change, so there is nothing to animate, and coming back never replays old exits.

Each actor enters and leaves somewhere sensible:

| Actor | Enters | Leaves |
|---|---|---|
| a bed's bees | fly in from above | fly up and fade |
| working bees | from the bed's post | fly home to the post and fold away |
| sprouts | rise out of the soil | sink into the soil. One that has to move far sinks here and rises there |
| Seedwyrm | glides out of the crown | over the left edge. If a storm cuts it short, it fades into the sky |
| its seed | is drawn falling from the start | drifts down, lands, fades into the soil |
| the tree's beads, bands and flyers | fade in | fade out before their window ends |
| sun, moon, stars, fireflies, clouds | crossfade over the sky's 20 minutes | the same |
| the shower | its cloud gathers, then rain fades in below it | the rain thins out, then the cloud fades |
| weeds | grow out of the soil | sink into it |
| season flecks (petals, seeds, leaves, flakes) | fade in, in open air | fade out before they land |
| heirloom plants | rise out of the soil over 3 seconds | fade where they stand |
| a rare visitor | rises out of a bank of cloud (in half blocks the tortoise: from behind the far range) | sinks back into it |
| the week's flowers | grow out of the soil | the garden fades back in |
| a Works agent | climbs down the hatch | climbs out |

Two rules on the data's side stop pops at the source:

- Beds keep their order. A change in CPU between two projects never swaps them.
- A sprout for a plain busy process appears at 20% CPU and stays until it drops below 8%.

## Resize

Positions come from the layout, and what a glide remembers is scaled to the new canvas (`Frame::map`). So an actor in flight finishes its path in the new coordinates. Nothing enters again and no animation restarts.

## Rewind and calm

- A step in the rewind is covered by a 0.4 second crossfade, so actors snap under it (`Garden::snap_motion`). Nothing sinks or pops in under the fade.
- Returning to live crossfades too, with strain, memory and CPU set to their live values under it.
- Calm mode uses the same clock, so turning it on or off moves nothing.

## Scenes that can be cut short

The Works' idle pairs play short scenes that real work may interrupt at any moment. Three rules keep that clean:

- A scene is a pose and some props on top of two seated workers, never a change of place. Its `level` (0 to 1) scales the lean and fades the props. Cutting it short starts the way out from wherever it had got to.
- Who takes part is checked in every frame, against the same state the scene is drawn from. So the scene ends in the frame the new state shows, and never holds anyone back.
- The pair is kept by session id from start to end, not chosen again as data arrives.

## The Seedwyrm

It flies at 13.6 px a second at any frame rate, eased out of the crown over 0.9 seconds, so a flight lasts as long as the sky is wide. It beats its wings most of the time: four beats, then a short glide. The winged looks rise on each downstroke.

It holds the stage only for its first 2.5 seconds (`choreo::RELEASE`). After that it flies on beside other events, so they don't wait for it.

Short gardens get a compact form, sized so that it takes the same share of the garden in the standard look and in HD.

## Data rate and frame rate

| Setting | Meaning | Default |
|---|---|---|
| `--hz N`, `ROOTOP_HZ`, `tick_secs` | readings a second, 0.1 to 60 | 16 |
| `--fps N`, `ROOTOP_FPS`, `fps` | frames a second, 4 to 60 | 24 |
| `fps_unfocused` | frames a second while another window has the focus | same as `fps` |

`+` and `-` step through 10s … 1s, 2hz, 4hz, 8hz, 12hz, 16hz, 24hz, 30hz, 60hz.

While the garden animates, its next frame carries the new data, so a fast data rate adds no frames. Views without a garden redraw once per reading.

Short event animations may ask for 30 frames a second when `fps` is lower, up to 300 such frames a minute.

Whatever depends on the data rate is written in seconds:

- Readings are blended over about half a second at fast rates.
- History and sparklines keep one sample a second at most. Only the right part of the CPU graph has a column per reading, so it slides one column at a time.
- The per-process scan runs at most twice a second. The readings in between are light.

**The live dot** in the header: green and breathing slowly while data arrives; amber when nothing came for 3 readings and at least 2 seconds; a grey ring when paused.

## How it is tested

**Frame by frame in the tests.** `src/ui/motion_tests.rs` runs scenes at the app's own frame rates and asserts that nothing pops, across:

- the start and end of every event, and a storm cutting one short;
- a session leaving, a run removed, beds laid out again;
- a change of strain level;
- a resize in mid-flight.

`every_seedwyrm_look_flies_a_whole_flight_without_a_pop` flies each look by day, night, dusk and in the fire. `a_scene_can_be_left_at_any_moment` (in the Works) cuts each pair scene short at twelve moments. A test in `src/ui/golden.rs` covers the rewind.

**In recordings.** `tools/popscan.py` flags clusters of pixels that appear or vanish with nothing alike nearby in the frame before or after:

```bash
rootop --demo --record /tmp/rec --size 120x40 --view 3 --fps 16 --secs 10
python3 tools/popscan.py /tmp/rec --cols 120 --rows 40 --y0 1 --y1 16
```

It needs ImageMagick. Some flags are poses that switch on purpose, so look at the frames it names.

## Known exceptions

- Faces and arms switch pose at strain levels, under a blink. The flames on a sprout switch with them.
- The sky clock's marks jump at dusk and dawn, when the arc changes from sun to moon.
- Text switches at once.
- Views can have gardens of different heights, so changing view lays everything out again.
