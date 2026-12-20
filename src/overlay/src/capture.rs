use crate::telemetry::{self, Level};
mod readback;
use windows::core::{factory, Error, Interface};
use std::time::{Duration, Instant};
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_CPU_ACCESS_READ,
    D3D11_BOX, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{
    BitBlt, ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, SRCCOPY,
};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowTextW, IsWindow,
    SM_CXSCREEN, SM_CYSCREEN,
};

#[derive(Clone, Copy)]
pub enum CaptureStatus {
    NewFrame,
    Unchanged,
    Error,
}

#[derive(Clone, Copy, Debug)]
pub enum CaptureScene {
    Idle,
    Equipment,
    Tree,
    Warplan,
}

#[derive(Default)]
pub struct CapturePace {
    next: Option<Instant>,
    active_until: Option<Instant>,
    equipment_hover: Option<EquipmentHover>,
    recovered_hover: bool,
    still_samples: usize,
}

enum EquipmentHover {
    Waiting(Instant),
    Confirming { started: Instant },
    Finished,
}

const EQUIPMENT_ACTIVE_INTERVAL: Duration = Duration::from_millis(30);
const EQUIPMENT_HOVER_WINDOW: Duration = Duration::from_millis(320);
const EQUIPMENT_CONFIRMATION_WINDOW: Duration = Duration::from_millis(100);

impl CapturePace {
    pub fn ready(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }

    pub fn wake(&mut self) {
        *self = Self::default();
    }

    pub fn expedite(&mut self, now: Instant, interval: Duration) {
        let deadline = now + interval;
        self.next = Some(self.next.map_or(deadline, |next| next.min(deadline)));
    }

    pub fn expedite_confirmation(&mut self, now: Instant) {
        self.expedite(now, Duration::from_millis(16));
    }

    pub fn activity(&mut self, now: Instant, scene: CaptureScene) {
        let ms = match scene {
            CaptureScene::Idle => return,
            CaptureScene::Equipment => 150,
            CaptureScene::Tree | CaptureScene::Warplan => 100,
        };
        self.start_burst(now, Duration::from_millis(ms));
    }

    pub fn equipment_hover(&mut self, now: Instant) {
        self.equipment_hover = Some(EquipmentHover::Waiting(now));
        self.recovered_hover = false;
        // Keep sampling through the tooltip's hover delay and fade-in.
        self.start_burst(now, EQUIPMENT_HOVER_WINDOW);
    }

    pub fn equipment_hover_started(&self) -> Option<Instant> {
        match self.equipment_hover {
            Some(EquipmentHover::Waiting(started) | EquipmentHover::Confirming { started, .. }) => {
                Some(started)
            }
            _ => None,
        }
    }

    pub fn observe_equipment_hover(&mut self, now: Instant, ocr_ready: bool) {
        if ocr_ready {
            self.finish_equipment_hover();
        } else if let Some(EquipmentHover::Waiting(started)) = self.equipment_hover {
            self.equipment_hover = Some(EquipmentHover::Confirming { started });
            self.active_until = Some(now + EQUIPMENT_CONFIRMATION_WINDOW);
        }
    }

    // A fading rail from the previous slot can consume all available
    // confirmation reads before the new card exists. Only after the
    // scanner discarded it, resume this pointer move's original wait.
    pub fn recover_equipment_hover(&mut self, now: Instant) -> bool {
        let Some(EquipmentHover::Confirming { started, .. }) = self.equipment_hover else {
            return false;
        };
        let until = started + EQUIPMENT_HOVER_WINDOW;
        if self.recovered_hover || now + EQUIPMENT_CONFIRMATION_WINDOW > until {
            return false;
        }
        self.recovered_hover = true;
        self.equipment_hover = Some(EquipmentHover::Waiting(started));
        self.active_until = Some(until);
        true
    }

    fn finish_equipment_hover(&mut self) {
        self.equipment_hover = Some(EquipmentHover::Finished);
        self.active_until = None;
    }

    pub fn equipment_scan_activity(&mut self, now: Instant) {
        // A hover owns its burst. Later scanner activity cannot rearm it.
        if self.equipment_hover.is_none() {
            self.activity(now, CaptureScene::Equipment);
        }
    }

    fn start_burst(&mut self, now: Instant, duration: Duration) {
        // A new burst can interrupt a long wait. Repeated input during that
        // burst extends it without skipping the minimum readback interval.
        if !self.active(now) {
            self.next = None;
        }
        self.active_until = Some(now + duration);
        self.still_samples = 0;
    }

    fn active(&self, now: Instant) -> bool {
        self.active_until.is_some_and(|until| now < until)
    }

    pub fn sampled(&mut self, now: Instant, status: CaptureStatus, scene: CaptureScene) {
        // Keep the last confirmation opportunity. An empty WGC poll does
        // not prove stability and must not consume a fresh-frame allowance.
        if matches!(scene, CaptureScene::Equipment)
            && matches!(self.equipment_hover, Some(EquipmentHover::Confirming { .. }))
            && !self.active(now)
        {
            self.finish_equipment_hover();
        }
        // WGC can keep delivering frames for an otherwise static UI, so
        // only scene or input activity keeps an active scene in its burst.
        let interval = match (status, scene, self.active(now)) {
            (CaptureStatus::Error, _, _) => Duration::from_millis(30),
            (_, CaptureScene::Idle, _) => Duration::from_millis(96),
            // Only a located card gets fast reads, bounded by the original
            // 100 ms window. Blank space remains at 30 ms.
            (_, CaptureScene::Equipment, true) if matches!(
                self.equipment_hover, Some(EquipmentHover::Confirming { .. })
            ) => match status {
                CaptureStatus::Unchanged => Duration::from_millis(3),
                _ => Duration::from_millis(14),
            },
            (_, CaptureScene::Equipment, true) => EQUIPMENT_ACTIVE_INTERVAL,
            (_, CaptureScene::Equipment, false) => Duration::from_millis(70),
            (_, CaptureScene::Tree | CaptureScene::Warplan, true) => Duration::from_millis(16),
            (_, CaptureScene::Tree | CaptureScene::Warplan, false) => {
                // The war plan is fixed while its tab, cursor and readings
                // are still. Avoid copying a full 1440p frame at tree rates.
                let delays = if matches!(scene, CaptureScene::Warplan) {
                    [32, 48, 64, 112]
                } else {
                    [24, 32, 48, 64]
                };
                let delay = delays[self.still_samples];
                self.still_samples = (self.still_samples + 1).min(delays.len() - 1);
                Duration::from_millis(delay)
            }
        };
        self.next = Some(now + interval);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowTarget {
    pub hwnd: HWND,
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
}

impl WindowTarget {
    pub fn local_pointer(self, x: i32, y: i32) -> (i32, i32) {
        (x - self.left, y - self.top)
    }

    pub fn same_surface(self, other: Self) -> bool {
        (self.hwnd, self.width, self.height) == (other.hwnd, other.width, other.height)
    }
}

fn game_title(title: &str) -> bool {
    matches!(title.trim(), "Diablo IV" | "Diablo® IV" | "暗黑破坏神IV" | "暗黑破坏神 IV" | "暗黑破坏神Ⅳ" | "暗黑破壞神IV" | "暗黑破壞神 IV")
}

pub fn get_mouse_state() -> (i32, i32, bool) {
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let lbtn = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
        (pt.x, pt.y, lbtn)
    }
}

fn client_offset(target: WindowTarget, size: (usize, usize), outer: RECT) -> Option<(usize, usize)> {
    if (outer.right - outer.left, outer.bottom - outer.top) != (size.0 as i32, size.1 as i32) {
        return None;
    }
    let x = usize::try_from(target.left - outer.left).ok()?;
    let y = usize::try_from(target.top - outer.top).ok()?;
    (x + target.width <= size.0 && y + target.height <= size.1).then_some((x, y))
}

fn capture_origin(target: WindowTarget, size: (usize, usize)) -> Option<(usize, usize)> {
    if size == (target.width, target.height) {
        return Some((0, 0));
    }
    let mut outer = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(
            target.hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut outer as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        ).is_ok() {
            if let Some(offset) = client_offset(target, size, outer) {
                return Some(offset);
            }
        }
        GetWindowRect(target.hwnd, &mut outer).ok()?;
    }
    client_offset(target, size, outer)
}

#[test]
fn wgc_client_coordinates_exclude_chrome_and_reject_stale_frames() {
    let target = WindowTarget { hwnd: HWND::default(), left: 0, top: 38, width: 2560, height: 1351 };
    let outer = RECT { left: -1, top: 0, right: 2561, bottom: 1390 };
    assert_eq!(client_offset(target, (2562, 1390), outer), Some((1, 38)));
    assert_eq!(client_offset(target, (2560, 1440), outer), None);
    assert_eq!(client_offset(WindowTarget { top: 40, ..target }, (2562, 1390), outer), None);
    let full = WindowTarget { top: 0, height: 1440, ..target };
    assert_eq!(capture_origin(full, (2560, 1440)), Some((0, 0)));
}

/// Mouse, GDI, overlay and analysis all use the game's client rectangle.
pub fn get_foreground_diablo() -> Option<WindowTarget> {
    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len <= 0 {
            return None;
        }
        let title = String::from_utf16_lossy(&buf[..len as usize]);
        if !game_title(&title) {
            return None;
        }
        let mut r = RECT::default();
        let mut origin = POINT::default();
        GetClientRect(hwnd, &mut r).ok()?;
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return None;
        }
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w < 640 || h < 480 {
            return None;
        }
        Some(WindowTarget {
            hwnd,
            left: origin.x,
            top: origin.y,
            width: w as usize,
            height: h as usize,
        })
    }
}

pub fn primary_screen_size() -> (usize, usize) {
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN).max(640) as usize;
        let h = GetSystemMetrics(SM_CYSCREEN).max(480) as usize;
        (w, h)
    }
}

/// Single-Window Windows.Graphics.Capture (WGC) backend (`CreateForWindow(d4_hwnd)`):
/// - Captures ONLY the Diablo IV window (never the full desktop / taskbar / other apps)
/// - Does NOT compete with RustDesk's monitor capture session
/// - Automatically hides cursor & Win11 yellow border
/// - Lazily created when Diablo IV is active and automatically rebuilt on HWND/size change
struct WgcWindowBackend {
    trace_frames: bool,
    source_time: Option<i64>,
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    winrt_device: IDirect3DDevice,
    _item: GraphicsCaptureItem,
    frame_pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    staging: Option<((usize, usize), ID3D11Texture2D)>,
    width: usize,
    height: usize,
}

impl WgcWindowBackend {
    fn try_new(hwnd: HWND) -> windows::core::Result<Self> {
        unsafe {
            if hwnd.0.is_null() || !IsWindow(hwnd).as_bool() {
                return Err(Error::new(E_INVALIDARG, "Invalid capture window"));
            }
            let mut device = None;
            let mut ctx = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )?;
            let device = device.ok_or_else(|| Error::new(E_FAIL, "Missing D3D11 device"))?;
            let ctx = ctx.ok_or_else(|| Error::new(E_FAIL, "Missing D3D11 context"))?;
            let dxgi_dev: IDXGIDevice = device.cast()?;
            let inspectable = CreateDirect3D11DeviceFromDXGIDevice(&dxgi_dev)?;
            let winrt_device: IDirect3DDevice = inspectable.cast()?;

            // Capture ONLY the Diablo IV HWND (NOT the whole monitor!)
            let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            let item: GraphicsCaptureItem = interop.CreateForWindow(hwnd)?;
            let size = item.Size()?;
            if size.Width <= 0 || size.Height <= 0 {
                return Err(Error::new(E_FAIL, "Capture window has no drawable area"));
            }

            let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                &winrt_device,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                size,
            )?;
            let session = frame_pool.CreateCaptureSession(&item)?;
            let _ = session.SetIsCursorCaptureEnabled(false);
            let _ = session.SetIsBorderRequired(false);
            session.StartCapture()?;

            Ok(Self {
                trace_frames: std::env::var_os("D4_AFFIX_TRACE").is_some(),
                source_time: None,
                device,
                ctx,
                winrt_device,
                _item: item,
                frame_pool,
                session,
                staging: None,
                width: size.Width as usize,
                height: size.Height as usize,
            })
        }
    }

    fn drain_latest_frame(&mut self) -> Result<Direct3D11CaptureFrame, CaptureStatus> {
        let mut latest: Option<Direct3D11CaptureFrame> = None;
        while let Ok(frame) = self.frame_pool.TryGetNextFrame() {
            if let Some(old) = latest.replace(frame) {
                let _ = old.Close();
            }
        }
        let frame = latest.ok_or(CaptureStatus::Unchanged)?;
        let Ok(size) = frame.ContentSize() else {
            let _ = frame.Close();
            return Err(CaptureStatus::Error);
        };
        if size.Width <= 0 || size.Height <= 0 {
            let _ = frame.Close();
            return Err(CaptureStatus::Unchanged);
        }
        if (self.width, self.height) != (size.Width as usize, size.Height as usize) {
            // The first resized frame still uses the old pool's texture dimensions.
            let _ = frame.Close();
            self.frame_pool
                .Recreate(
                    &self.winrt_device,
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    2,
                    size,
                )
                .map_err(|_| CaptureStatus::Error)?;
            (self.width, self.height) = (size.Width as usize, size.Height as usize);
            self.staging = None;
            return Err(CaptureStatus::Unchanged);
        }
        Ok(frame)
    }

    fn grab(&mut self, target: WindowTarget, out_bgra: &mut Vec<u8>) -> CaptureStatus {
        let frame = match self.drain_latest_frame() {
            Ok(frame) => frame,
            Err(status) => return status,
        };
        if self.trace_frames {
            self.source_time = frame.SystemRelativeTime().ok().map(|t| t.Duration);
        }
        unsafe {
            let Ok(surface) = frame.Surface() else {
                let _ = frame.Close();
                return CaptureStatus::Error;
            };
            let Ok(access) = surface.cast::<IDirect3DDxgiInterfaceAccess>() else {
                let _ = frame.Close();
                return CaptureStatus::Error;
            };
            let Ok(tex) = access.GetInterface::<ID3D11Texture2D>() else {
                let _ = frame.Close();
                return CaptureStatus::Error;
            };

            let mut desc = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut desc);
            let fw = desc.Width as usize;
            let fh = desc.Height as usize;
            if (fw, fh) != (self.width, self.height) {
                let _ = frame.Close();
                return CaptureStatus::Unchanged;
            }

            let Some((left, top)) = capture_origin(target, (fw, fh)) else {
                let _ = frame.Close();
                return CaptureStatus::Unchanged;
            };
            let size = (target.width, target.height);
            if self.staging.as_ref().map(|s| s.0) != Some(size) {
                let mut sdesc = desc;
                sdesc.Width = target.width as u32;
                sdesc.Height = target.height as u32;
                sdesc.Usage = D3D11_USAGE_STAGING;
                sdesc.BindFlags = 0;
                sdesc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
                sdesc.MiscFlags = 0;
                sdesc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
                let mut stg = None;
                if self
                    .device
                    .CreateTexture2D(&sdesc, None, Some(&mut stg))
                    .is_err()
                {
                    let _ = frame.Close();
                    return CaptureStatus::Error;
                }
                self.staging = stg.map(|tex| (size, tex));
            }

            let Some((_, staging)) = &self.staging else {
                let _ = frame.Close();
                return CaptureStatus::Error;
            };

            let _readback = crate::telemetry::span("capture_wgc_readback");
            if size == (fw, fh) {
                self.ctx.CopyResource(staging, &tex);
            } else {
                // The window frame is not part of the client's BGRA image.
                let region = D3D11_BOX {
                    left: left as u32,
                    top: top as u32,
                    front: 0,
                    right: (left + target.width) as u32,
                    bottom: (top + target.height) as u32,
                    back: 1,
                };
                self.ctx.CopySubresourceRegion(staging, 0, 0, 0, 0, &tex, 0, Some(&region));
            }
            let status = readback::receive(&self.ctx, staging, size, out_bgra);
            let _ = frame.Close();
            status
        }
    }
}

impl Drop for WgcWindowBackend {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.frame_pool.Close();
    }
}

struct GdiBackend {
    mem_dc: HDC,
    bitmap: HBITMAP,
    bits_ptr: *const u8,
    width: usize,
    height: usize,
}

impl GdiBackend {
    fn new(width: usize, height: usize) -> Option<Self> {
        unsafe {
            let screen_dc = GetDC(HWND::default());
            let mem_dc = CreateCompatibleDC(screen_dc);
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = width as i32;
            bmi.bmiHeader.biHeight = -(height as i32);
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB.0;
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bitmap =
                CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            SelectObject(mem_dc, bitmap);
            ReleaseDC(HWND::default(), screen_dc);
            Some(Self {
                mem_dc,
                bitmap,
                bits_ptr: bits as *const u8,
                width,
                height,
            })
        }
    }

    fn grab(&self, target: WindowTarget, out_bgra: &mut Vec<u8>) -> CaptureStatus {
        let _readback = crate::telemetry::span("capture_gdi_readback");
        unsafe {
            let screen_dc = GetDC(HWND::default());
            let ok = BitBlt(
                self.mem_dc,
                0,
                0,
                self.width as i32,
                self.height as i32,
                screen_dc,
                target.left,
                target.top,
                SRCCOPY,
            )
            .is_ok();
            ReleaseDC(HWND::default(), screen_dc);
            if !ok {
                return CaptureStatus::Error;
            }
            let total = self.width * self.height * 4;
            if out_bgra.len() != total {
                out_bgra.resize(total, 0);
            }
            let src = std::slice::from_raw_parts(self.bits_ptr, total);
            out_bgra.copy_from_slice(src);
            CaptureStatus::NewFrame
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_to_a_negative_monitor_preserves_only_window_local_coordinates() {
        let old = WindowTarget { hwnd: HWND::default(), left: 0, top: 0, width: 1920, height: 1080 };
        let moved = WindowTarget { left: -1920, top: 100, ..old };
        assert!(old.same_surface(moved));
        assert_ne!(old, moved);
        assert_eq!(old.local_pointer(20, 40), moved.local_pointer(-1900, 140));
        assert_eq!(moved.local_pointer(20, 40), (1940, -60));
        assert!(!old.same_surface(WindowTarget { width: 2560, ..old }));
        assert!(!old.same_surface(WindowTarget { height: 1200, ..old }));
        assert!(!old.same_surface(WindowTarget { hwnd: HWND(std::ptr::dangling_mut()), ..old }));
    }

    #[test]
    fn a_guide_or_launcher_in_the_foreground_is_not_the_game() {
        assert!(game_title("暗黑破坏神IV"));
        assert!(game_title("Diablo IV"));
        for title in ["暗黑破坏神IV 攻略", "Diablo IV – Battle.net", "暗黑破坏神IV - Google Chrome"] {
            assert!(!game_title(title));
        }
    }

    #[test]
    fn idle_readbacks_stay_at_96_ms_and_wake_resumes_immediately() {
        let start = Instant::now();
        let mut pace = CapturePace::default();
        let mut reads = 0;
        for ms in 0..1000 {
            let now = start + Duration::from_millis(ms);
            if pace.ready(now) {
                reads += 1;
                pace.sampled(now, CaptureStatus::NewFrame, CaptureScene::Idle);
            }
        }
        assert_eq!(reads, 11);
        println!("idle schedule allowed {reads} readbacks in 1 simulated second");
        pace.wake();
        assert!(pace.ready(start));
    }

    #[test]
    fn pending_scene_gets_a_prompt_follow_up_without_changing_the_idle_schedule() {
        let start = Instant::now();
        let mut pace = CapturePace::default();
        pace.sampled(start, CaptureStatus::NewFrame, CaptureScene::Idle);
        pace.expedite_confirmation(start);
        assert!(!pace.ready(start + Duration::from_millis(15)));
        let follow_up = start + Duration::from_millis(16);
        assert!(pace.ready(follow_up));

        pace.sampled(follow_up, CaptureStatus::Unchanged, CaptureScene::Idle);
        assert!(!pace.ready(follow_up + Duration::from_millis(95)));
        assert!(pace.ready(follow_up + Duration::from_millis(96)));
    }

    #[test]
    fn equipment_burst_wakes_at_once_and_repeated_motion_keeps_its_cap() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let scene = CaptureScene::Equipment;
        let mut pace = CapturePace::default();
        pace.sampled(start, CaptureStatus::NewFrame, scene);
        assert!(!pace.ready(at(69)));
        assert!(pace.ready(at(70)));
        pace.activity(at(20), scene);
        assert!(pace.ready(at(20)));
        pace.sampled(at(20), CaptureStatus::NewFrame, scene);
        pace.activity(at(29), scene);
        assert!(!pace.ready(at(49)));
        assert!(pace.ready(at(50)));
        pace.sampled(at(179), CaptureStatus::NewFrame, scene);
        assert!(!pace.ready(at(248)));
        assert!(pace.ready(at(249)));
    }

    #[test]
    fn equipment_hover_samples_through_fade_in_and_expires_over_blank_space() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let scene = CaptureScene::Equipment;
        let mut pace = CapturePace::default();
        pace.equipment_hover(start);
        pace.sampled(start, CaptureStatus::NewFrame, scene);
        pace.equipment_hover(at(10));
        assert!(!pace.ready(at(29)));
        assert!(pace.ready(at(30)));
        pace.sampled(at(270), CaptureStatus::NewFrame, scene);
        assert!(pace.ready(at(300)));
        pace.sampled(at(330), CaptureStatus::NewFrame, scene);
        assert!(!pace.ready(at(399)));
        assert!(pace.ready(at(400)));
    }

    #[test]
    fn confirming_hover_returns_to_equipment_idle_as_soon_as_ocr_is_ready() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let scene = CaptureScene::Equipment;
        let mut pace = CapturePace::default();
        pace.equipment_hover(start);
        assert_eq!(pace.equipment_hover_started(), Some(start));
        pace.observe_equipment_hover(at(210), false);
        pace.sampled(at(210), CaptureStatus::NewFrame, scene);
        assert!(!pace.ready(at(223)));
        assert!(pace.ready(at(224)));
        pace.observe_equipment_hover(at(240), true);
        pace.sampled(at(240), CaptureStatus::NewFrame, scene);
        pace.equipment_scan_activity(at(250));
        assert_eq!(pace.equipment_hover_started(), None);
        assert!(!pace.ready(at(309)));
        assert!(pace.ready(at(310)));
        pace.equipment_hover(at(260));
        assert!(pace.ready(at(260)));
        assert_eq!(pace.equipment_hover_started(), Some(at(260)));
        pace.wake();
        assert_eq!(pace.equipment_hover_started(), None);
    }

    #[test]
    fn equipment_confirmation_is_bounded_and_a_new_hover_replaces_it() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let scene = CaptureScene::Equipment;
        let mut pace = CapturePace::default();
        pace.equipment_hover(start);
        for ms in [200, 230, 260] {
            pace.observe_equipment_hover(at(ms), false);
            pace.sampled(at(ms), CaptureStatus::NewFrame, scene);
            assert!(pace.ready(at(ms + 30)));
        }
        pace.sampled(at(290), CaptureStatus::Unchanged, scene);
        assert!(!pace.ready(at(292)));
        assert!(pace.ready(at(293)));
        pace.sampled(at(293), CaptureStatus::Unchanged, scene);
        assert!(pace.ready(at(296)));
        pace.sampled(at(306), CaptureStatus::NewFrame, scene);
        assert_eq!(pace.equipment_hover_started(), None);
        assert!(!pace.ready(at(375)));
        assert!(pace.ready(at(376)));

        pace.equipment_hover(at(320));
        pace.observe_equipment_hover(at(520), false);
        pace.sampled(at(520), CaptureStatus::NewFrame, scene);
        pace.sampled(at(591), CaptureStatus::NewFrame, scene);
        assert!(pace.ready(at(607)));
        pace.equipment_hover(at(610));
        pace.observe_equipment_hover(at(820), false);
        pace.sampled(at(820), CaptureStatus::NewFrame, scene);
        pace.equipment_hover(at(825));
        assert_eq!(pace.equipment_hover_started(), Some(at(825)));
        assert!(pace.ready(at(850)));
        pace.sampled(at(950), CaptureStatus::NewFrame, scene);
        assert!(pace.ready(at(980)));
    }

    #[test]
    fn an_abandoned_rail_resumes_the_same_hover_until_real_confirmation() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let scene = CaptureScene::Equipment;
        let mut pace = CapturePace::default();
        pace.equipment_hover(start);
        // First-row slot 4. The early rail disappeared on two fresh
        // frames. The original cadence dropped to 70 ms at ~154 ms.
        pace.observe_equipment_hover(at(55), false);
        pace.sampled(at(55), CaptureStatus::NewFrame, scene);
        pace.sampled(at(88), CaptureStatus::NewFrame, scene);
        assert!(pace.recover_equipment_hover(at(121)));
        pace.sampled(at(121), CaptureStatus::NewFrame, scene);
        pace.sampled(at(154), CaptureStatus::NewFrame, scene);
        assert_eq!(pace.equipment_hover_started(), Some(start));
        assert!(!pace.ready(at(183)));
        assert!(pace.ready(at(184)));
        pace.sampled(at(184), CaptureStatus::NewFrame, scene);
        pace.observe_equipment_hover(at(215), false);
        pace.sampled(at(215), CaptureStatus::NewFrame, scene);
        assert!(pace.ready(at(245)));
        pace.observe_equipment_hover(at(245), true);
        pace.sampled(at(245), CaptureStatus::NewFrame, scene);
        pace.recover_equipment_hover(at(250));
        assert_eq!(pace.equipment_hover_started(), None);
        assert!(!pace.ready(at(314)));
        assert!(pace.ready(at(315)));
    }

    #[test]
    fn repeated_blanks_and_stationary_controller_frames_never_rearm_a_burst() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let scene = CaptureScene::Equipment;
        let mut pace = CapturePace::default();
        pace.recover_equipment_hover(start);
        pace.sampled(start, CaptureStatus::NewFrame, scene);
        assert!(!pace.ready(at(69)));
        pace.equipment_hover(at(100));
        pace.observe_equipment_hover(at(160), false);
        pace.recover_equipment_hover(at(220));
        assert_eq!(pace.active_until, Some(at(420)));
        pace.recover_equipment_hover(at(280));
        pace.sampled(at(420), CaptureStatus::NewFrame, scene);
        assert!(!pace.ready(at(489)));
        assert!(pace.ready(at(490)));
        pace.equipment_hover(at(500));
        pace.observe_equipment_hover(at(555), false);
        pace.recover_equipment_hover(at(615));
        pace.observe_equipment_hover(at(650), false);
        assert!(!pace.recover_equipment_hover(at(710)));
        assert_eq!(pace.active_until, Some(at(750)));
        pace.sampled(at(740), CaptureStatus::NewFrame, scene);
        assert!(pace.ready(at(756)));
        pace.sampled(at(756), CaptureStatus::NewFrame, scene);
        for frame in 0..60 {
            let ms = 756 + 70 * frame;
            pace.recover_equipment_hover(at(ms));
            assert!(!pace.ready(at(ms + 69)));
            assert!(pace.ready(at(ms + 70)));
            pace.sampled(at(ms + 70), CaptureStatus::NewFrame, scene);
        }
    }

    #[test]
    fn still_warplan_backs_off_and_input_can_wake_it() {
        let mut pace = CapturePace::default();
        let mut now = Instant::now();
        for ms in [32, 48, 64, 112, 112] {
            pace.sampled(now, CaptureStatus::NewFrame, CaptureScene::Warplan);
            assert!(!pace.ready(now + Duration::from_millis(ms - 1)));
            now += Duration::from_millis(ms);
            assert!(pace.ready(now));
        }
        pace.sampled(now, CaptureStatus::NewFrame, CaptureScene::Warplan);
        pace.activity(now, CaptureScene::Warplan);
        assert!(pace.ready(now));
        pace.sampled(now, CaptureStatus::NewFrame, CaptureScene::Warplan);
        assert!(!pace.ready(now + Duration::from_millis(15)));
        assert!(pace.ready(now + Duration::from_millis(16)));
    }

    #[test]
    fn tree_drag_and_tracking_back_off_even_when_frames_keep_arriving() {
        let mut now = Instant::now();
        let scene = CaptureScene::Tree;
        let mut pace = CapturePace::default();
        pace.activity(now, scene);
        pace.sampled(now, CaptureStatus::Unchanged, scene);
        assert!(!pace.ready(now + Duration::from_millis(15)));
        assert!(pace.ready(now + Duration::from_millis(16)));
        now += Duration::from_millis(100);
        for delay in [24, 32, 48, 64, 64] {
            pace.sampled(now, CaptureStatus::NewFrame, scene);
            assert!(!pace.ready(now + Duration::from_millis(delay - 1)));
            now += Duration::from_millis(delay);
            assert!(pace.ready(now));
        }
        pace.sampled(now, CaptureStatus::NewFrame, scene);
        pace.activity(now + Duration::from_millis(1), scene);
        assert!(pace.ready(now + Duration::from_millis(1)));
    }

    #[test]
    fn failures_retry_after_30_ms_in_each_scene() {
        let now = Instant::now();
        for scene in [CaptureScene::Idle, CaptureScene::Equipment, CaptureScene::Tree] {
            let mut pace = CapturePace::default();
            pace.activity(now, scene);
            pace.sampled(now, CaptureStatus::Error, scene);
            assert!(!pace.ready(now + Duration::from_millis(29)), "{scene:?}");
            assert!(pace.ready(now + Duration::from_millis(30)), "{scene:?}");
        }
    }
}

impl Drop for GdiBackend {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.mem_dc);
            let _ = DeleteObject(self.bitmap);
        }
    }
}

pub struct ScreenCapturer {
    force_gdi: bool,
    wgc: Option<WgcWindowBackend>,
    gdi: Option<GdiBackend>,
    target: Option<WindowTarget>,
    pub width: usize,
    pub height: usize,
}

impl ScreenCapturer {
    pub fn new(force_gdi: bool) -> Self {
        Self {
            force_gdi,
            wgc: None,
            gdi: None,
            target: None,
            width: 0,
            height: 0,
        }
    }

    pub fn attach_window(&mut self, target: WindowTarget) {
        if self
            .target
            .is_none_or(|previous| previous.hwnd != target.hwnd)
        {
            self.wgc = if self.force_gdi {
                None
            } else {
                match WgcWindowBackend::try_new(target.hwnd) {
                    Ok(wgc) => {
                        telemetry::event(Level::Info, "capture_wgc_ready", "WGC capture initialized");
                        Some(wgc)
                    }
                    Err(error) => {
                        telemetry::event(Level::Warn, "capture_gdi_fallback", format_args!("WGC initialization failed, using GDI: {error}"));
                        None
                    }
                }
            };
        }
        self.target = Some(target);
        if self.wgc.is_none() {
            if self
                .gdi
                .as_ref()
                .is_none_or(|g| (g.width, g.height) != (target.width, target.height))
            {
                self.gdi = GdiBackend::new(target.width, target.height);
                if self.gdi.is_some() {
                    telemetry::event(Level::Info, "capture_gdi_ready", "GDI capture initialized");
                } else {
                    telemetry::event(Level::Error, "capture_gdi_init_failed", "GDI capture initialization failed");
                }
            }
            (self.width, self.height) = (target.width, target.height);
        }
    }

    pub fn detach(&mut self) {
        self.wgc = None;
        self.target = None;
    }

    pub fn backend(&self) -> &'static str {
        if self.wgc.is_some() { "WGC" } else { "GDI" }
    }

    // WGC timestamps use the QPC clock in 100 ns units. GDI has no equivalent.
    pub fn trace_source_time(&self) -> Option<Instant> {
        use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
        let source = self.wgc.as_ref()?.source_time?;
        let (mut ticks, mut freq) = (0, 0);
        unsafe { QueryPerformanceFrequency(&mut freq).ok()? };
        let now = Instant::now();
        unsafe { QueryPerformanceCounter(&mut ticks).ok()? };
        let age = (i128::from(ticks) * 10_000_000).checked_div(i128::from(freq))? - i128::from(source);
        // Some compositors report a scheduled presentation in the future.
        // Keep that signed offset for diagnostics, never for scheduling.
        let delta = Duration::from_nanos((age.abs() * 100).try_into().ok()?);
        if age < 0 { now.checked_add(delta) } else { now.checked_sub(delta) }
    }

    pub fn grab(&mut self, out_bgra: &mut Vec<u8>) -> CaptureStatus {
        if let (Some(w), Some(target)) = (&mut self.wgc, self.target) {
            let status = w.grab(target, out_bgra);
            if matches!(status, CaptureStatus::NewFrame) {
                (self.width, self.height) = (target.width, target.height);
            }
            return status;
        }
        if let (Some(gdi), Some(target)) = (&self.gdi, self.target) {
            return gdi.grab(target, out_bgra);
        }
        CaptureStatus::Error
    }
}
