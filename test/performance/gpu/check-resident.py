"""Offline cross-check of GPU crop, readback, marks, score, load and restart."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
from resident import HERE, emit, read


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf8").splitlines()]


def p95(values):
    return sorted(values)[math.ceil(.95 * len(values)) - 1] if values else None


def collect(lab, run, split):
    root = lab / "resident"
    name = f"{run}-{split}"
    meta = read(root / (name + ".result.json"))
    assert (root / (name + ".err")).stat().st_size == meta["stderrBytes"]
    values = rows(root / (name + ".jsonl"))
    if run == "load":
        return [meta] + values
    profiles = values.pop()["profiles"]
    if run != "history":
        meta.update(values.pop(0))
    if run == "profile":
        for kind, expected in zip(("det", "rec"), profiles, strict=True):
            profile, = (root / name).glob(kind + "_*.json")
            nodes = [e["args"] for e in read(profile) if e["cat"] == "Node"]
            assert Counter(n["provider"] for n in nodes) == expected
            assert all(not n["op_name"].startswith("Memcpy") for n in nodes)
    else:
        assert not profiles
    return [{**meta, "profiles": profiles}] + values


def check_load(records, marks):
    load, recovered, rebuilt, relaunched = records
    n, period = load["arrivals"], load["period_ms"]
    assert (n, period) == (60, 30)
    jobs = load["jobs"]
    last = -1
    for seq, start, end, accepted, _ in jobs:
        assert seq == min(n-1, int(start // period)) and seq > last
        assert start <= end <= load["elapsed_ms"]
        assert accepted == (seq == n-1 or end < (seq + 1) * period)
        last = seq
    assert last == n-1 and jobs[-1][3]
    assert recovered["restored"] == marks["helm"]
    assert rebuilt["stale_accepted"] is False and rebuilt["rebuilt"] == marks["smith"]
    assert relaunched["restarted"] == marks["pants-changed-aspect"]
    return dict(arrivals=n, dispatched=len(jobs), skipped=n-len(jobs),
                stale=sum(not j[3] for j in jobs), final_age_ms=round(jobs[-1][2]-last*period, 3),
                cpu_pct=round(100*load["python_cpu_ms"]/load["elapsed_ms"]/load["logical"], 3),
                cupy_pool_mib=max(j[4] for j in jobs)/2**20, recovery_ms=recovered["recovery_ms"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lab", nargs="?", type=Path)
    parser.add_argument("--jsonl", action="store_true")
    args = parser.parse_args()
    cases = read(HERE.parent.parent / "baselines/equipment-baseline.json")
    base = {(s["id"], int(s["role"] == "equipped")): s for s in rows(HERE / "results.jsonl")
            if s["pair"].startswith("cpu-") and "id" in s}
    groups = [("history", "tune")] + [
        (r, s) for r in ("profile", "repeat1", "repeat2") for s in ("tune", "holdout")
    ] + [("load", "tune")]
    raw = ([row for run, split in groups for row in collect(args.lab, run, split)]
           if args.lab else rows(HERE / "resident-runs.jsonl"))
    data = iter(raw)
    hashes, marks, report = {}, {}, []
    for run, split in groups:
        meta = next(data)
        assert [meta["run"], meta["split"], meta["exit"], meta["stderrBytes"]] == [run, split, 0, 0]
        if run == "load":
            report.append(check_load(list(data), marks))
            break
        if run == "profile":
            assert len(meta["profiles"]) == 2
            assert all(list(p) == ["CUDAExecutionProvider"] for p in meta["profiles"])
        else:
            assert meta["profiles"] == []
        if split == "tune":
            calls, sizes, waits, stats = [], Counter(), [], []
        for screen, case in enumerate(c for c in cases if c["split"] == split):
            frame = next(data)
            name = case["id"]
            assert frame["id"] == name and frame["bytes"] == math.prod(case["size"])*4
            assert hashes.setdefault(case["fixture"], frame["input"]) == frame["input"]
            boxes = [s["rows"] for s in frame["sides"]]
            assert marks.setdefault(name, boxes) == boxes
            if run != "history":
                calls.extend(frame["locator_reads"])
            for i, (ann, crop, side) in enumerate(zip(case["cards"], frame["crops"], frame["sides"], strict=True)):
                reference = base[name, i]
                job = reference["job"]
                assert side["same_input"] and side["same_result"] and crop == job["crop"]
                assert all(side[k] == job[k] for k in ("bgra", "detector_crop", "detector_input", "issue"))
                assert [r[:2] for r in side["rows"]] == (job["rows"] or [])
                assert side["miss_y"] == reference["miss_y"] and side["extra"] == reference["extra"] == []
                for x, y, w, h in side["rows"]:
                    assert ann["x"][0] <= x < x+w <= ann["x"][1]
                    assert any(y <= anchor < y+h for anchor, _ in ann["rows"])
                if run == "history":
                    continue
                assert side["reads"][0][:2] == ["bgra", 4*crop[2]*crop[3]]
                calls.extend(side["reads"])
                stats.append((screen == 0, len(ann["rows"]), side))
        if run == "history" or split == "tune":
            continue
        for kind, size, ms in calls:
            sizes[kind] += size
            waits.append(ms)
        assert set(sizes) == {"count", "candidates", "bgra", "boxes", "tokens"}
        negative = [s for _, n, s in stats if not n]
        assert len(negative) == 3 and all(s["issue"] == "NoTarget" and s["ready_ms"] < 1200 for s in negative)
        hits = sum(n-len(s["miss_y"]) for _, n, s in stats if s["ready_ms"] < 1200)
        report.append(dict(run=run, reads=len(calls), payload=sizes, total=sum(sizes.values()),
                           host_wait_ms=round(sum(waits), 3), hits=hits))
        for cold in [True, False]:
            pos = [s for first, n, s in stats if first == cold and n]
            ok = sorted(s["ready_ms"] for s in pos if not s["miss_y"] and s["ready_ms"] < 1200)
            report.append(dict(run=run, cold=cold, exact=len(ok), expected=len(pos),
                               p50=ok[(len(ok)-1)//2] if ok else None, p95=p95(ok),
                               over300=sum(v > 300 for v in ok),
                               timeout=sum(s["ready_ms"] >= 1200 for s in pos)))
    for row in raw if args.jsonl else report:
        print(emit(row))


if __name__ == "__main__":
    main()
