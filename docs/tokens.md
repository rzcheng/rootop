# AI token usage

rootop shows how many AI tokens each project used, read from your coding agents' own local logs. Nothing is sent anywhere, and nothing needs setting up: if an agent's logs exist, they're read.

| Agent | Logs read |
|---|---|
| Claude Code (CLI and the desktop app's Code tab) | `~/.claude/projects/**/*.jsonl`; also under `$CLAUDE_CONFIG_DIR` (one folder or a comma-separated list) and `~/.config/claude` (newer Claude Code on Linux) |
| Codex CLI | `~/.codex/sessions/**/rollout-*.jsonl`, `~/.codex/archived_sessions/`; also under `$CODEX_HOME` |
| Gemini CLI | `~/.gemini/tmp/<project hash>/chats/*.json` |
| ChatGPT app, work chats | the same Codex logs. The app runs these chats through a bundled Codex, and each log names the app, so they count as "chatgpt" |

Cursor and plain ChatGPT chats keep no token data on your machine, so they aren't covered.

Codex logs (work chats included) mark each turn's start and end, so a Codex or ChatGPT session shows working while a turn runs and "your turn" once it ends, the way Claude Code sessions do.

## Where it shows

- **Ops (1):** today's tokens and a 7-day sparkline per project. Open a project (`⏎`) for its sessions and the split by agent and model.
- **Machine (2):** one `AI` line with today's total, the week, the models and the live rate. `⏎` opens the Tokens page.
- **Tokens (6):** the whole picture, described in [tokens-page.md](tokens-page.md).
- **Works (8):** each session's spend, and the day's: see [works.md](works.md).

## What the numbers mean

- **Work tokens** = input + output + cache writes. Cache reads are left out of the headline. In agent sessions they're usually over 90% of raw token volume and would drown out the real work.
- **Attribution:** tokens go to the project folder each response was made in. A session that `cd`s into another project is split correctly.
- **Finished turns** (counted for the Works): a Claude Code or Codex turn that ran 20 seconds or more and ended by itself counts once for its project, for the day. Stopped turns, quick answers and sub-agents' own turns don't count. Gemini's logs don't say when a turn ends.
- **Counted once:**
  - Streamed copies of one response are merged.
  - History copied into a resumed session isn't counted again.
  - A rewritten log never makes totals go down.

## ≈$ value

The Tokens page shows what the tokens would have cost at **API list prices**, labelled `≈$ … value`. It is not a bill: subscription plans don't pay these prices.
- **On or off:**
  - On by default on the Tokens page, where `$` toggles it.
  - In Ops and Machine, `$` (or `cost = true`) turns the `≈$` estimates on. They are off by default there.
- **Where prices come from:**
  - a table built into rootop, checked against Anthropic's, OpenAI's and Google's pricing pages at each release;
  - rootop never fetches prices from the network.
- **How it prices:**
  - Rows can start on a date, so a price change never rewrites the value of earlier days.
  - Some models charge more for requests with a long prompt: Haiku 5.5 over 100k tokens, OpenAI's over 272k, Gemini over 200k. Those requests' tokens are counted apart and priced at the long rate (from the first read after upgrading).
- **Unknown models** show `—`, and a window with some unpriced tokens shows `≈$211+`.
- **Cache saved** is the value of the cache reads at the full input price, less what they cost as reads.
- **Your own prices** go in the config. They add to the table or replace a row of the same model-name prefix (the longest prefix wins):

```toml
# ~/.config/rootop/config.toml, $ per million tokens
[tokens.prices."gpt-6-astra"]
input = 10.0
output = 50.0
cache_read = 1.0          # default 0.1 × input
cache_write = 12.5        # default 1.25 × input (cache_write_1h: default 2 × input)
long_over = 272000        # optional: prompts over this many tokens …
long_input = 20.0         # … are billed at these rates
long_output = 75.0
since = "2026-11-01"      # optional: the row applies from this day
```

## Settings

```toml
# ~/.config/rootop/config.toml
[tokens]
enabled = true   # false: don't read agent logs at all
cost = false     # true: start with ≈$ estimates shown in Ops and Machine
value = true     # false: the Tokens page starts without ≈$ value
```

`ROOTOP_TOKENS=0` turns the reader off for one run.

## Privacy and cost

**What is kept** are numbers and names: token counters, model names, tool names by kind, working folders, times and ids. Message text is never written to disk by rootop.

**The Works also shows a few short lines** per session: its title (or first prompt), the tool call it waits on, its git branch, the first line of its last message, and whether its last turn ended in an error. These are read only for sessions written in the last hour, cut to 96 characters, and held in memory while the session is on the board (`src/tokens/peek.rs`).

**An agent's own page** (`⏎` in the Works) also tells the session's last steps: your prompts, its tool calls with their times, the files it changed with line counts, its to-do list and its helpers. They are kept in memory only, for sessions written in the last hour: at most 400 steps, each text cut to 300 characters (`src/tokens/story.rs`).

**The cache** is `~/.cache/rootop/tokens-v3.json`, readable only by you. It holds:

- tokens per local hour for the last 5 weeks, and daily totals beyond that;
- per session, for the last 31 days and at most 3,000 sessions: totals, tool calls by kind, context size, the busiest minute, and a short timeline for those of the last week;
- project and model names, session ids and log file paths.

It is safe to delete, and rootop rebuilds it from the logs that still exist.

**What it costs:**

- The first run reads the existing logs in the background, at no more than about 15% of one core.
- After that only the bytes added since last time are read: every 2 seconds for logs in use, every 5 minutes for a look at all of them.
- The Works' lines come from the last 192 KB of a log, again only when it grew. An agent's steps come from its last 3 MB the first time, then only from what was added.

**History:** Claude Code deletes transcripts after 30 days by default (`cleanupPeriodDays` in its settings). rootop keeps the daily totals it has read, so its history can reach further back than the logs.

## Adding an agent

If another agent writes token counts to a local log, rootop can learn to read it:

1. Implement `tokens::source::Source` in a new file under `src/tokens/` (see `gemini.rs` for a short one): which folders to look in, which files to take, and how to turn a line or a whole file into token counts.
2. Add it to `source::all` in `src/tokens/source.rs`.
3. Add its prices to `src/tokens/prices.rs`, if they aren't there.
4. Write tests with a made-up log. Never keep or log message text.

To link processes to an agent's sessions you don't need code, only a few lines of config: see [agent-attribution.md](agent-attribution.md).
