# AI token usage

rootop shows how many AI tokens each project used, read from your coding agents' own local logs. Nothing is sent anywhere, and nothing needs setting up: if an agent's logs exist, they're read.

| Agent | Logs read |
|---|---|
| Claude Code (CLI and the desktop app's Code tab) | `~/.claude/projects/**/*.jsonl` |
| Codex CLI | `~/.codex/sessions/**/rollout-*.jsonl`, `~/.codex/archived_sessions/` |
| Gemini CLI | `~/.gemini/tmp/<project hash>/chats/*.json` |
| ChatGPT work chats (the ChatGPT app) | the same Codex logs: the app runs its work chats through a bundled Codex, and each log's first line names the app, so they count as "chatgpt" |

Cursor keeps no token data on your machine, so it isn't covered. Nor do plain (non-work) ChatGPT chats.

Codex logs (work chats included) mark each turn's start and end, so a Codex or ChatGPT session shows working while a turn runs and "your turn" once it ends, the way Claude Code sessions do.

## Where it shows

- **Ops (1):** an `AI tok · 7d` column with today's tokens and a 7-day sparkline. The number is amber while tokens are flowing. Expand a project (`⏎`) to see:
  - each agent session's tokens today and its live rate
  - the split by agent and model, for example `opus 80% sonnet 15% codex gpt-5 5%`
- **Machine (2):** an `AI` line with today's total, the week, the model split and the live rate. `⏎` opens the token page.
- **Tokens (6):** the whole picture, for today, the last 7 days or the last 30 (`←` `→`):
  - **the agent lab** (terminals with graphics: Ghostty, kitty, WezTerm): a band across the top, a token refinery where each live agent session is a scientist at a bench. Claude is a marigold, Codex a Venus flytrap, Gemini a star-cap mushroom, a ChatGPT work chat a sundew at a scribe's lectern (writing gold lines on a long sheet, or dozing under a book), all in glasses.
    - **Working:** on its stool, lifting a little flask of gold and tipping it into the funnel at its vial's side (that session's tokens); gold climbs its riser to the ceiling main, runs through the main's glass windows and drops, a droplet at a time, into the big flask on the left (today's total), each one plopping into the gold.
    - **Waiting on you:** holding up an amber `!` card.
    - **The context gauge:** a brass gauge on each bench shows how full that session's context window is (violet, amber past 60%, red past 85%), puffing smoke as it nears full; an engraved plate under it counts its compactions in Roman numerals, the metal getting worse as they add up (I gold, II silver, III bronze, then tarnished green).
    - **Done with its turn:** off its stool juggling flasks, throwing a paper plane, or solving a Rubik's cube (studying it, then solving it in bursts at superspeed, then tossing it up with a sparkle), and asleep after 5 minutes. Its lamp goes off, so an idle worker stands out.
    - The week's seven vials sit on a shelf beside the flask. Under each bench: the session, its rate or how long it has waited or idled, and its project.
  - **headline:** work tokens, total tokens (cache reads included, the number tokscale shows), their `≈$` value at API list prices, and responses
  - **split bar:** output, input and cache writes, to an eighth of a cell. Beside it, the cache meter: the share of input served from the cache and what that saved
  - **the day line:**
    - **today:** how far along today is against yesterday and against your usual day (the median of your last 30 active days), as `72% of yesterday 2.4M ≈$14`. A share past 100% turns honey.
    - **today's rank** among the days rootop remembers (`28th best of 131 days`, or `your best day yet`), and your streak (`✿ 42 days in a row`)
    - **7 and 30 days:** the window against the one before it, the days with work, and the streak
  - **the honey jar** (today), under the TODAY label: a glass jar with a ridged screw lid, narrower than the jar, on a glass neck.
    - **Half full is a usual day.** The jar holds twice your usual day; it grows only when today or yesterday went past that.
    - **A leaf line** across the glass, like a measuring jug's mark, shows where your usual day reaches, so you read the honey against it (the same line runs through the week's jars). The day line names it in the same colour.
    - **A pink lid** means today is your best day yet.
  - **NOW:** each working session's burn rate over the last 10 minutes and how full its context window is (amber past 60%, red past 85%), plus waiting / your turn and compactions
  - **PROJECTS, AGENTS, MODELS:** where the window's tokens went, each with its `≈$` value
  - **WHEN:** a heatmap of tokens by hour of day over the last weeks (today at the bottom, `▲` is now). Beside it:
    - **today:** the week as seven little jars on a shelf, all filled against the same brim (half full is a usual day), with your usual day as a leaf line through every jar at the same height. Today's tokens sit over its jar, and the week's biggest day over its own. Above: the week's total, `≈$`, and the usual day. Today's glass is brighter, and the best day remembered has a pink lid.
    - **7 days:** tokens per day over 30 days.
    - **30 days:** the year as a garden plot, a square per day. Days grow seed → sprout → leaf → lush by how they rank among your active days, the top 5% bloom pink, and today is honey. Under it: your streak, the days grown, and your best day.
  - **at midnight:**
    - yesterday's jar is sealed, the shelf slides one jar left, and today's jar starts empty;
    - for 5 minutes (or until a key) the day line reads yesterday back once: its tokens, `≈$`, rank and what the cache saved. Only in those first 5 minutes after midnight: opening the page later in the morning shows today.
  - **SESSIONS:** the heaviest sessions of the window: project, model, when last active, span, work tokens, cache share, the busiest minute, `≈ value`, and `↳ runs` it started (the same link as the garden's silk threads)
  - `↑` `↓` select a session and `⏎` opens it: tokens and context over time (a drop is a compaction), the cache share over time, tool calls by kind (read, edit, run, web, agents, other), the share of tokens spent in sub-agents, and the runs it started. `Esc` goes back.
  - **Pictures and motion:**
    - In Ghostty, kitty and WezTerm the jars are pixel art at the garden's resolution (2×4 pixels a cell), sent like the Disk view's tree. Elsewhere, and in 256 colours, they are text cells: a lid, glass, honey in eighth-blocks, and the usual mark beside the glass.
    - In HD (the default look in graphics terminals with big cells), the page is an alchemy bench in the Sky Garden's style: today is a corked flask of gold (a usual day fills the round bulb, bigger days climb the neck) and the week is a rack of corked vials. Same cells, same scale, same usual line.
    - After each update the numbers, bars and honey glide to their new values, then the page is still again. Calm mode (`z`) shows them as they are.

## What the numbers mean

- **Work tokens** = input + output + cache writes. Cache reads are left out of the headline. In agent sessions they're usually over 90% of raw token volume and would drown out the real work.
- **Attribution:** tokens go to the project folder each response was made in. A session that `cd`s into another project is split correctly.
- **Finished turns** (for the Rootworks): a Claude Code or Codex turn that ran 20 seconds or more and ended by itself counts once for its project, for the day. Stopped turns, quick answers and sub-agents' own turns don't count. Gemini's logs don't say when a turn ends.
- **Counted once:**
  - Streamed copies of one response are merged.
  - History copied into a resumed session isn't counted again.
  - A rewritten log never makes totals go down.

## What the token page keeps

- tokens per local hour for the last 5 weeks (24 numbers a day)
- per session, for the last 31 days (at most 3,000 sessions): totals, tool calls by kind, context size, the busiest minute, and for sessions of the last week a timeline of at most 48 slots (1-minute slots that merge in pairs as the session grows)
- about 160 bytes a session plus 16 per timeline slot: 30 days of heavy use is about 0.5 MB

The page is built by the reader thread when it publishes (every 2 s while agents write, every 30 s otherwise) and drawn only on the data tick or a key: it adds no frames.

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

- **What's read:** only token counters, model names, working folders, timestamps and ids. Message text is never stored or logged.
- **What's read for the token page:** the same lines as before. On top of the counters it keeps tool names (counted by kind, never their inputs) and each response's prompt size (the context).
- **What's read for the Rootworks board (view 8):** for sessions written in the last hour only, a few short lines from the head and tail of the session's own log: its title (or first prompt), the tool call it waits on (`run cargo test`, `edit board.rs`), its git branch, the first line of its last message, and whether its last turn hit an API error or a rate limit. Each is one line of at most 96 characters, held in memory while the session is on the board and never written to the cache or anywhere else. A log is re-read only when it grows, at most every 2 seconds, from its last 192 KB (about 2 ms for ten sessions). A title the tail lacks is looked for once from the start of the log, up to the first typed prompt (at most 1 MB). Codex threads go by the names Codex keeps in `~/.codex/session_index.jsonl`, read again only when it changes; a Gemini chat by its first prompt. A session with no title at all is called by its project and agent ("web-app Codex 2"), its ◆id in its card.
- **The cache:** `~/.cache/rootop/tokens-v3.json` (readable only by you). It holds numbers, project and model names, session ids and log file paths, and is safe to delete; rootop rebuilds it. The first start after an upgrade reads the logs once more for the hourly and per-session detail; days older than the logs still reach come over from the previous cache (`tokens.json`, which older builds keep using).
- **The first run** reads the existing logs in the background, capped at about 15% of one core. After that, rootop reads only the bytes appended since last time.
- **History:** Claude Code deletes transcripts after 30 days by default (`cleanupPeriodDays` in its settings). Once read, rootop keeps the daily totals, so its history can reach further back than the logs.
