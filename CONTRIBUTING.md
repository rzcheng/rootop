# Contributing

Issues and pull requests are welcome.

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt
rootop --demo          # every mood, event and strain level, no real data
```

A few rules the code keeps:

- **No subprocesses and no sudo** in the refresh loop. Platform code lives in `src/sys/` and `src/disk/` (`macos.rs`, `linux.rs`); everything else is shared.
- **Stay cheap.** rootop targets about 1% of one core. `python3 tools/ptyrun.py 120 40 60` runs it in a private terminal and reports bytes written; check CPU with `top`/`ps` while it runs.
- **Smooth, never janky.** Motion is a function of elapsed time, nothing moves more than one pixel per frame, nothing flickers randomly. See `docs/design.md`.
- **Characters are original.** Please don't add art from existing games or franchises.
