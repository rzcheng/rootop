# The Works (view 8)

The Works, or Rootworks, answers one question: which agent needs me, and what is each one doing?

It shows every agent session that is live or was seen in the last hour. In a graphics terminal it is a picture: a cutaway under the garden, with each agent in the room of what it does. From 120x38 it has everything; [a small window](#small-windows), down to 80x14 or a tall pane of 40x33, has the rooms and little else. Any other terminal gets [the board](#the-board), which says the same in text.

The code is `src/ui/works/` (who is here, the list, the board, keys) and `src/ui/lab/rw_*.rs` (the picture). What it reads from the agents' logs is in [tokens.md](tokens.md#privacy-and-cost).

## Design rules

- **Waiting on you is the only loud thing.** In the rooms, warm colour and blinking are kept for agents that wait. Lamps, brass, bees and kilns use cooler tones, so one amber bell is seen from across the room. The agents keep their own colours.
- **Rooms first, always in the same places.** The layout depends on the window alone, never on who is here. You learn once where the press is.
- **Nothing you look at is re-sorted.** Newcomers join the end; nobody changes place because someone else did.
- **Fresh data wins over any animation.** A playful scene ends in the frame its agent has work to do.
- **No guessing.** A field an agent's log doesn't report says "needs data".

## What the states mean

| State | When |
|---|---|
| asking | a tool call waits for your approval, or the agent asked a question |
| done | it finished its turn; the next move is yours |
| working | a turn is running |
| idle | no turn running |
| napping | idle, and quiet for 20 minutes (`NAP_S`) |
| stalled | working, but no output for 5 minutes (`STALL_S`) |
| crashed, rate-limited | its last turn ended that way |

A session leaves an hour after it was last seen (`PRESENT_S`), unless it is working or waiting.

The last two rows are problems, drawn grey and still so that they don't compete with the porch. An agent whose sub-agent is running never counts as stalled.

## The top line

Four groups, from the left:

1. **Who needs you:** how many, the oldest wait, how many of them ask. With no one waiting it says so.
2. **How the rest are:** working, quiet (stalled), crashed, limited, idle.
3. **The projects** by colour, each with its agents and how many of those wait. A click on one, or `f`, lights only that project.
4. **Today:** turns finished, ≈$ spent, and ≈$ per hour (the last 60 minutes, at today's price per token).

A narrow window drops the least useful first. Who needs you always stays.

## The sky

Each project floats over the rooms as an island: every one with an agent here or a turn finished today. `i` turns the islands into the plain Sky Garden and back, and rootop remembers which you had (`~/.cache/rootop/sky`).

- **It grows with the day's work.** The first finished turns bring flowers, a tree and a tent, then a house, a garden and a landmark of the project's own, such as a windmill. From 35 there is a second: a lighthouse, a clock tower or a tree house. Midnight clears it.
- **A finished turn comes home** as a parcel under a balloon that rises from the meadow, with the task's name under it. The parcels on the grass go into the next thing that is built.
- **Its sign** has the name, ≈$ today, who is at work there and the turns finished. If someone there waits on you it says so instead, in amber. Short of room, it keeps the name and who waits.
- **Amber lanterns** at its rim are agents waiting on you, one each, three at most. A small raincloud is a crash. The small figures on the grass are its agents at work.
- **A click** on an island or its sign picks whoever has waited longest there, or else its first agent. `f` lets the other islands step back, as it does with their workers.

Places go by the window and the number of projects, never by who is busy. Projects without room are counted ("+2 more"), never one that waits on you while one that doesn't has a place. The islands need 12 rows of sky, about 120x42; under that the garden's own sky shows.

## The rooms

| Room | Who is there |
|---|---|
| bell porch | agents waiting on you |
| periscope | web searches and fetches |
| study | reading and thinking |
| press | writing and editing files |
| engine | running commands |
| hive | running sub-agents |
| workshop | other work |
| hot spring | idle |
| dorm | napping |

How many rooms fit:

| Window | Layout |
|---|---|
| 200 columns or more | two floors, all nine rooms (five over four) |
| narrower, and tall enough to leave 12 rows of sky (about 50 rows) | three floors, all nine rooms |
| otherwise | two floors, seven rooms: no hive, no dorm, their agents share a room |

Every room keeps its height. Extra rows go to the garden and extra columns go to the rooms. A resize that keeps the same rooms moves nobody to another seat.

Each room is staged in small groups, at two heights or more, with people facing each other across their work. Each seat has one action of its own, and its loop's period varies a little, so no two agents move in step. Props never cover a face.

A worker's crown says which tool it is: a marigold for Claude, a flytrap for Codex, a mushroom for Gemini, a sundew for ChatGPT. Its scarf has its project's colour. What it wears (glasses, a pencil, headphones, freckles) comes from its session's id, so it looks the same every time; its size never varies (`look_by` in `rw_folk.rs`), and nothing it wears is ever over its eyes.

Everyone breathes, blinks and glances about, and works as hard as its tokens per minute: a fast one hammers the keys, a slow one stops to think. One that finishes its turn throws up a handful of paper stars. Stalled agents doze at their station, with a cobweb after ten minutes. A rate-limited one turns over an empty cup. One that compacts its context squeezes a pile of papers into a book. With little context left, the crown wilts.

### The porch

The porch is a line you can count.

- Waiters stand in ticket order, number 1 on the left: those asking first, then finished turns, the oldest first within each.
- The front row and the bench behind it take turns. The bench's faces sit in the gaps between the front row's heads.
- An agent that asks rings a hand bell. An agent that is done holds up a letter.
- A long wait shows: a cup beside the agent for every three minutes (four at most), a lean after five, a seat after ten.
- Those past the numbered places wait by the hatch, and "+N" says how many.
- Over the porch hangs the one lit sign of the view: "N need you · oldest 4m". It counts everyone waiting, drawn or not. Its glass takes the colour of the oldest wait, its light falls on the wood round it, and it is in front of everything, so no raised letter covers it (the row on the bench holds its letters just under it). With no one waiting it is a dark board that says "all clear".
- Each ticket number is cut out of a small lit plate: the front row's on the floor beam at its feet, the back row's on its owner.
- Once answered, an agent leaves with a green check over its head.

### The list

A notice board hangs in the sky on two ropes, with a plank per session: its project's colour, its ticket number or lamp, the task, what it asks or is at, for how long, and its context as a small vial. Those waiting come first, then those in trouble, the working and the idle, each kind by project. The planks of those who wait are lit by the lantern under the board.

The board is as tall as it needs to be, up to two fifths of the sky (18 rows at most). Its last line, "+N more", or `o`, opens the whole list over the rooms.

### Signs and name tags

- **A name board** hangs under each room's ceiling, in the room's own colour, clear of the ladders, pipes and high seats. It has the head count, and a pip for each agent there in its project's colour. Where the number doesn't fit between two pipes, the pips say it alone.
- **A name tag** says what a worker is on, in two to four words cut from the session's title, with its project's colour along the edge. The picked one's, and those of agents waiting on you, are on paper. There is none for sessions with no title, unless picked.
  - A tag goes over the head if it can, else on the floor beam under the feet or beside the worker. It never covers another tag, a sign, a ticket or a face.
  - A tag below or beside its worker is always nearer that head than any other on the floor. None hangs over someone else's head, unless theirs is below or beside them. If no place is left that fits, there is no tag (the picked one always has its own).
  - A name may lose its first word if that is a plain one ("Write ablation table" becomes "Ablation table"), never more. Where there is no room for everyone, the least useful goes first: a sleeper's, then an idle one's, never the picked one's. The porch's line is named whole or not at all, which in practice is while one or two wait: everyone there has a number.
  - Places are worked out again only when someone settles or leaves, and a tag that can stay does. One that moves, or makes way for someone walking by, fades in 0.22 s.

A session with no title is called by its project and agent, such as "web-app Codex 2".

### The card

Pick someone and their card opens in the sky, so it hides no room. It answers "do I go there now": the task, project, branch and model; since when it waits and what it asks, in full; its last message; its tool calls so far; its context, its ≈$ and how long it has run; the turns its project finished today. What an agent's log doesn't report is left out.

`y` copies the command that resumes the session, such as `claude --resume ID`. rootop asks the terminal to do that (OSC 52) and runs nothing itself; a terminal that doesn't allow it ignores it. The footer says which project's folder to run it in. A ChatGPT work chat has no such command.

### While you were away

After 5 minutes without a key or a click, the next one brings a short note: who asks you now, who finished, crashed or started since, what was spent, and who to go to first. It goes after 16 seconds or at `Esc`, and doesn't come if nothing changed. It is kept in memory only.

### Walking

An agent whose work changes room walks there, along the floors and up the ladders. It leaves at once when the change is clear. Otherwise it moves at most every 12 seconds, toward the room it used most in the last 30. New agents climb down the hatch with a bundle on a stick and wave; finished ones wave and climb out.

### Idle neighbours

Two idle agents seated side by side sometimes do something together: a chat, a drink, a tossed berry, a splashing match, a firefly in a jar (`rw_duo.rs`). Each scene takes 8 to 9 seconds. There is one per room and two in the whole view at a time, with 4 to 12 seconds of rest after each.

Only agents with nothing to do take part. When either one is called away, the scene ends in that frame and the props fade within 0.35 seconds. [motion.md](motion.md#scenes-that-can-be-cut-short) has the rules.

## The machine in the picture

A vaulted cellar runs the length of the house, under the rooms. From the left:

| Part | Shows |
|---|---|
| cistern | swap |
| kilns | one per CPU core. The fire stands in its window as high as the core's load: the top is 100%, the pale stones at the sides are 50%. It goes from violet embers to rose to coral with a white heart, and comes out of the chimney when the core is flat out. A performance core's kiln is a broad bottle of red clay, an efficiency core's a slim one under a green glaze. Where a machine has more cores than there is room for, 2, 4 or more neighbours share a kiln that burns with their mean |
| crystals | the GPU |
| rack of 24 vials | today's tokens, one vial an hour. Each is as full as its hour was busy, in layers of the projects' own colours. A scratch on the glass is what that hour usually has |
| round flask | the whole day, against the busiest day of the last month, in the same layers. The tick on the glass is a usual day |

In the rooms and the soil above:

| Part | Shows |
|---|---|
| memory vein | memory in use, by kind |
| network pipes in the periscope room | bytes per second in and out: the physical interfaces on macOS, everything but loopback on Linux |
| flywheel in the engine room | turns faster with the CPU; its hub shows the GPU |

The strain level (see [garden.md](garden.md#the-weather-is-the-cpu)) reaches the rooms too: a red underglow from below as it rises, then cracks and embers through the soil when the garden is on fire. The islands turn ember red with the sky, never amber: that stays with those who wait.

## Light

Every room has a dim light of its own colour, and lamps that brighten as someone comes near. By day the rooms are evenly lit; as it gets dark the lamps over occupied seats carry the light, and it falls on the workers too. The sky finds its way in through cracks in the turf, blue by moonlight and pale by day.

## Small life

A few creatures live in the hill without being anyone's agent. Each does one small thing, then rests for a long while: a cat on its cushion, a mouse that carries sheets home from the press, ants on a beam, a spider, a moth at a lamp, fireflies in the dorm after dark, and a mole out on the grass.

Some of it means something. The cat wakes and looks over when a turn finishes or someone crashes. The ants hurry when the network is busy. Snow, petals, thistledown or leaves come down the hatch with the season.

They are always drawn behind the agents.

## The ground

The soil is layered: turf that carries on from the garden's grass, dark humus with hair roots, loam, then stony subsoil. The turf takes the colour of the grass above it, so dawn, dusk, night and fire come down with it. The garden's ground line sets where the soil starts, so the two pictures meet at any window height.

In HD, the rooms and soil are still drawn on the standard grid. They then get a finish at the finer one: lit edges, contact shadows and a faint grain, so they match the HD garden above.

## Small windows

Under 120x38 the rooms are kept and the rest makes way (`src/ui/lab/rw_snug.rs`). As a window shrinks, these go, in this order: the islands, the list in the sky and the picked one's big card, the garden, the still, the memory vein, the kilns with the rest of the machine. Only then do rooms go, the least missed first: the dorm, the hive, the periscope, the press, the engine and the study. Their agents share a room that is left. The porch is always top left.

| Terminal | What shows |
|---|---|
| 80x24 | 6 rooms on two floors |
| 100x30 | 6 wider rooms, the memory vein and the kilns |
| 60x50 | 8 rooms on four floors, a strip of sky, the memory vein and the kilns |
| 120x20 | 4 rooms on one floor, the kilns and the still |
| 80x14, 51x24, 40x33 | 3 rooms: the porch, the workshop and the hot spring. The smallest pictures |
| smaller, or without graphics | text |

- **The list** is one plank at the top right: how many are in no room ("+11 more"; a small window has fewer seats) and `o`, which opens the whole list. Where that is longer than the window, it turns its pages with the picked one. A window with some sky and 84 columns has the list beside the tree.
- **The card** of the picked one is four or five rows, hung where it hides the fewest faces, and never its own agent.
- **`?`** has two columns, or one, and leaves out the keys for fun first. All keys work but `i`, as there are no islands.
- **The text page** has a line per agent, as many as there is height for, then "+N more"; `↑` `↓` bring up the others.

## The board

Terminals without graphics get the board:

- **The ticket rail:** everyone waiting on you, in the porch's order. Each ticket has a number, a glyph (`?` asks, `✉` done, `✗` crashed), the name, the project, the ask and its age. The age goes from amber to orange at 5 minutes and red at 10.
- **The cabinet:** a drawer per agent, grouped by project, in the order they first came. Each has a lamp for its state and a vial of context (yellow from 75%, red from 90%).

Drawers take one line from about 120x38 and two from about 180x52. Smaller windows get the same answers as plain text (`src/ui/works/text.rs`), and so do graphics terminals too small for any rooms.

## Keys

| Key | Does |
|---|---|
| `n` | the next who needs you: those who ask first, the longest wait first |
| `1`–`9` | pick a ticket |
| arrows | in the picture, go to whoever stands there; the first press picks whoever has waited longest. On the board, `↑` `↓` step through the drawers |
| `Tab`, `Shift-Tab` | in the picture, down and up the list while someone is picked; otherwise the next or previous view |
| click | pick a worker, its name, its line or its drawer |
| `o` | open or close the whole list |
| `y` | copy the command that resumes the picked session |
| `⏎`, or a second click | zoom in on the picked agent: [its own page](#an-agents-own-page) |
| `/` | find: type part of a task, a project, an agent or a branch. Who matches stays lit, the rest dims; `↑` `↓` choose, `⏎` goes there |
| `s` | put the picked one off, if it waits on you: 15 minutes, again an hour, again not at all. It leaves the porch and the count, sits in the spring with a cup, and comes back by itself, or at once if something new comes of it |
| `w` | light only those who need you |
| `f` | light one project after another; after the last one, all. `n` keeps to the lit one |
| `i` | the sky: an island for each project, or the plain garden |
| `t` | a tour: the light goes from one to the next every 7 seconds, those who need you first. It waits 45 seconds after anything you press |
| `h` | hide the words, and bring them back. The top line stays |
| `c`, `C` | save the scene without its words: a picture (PNG), a short film (GIF) |
| `,` `.` | turn the sky back or on an hour; it goes back by itself |
| `b`, space, `e`, `d` | for fun: ring the porch's bell, pat the picked one, blow the engine's whistle, drop a duck in the spring |
| `?` | all of these, on a board |
| `Esc` | let go |

The digits pick tickets here, so use `Tab` to leave the view.

The mouse also works on the scene itself. Rest the pointer on a thing, and a small board says what is behind it; a click keeps the board up:

| Point at | Says |
|---|---|
| a kiln | that core's load (or which cores share it, and their mean), and the busiest processes over all cores (rootop doesn't know which core a process is on) |
| a vial of the still | that hour's tokens, and which projects spent them |
| the flask | today's tokens by project |
| the memory vein, the cistern, the crystals | memory and its largest users, swap, the GPU |
| a room's name | who is in it, and for how long |

A click on a kiln also throws a log in. A click on the bell, the boiler or the spring does what its key does, and one on a lamp puts that room's lights out for a few seconds.

None of this touches the machine or an agent. Snoozes are kept in memory and end with rootop; the count in the terminal's title still has them. Pictures go to your Pictures folder, or to `ROOTOP_PICTURES`, and hold no words.

## An agent's own page

`⏎` zooms from the Works into the den of the picked agent. The room is its kind's (Claude, Codex, Gemini and ChatGPT each have their own), the textiles are in its project's colour, the window shows the sky of the hour, and the light tells its state: warm only while it waits for you, cool and bright at work, moonlit asleep, cold after a crash or at a limit. The agent sits at its desk and acts out what it does.

- **Now** (upper right): what it asks of you, in full, with the answers it offers; or what it is on, how long, what you asked of it, and whether it gets anywhere (its steps and changed files of the last 5 minutes).
- **The tapestry** (top): the last 10 to 90 minutes, a lane each for reads, edits, runs, web and helpers. A cream thread is a prompt of yours, a red end a step that failed, unlit cloth a time it waited for you.
- **What it did:** every step, the newest first. `j` `k` or the wheel go through it, and the needle on the tapestry follows.
- **To do:** its own list, where it keeps one.
- **Along the front:** how full its context is and with what, its plan's limits (Codex) and its cost; the files it changed; the processes it started on this Mac ([only Claude Code marks them by default](agent-attribution.md)); its helpers; and who else is on its project.

| Key | Does |
|---|---|
| `Esc`, `⏎` | back to the Works |
| `←` `→` | the agent before or after it, in the list's order |
| `n` | the next who needs you |
| `1`–`9` | that ticket's agent |
| `j` `k`, `↑` `↓`, `PgUp` `PgDn`, the wheel | through what it did |
| `y` | copy the command that resumes it |
| `t` | its details on the Tokens page |

Where an agent's log doesn't hold something, the page says "not reported". Without graphics, or under about 120x38, the page is the same words on plain grounds.

## Nobody shows up

The Works lists the agents whose logs were written in the last hour, read from where each agent keeps them ([the folders](tokens.md)). With nobody there, the list's first line says why:

- **"reading the agents' logs…":** rootop has just started. The newest logs are read first, so this passes in a moment.
- **"no agent logs found":** none of those folders exist. If Claude Code keeps its files elsewhere, start rootop with `CLAUDE_CONFIG_DIR` set as it is for Claude Code, and the same for Codex with `CODEX_HOME`. A variable set only in another shell or for one app doesn't reach rootop.
- **"no agents running":** logs were found, but none was written in the last hour.

Only coding agents keep logs on your machine: Claude Code, in the terminal or in the Claude app's Code tab, Codex, Gemini CLI, and the ChatGPT app's work chats. Ordinary chats in the Claude or ChatGPT apps are kept on their servers, so they never show here.

## How it stays affordable

This is the most expensive view: see [what it costs](how-it-works.md#what-it-costs).

- What never moves (soil, walls, furniture) is painted once per layout and kept.
- Each room's light is kept too, and worked out again only when something it comes from changes.
- A frame restores only what the last frame drew over, then draws what moves.
- Only the cells that changed go to the terminal, as a few small images over the first (`Kitty::patched` in `src/ui/kitty.rs`). A change too faint to see waits for a full pass, at most 48 frames away.
- Calm mode is one still picture. It is drawn again only when what it shows changes, and then nobody else moves: everyone keeps the pose of the same moment. Those at work change rooms at most every 10 seconds, all at once. Who starts to wait, finishes, comes or goes shows at once.

`tools/worksrun.py` measures a running rootop from the terminal's side: CPU, frames, bytes and key response. It runs on macOS only. The `works_bench` test times a frame. [CONTRIBUTING.md](../CONTRIBUTING.md#see-a-frame-without-a-terminal) has the variables that fix the demo's clock, its crowd and its waiters.
