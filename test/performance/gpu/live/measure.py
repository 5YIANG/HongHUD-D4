import argparse
import ctypes as c
from ctypes import wintypes as w
from contextlib import contextmanager
from datetime import datetime, timezone
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import threading
from time import perf_counter, sleep
from resident import Resident, Matcher, prepare, elapsed, emit

root = Path(__file__).resolve().parent
lab = root.parent
u = c.WinDLL('user32', use_last_error=True)
k = c.WinDLL('kernel32', use_last_error=True)

def bind(lib, name, output, *inputs):
    fn = getattr(lib, name)
    fn.restype, fn.argtypes = output, inputs
    return fn

foreground = bind(u, 'GetForegroundWindow', w.HWND)
owner = bind(u, 'GetWindowThreadProcessId', w.DWORD, w.HWND, c.POINTER(w.DWORD))
title = bind(u, 'GetWindowTextW', c.c_int, w.HWND, w.LPWSTR, c.c_int)
bounds = bind(u, 'GetWindowRect', w.BOOL, w.HWND, c.POINTER(w.RECT))
cursor = bind(u, 'GetCursorPos', w.BOOL, c.POINTER(w.POINT))
iconic = bind(u, 'IsIconic', w.BOOL, w.HWND)
open_process = bind(k, 'OpenProcess', w.HANDLE, w.DWORD, w.BOOL, w.DWORD)
close_handle = bind(k, 'CloseHandle', w.BOOL, w.HANDLE)
times = bind(k, 'GetProcessTimes', w.BOOL, w.HANDLE, *([c.POINTER(c.c_uint64)]*4))
pin = bind(k, 'GetModuleHandleExW', w.BOOL, w.DWORD, w.LPCWSTR, c.POINTER(w.HMODULE))
set_dpi = bind(u, 'SetProcessDpiAwarenessContext', w.BOOL, c.c_void_p)
SLOTS = ((1945,1015), (2018,1012))

def clock():
    return datetime.now(timezone.utc).isoformat(timespec='milliseconds')

def owner_ok(hwnd,pid):
    value = w.DWORD()
    text = c.create_unicode_buffer(128)
    owner(hwnd,c.byref(value))
    if not title(hwnd, text, len(text)):
        return False
    return value.value == pid and text.value.replace(' ','') in ('暗黑破坏神IV', 'DiabloIV')

def rect(hwnd):
    r = w.RECT()
    if not bounds(hwnd,c.byref(r)):
        return None
    return (r.left, r.top, r.right-r.left, r.bottom-r.top)

def point(origin):
    p = w.POINT()
    if not cursor(c.byref(p)):
        return None
    for idx,(x,y) in enumerate(SLOTS):
        if abs(p.x-origin[0]-x) <= 20 and abs(p.y-origin[1]-y) <= 22:
            return idx
    return None

def cpu_seconds(handle):
    a,b,x,y = [c.c_uint64() for _ in range(4)]
    if not times(handle,c.byref(a),c.byref(b),c.byref(x),c.byref(y)):
        return None
    return (x.value+y.value)*1e-7

@contextmanager
def monitor(out, game, helpers):
    handles = []
    smi = None
    thread = None
    try:
        for pid in [game,*helpers]:
            h = open_process(0x1000,False,pid)
            if not h:
                raise c.WinError(c.get_last_error())
            handles.append(h)
        smi = subprocess.Popen(['nvidia-smi','-i','0','--query-gpu=utilization.gpu,memory.used',
                                '--format=csv,noheader,nounits','--loop-ms=600'],
                               creationflags=subprocess.CREATE_NO_WINDOW,
                               stdout=subprocess.PIPE,stdin=subprocess.DEVNULL,text=True)
        def poll():
            with (out/'load.jsonl').open('w', encoding='utf8',buffering=1) as f:
                previous = perf_counter()
                prev = [cpu_seconds(h) for h in handles]
                for line in smi.stdout:
                    now = perf_counter()
                    values = [cpu_seconds(h) for h in handles]
                    parts = [v.strip() for v in line.split(',')]
                    if len(parts)!=2 or any(not v.isdigit() for v in parts):
                        continue
                    if None in values or None in prev:
                        break
                    cpus=[round(100*(v-u)/(now-previous)/(os.cpu_count() or 1),4)
                          for u,v in zip(prev,values)]
                    print(emit(dict(utc=clock(),dt=round(now-previous,4),game_cpu=cpus[0],
                                    overlay_cpu=round(sum(cpus[1:]),4),gpu=int(parts[0]),
                                    used_mib=int(parts[1]))),file=f)
                    previous,prev = now,values
        thread=threading.Thread(target=poll,daemon=True)
        thread.start()
        yield
    finally:
        if smi and smi.poll() is None:
            smi.terminate()
            smi.wait(timeout=3)
        if thread:
            thread.join(timeout=2)
        for h in handles:
            close_handle(h)

@contextmanager
def live_matcher():
    m=Matcher.__new__(Matcher)
    m.proc=subprocess.Popen([str(root/'matcher.exe'),'--exact','equipment_replay::baseline::resident::live',
                             '--ignored','--nocapture'],cwd=lab/'resident/overlay_native',
                             creationflags=subprocess.CREATE_NO_WINDOW,stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    try:
        if m.receive().get('ready') is not True:
            raise RuntimeError("Matching bridge did not initialize")
        yield m
    finally:
        m.proc.stdin.close()
        if m.proc.wait(timeout=5) != 0:
            raise RuntimeError("Matching bridge did not exit cleanly")

def prepare_live(old, out):
    prepare(old, out)
    files=runpy.run_path(str(root/'probe-exit.py'))['FILES']
    for name in ('bridge.dll','end-to-end.py','live-gpu.py'):
        data=(old/name).read_bytes()
        if hashlib.sha256(data).hexdigest()!=files[name]:
            raise RuntimeError(f"Unexpected prototype version in {name}")
        (out/name).write_bytes(data)
    for var,cache in (('CUDA_CACHE_PATH','cuda_cache'),('CUPY_CACHE_DIR','cupy')):
        os.environ[var]=str(lab/'resident'/cache)

def game(args, out, engine, stop):
    if not owner_ok(args.hwnd,args.pid):
        raise RuntimeError('PID/HWND or game title mismatch')
    start=perf_counter()
    gpu=Resident(lab/'resident',out,False)
    spec=importlib.util.spec_from_file_location("prototype",out/"end-to-end.py")
    prototype=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(prototype)
    gpu.r.cp.cuda.Device(0).use()
    gpu.r.cp.zeros(1).get()
    init_import=elapsed(start)
    hwnd=args.hwnd
    if not owner_ok(hwnd,args.pid):
        raise RuntimeError("Target changed")
    origin=rect(hwnd)
    if not origin or origin[2:]!=(2560,1440):
        raise RuntimeError(f"Expected 2560x1440 game bounds, got {origin}")
    capture=prototype.capture_mod.Capture(hwnd)
    overlay=None
    try:
        module=w.HMODULE()
        if not pin(1,'GraphicsCapture.dll',c.byref(module)):
            raise c.WinError(c.get_last_error())
        overlay=prototype.overlay_setup(capture.dll,hwnd,2560,1440)
        draw=lambda rows,on: prototype.draw(capture.dll,overlay,rows,on)
        draw([],False)
        gpu.loc=gpu.locator((1440,2560,3))
        with (out/'live.jsonl').open('w',encoding='utf8',buffering=1) as log:
            at=perf_counter()
            def event(kind,**values):
                print(emit(dict(utc=clock(),ms=elapsed(at),event=kind,**values)),file=log)
            def active():
                return (foreground()==hwnd and not iconic(hwnd) and owner_ok(hwnd,args.pid)
                        and rect(hwnd)==origin)
            slot=None
            shown=False
            tested=False
            geom=None
            first=None
            hover=at
            next_scan=at
            attempts=0
            frames=0
            def clear(reason):
                nonlocal shown
                if shown:
                    t=perf_counter()
                    draw([],False)
                    event("clear",reason=reason,draw_ms=elapsed(t))
                    shown=False
            def stable(a,b):
                return (a and b and len(a)==len(b)==2
                        and all(abs(v[0]-z[0])<=25 and abs(v[1]-z[1])<=45 for v,z in zip(a,b)))
            def capture_frame():
                t=perf_counter()
                frame=capture.get()
                if frame is not None:
                    gpu.r.sync()
                    if frame.shape!=(1440,2560,3):
                        raise RuntimeError("Unexpected game capture size")
                return frame,elapsed(t)
            event("ready",cupy_import_ms=init_import)
            (out/'ready').write_text(clock())
            while not stop():
                if not owner_ok(hwnd,args.pid):
                    break
                focused=active()
                current=point(origin) if focused else None
                if current!=slot:
                    clear('slot' if focused else 'focus')
                    slot=current
                    tested=False
                    geom=first=None
                    hover=next_scan=perf_counter()
                    attempts=0
                    event('move',slot=slot)
                if not focused or perf_counter()<next_scan:
                    sleep(.008 if focused else .05)
                    continue
                next_scan=perf_counter()+(.070 if tested or slot is None else .030)
                frame,grab=capture_frame()
                if frame is None:
                    continue
                frames+=1
                if slot is None:
                    event("idle",capture_ms=grab)
                    continue
                gpu.bgr=frame
                gpu.bgra=capture.pixel_buffer
                t=perf_counter()
                found=gpu.locate(SLOTS[slot][0])
                locate=elapsed(t)
                event("frame",slot=slot,capture_ms=grab,locate_ms=locate,locator_reads=gpu.events,crops=found)
                if len(found)!=2:
                    clear('no-comparison')
                    geom=first=None
                    tested=False
                    continue
                if not stable(geom,found):
                    clear('geometry')
                    geom=found
                    first=elapsed(hover)
                    tested=False
                    continue
                if tested or elapsed(hover)<135 or attempts>=3:
                    continue
                attempts+=1
                scan_start=elapsed(hover)
                init=0
                if not gpu.sessions:
                    t=perf_counter()
                    gpu.start()
                    init=elapsed(t)
                cards=[]
                for i,crop in enumerate(found):
                    if stop() or not active() or point(origin)!=slot:
                        break
                    gpu.events.clear()
                    t=perf_counter()
                    raw=gpu.pixels(crop)
                    config=engine.send(dict(id="smith",side=i,crop=crop),raw)
                    config_ms=elapsed(t)
                    t=perf_counter()
                    lines=gpu.recognize(crop,config)
                    ocr=elapsed(t)
                    result=engine.send(lines)
                    cards.append(dict(side=i,crop=crop,reads=gpu.events.copy(),ocr_ms=ocr,
                                      config_ms=config_ms,ready_ms=elapsed(hover),**config,**result))
                stale=stop() or not active() or point(origin)!=slot or len(cards)!=2
                if not stale:
                    latest,_=capture_frame()
                    if latest is not None:
                        latest_boxes=gpu.loc.find(latest,SLOTS[slot][0])
                        stale=not stable(found,latest_boxes)
                valid=not stale and all(card['chest'] for card in cards)
                marks=[r for card in cards for r in card['rows']]
                present=None
                if valid and marks and active() and point(origin)==slot and not stop():
                    t=perf_counter()
                    draw(marks,True)
                    present=elapsed(t)
                    shown=tested=True
                else:
                    clear('stale' if stale else 'unmatched')
                event('result',slot=slot,first_locate_ms=first,scan_ms=scan_start,init_ms=init,cards=cards,
                      stale=stale,submitted=present is not None,draw_ms=present,end_ms=elapsed(hover))
                if not tested:
                    next_scan=perf_counter()+.12
            clear('stop')
            event('end',frames=frames)
    finally:
        try:
            if overlay:
                try:
                    draw([],False)
                finally:
                    capture.dll.gpu_overlay_close(overlay)
        finally:
            capture.close()

def main():
    p=argparse.ArgumentParser()
    p.add_argument('--out',type=Path,required=True)
    p.add_argument('--old',type=Path,required=True)
    p.add_argument('--pid',type=int,required=True)
    p.add_argument('--hwnd',type=int,required=True)
    p.add_argument('--overlay-pid',type=int,default=0)
    p.add_argument('--seconds',type=int,default=90)
    p.add_argument('--monitor-only',action='store_true')
    p.add_argument('--offline',action='store_true')
    a=p.parse_args()
    set_dpi(c.c_void_p(-4))
    out=a.out
    deadline=perf_counter()+min(90,max(1,a.seconds))
    stop=lambda: (out/'stop').exists() or perf_counter()>=deadline
    if a.offline:
        prepare_live(a.old,out)
        with live_matcher() as m:
            pix=bytes(180*320*4)
            conf=m.send(dict(id='smith',side=0,crop=[500,80,180,320]),pix)
            verdict=m.send([])
            print(emit(dict(config=conf,empty=verdict)))
        return
    if not owner_ok(a.hwnd,a.pid):
        raise RuntimeError('PID/HWND or game title mismatch')
    if a.monitor_only:
        with monitor(out,a.pid,[a.overlay_pid] if a.overlay_pid else []):
            (out/'ready').write_text(clock())
            while not stop() and owner_ok(a.hwnd,a.pid):
                sleep(.05)
    else:
        prepare_live(a.old,out)
        with live_matcher() as engine,monitor(out,a.pid,[os.getpid(),engine.proc.pid]):
            game(a,out,engine,stop)
    (out/'done').write_text(clock())

if __name__=='__main__':
    main()
