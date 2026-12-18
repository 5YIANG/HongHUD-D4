"""Isolated exit probe for the historical Python prototype, Windows only."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


# Lock the external replay to the exact static, hidden-draw version tested.
FILES = {
    "bridge.dll": "b52ef4e42846d9aa251ee1a2bab311a78b069aa1de6a647ec218ed99c61522c4",
    "replay-e2e.py": "6d912b2428d8ef0c36c70881e3b1d3bd7d22bbdacb8a707e8017eebc90b0061a",
    "end-to-end.py": "cccdfb2644bc0857bfc6b3e0cc15eb6f5017fbfb4b4cb8673679799d768828bc",
    "gpu_locator.py": "ddb86a15b98c485fbe71f6fb162427c55c68d79ea08f48ff7a14926511b24857",
    "live-gpu.py": "d826d6a26cd4b3e60d6992d64e0abe7d857df5528783763b9aba4663b7cb1f9b",
    "resident_ocr.py": "d2fdc01c5f671fae460abacb28f11e1ee960e8206675d0e8d503a12594326c63",
    "prepare.cu": "8fcdc10c1771ec0b0e368d4fef3257d6e7e39927c2ea20709369ba35c55b953a",
    "locate.cu": "89b7f8ed52a51edc1319b5f1dae53ce99cf170419982124c5b1dd3849e44b75f",
}

WINDOW = """
import ctypes as ctypes_local
from ctypes.wintypes import HWND, LPCWSTR, DWORD, HINSTANCE, HMENU, LPVOID
win32 = ctypes_local.WinDLL("user32", use_last_error=True)
win32.CreateWindowExW.argtypes = (
    DWORD, LPCWSTR, LPCWSTR, DWORD, ctypes_local.c_int, ctypes_local.c_int,
    ctypes_local.c_int, ctypes_local.c_int, HWND, HMENU, HINSTANCE, LPVOID)
win32.CreateWindowExW.restype = HWND
win32.DestroyWindow.argtypes = (HWND,)
probe_hwnd = win32.CreateWindowExW(
    0x08000080, "STATIC", "hidden replay", 0x80000000, 0, 0, 2560, 1600, None, None, None, None)
assert probe_hwnd, ctypes_local.get_last_error()
"""

NO_WGC = """
class TestHarness:
    def __init__(self, hwnd):
        self.ole = ctypes_local.WinDLL("ole32")
        assert self.ole.CoInitializeEx(None, 0) in (0, 1)
        self.dll = ctypes_local.WinDLL(str(Path(__file__).with_name("bridge.dll")))

    def close(self):
        self.ole.CoUninitialize()

prototype.capture_mod.Capture = TestHarness
"""


PIN = """
# Keep the already loaded capture server available until this child exits.
import ctypes as c
kernel32 = c.WinDLL("kernel32", use_last_error=True)
pin = kernel32.GetModuleHandleExW
pin.argtypes = (c.c_uint32, c.c_wchar_p, c.POINTER(c.c_void_p))
pin.restype = c.c_int
module = c.c_void_p()
if not pin(1, "GraphicsCapture.dll", c.byref(module)):  # GET_MODULE_HANDLE_EX_FLAG_PIN
    error = c.get_last_error()
    capture.close()
    raise c.WinError(error)
"""


def run_in_corner(cmd, tmp, env, out):
    """Own the only capture target in the parent. Never accept an external HWND."""
    import ctypes as c
    from ctypes import wintypes as w
    u = c.WinDLL("user32", use_last_error=True)

    def function(name, result, *args):
        f = getattr(u, name)
        f.argtypes, f.restype = args, result
        return f

    create = function("CreateWindowExW", w.HWND, w.DWORD, w.LPCWSTR, w.LPCWSTR, w.DWORD,
                      c.c_int, c.c_int, c.c_int, c.c_int, w.HWND, w.HMENU, w.HINSTANCE, w.LPVOID)
    destroy = function("DestroyWindow", w.BOOL, w.HWND)
    layer = function("SetLayeredWindowAttributes", w.BOOL, w.HWND, w.COLORREF, w.BYTE, w.DWORD)
    position = function("SetWindowPos", w.BOOL, w.HWND, w.HWND, c.c_int, c.c_int, c.c_int, c.c_int, w.UINT)
    visible = function("IsWindowVisible", w.BOOL, w.HWND)
    update = function("UpdateWindow", w.BOOL, w.HWND)
    foreground = function("GetForegroundWindow", w.HWND)
    owner = function("GetWindowThreadProcessId", w.DWORD, w.HWND, c.POINTER(w.DWORD))
    peek = function("PeekMessageW", w.BOOL, c.POINTER(w.MSG), w.HWND, w.UINT, w.UINT, w.UINT)
    dispatch = function("DispatchMessageW", c.c_ssize_t, c.POINTER(w.MSG))
    # NOACTIVATE | LAYERED | TRANSPARENT | TOOLWINDOW, POPUP | SS_BLACKRECT
    hwnd = create(0x080800A0, "STATIC", "", 0x80000004, 0, 0, 80, 48, None, None, None, None)
    if not hwnd:
        raise c.WinError(c.get_last_error())
    child = None
    try:
        pid = w.DWORD()
        owner(hwnd, c.byref(pid))
        if pid.value != os.getpid() or not layer(hwnd, 0, 255, 2):
            raise RuntimeError("Cannot set up a private click-through window")
        if not position(hwnd, None, 0, 0, 80, 48, 0x0010 | 0x0040):  # NOACTIVATE | SHOWWINDOW
            raise c.WinError(c.get_last_error())
        update(hwnd)
        if not visible(hwnd) or foreground() == hwnd:
            raise RuntimeError("Unexpected window state")
        c.WinDLL("dwmapi").DwmFlush()
        with (out / "replay.out").open("wb") as stdout, (out / "replay.err").open("wb") as stderr:
            child = subprocess.Popen(cmd(hwnd), creationflags=subprocess.CREATE_NO_WINDOW,
                                     stdout=stdout, stderr=stderr, cwd=tmp, env=env)
            msg = w.MSG()
            deadline = time.monotonic() + 60
            while child.poll() is None:
                while peek(c.byref(msg), hwnd, 0, 0, 1):
                    dispatch(c.byref(msg))
                if foreground() == hwnd or time.monotonic() > deadline:
                    raise RuntimeError("Unexpected activation or child timeout")
                time.sleep(.01)
            return child.returncode
    finally:
        if child is not None and child.poll() is None:
            child.kill()
            child.wait()
        if not destroy(hwnd):
            raise c.WinError(c.get_last_error())


def compare_exit(args, tmp, env, source):
    marker = "capture=prototype.capture_mod.Capture(args.hwnd)"
    repaired = source.replace(marker, marker + PIN)
    (tmp / "pin.py").write_text(repaired, encoding="utf8")
    if args.prepare_only:
        return
    for rounds in (1, 13):
        for name in ("replay-e2e", "pin"):
            out = tmp / f"{name}-{rounds}"
            out.mkdir()

            def cmd(hwnd):
                return [sys.executable, "-X", "faulthandler", "-u", str(tmp / (name + ".py")),
                        str(args.src.resolve()), str(hwnd), str(out / "trials.json"), "--rounds", str(rounds)]

            code = run_in_corner(cmd, tmp, env, out)
            result = dict(script=name, rounds=rounds, exit=code, stderrBytes=(out / "replay.err").stat().st_size)
            if (out / "trials.json").exists():
                rows = json.loads((out / "trials.json").read_text(encoding="utf8"))
                values = [{k: r[k] for k in ("case", "trial", "cards", "matches")} for r in rows]
                data = json.dumps(values, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
                result.update(submitted=len(rows), sha256=hashlib.sha256(data.encode()).hexdigest())
            (out / "result.json").write_text(json.dumps(result), encoding="utf8")
            print(result, flush=True)
            if name == "replay-e2e":
                original = result
            elif (code or result["stderrBytes"] or result.get("submitted") != 2 * rounds
                  or result.get("sha256") != original.get("sha256")):
                raise RuntimeError(f"Exit or replay mismatch in {out}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prototype", type=Path)
    parser.add_argument("src", type=Path, help="exported repository under the run.ps1 lab")
    parser.add_argument("--prepare-only", action="store_true")
    parser.add_argument("--corner", action="store_true",
                        help="Compare original (can crash) and repaired WGC child on a small private black window")
    args = parser.parse_args()
    tmp = Path(tempfile.mkdtemp(prefix="honghud-06-exit-"))
    print(tmp, flush=True)
    for name, expected in FILES.items():
        data = (args.prototype / name).read_bytes()
        if hashlib.sha256(data).hexdigest() != expected:
            raise ValueError(f"Unexpected prototype version in {name}")
        (tmp / name).write_bytes(data)
    source = (tmp / "replay-e2e.py").read_text(encoding="utf8")
    env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1", PYTHONUTF8="1",
               CUPY_CACHE_DIR=str(tmp / "cupy"), CUDA_CACHE_PATH=str(tmp / "cuda_cache"))
    if args.corner:
        return compare_exit(args, tmp, env, source)
    for wgc, rounds in [(True, 1), (False, 1), (False, 13)]:
        name = ("original-" if wgc else "fixture-original-") + str(rounds)
        marker = "args=p.parse_args()"
        injection = WINDOW + ("" if wgc else NO_WGC) + "\nargs.hwnd=probe_hwnd"
        code = source.replace(marker, marker + injection) + "\nassert win32.DestroyWindow(probe_hwnd)\n"
        script = tmp / (name + ".py")
        script.write_text(code, encoding="utf8")
        if args.prepare_only:
            continue
        p = subprocess.run([sys.executable, "-X", "faulthandler", "-u", str(script),
                            str(args.src.resolve()), "0", str(tmp / (name + ".json")),
                            "--rounds", str(rounds)], env=env, cwd=tmp, capture_output=True,
                           creationflags=subprocess.CREATE_NO_WINDOW, timeout=60)
        (tmp / (name + ".out")).write_bytes(p.stdout)
        (tmp / (name + ".err")).write_bytes(p.stderr)
        result = dict(wgc=wgc, rounds=rounds, exit=p.returncode, stdout=p.stdout.decode("utf8", "replace"),
                      stderrBytes=len(p.stderr))
        (tmp / (name + ".result.json")).write_text(json.dumps(result), encoding="utf8")
        print(result, flush=True)


if __name__ == "__main__":
    main()
