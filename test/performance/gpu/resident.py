"""Replay fixed fixtures through the local resident prototype and Rust finish_scan."""
import argparse
from collections import Counter
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
from time import perf_counter, process_time, sleep


HERE = Path(__file__).resolve().parent
# prepare-resident.ps1 exports d97d5938, before the baselines/ migration.
RESIDENT_CASES = "overlay_native/tests/equipment-baseline.json"


def elapsed(start):
    return round((perf_counter() - start) * 1000, 3)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read(path):
    return json.loads(path.read_text(encoding="utf8"))


def emit(data):
    return json.dumps(data, ensure_ascii=False, separators=(",", ":"))


class Matcher:
    def __init__(self, folder, out):
        self.frames = out
        self.proc = subprocess.Popen(
            [str(folder / "matcher.exe"), "--exact", "equipment_replay::baseline::resident::bridge",
             "--ignored", "--nocapture"], cwd=folder / "overlay_native",
            creationflags=subprocess.CREATE_NO_WINDOW, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            env=dict(os.environ, D4_RESIDENT_FRAMES=str(out)))

    def receive(self):
        for line in self.proc.stdout:
            if line.startswith(b"RESIDENT "):
                return json.loads(line[9:])
        raise RuntimeError("No Rust matcher response")

    def send(self, obj, data=b""):
        self.proc.stdin.write(emit(obj).encode() + b"\n")
        self.proc.stdin.write(data)
        self.proc.stdin.flush()
        return self.receive()


@contextmanager
def matcher(folder, out):
    bridge = Matcher(folder, out)
    try:
        assert bridge.receive()["ready"] == 5
        yield bridge
    finally:
        bridge.proc.stdin.close()
        if bridge.proc.wait(timeout=10):
            raise RuntimeError("Rust matcher failed")


def prepare(old, out):
    hashes = runpy.run_path(str(HERE / "probe-exit.py"))["FILES"]
    patches = {
        "gpu_locator.py": [
            ("self.count.get()", 'observe("count", self.count)'),
            ("cp.asnumpy(self.result[:n])", 'observe("candidates", self.result[:n])')],
        "resident_ocr.py": [
            ("cp.asnumpy(out)", 'observe("boxes", out)'),
            ("cp.asnumpy(cp.argmax(run(rec,input),axis=-1))",
             'observe("tokens", cp.argmax(run(rec,input),axis=-1))')],
    }
    for name in ("gpu_locator.py", "resident_ocr.py", "locate.cu", "prepare.cu"):
        raw = (old / name).read_bytes()
        if digest(raw) != hashes[name]:
            raise ValueError(f"Wrong historical prototype version for {name}")
        text = raw.decode()
        for before, after in patches.get(name, []):
            assert text.count(before) == 1
            text = text.replace(before, after)
        (out / name).write_text(text, encoding="utf8")


class Resident:
    def __init__(self, folder, out, profile):
        sys.path.insert(0, str(out))
        import resident_ocr as r
        import gpu_locator as g
        self.r = r
        self.locator = g.Locator
        self.events = []
        r.observe = g.observe = self.copy
        self.assets = folder / "data/assets/ocr"
        self.dictionary = [""] + (self.assets / "tiny_dict.txt").read_text(encoding="utf8").splitlines() + [" "]
        self.profile = profile
        self.out = out
        self.sessions = []

    def start(self):
        r = self.r
        for name in ["det", "rec"]:
            opts = r.ort.SessionOptions()
            opts.intra_op_num_threads = 4
            opts.inter_op_num_threads = 1
            opts.enable_profiling = self.profile
            opts.profile_file_prefix = str(self.out / name)
            ep = [("CUDAExecutionProvider", {"cudnn_conv_algo_search": "HEURISTIC"})]
            model = r.ort.InferenceSession(str(self.assets / f"tiny_{name}.onnx"), opts, providers=ep)
            if model.get_providers()[0] != "CUDAExecutionProvider":
                raise RuntimeError("CUDAExecutionProvider initialization failed")
            self.sessions.append(model)

    def finish(self):
        counts = []
        if self.profile:
            for model in self.sessions:
                nodes = [e["args"] for e in read(Path(model.end_profiling())) if e["cat"] == "Node"]
                providers = Counter(n.get("provider") for n in nodes)
                if set(providers) != {"CUDAExecutionProvider"}:
                    raise RuntimeError(f"Unexpected execution providers {providers}")
                counts.append(dict(providers))
        return counts

    def copy(self, name, tensor):
        start = perf_counter()
        values = tensor.get()
        self.events.append([name, values.nbytes, elapsed(start)])
        return values

    def open_frame(self, data, width, height):
        r = self.r
        original = r.np.frombuffer(data, dtype=r.np.uint8).reshape(height, width, 4)
        self.bgra = r.cp.asarray(original)
        self.bgr = r.cp.ascontiguousarray(self.bgra[:, :, :3])
        self.loc = self.locator(self.bgr.shape)
        r.sync()

    def locate(self, cursor_x):
        self.events.clear()
        return self.loc.find(self.bgr, cursor_x)

    def pixels(self, crop):
        x, y, width, height = crop
        region = self.bgra[y:y + height, x:x + width]
        return self.copy("bgra", self.r.cp.ascontiguousarray(region)).tobytes()

    def recognize(self, crop, config):
        x, y, width, height = crop
        r = self.r
        det, rec = self.sessions
        frame = r.cp.ascontiguousarray(self.bgr[y:y + height, x:x + width])
        area = config["area"]
        dw, dh = config["input"]
        source = r.image_tensor(frame, area, dw, dh, dw, True)[None, ...]
        heat = r.run(det, source)[0, 0]
        boxes = r.regions(heat, area)
        return r.read_rows(frame, boxes, rec, self.dictionary)


def reference():
    rows = [json.loads(line) for line in (HERE / "results.jsonl").read_text().splitlines()]
    return {(s["id"], int(s["role"] == "equipped")): s["job"]
            for s in rows if s["pair"].startswith("cpu-") and "id" in s}


def one_frame(case, data, baseline, bridge, gpu, history=None):
    name = case["id"]
    w, h = case["size"]
    frame = {"id": name, "input": digest(data), "bytes": len(data), "sides": []}
    if gpu:
        start = perf_counter()
        gpu.open_frame(data, w, h)
        frame["upload_ms"] = elapsed(start)
    start = perf_counter()
    if gpu:
        crops = gpu.locate(case["cursor_x"])
        frame.update(locate_ms=elapsed(start), locator_reads=gpu.events.copy())
        if not gpu.sessions:
            init = perf_counter()
            gpu.start()
            frame["init_ms"] = elapsed(init)
    else:
        crops = [baseline[name, 0]["crop"]]
    frame["crops"] = crops
    for side, crop in enumerate(crops[:len(case["cards"])]):
        x, y, width, height = crop
        if gpu:
            gpu.events.clear()
            pixels = gpu.pixels(crop)
        else:
            pixels = b"".join(data[(i*w+x)*4:(i*w+x+width)*4] for i in range(y,y+height))
        config = bridge.send(dict(id=name, side=side, crop=crop), pixels)
        reference_job = baseline[name, side]
        matched = dict(bgra=config["bgra"], detector_crop=config["area"], detector_input=config["input"])
        t = perf_counter()
        lines = gpu.recognize(crop, config) if gpu else history[case["fixture"]]
        ocr_ms = elapsed(t)
        result = bridge.send(lines)
        if gpu:
            result.update(ready_ms=elapsed(start), ocr_ms=ocr_ms, reads=gpu.events.copy())
        result.update(matched, lines=len(lines))
        result["same_input"] = (crop == reference_job["crop"]
                                and all(reference_job[k] == v for k, v in matched.items()))
        result["same_result"] = (result["issue"] == reference_job["issue"]
                                 and [r[:2] for r in result["rows"]] == (reference_job["rows"] or []))
        frame["sides"].append(result)
    return frame


def replay(args, folder, out, bridge):
    baseline = reference()
    cases = read(folder / RESIDENT_CASES)
    assert args.split in {"tune", "holdout"}
    gpu = None
    history = {}
    if args.history:
        assert args.split == "tune"
        for entry in read(args.prototype / "resident.json")["rows"]:
            if entry["round"] == 0:
                history[entry["file"]] = entry["lines"]
    else:
        start = perf_counter()
        gpu = Resident(folder, out, args.profile)
        print(emit({"cupy_import_ms": elapsed(start)}), flush=True)
    for case in cases:
        if case["split"] != args.split:
            continue
        data = (out / (case["fixture"] + ".bgra")).read_bytes()
        frame = one_frame(case, data, baseline, bridge, gpu, history)
        print(emit(frame), flush=True)
    print(emit({"profiles": gpu.finish() if gpu else []}), flush=True)


class LostDevice(OSError):
    pass


class UnavailableDetector:
    def io_binding(self):
        raise LostDevice("simulated detector device unavailable")


class Sink:
    """Only a simulated consumer. Never draws or creates a window."""
    def __init__(self):
        self.generation = 0
        self.visible = []

    def invalidate(self):
        self.generation += 1
        self.visible = []

    def offer(self, generation, frame):
        if generation != self.generation:
            return False
        self.visible = [side["rows"] for side in frame["sides"]]
        return True


def stress(folder, out):
    # Use actual matcher and GPU service times against a deterministic arrival
    # schedule. Elide all but the last waiting request after a busy interval.
    gpu = Resident(folder, out, False)
    baseline = reference()
    cases = {c["id"]: c for c in read(folder / RESIDENT_CASES)}
    names = ["helm", "pants-changed-aspect", "smith"]
    sink = Sink()

    def process(name):
        result = one_frame(cases[name], inputs[name], baseline, bridge, gpu)
        assert len(result["sides"]) == len(cases[name]["cards"])
        assert all(s["same_input"] and s["same_result"] for s in result["sides"])
        return result

    with matcher(folder, out) as bridge:
        inputs = {n: (out / (cases[n]["fixture"] + ".bgra")).read_bytes() for n in names}
        for name in names[:2]:
            process(name)
        log = []
        count, period, last = 60, 30, -1
        cpu = process_time()
        clock = perf_counter()
        while last < count - 1:
            due = clock + (last + 1) * period / 1000
            if perf_counter() < due:
                sleep(max(0, due - perf_counter()))
            start = elapsed(clock)
            seq = min(count - 1, int(start // period))
            if seq <= last:
                continue
            sink.invalidate()
            ticket = sink.generation
            result = process(names[seq % 2])
            finish = elapsed(clock)
            if seq < count - 1 and finish >= (seq + 1) * period:
                sink.invalidate()
            accepted = sink.offer(ticket, result)
            log.append([seq, start, finish, accepted, gpu.r.cp.get_default_memory_pool().total_bytes()])
            last = seq
        print(emit(dict(arrivals=count, period_ms=period, elapsed_ms=elapsed(clock),
                        python_cpu_ms=round((process_time()-cpu)*1000, 3),
                        logical=os.cpu_count(), jobs=log)), flush=True)

        # Fault injection is limited to the Python detector interface.
        assert sink.visible
        gpu.sessions[0] = UnavailableDetector()
        recovery = perf_counter()
        try:
            process("helm")
        except LostDevice:
            sink.invalidate()
            assert not sink.visible
            bridge.send([])  # finish the interrupted IPC request without publishing
            gpu.r.sync()
            gpu.sessions.clear()
        else:
            raise AssertionError("device fault did not fire")
        restored = process("helm")
        assert sink.offer(sink.generation, restored)
        print(emit(dict(recovery_ms=elapsed(recovery), restored=sink.visible)), flush=True)

        # Change dimensions and epoch before delivering the preceding reply.
        ticket = sink.generation
        stale = process("helm")
        sink.invalidate()
        accepted = sink.offer(ticket, stale)
        assert not accepted and not sink.visible
        resized = process("smith")
        assert sink.offer(sink.generation, resized)
        print(emit(dict(stale_accepted=accepted, rebuilt=sink.visible)), flush=True)

    # Exercise a real child EOF, wait, relaunch and fresh fixture export.
    sink.invalidate()
    with matcher(folder, out) as bridge:
        fresh = process("pants-changed-aspect")
        assert sink.offer(sink.generation, fresh)
        print(emit(dict(restarted=sink.visible)), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lab", type=Path)
    parser.add_argument("prototype", type=Path)
    parser.add_argument("split", choices=("tune", "holdout"))
    parser.add_argument("run", choices=("history", "profile", "repeat1", "repeat2", "load"))
    args = parser.parse_args()
    args.history, args.profile = args.run == "history", args.run == "profile"
    folder = args.lab.resolve() / "resident"
    out = folder / (args.run + "-" + args.split)
    out.mkdir()
    if not args.history:
        prepare(args.prototype, out)
        for var, cache in (("CUPY_CACHE_DIR", "cupy"), ("CUDA_CACHE_PATH", "cuda_cache")):
            dst = folder / cache
            if not dst.exists() and (args.lab / cache).exists():
                shutil.copytree(args.lab / cache, dst)
            os.environ[var] = str(dst)
    if args.run == "load":
        return stress(folder, out)
    with matcher(folder, out) as bridge:
        replay(args, folder, out, bridge)


if __name__ == "__main__":
    main()
