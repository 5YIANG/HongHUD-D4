use super::CaptureStatus;
use crate::telemetry;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11DeviceContext, ID3D11Texture2D, D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ,
};

#[cfg(test)]
mod bench;

// Always map this grab's copy. Reading a previous staging buffer would add an
// entire capture interval (16–112 ms), including on a pointer move.
// SAFETY: staging must contain the specified number of BGRA pixels in
// each of size.1 rows, already copied on this immediate context.
pub(super) unsafe fn receive(
    ctx: &ID3D11DeviceContext,
    staging: &ID3D11Texture2D,
    size: (usize, usize),
    output: &mut Vec<u8>,
) -> CaptureStatus {
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    {
        let _wait = telemetry::span("capture_wgc_map");
        if unsafe { ctx.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }.is_err() {
            return CaptureStatus::Error;
        }
    }
    let _copy = telemetry::span("capture_wgc_copy");
    // SAFETY: staging was created at exactly size; the mapping remains
    // valid until Unmap and cannot alias the caller's Vec.
    let success = unsafe { copy_pixels(&mapped, size, output) };
    unsafe { ctx.Unmap(staging, 0) };
    if success {
        CaptureStatus::NewFrame
    } else {
        CaptureStatus::Error
    }
}

// SAFETY: the non-null mapping must expose height readable BGRA rows at RowPitch.
// Do not form a slice containing uninitialized padding bytes.
unsafe fn copy_pixels(
    mapped: &D3D11_MAPPED_SUBRESOURCE,
    (width, height): (usize, usize),
    output: &mut Vec<u8>,
) -> bool {
    let pitch = mapped.RowPitch as usize;
    let Some(row) = width.checked_mul(4) else {
        return false;
    };
    let src = mapped.pData.cast::<u8>();
    if src.is_null()
        || row == 0
        || height == 0
        || pitch < row
        || height > isize::MAX as usize / pitch
    {
        return false;
    }
    let total = row * height;
    if output
        .try_reserve_exact(total.saturating_sub(output.len()))
        .is_err()
    {
        return false;
    }
    output.clear();
    if pitch == row {
        output.extend_from_slice(unsafe { std::slice::from_raw_parts(src, total) });
    } else {
        for y in 0..height {
            output
                .extend_from_slice(unsafe { std::slice::from_raw_parts(src.add(y * pitch), row) });
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_and_padded_frames_replace_pixels_without_row_padding() {
        let mut out = vec![0xFF; 22];
        let mut pixels = [1u8, 2, 3, 4, 9, 9, 9, 9, 5, 6, 7, 8];
        let mut mapped = D3D11_MAPPED_SUBRESOURCE {
            pData: pixels.as_mut_ptr().cast(),
            RowPitch: 8,
            DepthPitch: 0,
        };
        let ptr = out.as_ptr();
        assert!(unsafe { copy_pixels(&mapped, (1, 2), &mut out) });
        assert_eq!(out, [1, 2, 3, 4, 5, 6, 7, 8]);
        mapped.RowPitch = 4;
        assert!(unsafe { copy_pixels(&mapped, (1, 2), &mut out) });
        assert_eq!(out, [1, 2, 3, 4, 9, 9, 9, 9]);
        assert_eq!(out.as_ptr(), ptr);
    }

    #[test]
    fn invalid_pitch_or_size_leaves_the_previous_buffer_untouched() {
        let mut out = vec![7; 4];
        let mut pixels = [0u8; 4];
        let mapped = D3D11_MAPPED_SUBRESOURCE {
            pData: pixels.as_mut_ptr().cast(),
            RowPitch: 4,
            DepthPitch: 0,
        };
        for invalid in [(2, 1), (0, 1), (usize::MAX, 1), (1, usize::MAX)] {
            assert!(!unsafe { copy_pixels(&mapped, invalid, &mut out) });
        }
        assert!(!unsafe { copy_pixels(&Default::default(), (1, 1), &mut out) });
        assert_eq!(out, [7; 4]);
    }
}
