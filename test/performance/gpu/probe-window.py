"""Probe the historical WGC/CUDA adapter with process-owned synthetic windows only."""
import argparse
import ctypes as c
from ctypes import wintypes as w
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
from time import perf_counter, sleep
from contextlib import contextmanager

HASH = {
    "bridge.dll": "b52ef4e42846d9aa251ee1a2bab311a78b069aa1de6a647ec218ed99c61522c4",
    "live-gpu.py": "d826d6a26cd4b3e60d6992d64e0abe7d857df5528783763b9aba4663b7cb1f9b",
    "gpu_locator.py": "ddb86a15b98c485fbe71f6fb162427c55c68d79ea08f48ff7a14926511b24857",
    "locate.cu": "89b7f8ed52a51edc1319b5f1dae53ce99cf170419982124c5b1dd3849e44b75f",
}

def check_files(root):
    for name, sha in HASH.items():
        if hashlib.sha256((root / name).read_bytes()).hexdigest() != sha:
            raise RuntimeError(f"Unknown prototype {name}")

def bind(library, symbol, result, *params):
    f = getattr(library, symbol)
    f.restype, f.argtypes = result, params
    return f

def ok(value):
    if not value:
        raise c.WinError(c.get_last_error())
    return value

def require(value, reason):
    if not value:
        raise RuntimeError(reason)

def event(kind, **fields):
    print(json.dumps(dict(event=kind, **fields), separators=(',', ':')), flush=True)

def marker(seq, quadrant):
    return [seq, 255-seq, 50+quadrant*40, 255]

# No external target, foreground query, mouse, input or screen DC. A small
# layered popup outside the virtual desktop takes its entire content from an
# explicit memory bitmap, including the marker and its inverse.
class Surface:
    def __init__(self, width, height, seq):
        u = c.WinDLL("user32", use_last_error=True)
        g = c.WinDLL("gdi32", use_last_error=True)
        metric = bind(u, "GetSystemMetrics", c.c_int, c.c_int)
        self.pos = w.POINT(metric(76)-1024, metric(77)-1024)
        self.active = bind(u, "GetActiveWindow", w.HWND)
        self.focus = bind(u, "GetFocus", w.HWND)
        self.owner = bind(u, "GetWindowThreadProcessId", w.DWORD, w.HWND, c.POINTER(w.DWORD))
        self.visible = bind(u, "IsWindowVisible", w.BOOL, w.HWND)
        self.rect = bind(u, "GetWindowRect", w.BOOL, w.HWND, c.POINTER(w.RECT))
        self.peek = bind(u, "PeekMessageW", w.BOOL, c.POINTER(w.MSG), w.HWND, w.UINT, w.UINT, w.UINT)
        self.dispatch = bind(u, "DispatchMessageW", c.c_ssize_t, c.POINTER(w.MSG))
        self.destroy = bind(u, "DestroyWindow", w.BOOL, w.HWND)
        self.flush = bind(c.WinDLL("dwmapi"), "DwmFlush", c.c_long)
        self.dc = bind(g, "CreateCompatibleDC", w.HDC, w.HDC)
        self.dib = bind(g, "CreateDIBSection", w.HBITMAP, w.HDC, w.LPVOID, w.UINT, c.POINTER(w.LPVOID), w.HANDLE, w.DWORD)
        self.select = bind(g, "SelectObject", w.HANDLE, w.HDC, w.HANDLE)
        self.free = bind(g, "DeleteObject", w.BOOL, w.HANDLE)
        self.drop = bind(g, "DeleteDC", w.BOOL, w.HDC)
        self.paint = bind(u, "UpdateLayeredWindow", w.BOOL, w.HWND, w.HDC, c.POINTER(w.POINT),
                          c.POINTER(w.SIZE), w.HDC, c.POINTER(w.POINT), w.COLORREF, w.LPVOID, w.DWORD)
        create = bind(u, "CreateWindowExW", w.HWND, w.DWORD, w.LPCWSTR, w.LPCWSTR, w.DWORD,
                      c.c_int, c.c_int, c.c_int, c.c_int, w.HWND, w.HMENU, w.HINSTANCE, w.LPVOID)
        show = bind(u, "SetWindowPos", w.BOOL, w.HWND, w.HWND, c.c_int, c.c_int, c.c_int, c.c_int, w.UINT)
        # NOACTIVATE | LAYERED | TRANSPARENT | TOOLWINDOW, POPUP
        self.hwnd = ok(create(0x080800A0, "STATIC", "", 0x80000000, self.pos.x, self.pos.y,
                              width, height, None, None, None, None))
        self.tid = c.WinDLL("kernel32").GetCurrentThreadId()
        try:
            self.send(width, height, seq)
            # HWND_BOTTOM, SWP_NOACTIVATE | SWP_SHOWWINDOW
            ok(show(self.hwnd, 1, self.pos.x, self.pos.y, width, height, 0x0050))
            self.pump()
            ok(self.visible(self.hwnd))
            self.sync()
        except BaseException:
            self.close()
            raise

    def close(self):
        if self.hwnd:
            ok(self.destroy(self.hwnd))
            self.hwnd = None

    def pump(self):
        require(self.hwnd is not None, "closed window")
        msg = w.MSG()
        while self.peek(c.byref(msg), self.hwnd, 0, 0, 1):
            self.dispatch(c.byref(msg))
        pid = w.DWORD()
        tid = self.owner(self.hwnd, c.byref(pid))
        require(pid.value == os.getpid() and tid == self.tid, "unexpected HWND owner")
        require(self.hwnd not in (self.active(), self.focus()), "window took focus")
        r = w.RECT()
        ok(self.rect(self.hwnd, c.byref(r)))
        require(r.right < self.pos.x+900 and r.bottom < self.pos.y+900, "window moved on screen")

    def sync(self):
        self.pump()
        require(self.flush() == 0, "DWM sync failed")
        self.pump()

    def send(self, width, height, seq):
        self.pump()
        dc = ok(self.dc(None))
        try:
            header = (c.c_uint32 * 10)(40, width, -height, 0x00200001)
            bits = w.LPVOID()
            bm = ok(self.dib(dc, c.byref(header), 0, c.byref(bits), None, 0))
            try:
                require(width % 2 == 0 and height % 2 == 0, "expected even dimensions")
                blocks = [bytes(marker(seq, q))*(width//2) for q in range(4)]
                raw = (blocks[0]+blocks[1])*(height//2) + (blocks[2]+blocks[3])*(height//2)
                c.memmove(bits, raw, len(raw))
                old = ok(self.select(dc, bm))
                try:
                    blend = (c.c_ubyte * 4)(0, 0, 255, 1)
                    ok(self.paint(self.hwnd, None, c.byref(self.pos), c.byref(w.SIZE(width, height)),
                                  dc, c.byref(w.POINT(0,0)), 0, c.byref(blend), 2))
                finally:
                    ok(self.select(dc, old))
            finally:
                ok(self.free(bm))
        finally:
            ok(self.drop(dc))
        self.sync()

@contextmanager
def capture(prototype, target):
    target.pump()
    cap = prototype.Capture(target.hwnd)
    try:
        pin = bind(c.WinDLL("kernel32", use_last_error=True), "GetModuleHandleExW",
                   w.BOOL, w.DWORD, w.LPCWSTR, c.POINTER(w.HMODULE))
        module = w.HMODULE()
        ok(pin(1, "GraphicsCapture.dll", c.byref(module)))
        yield cap
    finally:
        cap.close()

def get(cap):
    image = cap.get()
    if image is None:
        return None
    height, width, _ = image.shape
    seq = None
    for q in range(4):
        x = (1 + (q % 2)*2) * width // 4
        y = (1 + (q // 2)*2) * height // 4
        bgra = cap.pixel_buffer[y, x].get().tolist()
        if seq is None:
            seq = bgra[0]
        require(bgra == marker(seq, q), "unknown or mixed BGRA markers")
        require(image[y, x].get().tolist() == bgra[:3], "BGR transfer differs")
    return [width, height, seq]

def wait_frame(cap, target, shape, seq, kind):
    target.pump()
    begin = perf_counter()
    seen = []
    refresh = begin + .08
    refresh_count = 0
    while perf_counter() < begin + 2.0:
        target.pump()
        frame = get(cap)
        if frame is not None:
            seen.append(frame)
            if frame == [*shape, seq]:
                event(kind, seen=seen, repeated=refresh_count, ms=round((perf_counter()-begin)*1000, 3))
                return
        if perf_counter() > refresh:
            target.send(*shape, seq)
            refresh_count += 1
            refresh += .08
        sleep(.004)
    event("timeout", stage=kind, seen=seen)
    raise RuntimeError("missing synthetic frame")

def mapped_shutdown(cap, window, shape, seq):
    window.send(*shape, seq)
    array, width, height = c.c_void_p(), c.c_uint32(), c.c_uint32()
    args = (cap.handle, c.byref(array), c.byref(width), c.byref(height))
    deadline = perf_counter()+.4
    while perf_counter()<deadline:
        window.pump()
        result = cap.dll.capture_frame(*args)
        if result == 0:
            sleep(.003)
            continue
        require(result == 1 and array.value and (width.value,height.value)==shape, "unexpected mapped frame")
        busy = cap.dll.capture_frame(*args)
        require(busy == -2, "duplicate lease not refused")
        event("close_mapped",busy=busy)
        # The historical capture_close unmaps and closes an outstanding frame.
        return
    raise RuntimeError("mapped shutdown frame missing")

def exercise(p, first):
    flags = bind(c.WinDLL("user32",use_last_error=True), "SetThreadDpiAwarenessContext", w.HANDLE, w.HANDLE)
    previous = ok(flags(-4))  # Private worker thread only, PER_MONITOR_AWARE_V2
    try:
        size = (160, 96)
        window = Surface(*size, first)
        start_hwnd = window.hwnd
        try:
            with capture(p, window) as cap:
                wait_frame(cap, window, size, first, "open")
                start = perf_counter()
                for seq in range(first+1, first+13):
                    window.send(*size, seq)
                event("stalled_reader", produced=12, ms=round((perf_counter()-start)*1000,3))
                wait_frame(cap, window, size, first+12, "resume")
                window.send(*size, first+13)
                wait_frame(cap, window, size, first+13, "advance")
                size = (224,132)
                window.send(*size, first+14)
                wait_frame(cap, window, size, first+14, "resize")
                # Queue a final update and destroy the owned HWND while the
                # capture object still exists. Never publish a retired frame.
                window.send(*size, first+15)
                window.close()
                retired = []
                for _ in range(3):
                    frame = get(cap)
                    if frame is not None:
                        retired.append(frame)
                    sleep(.01)
                event("retired",seen=retired)
        finally:
            window.close()
        size = (128,88)
        window = Surface(*size, first+16)
        try:
            require(window.hwnd != start_hwnd, "expected different window")
            with capture(p, window) as cap:
                wait_frame(cap, window, size, first+16, "recreated")
                mapped_shutdown(cap, window, size, first+17)
            window.send(*size, first+18)
            with capture(p, window) as cap:
                wait_frame(cap, window, size, first+18, "reopened")
        finally:
            window.close()
    finally:
        ok(flags(previous))

def child(first):
    root = Path.cwd()
    check_files(root)
    sys.path.insert(0, str(root))
    spec = importlib.util.spec_from_file_location("probe", root/"live-gpu.py")
    p = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(p)
    p.cp.cuda.Device(0).use()
    p.cp.zeros(1).get()
    exercise(p, first)
    event("done")

def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("prototype", type=Path)
    cli.add_argument("out", type=Path)
    args = cli.parse_args()
    check_files(args.prototype)
    args.out.mkdir(exist_ok=False)
    for name in HASH:
        (args.out/name).write_bytes((args.prototype/name).read_bytes())
    env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1", PYTHONUTF8="1",
               CUPY_CACHE_DIR=str(args.out.resolve()/"cupy"), CUDA_CACHE_PATH=str(args.out.resolve()/"cuda_cache"))
    for n in range(2):
        r = subprocess.run([sys.executable,"-X","faulthandler","-u",str(Path(__file__).resolve()),"--child",str(20+n*100)],
                           creationflags=subprocess.CREATE_NO_WINDOW, env=env, cwd=args.out, capture_output=True, timeout=35)
        (args.out/f"run{n}.jsonl").write_bytes(r.stdout)
        (args.out/f"run{n}.err").write_bytes(r.stderr)
        print(r.stdout.decode("utf8","replace"))
        event("exit", code=r.returncode, stderr=len(r.stderr))
        require(r.returncode==0 and not r.stderr,"child process failed")

if __name__ == "__main__":
    if sys.argv[1:2]==["--child"]:
        child(int(sys.argv[2]))
    else:
        main()
