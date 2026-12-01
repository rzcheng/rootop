#!/usr/bin/env python3
"""Find pops in a `rootop --record` run: clusters of scene pixels that appear or vanish between
two frames with nothing alike within 2 px in the other frame (smooth motion moves at most a
pixel a frame and fades change colour a little at a time, so neither is flagged).

usage: tools/popscan.py DIR [--cols 120] [--rows 30] [--hires | --hd] [--y0 1] [--y1 ROWS] [--skip-text]
DIR holds fNNNN.mvg from --record; they are rendered with ImageMagick (`magick`) once and
cached as fNNNN.rgb. Prints one line per pop: frame pair, appear/vanish, size, bbox (scene px).
Text rows (HUD pills) are skipped with --mask x0,y0,x1,y1 (cells, repeatable).
--hd (HD beta, 4x8 scene px per cell) reads the garden's exact pixels, the cNNNN.ppm files that
`ROOTOP_DUMP_CANVAS=1 rootop --record DIR --hires --hd` writes; rows are then garden rows
(--y0 0 by default).
"""
import os
import subprocess
import sys


def arg(name, default):
    if name in sys.argv:
        return sys.argv[sys.argv.index(name) + 1]
    return default


def main():
    d = sys.argv[1]
    cols = int(arg("--cols", 120))
    rows = int(arg("--rows", 30))
    hires = "--hires" in sys.argv
    hd = "--hd" in sys.argv
    pxc, pyr = (4, 8) if hd else (2, 4) if hires else (1, 2)
    y0c = int(arg("--y0", 0 if hd else 1))
    y1c = int(arg("--y1", rows))
    masks = []
    for i, a in enumerate(sys.argv):
        if a == "--mask":
            masks.append(tuple(int(v) for v in sys.argv[i + 1].split(",")))
    W, H = cols * pxc, rows * pyr
    frames = sorted(f for f in os.listdir(d) if f.endswith(".mvg"))
    imgs = []
    if hd:
        # the garden canvas itself (P6 PPM): its own size
        for f in sorted(f for f in os.listdir(d) if f.startswith("c") and f.endswith(".ppm")):
            b = open(os.path.join(d, f), "rb").read()
            parts = b.split(b"\n", 3)
            W, H = int(parts[1].split()[0]), int(parts[1].split()[1])
            imgs.append(parts[3])
        y1c = min(y1c, H // pyr)
        frames = []
    for f in frames:
        raw = os.path.join(d, f[:-4] + ".rgb")
        if not os.path.exists(raw):
            subprocess.run(["magick", "mvg:" + os.path.join(d, f), "-sample", f"{W}x{H}!", "-depth", "8", "rgb:" + raw], check=True)
        b = open(raw, "rb").read()
        imgs.append(b)
    T, T2, R = 70, 45, 2

    def px(b, x, y):
        i = (y * W + x) * 3
        return b[i], b[i + 1], b[i + 2]

    def diff(a, c):
        return max(abs(a[0] - c[0]), abs(a[1] - c[1]), abs(a[2] - c[2]))

    def masked(x, y):
        cx, cy = x // pxc, y // pyr
        if cy < y0c or cy >= y1c:
            return True
        return any(m[0] <= cx < m[2] and m[1] <= cy < m[3] for m in masks)

    def orphans(A, B):
        out = set()
        for y in range(H):
            for x in range(W):
                if masked(x, y):
                    continue
                b = px(B, x, y)
                if diff(b, px(A, x, y)) <= T:
                    continue
                ok = False
                for dy in range(-R, R + 1):
                    for dx in range(-R, R + 1):
                        xx, yy = x + dx, y + dy
                        if 0 <= xx < W and 0 <= yy < H and diff(b, px(A, xx, yy)) < T2:
                            ok = True
                            break
                    if ok:
                        break
                if not ok:
                    out.add((x, y))
        return out

    def clusters(s):
        s = set(s)
        res = []
        while s:
            p = s.pop()
            st, c = [p], [p]
            while st:
                x, y = st.pop()
                for dy in (-1, 0, 1):
                    for dx in (-1, 0, 1):
                        q = (x + dx, y + dy)
                        if q in s:
                            s.remove(q)
                            st.append(q)
                            c.append(q)
            res.append(c)
        return res

    minsz = int(arg("--min", 2))
    n = 0
    for k in range(1, len(imgs)):
        A, B = imgs[k - 1], imgs[k]
        for kind, s in (("appear", orphans(A, B)), ("vanish", orphans(B, A))):
            for c in clusters(s):
                if len(c) < minsz:
                    continue
                xs = [p[0] for p in c]
                ys = [p[1] for p in c]
                print(f"f{k-1:04d}->f{k:04d} {kind} {len(c)}px bbox x{min(xs)}-{max(xs)} y{min(ys)}-{max(ys)}")
                n += 1
    print(f"{n} pops in {len(imgs)} frames")


main()
