# Which agent started that process?

Coding agents (Claude Code, Codex, …) launch real work on your machine: training runs, builds, renders, servers. A system monitor can tell you a `python3` is using 600% CPU. rootop also tells you **which agent session started it**, without hooks, wrappers or root.

## Why the process tree doesn't work

The obvious approach is to walk up `ppid` from each process until you reach the agent. In practice the chain is broken more often than not:

- **Jobs are re-parented.** Anything started with `nohup`, `&` plus a shell exit, `setsid` or a terminal multiplexer ends up under `launchd` (macOS) or `init`/a subreaper (Linux) as soon as its parent exits.
- **Agents don't own their shells.** A desktop agent app often runs commands through a helper process, so a training job's parent chain is `zsh → app helper → app`, and the agent's own CLI process is not an ancestor at all.
- **PIDs are reused.** A walk over a snapshot can't tell whether pid 4242 is still the process it was when the job started.

## The approach: inherited environment

Agents export their identity to every command they run. Claude Code, for example, sets `CLAUDE_CODE_SESSION_ID`, `CLAUDE_PID` and `AI_AGENT`. Children inherit their parent's environment, so every process downstream of an agent command — however it was re-parented — still carries the session id.

rootop reads that environment **once per new process**:

| | source | cost |
|---|---|---|
| macOS | `sysctl(KERN_PROCARGS2)`: `argc`, exec path, `argv`, then the environment, in one buffer | one syscall |
| Linux | `/proc/<pid>/environ` (and `cmdline`) | one file read |

The result is cached on `(pid, process start time)`, so a reused pid never inherits a stale tag and steady-state cost is zero: only processes that appeared since the last tick are read.

The agent's own pid (`CLAUDE_PID`) links the tag back to the agent process, whose working directory says which project the session is in. A job started by an agent *outside* any project folder is still counted toward that agent's project.

## A subtlety: the environment is an exec-time snapshot

Both sources show the environment **as it was at `execve`**, not the live one. Agent tools typically start a shell and then `source` a setup script that exports the session variables. So:

- the wrapper shell itself shows **no** tag (it exported the variables after it started), and
- every process **it** launches carries the tag (they inherit the exported environment at their own `execve`).

That is exactly the split you want: the plumbing stays untagged, the jobs get tagged.

## Privacy

A process environment also holds tokens, emails and paths. The parser walks the entries and compares only key prefixes against an allowlist (`AI_AGENT`, the configured session and pid keys); every other entry is skipped without being copied, and a key must match exactly up to `=` (`FOO_SESSION_ID_OLD` does not match `FOO_SESSION_ID`). rootop makes no network calls.

## Other agents

Any agent that exports a per-session variable can be tracked:

```toml
# ~/.config/rootop/config.toml
[[agent]]
session = "MY_AGENT_SESSION_ID"
pid = "MY_AGENT_PID"      # optional
name = "my-agent"         # optional label
```

`AI_AGENT=<name>_<version>_…`, when present, names the agent.

## Limits

- Other users' processes: their environment isn't readable without root (same as `ps eww`), so they stay untagged.
- Commands that clear the environment (`env -i`, some `sudo` configurations) drop the tag.
- It is attribution, not security: a process can set or unset these variables itself.

The parser is in [`src/sys/mod.rs`](../src/sys/mod.rs) (`parse_env`), with tests for prefix collisions, custom markers, truncated buffers and both platforms' formats.
