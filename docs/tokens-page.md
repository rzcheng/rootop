# The Tokens page (view 6)

One page for where your AI tokens go, over today, the last 7 days or the last 30. What the numbers mean, the prices and the settings are in [tokens.md](tokens.md).

The code is `src/ui/tokens_view.rs` for the page and `src/ui/lab/` for the agent lab.

| Key | Does |
|---|---|
| `←` `→` (or `h` `l`) | today, 7 days, 30 days |
| `↑` `↓` | pick a session |
| `⏎` | open the picked session |
| `Esc` | go back |
| `$` | show or hide `≈$` |

## From top to bottom

**Headline.** Work tokens, total tokens (cache reads included), their `≈$` value and the number of responses.

**Split bar.** Output, input and cache writes. Beside it, the cache meter: the share of input served from the cache, and what that saved.

**The day line.**

- Today: how far along you are against yesterday and against your usual day, such as `72% of yesterday 2.4M ≈$14`. Then today's rank among the days rootop remembers, and your streak.
- 7 and 30 days: the window against the one before it, the days with work, and the streak.

Your **usual day** is the median of your last 30 active days.

**NOW.** One row per working session: its tokens per minute, how full its context is (amber past 60%, red past 85%), whether it waits on you, and how often it was compacted. A row keeps its place unless another session burns twice as fast.

**PROJECTS, AGENTS, MODELS.** Where the window's tokens went.

**WHEN.** A heatmap by hour of day, with today at the bottom and `▲` at the current hour. Beside it:

| Window | Shows |
|---|---|
| today | the week as seven jars, all on one scale |
| 7 days | tokens per day for 30 days |
| 30 days | a year of days as a garden plot: seed, sprout, leaf, lush, and in bloom for the top 5% |

**SESSIONS.** The heaviest sessions of the window: project, model, when last active, tokens, cache share, busiest minute, value, and how many runs each started. Opening one shows its tokens, context and cache share over time (a drop in context is a compaction), its tool calls by kind, the share spent in sub-agents and the runs it started.

The layout depends on the window's size alone, never on the data, so nothing shifts as numbers change. A full-screen window adds TOOLS and turns the three lists into tables.

## Jars and flasks

Today is a jar of honey, and the week is seven small ones.

- **Half full is a usual day.** The jar holds twice that, and grows only on a bigger day.
- **The leaf-green line** across the glass is your usual day.
- **A pink lid** marks your best day yet.

In HD the jars are alchemy glass: a round-bottomed flask for today and a rack of corked vials for the week, on the same scale. In terminals without graphics they are drawn with text.

At midnight yesterday's jar is sealed, the shelf slides one place left, and the day line sums up yesterday for 5 minutes or until a key.

## The agent lab

In graphics terminals with at least 28 rows and 40 columns for the page, a band across the top shows a token refinery. Each live session is a scientist at a bench, and all of them fill today's flask on the left.

| Agent | Scientist |
|---|---|
| Claude Code | a marigold |
| Codex | a Venus flytrap |
| Gemini | a star-cap mushroom |
| ChatGPT work chat | a sundew, writing at a lectern |

| The session is | The scientist |
|---|---|
| working | pours gold into the funnel. The gold runs through the ceiling pipe and drops into the flask |
| waiting on you | holds up an amber `!` card |
| done with its turn | juggles, throws a paper plane or solves a Rubik's cube |
| quiet for over 5 minutes | sleeps |

The sundew has one pastime: it dozes under an open book.

- **The gauge on each bench** is how full the session's context is: violet, amber from 60%, red from 85%, with smoke from 75%.
- **The plate under it** counts compactions in Roman numerals. Its metal gets worse as they add up: gold, silver, bronze, then tarnished.
- **Under each bench** are the session, its rate or how long it has waited, and its project.
- Sessions that don't fit are counted as "+N more".

## Cost

- The page is put together by the reader thread when it publishes: every 2 seconds while agents write, otherwise every 30.
- It is drawn on a data tick or a key. After new data, numbers and bars glide to their new values for about a second.
- The lab draws 8 frames a second while anyone is at a bench, and only what moves.
- Calm mode draws none of these extra frames.
