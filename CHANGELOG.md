# Changelog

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
