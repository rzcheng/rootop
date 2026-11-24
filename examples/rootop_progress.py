"""Report training progress to rootop. Copy this file (or the function) into any project.

    from rootop_progress import report
    report("lr5 s2", step, total_steps, phase="adam", loss=float(loss))   # inside the loop
    report("lr5 s2", total_steps, total_steps, status="done")             # at the end
    report("lr5 s2", step, total_steps, status="failed")                  # in an except block

Writes .rootop/<run>.json next to the working directory, at most every 2 s, swapped in
atomically. rootop reads it; nothing else is needed.
"""
import json, os, re, time

_last = {}
_start = {}

def report(run, done, total, phase=None, status="running", **extra):
    now = time.time()
    if status == "running" and done < total and now - _last.get(run, 0) < 2:
        return
    _last[run] = now
    t0, done0 = _start.setdefault(run, (now, done))
    os.makedirs(".rootop", exist_ok=True)
    path = os.path.join(".rootop", re.sub(r"[^\w.-]+", "_", str(run)) + ".json")
    rec = {"label": str(run), "done": done, "total": total, "status": status, "now": now, "t0": t0, "done0": done0, "pid": os.getpid(), **extra}
    if phase is not None:
        rec["phase"] = phase
    with open(path + ".tmp", "w") as f:
        json.dump(rec, f)
    os.replace(path + ".tmp", path)
