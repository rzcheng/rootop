"""Fake training batch for testing rootop: python3 examples/fake_train.py [seconds_per_run]"""
import sys, time, math, multiprocessing as mp
sys.path.insert(0, "examples")
from rootop_progress import report

def run(name, steps, speed, fail_at=None):
    try:
        for i in range(steps + 1):
            if fail_at is not None and i >= fail_at * steps:
                raise RuntimeError("diverged")
            phase = "adam" if i < steps * 0.7 else "lbfgs"
            report(name, i, steps, phase=phase, loss=math.exp(-i / steps * 4))
            t = time.time()
            while time.time() - t < 1.0 / speed:  # burn a little CPU like a real job
                pass
        report(name, steps, steps, phase="lbfgs", status="done")
    except Exception:
        report(name, i, steps, status="failed")

if __name__ == "__main__":
    secs = float(sys.argv[1]) if len(sys.argv) > 1 else 60
    jobs = [("demo a", 300, 300 / secs, None), ("demo b", 300, 300 / (secs * 1.5), None), ("demo c", 300, 300 / secs, 0.4)]
    ps = [mp.Process(target=run, args=j) for j in jobs]
    [p.start() for p in ps]
    [p.join() for p in ps]
