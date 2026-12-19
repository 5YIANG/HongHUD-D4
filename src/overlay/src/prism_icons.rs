// Tuning-prism badge icons, embedded into the binary so deployment never
// depends on loose image files. Source: bubaigei.com/d4/prisms (16px badges).
//
// Each webp is decoded to RGBA and cropped to its non-transparent bounding
// box, so the overlay can scale the icon body to the affix row height.

// Chinese short name (as stored in prisms.json) -> embedded webp bytes.
static AGGRESSIVE: &[u8] = include_bytes!("../../../data/prism_icons/aggressive.webp");
static PROTECTOR: &[u8] = include_bytes!("../../../data/prism_icons/protector.webp");
static RESOURCEFUL: &[u8] = include_bytes!("../../../data/prism_icons/resourceful.webp");
static PRAGMATIC: &[u8] = include_bytes!("../../../data/prism_icons/pragmatic.webp");
static CHROMATIC: &[u8] = include_bytes!("../../../data/prism_icons/chromatic.webp");
static ADEPT: &[u8] = include_bytes!("../../../data/prism_icons/adept.webp");

pub fn icon_bytes(name: &str) -> Option<&'static [u8]> {
    match name {
        "侵略" => Some(AGGRESSIVE),
        "保护" => Some(PROTECTOR),
        "资源" => Some(RESOURCEFUL),
        "实用" => Some(PRAGMATIC),
        "多彩" => Some(CHROMATIC),
        "娴熟" => Some(ADEPT),
        _ => None,
    }
}

/// Decode an embedded icon into a tightly-cropped RGBA image plus its size.
pub fn decode(name: &str) -> Option<(Vec<u8>, u32, u32)> {
    let bytes = icon_bytes(name)?;
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let raw = img.as_raw();
    // Non-transparent bounding box (alpha > 24).
    let mut x0 = w;
    let mut y0 = h;
    let mut x1 = 0u32;
    let mut y1 = 0u32;
    for y in 0..h {
        for x in 0..w {
            if raw[(y * w + x) as usize * 4 + 3] > 24 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x1 < x0 || y1 < y0 {
        return None;
    }
    let cw = x1 - x0 + 1;
    let ch = y1 - y0 + 1;
    let mut out = Vec::with_capacity((cw * ch * 4) as usize);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = (y * w + x) as usize * 4;
            out.extend_from_slice(&raw[i..i + 4]);
        }
    }
    Some((out, cw, ch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_prism_icons_decode() {
        for name in ["侵略", "保护", "资源", "实用", "多彩", "娴熟"] {
            let (rgba, w, h) = decode(name).expect(name);
            assert_eq!(rgba.len(), (w * h * 4) as usize);
            assert!(w > 0 && h > 0, "{name}");
        }
    }

    #[test]
    fn unknown_prism_has_no_icon() {
        assert!(icon_bytes("熵能").is_none());
        assert!(decode("不存在").is_none());
    }
}
