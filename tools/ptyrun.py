"""Run rootop in a private pseudo-terminal of a fixed size and drain its output.
usage: python3 tools/ptyrun.py COLS ROWS SECONDS [rootop args...]   (env passes through)
Prints total bytes written to the terminal. Used for CPU measurements independent of any GUI terminal.

PTY_KITTY=1 emulates a kitty-graphics terminal: it answers rootop's startup probe (graphics OK,
8x17-pixel cells) and removes each shared-memory image rootop hands over, as a terminal would
after reading it, so the graphics path can be measured without a GUI terminal.
PTY_CELL=14x34 answers with another cell size (device px), e.g. a Retina cell for HD (beta)."""
import os, pty, re, sys, time, fcntl, termios, struct, select, signal, base64

cols, rows, secs = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3])
kitty = os.environ.get("PTY_KITTY") == "1"
shm_unlink = None
if kitty:
    from _posixshmem import shm_unlink  # CPython's own binding (no extra package)
pid, fd = pty.fork()
if pid == 0:
    os.execv(os.environ.get("PTY_BIN", "./target/release/rootop"), ["rootop"] + sys.argv[4:])
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
os.kill(pid, signal.SIGWINCH)
total, t0 = 0, time.time()
tail = b""
answered = False
names = re.compile(rb"t=s,[^;\x1b]*;([A-Za-z0-9+/=]+)\x1b\\")
unlinked = 0
last_out = b""
while time.time() - t0 < secs:
    r, _, _ = select.select([fd], [], [], 0.5)
    if r:
        try:
            data = os.read(fd, 65536)
        except OSError:
            break
        total += len(data)
        last_out = (last_out + data)[-65536:]
        if kitty:
            buf = tail + data
            if not answered and b"_Gi=31" in buf:
                cw, ch = (int(v) for v in os.environ.get("PTY_CELL", "8x17").split("x"))
                os.write(fd, b"\x1b]11;rgb:1111/1414/0f0f\x1b\\\x1b_Gi=31;OK\x1b\\\x1b[6;%d;%dt\x1b[?62;22c" % (ch, cw))
                answered = True
            last = 0
            for m in names.finditer(buf):
                try:
                    shm_unlink(base64.b64decode(m.group(1)).decode())
                    unlinked += 1
                except (OSError, ValueError):
                    pass
                last = m.end()
            tail = buf[max(last, len(buf) - 512):]
tail_file = os.environ.get("PTY_TAIL")
if tail_file:  # keep the last output, e.g. to read a panic message
    with open(tail_file, "wb") as f:
        f.write(last_out)
done, status = os.waitpid(pid, os.WNOHANG)
early = f" exited_early=status{status}" if done else ""
if not done:
    os.kill(pid, signal.SIGTERM)
extra = (f" images={unlinked}" if kitty else "") + early
print(f"bytes={total} secs={secs:.0f} Bps={total/secs:.0f}{extra}")
