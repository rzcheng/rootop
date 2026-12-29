# Reporting progress

rootop can show how far a job is, how fast it goes and when it will finish, if the job writes one small file. rootop defines the format and jobs write it. That is simpler and sturdier than teaching rootop every project's own logs.

## From Python

Copy [`examples/rootop_progress.py`](../examples/rootop_progress.py) into your project and call one function:

```python
from rootop_progress import report
report("lr5 s2", step, total_steps, phase="adam", loss=float(loss))   # in the loop
report("lr5 s2", total_steps, total_steps, status="done")             # at the end
report("lr5 s2", step, total_steps, status="failed")                  # in an except block
```

It writes at most once every 2 seconds and swaps the file in atomically, so you can call it every step.

`python3 examples/fake_train.py` runs a made-up batch to try it with. One of its runs fails on purpose.

## The file

One JSON file per run, in a `.rootop/` folder:

```json
{"label": "lr5 s2", "done": 1650, "total": 5000, "phase": "adam", "status": "running", "loss": 0.013}
```

| Field | |
|---|---|
| `done`, `total` | numbers, required |
| `label` | short name; the file's name if left out |
| `phase` | shown beside the run; one containing `lbfgs` turns the sprout's leaves teal |
| `status` | `running`, `done` or `failed`. Writing the last two makes the ending certain instead of inferred |
| `loss` (or `train_loss`) | read for the run's health, below |
| `t0` | when the run started, in unix seconds; the helper adds it. Without it rootop can't tell a run is over 24 hours old |
| `now`, `pid` | the time of the update and the process; the helper adds them |
| any other number | shown as an extra column |

rootop looks for `.rootop/` in the project's folder, and in the working folder of each live process of the project and its parents up to the project's. There is nothing to configure.

## Jobs you can't change

If a job already writes its own JSON, map its field names in the project's `.rootop.toml`, or in `~/.config/rootop/config.toml` with a `project` line:

```toml
[[progress]]
project = "~/code/demo-lab"                # only in the global config
glob  = "runs/progress/*.json"
total = ["stage1_steps", "stage2_steps"]   # several fields are added up
label = '_(lr\d+)_.*_(s\d+)$'              # run_lr3_..._s2  ->  "lr3 s2"
```

`done`, `now`, `phase` and `start` can be mapped too. The standard `.rootop/` files are always read as well. If both have a file of the same name, the standard one wins.

## What rootop works out

- **Speed:** the change in `done` over time, smoothed.
- **ETA:** the steps left at that speed. A batch's ETA is all its runs' steps left at their combined speed.
- **Stalled:** the project still has live processes, but the file hasn't changed for 60 seconds or 10 times its usual interval, whichever is longer.
- **Finished:** `status` says so, `done` reached `total`, or the file disappeared.
- **Exited early:** `status` says `failed`; or the process is gone before `done` reached `total`.

Finished runs stay listed for 10 minutes.

**Health** comes from the last 64 loss values, one per 2 seconds of updates, so it doesn't depend on how often you report:

| Health | When |
|---|---|
| NaN | the latest value is NaN or infinite (`NaN` and `Infinity` as Python writes them are read too) |
| spike | the latest value is at least 3 times the lower quartile of the 16 before it |
| plateau | at least 20 values, past 5% of the run, and the best of the last 12 beats the best of the 12 before by less than 1% |

## Cost

Each check is one folder listing and one `stat` per file, at most twice a second. A file is opened only when it has changed. The code is `src/progress.rs`.
