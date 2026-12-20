// Offscreen D3D readback only. Does not open a window, connect to WGC, or sample the desktop.
use super::*;
use std::time::Instant;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

#[test]
#[ignore = "requires a D3D11 hardware adapter"]
fn same_frame_readback() -> windows::core::Result<()> {
    unsafe {
        let (mut device, mut ctx) = (None, None);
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
        let device = device.unwrap();
        let ctx = ctx.unwrap();
        let (width, height) = (2560, 1440);
        let mut desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            ArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            ..Default::default()
        };
        let total = (4 * width * height) as usize;
        let mut pixels = vec![0u8; total];
        let mut src = Vec::new();
        for bgra in [0x37, 0xc5] {
            pixels.fill(bgra);
            let init = D3D11_SUBRESOURCE_DATA {
                pSysMem: pixels.as_ptr().cast(),
                SysMemPitch: width * 4,
                SysMemSlicePitch: 0,
            };
            let mut t = None;
            device.CreateTexture2D(&desc, Some(&init), Some(&mut t))?;
            src.push((t.unwrap(), bgra));
        }
        desc.Usage = D3D11_USAGE_STAGING;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as _;
        let mut stage = None;
        device.CreateTexture2D(&desc, None, Some(&mut stage))?;
        let stage = stage.unwrap();
        let mut durations = [vec![], vec![]];
        for n in 0..280 {
            let which = [0, 1, 1, 0][n % 4];
            let (texture, pattern) = &src[n % 2];
            let start = Instant::now();
            ctx.CopyResource(&stage, texture);
            if which == 0 {
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                ctx.Map(&stage, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                for y in 0..height as usize {
                    let row = (width * 4) as usize;
                    let bytes = std::slice::from_raw_parts(
                        m.pData.cast::<u8>().add(y * m.RowPitch as usize),
                        row,
                    );
                    pixels[y * row..(y + 1) * row].copy_from_slice(bytes);
                }
                ctx.Unmap(&stage, 0);
            } else {
                assert!(matches!(
                    receive(&ctx, &stage, (width as usize, height as usize), &mut pixels),
                    CaptureStatus::NewFrame
                ));
            }
            if n >= 40 {
                durations[which].push(start.elapsed().as_micros())
            }
            assert_eq!(pixels.len(), total);
            for i in [0, total / 2, total - 1] {
                assert_eq!(pixels[i], *pattern);
            }
        }
        for (i, t) in durations.iter_mut().enumerate() {
            t.sort_unstable();
            eprintln!(
                "{} n={} p50={}us p95={}us p99={}us",
                ["row", "packed"][i],
                t.len(),
                t[(t.len() * 50).div_ceil(100) - 1],
                t[(t.len() * 95).div_ceil(100) - 1],
                t[(t.len() * 99).div_ceil(100) - 1]
            );
        }
    }
    Ok(())
}
