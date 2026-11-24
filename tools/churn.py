"""Synthetic file churn for testing rootop's disk upkeep cost.
usage: python3 tools/churn.py SECONDS DIR
Every second: rewrites a file in each of 300 folders. Every 20 s: creates a new tree of
40 folders × 50 files (like an npm install / unzip) and deletes the previous one."""
import os, sys, time, shutil
secs, root = float(sys.argv[1]), sys.argv[2]
os.makedirs(root, exist_ok=True)
dirs = [os.path.join(root, f"d{i:03}") for i in range(300)]
for d in dirs:
    os.makedirs(d, exist_ok=True)
t0, k, last_tree = time.time(), 0, 0
while time.time() - t0 < secs:
    for d in dirs:
        with open(os.path.join(d, "f.bin"), "wb") as f:
            f.write(os.urandom(4096 * (1 + k % 4)))
    if time.time() - last_tree > 20:
        last_tree = time.time()
        tree = os.path.join(root, f"tree{k}")
        for a in range(40):
            p = os.path.join(tree, f"pkg{a}")
            os.makedirs(p, exist_ok=True)
            for b in range(50):
                with open(os.path.join(p, f"m{b}.js"), "wb") as f:
                    f.write(b"x" * 2000)
        old = os.path.join(root, f"tree{k-1}")
        shutil.rmtree(old, ignore_errors=True)
    k += 1
    time.sleep(1)
shutil.rmtree(root, ignore_errors=True)
