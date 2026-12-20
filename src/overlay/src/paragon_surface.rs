use crate::capture::WindowTarget;
use std::{
    cell::RefCell,
    collections::VecDeque,
    time::{Duration, Instant},
};
use windows::core::{w, Interface, Result};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, POINT};
use windows::Win32::Graphics::Direct2D::{
    Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_RECT_F},
    ID2D1Factory, ID2D1RenderTarget, D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionSurface, IDCompositionTarget,
    IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::{
    Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
    IDXGIDevice1, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_PRESENT,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SetLayeredWindowAttributes, LWA_ALPHA, WS_DISABLED,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

/// Alpha-composited planes for boards, maps and equipment. The GDI window
/// continues to own the tray and hotkeys and is the rendering fallback.
pub struct BoardSurface {
    pub hwnd: HWND,
    pub bounds: WindowTarget,
    chain: IDXGISwapChain1,
    device: IDCompositionDevice,
    _target: IDCompositionTarget,
    root: IDCompositionVisual,
    foreground: IDCompositionVisual,
    card: RefCell<CardPlane>,
}

impl BoardSurface {
    pub unsafe fn new(
        factory: &ID2D1Factory,
        bounds: WindowTarget,
    ) -> Result<(Self, ID2D1RenderTarget)> {
        let mut d3d = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d3d),
            None,
            None,
        )?;
        let d3d = d3d.unwrap();
        let dxgi: IDXGIDevice1 = d3d.cast()?;
        dxgi.SetMaximumFrameLatency(1)?;
        let dxgi_factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: bounds.width as u32,
            Height: bounds.height as u32,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        let chain = dxgi_factory.CreateSwapChainForComposition(&d3d, &desc, None)?;
        let surface: IDXGISurface = chain.GetBuffer(0)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: desc.Format,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let rt = factory.CreateDxgiSurfaceRenderTarget(&surface, &props)?;
        let device: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
        let visual = device.CreateVisual()?;
        visual.SetContent(&chain)?;
        let root = device.CreateVisual()?;
        root.AddVisual(&visual, true, None)?;
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE
                | WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOOLWINDOW
                | WS_EX_TOPMOST,
            w!("HongHUDLayeredOverlay"),
            w!("HongHUD-D4 Paragon"),
            WS_POPUP | WS_DISABLED,
            bounds.left,
            bounds.top,
            bounds.width as i32,
            bounds.height as i32,
            None,
            None,
            HINSTANCE(GetModuleHandleW(None)?.0),
            None,
        )?;
        let attached = (|| -> Result<IDCompositionTarget> {
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
            let target = device.CreateTargetForHwnd(hwnd, true)?;
            target.SetRoot(&root)?;
            device.Commit()?;
            Ok(target)
        })();
        match attached {
            Ok(target) => Ok((
                Self {
                    hwnd,
                    bounds,
                    chain,
                    device,
                    _target: target,
                    root,
                    foreground: visual,
                    card: RefCell::default(),
                },
                rt,
            )),
            Err(e) => {
                let _ = DestroyWindow(hwnd);
                Err(e)
            }
        }
    }

    pub fn begin_frame(&self) {
        // A denied frame must never leak its card into a later present.
        let mut card = self.card.borrow_mut();
        card.staged = None;
        card.wanted = false;
    }

    pub fn card_retry_due(&self) -> bool {
        let card = self.card.borrow();
        card.wanted && card.retry.due(Instant::now())
    }

    pub fn card_active(&self) -> bool {
        self.card.borrow().shown.is_some()
    }

    pub fn stage_card(
        &self,
        generation: u64,
        factory: &ID2D1Factory,
        width: u32,
        height: u32,
        dst: D2D_RECT_F,
        paint: impl FnOnce(&ID2D1RenderTarget) -> Option<()>,
    ) -> bool {
        let mut card = self.card.borrow_mut();
        card.wanted = true;
        if card.retry.blocked(Instant::now()) {
            return false;
        }
        let key = (generation, width, height);
        let staged = card.textures.get_or_try_insert(key, || unsafe {
            paint_surface(&self.device, factory, width, height, paint)
        });
        match staged {
            None => {
                card.retry.fail(Instant::now());
                crate::telemetry::count("card_layer_stage_failed");
                return false;
            }
            Some(true) => crate::telemetry::count("card_layer_cache_hit"),
            Some(false) => crate::telemetry::count("card_layer_cache_miss"),
        }
        card.staged = Some((key, dst));
        true
    }

    // Called only after the overlay's foreground/visibility authorization.
    unsafe fn sync_card(&self) -> Result<()> {
        let mut card = self.card.borrow_mut();
        let next = card.staged.take();
        if next == card.shown {
            return Ok(());
        }
        if let Some(((.., width, height), dst)) = next {
            if card.visual.is_none() {
                let visual = self.device.CreateVisual()?;
                self.root.AddVisual(&visual, false, &self.foreground)?;
                card.visual = Some(visual);
            }
            let visual = card.visual.as_ref().unwrap();
            if card.shown.map(|(key, _)| key) != next.map(|(key, _)| key) {
                visual.SetContent(&card.textures.entries.front().unwrap().1)?;
            }
            visual.SetTransform2(&Matrix3x2 {
                M11: (dst.right - dst.left) / width as f32,
                M22: (dst.bottom - dst.top) / height as f32,
                M31: dst.left,
                M32: dst.top,
                ..Default::default()
            })?;
        } else if let Some(visual) = card.visual.take() {
            self.root.RemoveVisual(&visual)?;
        }
        self.device.Commit()?;
        card.shown = next;
        if next.is_some() && card.retry.recovered() {
            crate::telemetry::count("card_layer_recovered");
        }
        Ok(())
    }

    pub fn present(&self) -> std::result::Result<(), PresentError> {
        unsafe {
            if self.sync_card().is_err() {
                crate::telemetry::count("card_layer_commit_failed");
                let mut card = self.card.borrow_mut();
                card.retry.fail(Instant::now());
                card.textures.entries.clear();
                card.visual = None;
                card.shown = None;
                // The failed transaction may have partially queued visual changes.
                // Restore the foreground alone before retrying on the same chain.
                self.root
                    .RemoveAllVisuals()
                    .and_then(|_| self.root.AddVisual(&self.foreground, true, None))
                    .and_then(|_| self.device.Commit())
                    .map_err(|_| PresentError::Main)?;
                return Err(PresentError::CardLayer);
            }
            self.chain
                .Present(0, DXGI_PRESENT(0))
                .ok()
                .map_err(|_| PresentError::Main)
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PresentError {
    CardLayer,
    Main,
}

type CardKey = (u64, u32, u32);

#[derive(Default)]
struct Retry {
    deadline: Option<Instant>,
    failures: u8,
}

impl Retry {
    fn fail(&mut self, now: Instant) {
        self.deadline = Some(now + Duration::from_millis(500 << self.failures.min(4)));
        self.failures = self.failures.saturating_add(1);
    }
    fn due(&self, now: Instant) -> bool {
        self.deadline.is_some_and(|t| now >= t)
    }
    fn blocked(&self, now: Instant) -> bool {
        self.deadline.is_some_and(|t| now < t)
    }
    fn recovered(&mut self) -> bool {
        self.failures = 0;
        self.deadline.take().is_some()
    }
}

// Each entry is one fully painted BGRA card, scoped to this DComp device.
// Keep recently visited equipment slots without retaining unlimited surfaces.
struct CardTextures<T> {
    entries: VecDeque<(CardKey, T)>,
}
impl<T> Default for CardTextures<T> {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
        }
    }
}

impl<T> CardTextures<T> {
    const LIMIT: u64 = 16 * 1024 * 1024;

    // On success the front is the staged surface. Never evict on failed paint.
    fn get_or_try_insert(
        &mut self,
        key: CardKey,
        paint: impl FnOnce() -> Option<T>,
    ) -> Option<bool> {
        if let Some(index) = self.entries.iter().position(|(k, _)| *k == key) {
            if index != 0 {
                let entry = self.entries.remove(index)?;
                self.entries.push_front(entry);
            }
            return Some(true);
        }
        let bytes =
            |(_, w, h): CardKey| u64::from(w).saturating_mul(u64::from(h)).saturating_mul(4);
        if bytes(key) == 0 || bytes(key) > Self::LIMIT {
            return None;
        }
        let texture = paint()?;
        self.entries.push_front((key, texture));
        while self.entries.len() > 12
            || self.entries.iter().map(|(k, _)| bytes(*k)).sum::<u64>() > Self::LIMIT
        {
            self.entries.pop_back();
        }
        Some(false)
    }
}

#[derive(Default)]
struct CardPlane {
    textures: CardTextures<IDCompositionSurface>,
    visual: Option<IDCompositionVisual>,
    staged: Option<(CardKey, D2D_RECT_F)>,
    shown: Option<(CardKey, D2D_RECT_F)>,
    retry: Retry,
    wanted: bool,
}

// The compositor owns this texture. BeginDraw may return a subregion of an
// atlas, so use its exact offset and never touch pixels outside that region.
unsafe fn paint_surface(
    device: &IDCompositionDevice,
    factory: &ID2D1Factory,
    width: u32,
    height: u32,
    paint: impl FnOnce(&ID2D1RenderTarget) -> Option<()>,
) -> Option<IDCompositionSurface> {
    let surface = device
        .CreateSurface(
            width,
            height,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_PREMULTIPLIED,
        )
        .ok()?;
    let mut offset = POINT::default();
    let region: IDXGISurface = surface.BeginDraw(None, &mut offset).ok()?;
    let drawn = (|| {
        let rt = factory
            .CreateDxgiSurfaceRenderTarget(
                &region,
                &D2D1_RENDER_TARGET_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                    ..Default::default()
                },
            )
            .ok()?;
        rt.BeginDraw();
        rt.SetTransform(&Matrix3x2 {
            M11: 1.,
            M22: 1.,
            M31: offset.x as f32,
            M32: offset.y as f32,
            ..Default::default()
        });
        rt.PushAxisAlignedClip(
            &D2D_RECT_F {
                left: 0.,
                top: 0.,
                right: width as f32,
                bottom: height as f32,
            },
            windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED,
        );
        let result = paint(&rt);
        rt.PopAxisAlignedClip();
        rt.EndDraw(None, None).ok()?;
        result
    })();
    drop(region);
    surface.EndDraw().ok()?;
    drawn?;
    Some(surface)
}

impl Drop for BoardSurface {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[test]
fn card_textures_reuse_recent_slots_and_reject_stale_or_failed_paints() {
    let mut textures = CardTextures::default();
    for generation in 1..=12 {
        assert_eq!(
            textures.get_or_try_insert((generation, 436, 200), || Some(generation)),
            Some(false)
        );
    }
    assert_eq!(
        textures.get_or_try_insert((1, 436, 200), || panic!("repaint")),
        Some(true)
    );
    assert_eq!(textures.entries.front().unwrap().1, 1);
    assert_eq!(textures.get_or_try_insert((13, 436, 200), || None), None);
    assert_eq!(textures.entries.len(), 12);
    assert_eq!(
        textures.get_or_try_insert((13, 436, 200), || Some(13)),
        Some(false)
    );
    assert!(!textures.entries.iter().any(|(_, v)| *v == 2));
    assert_eq!(
        textures.get_or_try_insert((1, 436, 201), || Some(10)),
        Some(false)
    );
    assert_eq!(textures.entries.front().unwrap().1, 10);
}

#[test]
fn card_textures_limit_bytes_before_accepting_more_cards() {
    let mut textures = CardTextures::default();
    for generation in 1..=8 {
        textures
            .get_or_try_insert((generation, 436, 1600), || Some(generation))
            .unwrap();
    }
    assert_eq!(textures.entries.len(), 6);
    assert_eq!(
        textures.get_or_try_insert((9, u32::MAX, u32::MAX), || panic!("oversize")),
        None
    );
    assert_eq!(
        textures.get_or_try_insert((9, 0, 1), || panic!("zero")),
        None
    );
}

#[test]
fn card_layer_retry_backs_off_and_resets_after_a_successful_commit() {
    let mut retry = Retry::default();
    let mut now = Instant::now();
    assert!(!retry.blocked(now) && !retry.due(now));
    for ms in [500, 1000, 2000, 4000, 8000, 8000] {
        retry.fail(now);
        now += Duration::from_millis(ms);
        assert!(retry.blocked(now - Duration::from_millis(1)));
        assert!(retry.due(now) && !retry.blocked(now));
    }
    assert!(retry.recovered());
    assert!(!retry.due(now) && !retry.recovered());
    retry.fail(now);
    assert!(retry.due(now + Duration::from_millis(500)));
}

#[test]
#[ignore = "requires a D3D11 adapter and DirectComposition"]
fn card_texture_upload_without_window() -> Result<()> {
    unsafe {
        let mut device = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
        let dxgi: IDXGIDevice1 = device.unwrap().cast()?;
        let device: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
        use windows::Win32::Graphics::Direct2D::{
            D2D1CreateFactory, D2D1_FACTORY_TYPE_SINGLE_THREADED,
        };
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let surface = paint_surface(&device, &factory, 436, 139, |rt| {
            rt.Clear(None);
            Some(())
        })
        .expect("native card surface");
        let root = device.CreateVisual()?;
        let dynamic = device.CreateVisual()?;
        let card = device.CreateVisual()?;
        root.AddVisual(&dynamic, true, None)?;
        root.AddVisual(&card, false, &dynamic)?;
        card.SetContent(&surface)?;
        device.Commit()?;
        root.RemoveVisual(&card)?;
        device.Commit()
    }
}
