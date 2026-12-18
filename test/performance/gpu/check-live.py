"""Verify the single 06 same-position comparison. Default input is sanitized."""
import argparse
from collections import Counter
from datetime import datetime
import json
import math
from pathlib import Path
from statistics import mean


BASE = Path(__file__).resolve().parent
POINTS = [[1945, 1015], [2018, 1012], [1945, 1015], [2290, 1227], [1945, 1015]]
# Right (hovered), then left (equipped), in physical screen pixels.
LEGENDARY = [(1350, [523, 587], ["生命上限", "怒气回复"]), (813, [483, 519], ["怒气回复", "点全元素抗性"])]
RARE = [(1425, [], []), (877, [679, 714], ["怒气回复", "点全元素抗性"])]
PAIRED = [0, 1, 3]


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8-sig").splitlines()]


def stamp(iso):
    return round(datetime.fromisoformat(iso).timestamp() * 1000)


def subset(obj, fields):
    return {k: round(obj[k], 3) if isinstance(obj[k], float) else obj[k] for k in fields.split()}


def loads(folder, origin):
    status = rows(folder / "result.json")[0]
    assert status == dict(exit=0, stderrBytes=0, done=True)
    assert (folder / "stderr.log").stat().st_size == 0
    assert (folder / "done").is_file()
    result = []
    for e in rows(folder / "load.jsonl"):
        result.append([round(stamp(e["utc"]) - origin, 3), e["dt"], e["game_cpu"],
                       e["overlay_cpu"], e["gpu"], e["used_mib"]])
    return dict(status=status, samples=result)


def extract_cpu(folder, log):
    events = rows(log / "affix.jsonl")
    perf = rows(log / "perf.jsonl")
    assert any(e.get("event") == "overlay_exit" for e in perf)
    idle = [e["unix_ms"] for e in perf if e.get("event") == "overlay_state_changed" and e["message"] == "idle"]
    sessions = []
    for e in events:
        if e["event"] == "hover":
            sessions.append([])
        sessions[-1].append(e)
    assert [s[0]["point"] for s in sessions] == [[2290, 1227], *POINTS]
    assert all(s[-1]["event"] == "hover_end" for s in sessions)
    duration = [round(s[-1]["ms"], 3) for s in sessions]
    # Affix trace has no wall clock. Align only the coarse load samples.
    origin = idle[-1] - sum(duration[1:])
    cpu = loads(folder, origin)
    cpu.update(engine_exit_event=True, duration=duration, points=POINTS, actions=[])
    cpu["readback"] = [[round(e["unix_ms"] - origin), e["window_ms"], r["count"], r["p95_us"]]
                       for e in perf if (r := e.get("stages", {}).get("capture_wgc_readback"))]
    for index, session in enumerate(sessions):
        kinds = Counter(e["event"] for e in session)
        if index in (0, 4):
            assert not kinds["present"] and not kinds["scan"]
            if index == 4:
                assert kinds["hidden"]
            continue
        assert kinds["scan"] == kinds["scan_done"] == kinds["present"] == 2
        if index in (2, 3):
            assert kinds["hidden"]
        cards = []
        for present in [e for e in session if e["event"] == "present"]:
            def lookup(kind):
                entry, = [e for e in session if e["event"] == kind and e["scan"] == present["scan"]]
                return entry
            sent, done = lookup("scan"), lookup("scan_done")
            assert done["changed"] and done["current_generation"] and done["result"] == "view"
            assert present["card"] == done["card"] and present["slot"] == "胸甲"
            assert present["rows"] == len(done["rows"]) == len(present["row_centers"])
            card = subset(done, "card scan crop rows issue copy_ms startup_ms queue_ms ocr_ms match_ms ready_ms result_delivery_ms")
            card.update(subset(sent, "frame_ms hover_ms"), **subset(present, "row_centers readable_ms ms draw_ms"))
            card["locate"] = round(next(f["started_ms"] + f["locate_ms"] for f in session[-1]["scanner_frames"]
                                         if f["located" if not card["card"] else "equipped"] is not None), 3)
            cards.append(card)
        cpu["actions"].append(cards)
    return cpu


def extract_gpu(folder):
    events = rows(folder / "live.jsonl")
    assert events[0]["event"] == "ready" and events[-1]["event"] == "end"
    first = next(e for e in events if e["event"] == "move")
    gpu = loads(folder, stamp(first["utc"]))
    gpu.update(import_ms=events[0]["cupy_import_ms"], moves=[], frames=[], actions=[], clears=[])
    for e in events:
        t = round(e["ms"] - first["ms"], 3)
        if e["event"] == "move":
            gpu["moves"].append([t, e["slot"]])
            if e["slot"] is not None:
                gpu["actions"].append([])
        elif e["event"] == "clear":
            gpu["clears"].append([t, e["reason"], e["draw_ms"]])
        elif e["event"] == "result":
            result = subset(e, "slot first_locate_ms scan_ms init_ms stale submitted draw_ms end_ms")
            result.update(t=t, cards=[])
            for card in e["cards"]:
                result["cards"].append(subset(card, "side crop area input reads config_ms ocr_ms match_ms ready_ms chest issue rows stats"))
            gpu["actions"][-1].append(result)
        elif e["event"] in ("frame", "idle"):
            sample = [t, e["capture_ms"]]
            if e["event"] == "frame":
                reads = e["locator_reads"]
                sample.extend([e["locate_ms"], len(e["crops"]), sum(r[1] for r in reads),
                               round(sum(r[2] for r in reads), 3)])
            gpu["frames"].append(sample)
    assert len(gpu["frames"]) == events[-1]["frames"]
    return gpu


def rank(values, p):
    return sorted(values)[math.ceil(p * len(values)) - 1] if values else None


def score(cpu, gpu):
    assert cpu["engine_exit_event"] and cpu["points"] == POINTS
    assert [s for _, s in gpu["moves"]] == [0, 1, 0, None, 0, None]
    assert len(cpu["actions"]) == len(gpu["actions"]) == 4
    assert [len(seq) for seq in gpu["actions"]] == [1, 1, 1, 3]
    assert [r["submitted"] for r in gpu["actions"][-1]] == [False, True, True]
    assert [row[1] for row in gpu["clears"]] == ["slot", "slot", "slot", "geometry", "slot"]
    gap = gpu["clears"][3][0]
    redraw = gpu["actions"][3]
    assert redraw[1]["t"] < gap < redraw[2]["t"]
    for i, (cards, attempts) in enumerate(zip(cpu["actions"], gpu["actions"])):
        # The third GPU action still showed the rare item, verified visually.
        for backend, expected in [("cpu", RARE if i == 1 else LEGENDARY),
                                  ("gpu", RARE if i in (1, 2) else LEGENDARY)]:
            for actual in ([cards] if backend == "cpu" else [s["cards"] for s in attempts]):
                for j, (card, (x, ys, labels)) in enumerate(zip(actual, expected, strict=True)):
                    assert abs(card["crop"][0] - x) < 50 and card["issue"] is None
                    if backend == "cpu":
                        assert card["card"] == j and card["ready_ms"] <= card["ms"]
                        centers = card["row_centers"]
                    else:
                        assert card["chest"] and card["side"] == j and card["stats"] == labels
                        assert card["reads"][0][:2] == ["bgra", 4*math.prod(card["crop"][2:])]
                        centers = [y + h/2 for _, y, _, h in card["rows"]]
                    assert len(centers) == len(ys)
                    assert all(abs(a-b) <= 8 for a, b in zip(centers, ys))
        for r in attempts:
            assert r["slot"] == (1 if i == 1 else 0)
            assert r["submitted"] == (not r["stale"]) == (r["draw_ms"] is not None)
            assert 0 < r["first_locate_ms"] <= r["scan_ms"] <= r["cards"][-1]["ready_ms"] <= r["end_ms"]
            start = gpu["moves"][[0, 1, 2, 4][i]][0]
            assert abs(r["end_ms"] - (r["t"] - start)) < 1
    assert sum(len(card["rows"]) for i in PAIRED for card in cpu["actions"][i]) == 10
    assert Counter(map(len, gpu["frames"])) == Counter({2:381, 6:480})
    yield dict(clear_after_ms=round(gap-redraw[1]["t"], 3), hidden_ms=round(redraw[2]["t"]-gap, 3))
    reads = [r for action in gpu["actions"] for attempt in action for card in attempt["cards"] for r in card["reads"]]
    yield dict(card_gets=len(reads), card_bytes=sum(r[1] for r in reads), card_wait_ms=round(sum(r[2] for r in reads), 3),
               bgra_max_ms=max(r[2] for r in reads if r[0] == "bgra"),
               gpu_capture_p95=rank([f[1] for f in gpu["frames"]], .95))
    for arm, run in (("cpu",cpu), ("gpu",gpu)):
        assert run["status"] == dict(exit=0, stderrBytes=0, done=True)
        assert len(run["samples"]) > 10
        if arm == "cpu":
            starts = [round(sum(cpu["duration"][1:i+1]), 3) for i in (0,1,4)]
        else:
            starts = [gpu["moves"][i][0] for i in (0,1,4)]
        for window, bounds in [("idle", [(-6000, 0)]), ("actions", [(t, t+4000) for t in starts])]:
            samples = [s for s in run["samples"] if any(lo <= s[0]-s[1]*1000 and s[0] <= hi for lo, hi in bounds)]
            assert samples and all(.5 < s[1] < .7 for s in samples)
            yield dict(arm=arm, window=window, n=len(samples), game_cpu=round(mean(s[2] for s in samples), 3),
                       overlay_cpu=round(mean(s[3] for s in samples), 3), gpu=round(mean(s[4] for s in samples), 3),
                       peak_mib=max(s[5] for s in samples))
        for cold, indexes in [(True, PAIRED[:1]), (False, PAIRED[1:])]:
            # Score each positive side once. A geometry hide followed by a
            # re-submit is a flicker even if the first marks were correct.
            ok, late, flicker = [], 0, 0
            for i in indexes:
                for j, card in enumerate(cpu["actions"][i]):
                    if not card["rows"]:
                        continue
                    if arm == "cpu":
                        times = [card["ms"]]
                    else:
                        times = [s["end_ms"] for s in gpu["actions"][i] if s["submitted"]]
                    if times[0] > 1200:
                        late += 1
                    elif len(times) > 1:
                        flicker += 1
                    else:
                        ok.append(times[0])
            n = len(ok)+late+flicker
            assert n == (2 if cold else 3)
            yield dict(arm=arm, cold=cold, exact=len(ok), expected=n, late=late, flicker_sides=flicker,
                       p50=rank(ok,.50), p95=rank(ok,.95), over300=sum(t>300 for t in ok))


def main():
    if not __debug__:
        raise RuntimeError("Validation needs normal Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--live", type=Path)
    parser.add_argument("--cpu", type=Path)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    if args.live and args.cpu:
        data = dict(cpu=extract_cpu(args.live / "cpu1", args.cpu), gpu=extract_gpu(args.live / "gpu1"))
    elif args.live or args.cpu:
        parser.error("Pass both experiment directories")
    else:
        data = json.loads((BASE / "live-runs.json").read_text(encoding="utf8"))
    summary = list(score(**data))
    if args.json:
        print(json.dumps(data, ensure_ascii=False, separators=(",", ":")))
    else:
        for row in summary:
            print(json.dumps(row))


if __name__ == "__main__":
    main()
