# AI token usage

rootop shows how many AI tokens each project used, read from your coding agents' own local logs. Nothing is sent anywhere, and nothing needs setting up: if an agent's logs exist, they're read.

| Agent | Logs read |
|---|---|
| Claude Code (CLI and the desktop app's Code tab) | `~/.claude/projects/**/*.jsonl` |
| Codex CLI | `~/.codex/sessions/**/rollout-*.jsonl`, `~/.codex/archived_sessions/` |
| Gemini CLI | `~/.gemini/tmp/<project hash>/chats/*.json` |

Cursor keeps no token data on your machine, so it isn't covered.

## Where it shows

- **Ops (1):** an `AI tok · 7d` column with today's tokens and a 7-day sparkline. The number is amber while tokens are flowing. Expand a project (`⏎`) to see:
  - each agent session's tokens today and its live rate
  - the split by agent and model, for example `opus 80% sonnet 15% codex gpt-5 5%`
- **Machine (2):** an `AI` line with today's total, the week, the model split and the live rate. `⏎` opens the token page.
- **Tokens (6):** the whole picture, for today, the last 7 days or the last 30 (`←` `→`):
  - **headline:** work tokens, the share of input served from the cache, responses, and `≈$` when costs are on
  - **split bar:** output, input, cache writes and cache reads
  - **NOW:** each working session's burn rate over the last 10 minutes and how full its context window is (amber past 60%, red past 85%), plus waiting / your turn and compactions
  - **PROJECTS, AGENTS, MODELS:** where the window's tokens went
  - **WHEN:** a heatmap of tokens by hour of day over the last weeks (today at the bottom, `▲` is now), and tokens per day over 30 days
  - **SESSIONS:** the heaviest sessions of the window: project, model, when last active, span, work tokens, cache share, the busiest minute, and `↳ runs` it started (the same link as the garden's silk threads)
  - `↑` `↓` select a session and `⏎` opens it: tokens and context over time (a drop is a compaction), the cache share over time, tool calls by kind (read, edit, run, web, agents, other), the share of tokens spent in sub-agents, and the runs it started. `Esc` goes back.

## What the numbers mean

- **Work tokens** = input + output + cache writes. Cache reads are left out of the headline. In agent sessions they're usually over 90% of raw token volume and would drown out the real work.
- **Attribution:** tokens go to the project folder each response was made in. A session that `cd`s into another project is split correctly.
- **Counted once:**
  - Streamed copies of one response are merged.
  - History copied into a resumed session isn't counted again.
  - A rewritten log never makes totals go down.

## What the token page keeps

- tokens per local hour for the last 5 weeks (24 numbers a day)
- per session, for the last 31 days (at most 3,000 sessions): totals, tool calls by kind, context size, the busiest minute, and for sessions of the last week a timeline of at most 48 slots (1-minute slots that merge in pairs as the session grows)
- about 160 bytes a session plus 16 per timeline slot: 30 days of heavy use is about 0.5 MB

The page is built by the reader thread when it publishes (every 2 s while agents write, every 30 s otherwise) and drawn only on the data tick or a key: it adds no frames.

## Cost estimates (off by default)

Press `$` (or set `cost = true` under `[tokens]`) to show `≈$`.
- These are **API-equivalent estimates** from a price table built into rootop. Subscription plans don't pay them.
- Models missing from the table show `—` instead of a guess.

## Settings

```toml
# ~/.config/rootop/config.toml
[tokens]
enabled = true   # false: don't read agent logs at all
cost = false     # true: start with ≈$ estimates shown
```

`ROOTOP_TOKENS=0` turns the reader off for one run.

## Privacy and cost

- **What's read:** only token counters, model names, working folders, timestamps and ids. Message text is never stored or logged.
- **What's read for the token page:** the same lines as before. On top of the counters it keeps tool names (counted by kind, never their inputs) and each response's prompt size (the context).
- **The cache:** `~/.cache/rootop/tokens-v3.json` (readable only by you). It holds numbers, project and model names, session ids and log file paths, and is safe to delete; rootop rebuilds it. The first start after an upgrade reads the logs once more for the hourly and per-session detail; days older than the logs still reach come over from the previous cache (`tokens.json`, which older builds keep using).
- **The first run** reads the existing logs in the background, capped at about 15% of one core. After that, rootop reads only the bytes appended since last time.
- **History:** Claude Code deletes transcripts after 30 days by default (`cleanupPeriodDays` in its settings). Once read, rootop keeps the daily totals, so its history can reach further back than the logs.
