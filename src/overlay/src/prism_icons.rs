pub const GAP: f32 = 2.0;

pub fn fits(available: i32, width: f32, count: usize) -> bool {
    count > 0 && width + (count - 1) as f32 * GAP <= available as f32
}

fn icon_bytes(sno_item: u32) -> Option<&'static [u8]> {
    Some(match sno_item {
        2533710 => include_bytes!("../../../data/prism_icons/2533710.webp"),
        2533715 => include_bytes!("../../../data/prism_icons/2533715.webp"),
        2533718 => include_bytes!("../../../data/prism_icons/2533718.webp"),
        2533720 => include_bytes!("../../../data/prism_icons/2533720.webp"),
        2533724 => include_bytes!("../../../data/prism_icons/2533724.webp"),
        2533727 => include_bytes!("../../../data/prism_icons/2533727.webp"),
        _ => return None,
    })
}

/// Decode an embedded icon into a tightly-cropped RGBA image plus its size.
pub fn decode(sno_item: u32) -> Option<(Vec<u8>, u32, u32)> {
    let bytes = icon_bytes(sno_item)?;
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
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../../../data/prisms.json")).unwrap();
        let items = data["items"].as_array().unwrap();
        assert_eq!(items.len(), 6);
        for item in items {
            let sno = item["snoItem"].as_u64().unwrap() as u32;
            let (rgba, w, h) = decode(sno).unwrap();
            assert_eq!(rgba.len(), (w * h * 4) as usize);
            assert!(w > 0 && h > 0);
        }
        assert!(decode(2533731).is_none());
    }

    #[test]
    fn prism_pool_needs_space_for_every_icon() {
        assert!(!fits(0, 12.0, 1));
        assert!(!fits(38, 37.0, 2));
        assert!(fits(39, 37.0, 2));
    }
}
