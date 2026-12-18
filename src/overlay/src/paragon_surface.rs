use crate::capture::WindowTarget;
use windows::core::{w, Interface, Result};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND};
use windows::Win32::Graphics::Direct2D::{
    Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT},
    ID2D1Factory, ID2D1RenderTarget, D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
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

/// An alpha-composited plane for magnified paragon marks. The GDI window
/// continues to own the tray and hotkeys and is the rendering fallback.
pub struct BoardSurface {
    pub hwnd: HWND,
    pub bounds: WindowTarget,
    chain: IDXGISwapChain1,
    _device: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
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
            target.SetRoot(&visual)?;
            device.Commit()?;
            Ok(target)
        })();
        match attached {
            Ok(target) => Ok((
                Self {
                    hwnd,
                    bounds,
                    chain,
                    _device: device,
                    _target: target,
                    _visual: visual,
                },
                rt,
            )),
            Err(e) => {
                let _ = DestroyWindow(hwnd);
                Err(e)
            }
        }
    }

    pub fn present(&self) -> bool {
        unsafe { self.chain.Present(0, DXGI_PRESENT(0)).is_ok() }
    }
}

impl Drop for BoardSurface {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
