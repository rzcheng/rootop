"""Measure a running rootop the way a graphics terminal sees it: CPU, frames, bytes, key response.
usage: python3 tools/worksrun.py COLS ROWS SECONDS [rootop args...]   (env passes through)

Runs rootop in a private pseudo-terminal, answers its startup probe (kitty graphics, cells of
PTY_CELL device px, default 14x34) and takes each shared-memory image as a terminal would. After
PTY_WARM seconds (default 6) it counts, over SECONDS:
  cpu       rootop's user+system CPU, % of one core
  work      its instructions, per frame: what else the machine does hardly changes it, so
            compare builds by this
  cycles    the same in CPU cycles: with the time it waits for memory, at any clock speed
  fps       pictures completed per second (synchronized-output ends), and the gaps between them
  tty, img  bytes: escape codes and text a second, image pixels handed over in shared memory a frame
  term      the terminal's likely CPU per frame for that, ms (a model measured in Ghostty at 16x34
            px a cell: 1.9 + 0.03 per image on screen + 0.05 per image sent + 1.5 us per cell of it)
  key       ms from a key press to the end of the first frame begun after it (PTY_KEY, default
            the arrow keys; none with PTY_KEY=)
PTY_BIN is the binary (default $CARGO_TARGET_DIR/release/rootop or ./target/release/rootop)."""
import base64, ctypes, fcntl, os, pty, re, resource, select, signal, struct, sys, termios, time
from _posixshmem import shm_unlink

cols, rows, secs = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3])
warm = float(os.environ.get("PTY_WARM", "6"))
cw, ch = (int(v) for v in os.environ.get("PTY_CELL", "14x34").split("x"))
exe = os.environ.get("PTY_BIN") or os.path.join(os.environ.get("CARGO_TARGET_DIR", "./target"), "release/rootop")
keys = [b"\x1b[B", b"\x1b[A"] if "PTY_KEY" not in os.environ else [k.encode() for k in os.environ["PTY_KEY"]]
pid, fd = pty.fork()
if pid == 0:
    time.sleep(0.2)  # the size is set first
    os.execv(exe, ["rootop"] + sys.argv[4:])
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))


def cpu():
    """rootop's own CPU seconds, instructions and cycles so far (proc_pid_rusage, version 4)."""
    buf = (ctypes.c_uint64 * 64)()
    ctypes.CDLL(None).proc_pid_rusage(pid, 4, ctypes.byref(buf))
    return (buf[2] + buf[3]) * TICK, buf[31], buf[32]


class TB(ctypes.Structure):
    _fields_ = [("n", ctypes.c_uint32), ("d", ctypes.c_uint32)]


tb = TB()
ctypes.CDLL(None).mach_timebase_info(ctypes.byref(tb))
TICK = tb.n / tb.d * 1e-9
img = re.compile(rb"\x1b_Ga=d,d=I,i=(\d+)|\x1b_Ga=T,i=(\d+),[^;]*?c=(\d+),r=(\d+),S=(\d+)[^;]*;([A-Za-z0-9+/=]+)\x1b\\|\x1b\[\?2026([hl])")
tail, answered, t0 = b"", False, time.time()
c0 = None
tty = px = imgs = cells = ups = 0
live = set()
ends, lat, pend, begun = [], [], None, 0.0
next_key, nk = t0 + warm + 0.7, 0
while True:
    now = time.time()
    if now - t0 >= warm + secs:
        break
    if c0 is None and now - t0 >= warm:
        c0, m0 = cpu(), now
    if keys and now >= next_key:
        os.write(fd, keys[nk % len(keys)])
        pend, nk, next_key = now, nk + 1, now + 0.737
    r, _, _ = select.select([fd], [], [], 0.02)
    if not r:
        continue
    try:
        data = os.read(fd, 65536)
    except OSError:
        break
    now = time.time()
    on = c0 is not None
    tty += len(data) * on
    buf = tail + data
    if not answered and b"_Gi=31" in buf:
        os.write(fd, b"\x1b]11;rgb:1111/1414/0f0f\x1b\\\x1b_Gi=31;OK\x1b\\\x1b[6;%d;%dt\x1b[?62;22c" % (ch, cw))
        answered = True
    last = 0
    for m in img.finditer(buf):
        last = m.end()
        if m.group(7) == b"h":
            begun = now
        elif m.group(7) == b"l":
            if on:
                ends.append(now)
                ups += len(live)
            if pend is not None and begun > pend:
                lat.append((now - pend) * 1e3)
                pend = None
        elif m.group(1):
            live.discard(m.group(1))
        else:
            live.add(m.group(2))
            if on:
                cells += int(m.group(3)) * int(m.group(4))
                px += int(m.group(5))
                imgs += 1
            try:
                shm_unlink(base64.b64decode(m.group(6)).decode())
            except (OSError, ValueError):
                pass
    tail = buf[max(last, len(buf) - 300) :]
c1, span = cpu(), time.time() - m0
used, work, cycles = (b - a for a, b in zip(c0, c1))
os.kill(pid, signal.SIGTERM)
time.sleep(0.1)
q = lambda v, p: sorted(v)[min(len(v) - 1, int(len(v) * p))] if v else float("nan")
gaps = [(b - a) * 1e3 for a, b in zip(ends, ends[1:])]
print(
    f"cpu={used / span * 100:.1f}% work={work / 1e6 / len(ends):.1f}M/frame cycles={cycles / 1e6 / len(ends):.1f}M/frame fps={len(ends) / span:.1f} gap_ms p50={q(gaps, .5):.0f} p95={q(gaps, .95):.0f} max={max(gaps, default=0):.0f} "
    f"tty={tty / span / 1e3:.0f}kB/s img={px / 1e6 / len(ends):.2f}MB/frame images={imgs / len(ends):.0f}/frame up={ups / len(ends):.0f} "
    f"term={1.9 + (0.03 * ups + 0.05 * imgs + 0.0015 * cells) / len(ends):.1f}ms key_ms p50={q(lat, .5):.0f} p95={q(lat, .95):.0f} n={len(lat)}"
)
