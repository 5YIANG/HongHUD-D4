"""Offline validation of two isolated WGC runs. No GPU or windows required."""
import json
import math
from pathlib import Path
import sys


def check(condition, detail):
    if not condition:
        raise ValueError(detail)


def verify(records):
    order = ["open", "stalled_reader", "resume", "advance", "resize", "retired",
             "recreated", "close_mapped", "reopened", "done", "exit"]
    check([row["event"] for row in records] == order * 2, "missing event or process")
    results = []
    for i, first in enumerate([20, 120]):
        rows = {row["event"]: row for row in records[len(order)*i:len(order)*(i+1)]}
        check(rows["exit"] == {"event": "exit", "code": 0, "stderr": 0}, "child did not exit cleanly")
        check(rows["close_mapped"]["busy"] == -2, "unprotected second lease")
        check(rows["stalled_reader"]["produced"] == 12, "wrong input count")
        for name in ("open", "stalled_reader", "resume", "advance", "resize", "recreated", "reopened"):
            ms = rows[name]["ms"]
            check(math.isfinite(ms) and ms >= 0, f"invalid timing in {name}")
        old, resized, new = (160, 96), (224, 132), (128, 88)
        expected = {
            "open": (old, 0), "resume": (old, 12), "advance": (old, 13),
            "resize": (resized, 14), "recreated": (new, 16), "reopened": (new, 18),
        }
        for name, (size, offset) in expected.items():
            row = rows[name]
            check(row["repeated"] == 0, f"{name} needed an extra update, review separately")
            seen = row["seen"]
            check(seen and seen[-1] == [*size, first + offset], f"wrong final marker in {name}")
            if name == "resume":
                ids = []
                for x, y, seq in seen:
                    check((x, y) == old and first <= seq <= first + offset, "unexpected queued frame")
                    ids.append(seq)
                check(ids == sorted(ids), "queued frames reversed")
            else:
                check(len(seen) == 1, f"stale frame in {name}, review separately")
        retired = rows["retired"]["seen"]
        check(len(retired) <= 3 and all(s == [*resized, first + 15] for s in retired),
              "unexpected content on retired session")
        results.append(dict(stall_ms=rows["stalled_reader"]["ms"], resume_ms=rows["resume"]["ms"],
                            resumed_after=[v-first for v in ids], retired_frames=len(retired),
                            resize_ms=rows["resize"]["ms"], recreate_ms=rows["recreated"]["ms"],
                            reopen_ms=rows["reopened"]["ms"]))
    return results


if __name__ == "__main__":
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).with_name("window-runs.jsonl")
    raw = path.read_bytes()
    text = raw.decode("utf-16" if raw.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-8-sig")
    records = [json.loads(row) for row in text.splitlines() if row.strip()]
    for run, data in enumerate(verify(records), 1):
        print(run, json.dumps(data, separators=(",", ":")))
