# What rootop reads

Everything is read straight from the system, with no subprocesses and no root. The platform code is `src/sys/` and `src/disk/`, each with a `macos.rs` and a `linux.rs` that offer the same functions. Sampling and grouping is `src/collect.rs`.

## Sources

| Data | macOS | Linux |
|---|---|---|
| list of processes | `proc_listallpids` | `/proc` |
| CPU time, memory, disk bytes per process | `proc_pid_rusage`, one call for all three | `/proc/<pid>/stat` and `io` |
| working folder, program, start time | `proc_pidinfo`, `proc_pidpath` | `/proc/<pid>/cwd`, `exe`, `stat` |
| arguments and agent tag | `sysctl(KERN_PROCARGS2)` | `/proc/<pid>/cmdline`, `environ` |
| threads (Ops view only) | `proc_pidinfo(PROC_PIDTASKINFO)` | `/proc/<pid>/stat` |
| CPU per core | Mach | `/proc/stat` |
| memory and swap | Mach, `vm.swapusage` | `/proc/meminfo`, `/proc/vmstat` |
| memory pressure | `kern.memorystatus_vm_pressure_level` | `/proc/pressure/memory`, or the memory still available on older kernels |
| GPU use | IOKit's `IOAccelerator` | `gpu_busy_percent` in sysfs, where the driver has it |
| thermal state | the system's thermal pressure notification | growth of the CPU's throttle counters, where they exist |
| network | `getifaddrs`, physical interfaces | `/proc/net/dev`, all but loopback |
| AI tokens | the agents' own logs: [tokens.md](tokens.md) | the same |

A process's folder, program, arguments and agent tag are read once, then cached by its pid and start time. A reused pid never inherits old data.

## Where the platforms differ

- **Process memory:** on macOS it is the footprint, the number Activity Monitor shows. On Linux it is the resident set.
- **Performance and efficiency cores** are told apart on Apple Silicon, on hybrid Intel parts and on ARM Linux boards with two sizes of core, by asking the system which core is which. They carry the names macOS gives them. Elsewhere all cores are one kind, and nothing is said of kinds.
- **GPU:** on Linux, only drivers that report a busy percentage. Otherwise it says n/a.
- **Disk changes:** macOS tells rootop which folders changed. Linux folders are walked again, see below.
- **Other users' processes** are listed, but their folder and environment can't be read without root.

## How often

- The machine's own readings (CPU, memory, GPU, network) are taken 16 times a second. `--hz N`, or `+` and `-` while running, changes that from 60 a second to one in 10 seconds.
- GPU use and network rates are read at most four times a second.
- The list of processes and the progress files are read at most twice a second, whatever the rate (`FULL_EVERY` in `src/model.rs`). That scan is the expensive part.
- Readings less than 1.5 seconds apart are blended with the one before, so the digits stay steady at any rate.
- Calm mode reads at most once a second.
- All of this, and the free disk space, is read on a thread of its own (`src/sampler.rs`). The loop that draws waits at most 2 ms for a reading and then goes on, so a call the system holds up delays the numbers, never the picture or a key. The first frame is drawn after 0.3 seconds even with no reading yet.

CPU per process is CPU time over wall time, so 100% is one full core.

## Who a process belongs to

1. **A project**, if its working folder or program is inside a project root. The roots are `~/code`, `~/projects`, `~/src` and `~/dev` unless `roots` in the config says otherwise. The program's path catches workers that run from a project's `.venv`.
2. **The project of the agent that started it**, if it runs outside every root but carries an [agent tag](agent-attribution.md).
3. **Other**, grouped by app.

A `claude` process counts under the project it works in, and shows in Ops as an `agents ×N` row. One that works outside every root is grouped as `scratch`.

## Disk sizes

The Disk view knows how big your folders are without scanning them each time. The code is `src/disk/mod.rs`.

**Sizes are space really used.** A sparse file, such as a virtual disk, counts for the blocks it occupies and not for the size it claims.

1. **One scan of your home folder**, in the background at low priority. It works in short slices and sleeps between them, at about 15% of one core. Sizes fill in as it goes.
2. **The result is kept** in `~/.cache/rootop/`: `disk.json` has folder sizes three levels deep, and `dirs.bin` has 12 bytes per folder. Their size follows the number of folders and doesn't grow over time.
3. **Then only changes are read.** On macOS, FSEvents names the folders that changed, and each costs one folder read. On Linux, each top-level folder is walked again every 30 minutes.
4. **Once a week, a full recheck** walks everything again at about 5% of one core, and replaces the sizes in one step at the end. Small errors can't add up for longer than that. If the total ever claims more than the disk can hold, the recheck runs within a day. A correction is not shown as growth. On macOS this is also what catches changes made while rootop was closed, unless the folder changes again first.

The upkeep has a hard budget: 0.3% of one core averaged over 10 minutes, or 1% while the Disk view is open. Past it, sizes update later instead. While the view is closed, changes are collected and read every 5 minutes. A folder whose read took N milliseconds is left alone for N seconds, so a browser cache that changes all day costs almost nothing.

Some folders are never entered: Mail, Messages, Photos, Safari, app containers and the Trash (`disk_skip` in the config replaces this list), and synced cloud folders. macOS protects most of them.

**Big recent files** (over 500 MB, changed in the last 7 days) come from a Spotlight query on macOS, which costs about 0.2 seconds. It runs again when something big appears, and otherwise every 30 minutes. On Linux they are noticed during the walks. Spotlight skips hidden folders, so growth in a `.venv` shows up in the folder sizes instead.

rootop never deletes anything.

## What is kept on disk

| File in `~/.cache/rootop/` | Holds |
|---|---|
| `disk.json`, `dirs.bin` | folder sizes, a day of free-space history |
| `tokens-v3.json` | token totals; see [tokens.md](tokens.md#privacy-and-cost). The [heirloom border](garden.md#the-heirloom-border) is worked out from these; nothing more is kept. Changing `roots` or deleting this file starts its count again from the logs that are left |

rootop also remembers which view you were in. Everything else (graphs, the timeline, the rewind) lives in memory and is gone when rootop closes.
