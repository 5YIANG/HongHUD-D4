use super::*;
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};
use windows::Win32::Graphics::{
    Direct2D::{
        Common::D2D_SIZE_U, ID2D1Bitmap, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        D2D1_BITMAP_PROPERTIES,
    },
    DirectWrite::{DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_RANGE},
};

#[derive(serde::Deserialize)]
struct RawRow {
    kind: String,
    #[serde(default)]
    label: String,
    runs: Vec<(String, String)>,
    icon: String,
    core: bool,
    seal: bool,
}
#[derive(serde::Deserialize)]
struct Spec {
    revision: u64,
    variant: usize,
    index: usize,
    grade: String,
    #[serde(default)]
    slot: Option<String>,
    art: String,
    rows: Vec<RawRow>,
}

pub(super) struct Row {
    kind: String,
    icon: String,
    core: bool,
    prisms: Vec<String>,
    wide: Box<[u16]>,
    base: u32,
    effects: Box<[(u32, DWRITE_TEXT_RANGE)]>,
}
impl Row {
    fn prepare(row: RawRow, quality: u32) -> Self {
        let base = match row.kind.as_str() {
            _ if row.seal => 0xa0d687,
            _ if row.core => 0xffdf8d,
            "title" | "item-type" if quality == 0xe4a6ff => 0xe7bc82,
            "title" | "item-affect" | "item-type" => quality,
            "item-power" | "interval" => 0xb7a996,
            "item-quality" => 0xa3aaff,
            _ => 0xd6cabc,
        };

        let mut wide = Vec::new();
        let mut effects = Vec::new();
        for (tone, s) in row.runs {
            let start = wide.len();
            wide.extend(s.encode_utf16());
            if wide.len() == start {
                continue;
            }
            let ink = match tone.as_str() {
                "interval" => 0xb7a996,
                "gold" | "temper-label" => 0xf4b865,
                // Legacy cards only carry "roll". No verified colour survives that format.
                "roll" | "roll-neutral" => 0xe1dfda,
                "roll-prefix" => 0xbeb5a8,
                "roll-quality" => 0x8b8bf6,
                "roll-master" => 0xf98f0a,
                "roll-yellow" => 0xedef13,
                "roll-lilac" => 0xe0a8f0,
                "rune-name" => 0xffdf8d,
                _ => base,
            };

            if ink != base {
                effects.push((
                    ink,
                    DWRITE_TEXT_RANGE {
                        startPosition: start as u32,
                        length: (wide.len() - start) as u32,
                    },
                ));
            }
        }
        let prisms = if row.kind == "core-affix" {
            crate::affix::prisms::for_roll(&row.label).unwrap_or_default()
                .iter().map(|id| format!("prism-{id}")).collect()
        } else {
            Vec::new()
        };
        Self {
            prisms,
            kind: row.kind,
            icon: row.icon,
            core: row.core,
            wide: wide.into_boxed_slice(),
            base,
            effects: effects.into_boxed_slice(),
        }
    }
    fn range(&self) -> DWRITE_TEXT_RANGE {
        DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: self.wide.len() as u32,
        }
    }
}
const FRAME: [&str; 11] = [
    "tooltip-titlebar",
    "card-base",
    "card-divider",
    "card-tl",
    "card-tr",
    "card-bl",
    "card-br",
    "card-top",
    "card-bottom",
    "card-left",
    "card-right",
];
#[derive(Default)]
pub(super) struct Atlas(HashMap<String, Weak<image::RgbaImage>>);
pub(super) struct Item {
    ring: bool,
    amulet: bool,
    rows: Vec<Row>,
    skin: String,
    art: String,
    assets: HashMap<String, Arc<image::RgbaImage>>,
}
// Only immutable embedded game art is shared between slots. Direct2D bitmaps
// belong to one target, so a transient atlas must never borrow a DC bitmap.
const ART_BYTES: usize = 16 * 1024 * 1024;
pub(super) struct Art {
    target: ID2D1RenderTarget,
    images: HashMap<String, (ID2D1Bitmap, usize)>,
    // Only the fixed native palette below supplies these keys.
    brushes: HashMap<u32, ID2D1SolidColorBrush>,
}
impl Atlas {
    // Decode only embedded 74542 art, once per live resource. No UI thread I/O.
    pub fn read(&mut self, bytes: &[u8], key: (u64, usize, usize)) -> Option<Item> {
        let spec: Spec = serde_json::from_slice(bytes).ok()?;
        if (spec.revision, spec.variant, spec.index) != key
            || spec.rows.len() > 64
            || !spec.rows.iter().any(|r| r.kind == "title")
        {
            return None;
        }
        self.0.retain(|_, v| v.strong_count() > 0);
        let quality = match spec.grade.as_str() {
            "legendary" => 0xffa746,
            "unique" => 0xffcca0,
            "mythic" => 0xe4a6ff,
            "set" => 0x8feb79,
            "rare" => 0xfff000,
            "magic" => 0x92a3ff,
            _ => 0xe0d5c5,
        };
        let rows: Vec<_> = spec
            .rows
            .into_iter()
            .map(|r| Row::prepare(r, quality))
            .collect();
        let skin = format!("tooltip-{}", spec.grade);
        let mut assets = HashMap::new();
        let mut remaining = ART_BYTES;
        for id in FRAME
            .into_iter()
            .chain([skin.as_str(), spec.art.as_str()])
            .chain(rows.iter().map(|r| r.icon.as_str()))
            .chain(rows.iter().flat_map(|r| r.prisms.iter().map(String::as_str)))
        {
            if id.is_empty() || assets.contains_key(id) {
                continue;
            }
            let Some(data) = crate::panel_assets::get(id) else {
                continue;
            };
            let asset = if let Some(img) = self.0.get(id).and_then(Weak::upgrade) {
                img
            } else {
                let mut img = image::load_from_memory(data).ok()?.into_rgba8();
                for p in img.pixels_mut() {
                    let [r, g, b, a] = p.0;
                    let premul = |c: u8| ((c as u16 * a as u16 + 127) / 255) as u8;
                    p.0 = [premul(b), premul(g), premul(r), a];
                }
                let img = Arc::new(img);
                self.0.insert(id.into(), Arc::downgrade(&img));
                img
            };
            remaining = remaining.checked_sub(asset.as_raw().len())?;
            assets.insert(id.to_owned(), asset);
        }
        Some(Item {
            amulet: spec.art == "item-Amulet" || spec.slot.as_deref() == Some("护符"),
            ring: spec.art == "item-Ring"
                || matches!(spec.slot.as_deref(), Some("戒指一" | "戒指二")),
            rows,
            skin,
            art: spec.art,
            assets,
        })
    }
}

pub(super) struct Line {
    pub y: f32,
    x: f32,
    width: f32,
    text: Option<IDWriteTextLayout>,
}
pub(super) const WIDTH: u32 = 536;
const HEADER: f32 = 55.;
const CROSSBAR: f32 = 54.;
const FRAME_SIZE: f32 = 89.;
const CORNER: f32 = 107.;
pub(super) const BODY_RAIL_Y: i32 = CROSSBAR as i32 + 7;

// Share the same private client subsets as the desktop panel. No installed
// fonts or temporary files are required. Older DirectWrite can use system fonts.
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory5, IDWriteFontCollection, IDWriteInMemoryFontFileLoader,
    DWRITE_CONTAINER_TYPE_WOFF2, DWRITE_FONT_WEIGHT_BLACK,
};
struct Fonts {
    factory: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader,
    collection: Option<IDWriteFontCollection>,
}
impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            let _ = self.factory.UnregisterFontFileLoader(&self.loader);
        }
    }
}
impl Fonts {
    unsafe fn load(f: &IDWriteFactory) -> Option<Self> {
        let factory: IDWriteFactory5 = f.cast().ok()?;
        let loader = factory.CreateInMemoryFontFileLoader().ok()?;
        factory.RegisterFontFileLoader(&loader).ok()?;
        let mut fonts = Self {
            factory,
            loader,
            collection: None,
        };
        let builder = fonts.factory.CreateFontSetBuilder().ok()?;
        for key in ["font-title", "font-body"] {
            let data = crate::panel_assets::get(key)?;
            let stream = fonts
                .factory
                .UnpackFontFile(
                    DWRITE_CONTAINER_TYPE_WOFF2,
                    data.as_ptr().cast(),
                    data.len() as u32,
                )
                .ok()?;
            let size = u32::try_from(stream.GetFileSize().ok()?).ok()?;
            let (mut bytes, mut ctx) = (std::ptr::null_mut(), std::ptr::null_mut());
            stream
                .ReadFileFragment(&mut bytes, 0, size as u64, &mut ctx)
                .ok()?;
            let file = fonts
                .loader
                .CreateInMemoryFontFileReference(f, bytes, size, None);
            stream.ReleaseFileFragment(ctx);
            builder.AddFontFile(&file.ok()?).ok()?;
        }
        fonts.collection = Some(
            fonts
                .factory
                .CreateFontCollectionFromFontSet(&builder.CreateFontSet().ok()?)
                .ok()?
                .cast()
                .ok()?,
        );
        Some(fonts)
    }
}
thread_local! {
    static FONTS: std::cell::OnceCell<Option<Fonts>> = const { std::cell::OnceCell::new() };
}

pub(super) struct Layout {
    banner: IDWriteTextFormat,
    pub height: u32,
    pub lines: Vec<Line>,
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn color(hex: u32) -> D2D1_COLOR_F {
    let c = |n: u32| ((hex >> n) & 255) as f32 / 255.;
    D2D1_COLOR_F {
        r: c(16),
        g: c(8),
        b: c(0),
        a: 1.,
    }
}
impl Item {
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    pub unsafe fn layout(&self, f: &IDWriteFactory) -> Option<Layout> {
        let collection = FONTS.with(|cache| {
            cache
                .get_or_init(|| Fonts::load(f))
                .as_ref()?
                .collection
                .clone()
        });
        let font = |title: bool, size: f32| {
            let family = match (collection.is_some(), title) {
                (true, true) => w!("AR ShuYuanSongH32GBK"),
                (true, false) => w!("AR UDJingXiHeiGBK"),
                (false, true) => w!("SimSun"),
                _ => w!("Microsoft YaHei UI"),
            };
            f.CreateTextFormat(
                family,
                collection.as_ref(),
                if title {
                    DWRITE_FONT_WEIGHT_BLACK
                } else {
                    DWRITE_FONT_WEIGHT_NORMAL
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("zh-CN"),
            )
            .ok()
        };
        let title = font(true, 35.)?;
        let normal = font(false, 26.)?;
        let banner = font(true, 31.)?;
        banner.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER).ok()?;
        banner
            .SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
            .ok()?;
        let mut lines = Vec::with_capacity(self.rows.len());
        let mut y: f32 = HEADER + 38.;
        let mut head = true;
        for row in self.rows() {
            if row.kind == "item-rule" {
                y = y.max(HEADER + 149.);
                lines.push(Line {
                    y,
                    x: 44.,
                    width: 0.,
                    text: None,
                });
                y += 20.;
                head = false;
                continue;
            }
            let heading = row.kind == "title";
            let x = if row.icon.is_empty() || heading {
                44.
            } else {
                77.
            };
            let right = if !head {
                496.
            } else if heading && !row.icon.is_empty() {
                338.
            } else {
                370.
            };
            let text = f
                .CreateTextLayout(
                    &row.wide,
                    if heading { &title } else { &normal },
                    right - x,
                    4096.,
                )
                .ok()?;
            let (spacing, baseline) = if heading { (49., 36.) } else { (35., 28.) };
            text.SetLineSpacing(
                windows::Win32::Graphics::DirectWrite::DWRITE_LINE_SPACING_METHOD_UNIFORM,
                spacing,
                baseline,
            )
            .ok()?;
            if row.core && !row.wide.is_empty() {
                text.SetUnderline(true, row.range()).ok()?;
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            text.GetMetrics(&mut m).ok()?;
            let h = m.height.ceil();
            lines.push(Line {
                y,
                x,
                width: m.width,
                text: Some(text),
            });
            y += h;
        }
        let height = y.ceil() as u32 + 42;
        (height <= 2304).then_some(Layout {
            height,
            lines,
            banner,
        })
    }
    pub(super) fn asset_sizes(&self) -> impl Iterator<Item = (&str, usize)> {
        self.assets
            .iter()
            .map(|(key, img)| (key.as_str(), img.as_raw().len()))
    }

    unsafe fn upload(&self, rt: &ID2D1RenderTarget, art: &mut Art) -> Option<()> {
        let missing: usize = self
            .asset_sizes()
            .filter(|(id, _)| !art.images.contains_key(*id))
            .map(|(_, size)| size)
            .sum();
        if missing == 0 {
            return Some(());
        }
        // On pressure retain the active frame, grade skin and common icons.
        let used: usize = art.images.values().map(|(_, bytes)| bytes).sum();
        if used + missing > ART_BYTES || art.images.len() + self.assets.len() > 128 {
            art.images.retain(|id, _| self.assets.contains_key(id));
        }
        for (id, img) in &self.assets {
            if art.images.contains_key(id) {
                continue;
            }
            let bmp = rt
                .CreateBitmap(
                    D2D_SIZE_U {
                        width: img.width(),
                        height: img.height(),
                    },
                    Some(img.as_ptr().cast()),
                    img.width() * 4,
                    &D2D1_BITMAP_PROPERTIES {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        },
                        dpiX: 96.,
                        dpiY: 96.,
                    },
                )
                .ok()?;
            art.images.insert(id.clone(), (bmp, img.as_raw().len()));
        }
        Some(())
    }

    pub unsafe fn paint(
        &self,
        rt: &ID2D1RenderTarget,
        layout: &Layout,
        art: &mut Option<Art>,
    ) -> Option<()> {
        if art.as_ref().is_none_or(|a| &a.target != rt) {
            *art = Some(Art {
                target: rt.clone(),
                images: HashMap::new(),
                brushes: HashMap::new(),
            });
        }
        let art = art.as_mut()?;
        self.upload(rt, art)?;
        let images = &art.images;
        let draw = |id: &str, dst: D2D_RECT_F, src: Option<&D2D_RECT_F>| {
            if let Some((b, _)) = images.get(id) {
                rt.DrawBitmap(
                    b,
                    Some(&dst),
                    1.,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    src.map(|r| r as *const _),
                )
            }
        };
        let icon = |id: &str, x: f32, y: f32, size: f32| {
            if let Some(img) = self.assets.get(id) {
                let k = size / img.width().max(img.height()) as f32;
                let w = img.width() as f32 * k;
                let h = img.height() as f32 * k;
                draw(
                    id,
                    rect(x + (size - w) / 2., y + (size - h) / 2., w, h),
                    None,
                );
            }
        };
        let h = layout.height as f32;
        let brushes = &mut art.brushes;
        let mut brush = |hex| {
            if let Some(cached) = brushes.get(&hex) {
                return Some(cached.clone());
            }
            let created = rt.CreateSolidColorBrush(&color(hex), None).ok()?;
            brushes.insert(hex, created.clone());
            Some(created)
        };
        let width = WIDTH as f32;
        rt.FillRectangle(&rect(6., 6., width - 12., h - 12.), &brush(0x141215)?);
        draw(
            "card-base",
            rect(6., HEADER, width - 12., h - HEADER - 6.),
            None,
        );
        draw("tooltip-titlebar", rect(10., 11., width - 20., 54.), None);
        let skin = self.skin.as_str();
        if let Some(img) = self.assets.get(skin) {
            let dx = [12., 12. + CORNER, width - 12. - CORNER, width - 12.];
            let dy = [HEADER + 12., HEADER + 12. + CORNER, h - 12. - CORNER, h - 12.];
            let cuts = |size: u32| [0., 128., size as f32 - 128., size as f32];
            let sx = cuts(img.width());
            let sy = cuts(img.height());
            for i in 0..3 {
                for j in 0..3 {
                    draw(
                        skin,
                        rect(dx[i], dy[j], dx[i + 1] - dx[i], dy[j + 1] - dy[j]),
                        Some(&rect(sx[i], sy[j], sx[i + 1] - sx[i], sy[j + 1] - sy[j])),
                    );
                }
            }
        }
        // The metal surround is a single continuous frame with a crossbar.
        let f = FRAME_SIZE;
        // The outside two pixels of the UV are transparent shadow bleed.
        let left = -2.;
        let right = width + 2. - f;
        let mid = left + f;
        let span = right - mid;
        for (id, x, y, w, l) in [
            ("card-top", mid, 0., span, f),
            ("card-bottom", mid, h - f, span, f),
            ("card-left", left, f, f, h - 2. * f),
            ("card-right", right, f, f, h - 2. * f),
            ("card-tl", left, 0., f, f),
            ("card-tr", right, 0., f, f),
            ("card-bl", left, h - f, f, f),
            ("card-br", right, h - f, f, f),
            ("card-top", mid, CROSSBAR, span, f),
            ("card-tl", left, CROSSBAR, f, f),
            ("card-tr", right, CROSSBAR, f, f),
        ] {
            draw(id, rect(x, y, w, l), None);
        }
        for x in [51., width - 51.] {
            for (radius, ink) in [(6, 0x211f1d), (4, 0x44433e), (2, 0x666259)] {
                for dy in -radius..radius {
                    let dx = (radius - i32::abs(dy)) as f32;
                    rt.FillRectangle(&rect(x - dx, 40. + dy as f32, 2. * dx, 1.), &brush(ink)?);
                }
            }
        }
        rt.DrawText(
            &"HongHUD 攻略目标".encode_utf16().collect::<Vec<_>>(),
            &layout.banner,
            &rect(0., 12.5, width, 55.),
            &brush(0x100f0f)?,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
        if let Some(img) = self.assets.get(&self.art) {
            // Inventory art has its own transparent margins, including the
            // empty top/bottom of jewelry. Fit by cell width, not long side.
            let (cell, limit, cx, cy) = if self.ring {
                (132., 198., 444., 148.)
            } else if self.amulet {
                (114., 171., 442., 157.5)
            } else {
                (128., 136., 442., 146.)
            };
            let k = (cell / img.width() as f32).min(limit / img.height() as f32);
            let (w, l) = (img.width() as f32 * k, img.height() as f32 * k);
            draw(&self.art, rect(cx - w / 2., cy - l / 2., w, l), None);
        }
        for (row, line) in self.rows().iter().zip(&layout.lines) {
            let Some(text) = &line.text else {
                if let Some(i) = self.assets.get("card-divider") {
                    draw(
                        "card-divider",
                        rect(40., line.y + 2., 238., 14.),
                        Some(&rect(0., 0., i.width() as f32 * 0.54, i.height() as f32)),
                    );
                }
                continue;
            };
            if row.kind == "title" {
                let (mut x, mut y) = (line.width, 0.);
                if !row.icon.is_empty() && !row.wide.is_empty() {
                    let mut metrics =
                        windows::Win32::Graphics::DirectWrite::DWRITE_HIT_TEST_METRICS::default();
                    let _ = text.HitTestTextPosition(
                        row.wide.len() as u32 - 1,
                        true,
                        &mut x,
                        &mut y,
                        &mut metrics,
                    );
                }
                icon(&row.icon, 46. + x, line.y + y + 7., 29.)
            } else {
                let size = match row.icon.as_str() {
                    "card-bullet" => 8.,
                    "card-transfiguration" | "card-legendary" | "card-unique" | "card-mythic" => 20.,
                    _ if row.kind == "core-affix" => 16.,
                    _ => 27.,
                };
                icon(&row.icon, 55.5 - size / 2., line.y + 17.5 - size / 2., size)
            }

            let painted = (|| {
                rt.DrawTextLayout(
                    D2D_POINT_2F {
                        x: line.x + 1.5,
                        y: line.y + 1.5,
                    },
                    text,
                    &brush(0x090807)?,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                for &(ink, range) in &row.effects {
                    text.SetDrawingEffect(&brush(ink)?, range).ok()?;
                }
                rt.DrawTextLayout(
                    D2D_POINT_2F {
                        x: line.x,
                        y: line.y,
                    },
                    text,
                    &brush(row.base)?,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                Some(())
            })();
            // Release device-specific effects before reusing this layout on another target.
            if !row.effects.is_empty() {
                text.SetDrawingEffect(None, row.range()).ok()?;
            }
            painted?;
            for (i, id) in row.prisms.iter().rev().enumerate() {
                icon(id, 480. - i as f32 * 25., line.y, 35.);
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "D4_CARD_EXPORT points to local desktop .card files"]
    fn render_native_cards_offline() {
        let dir = std::path::PathBuf::from(std::env::var_os("D4_CARD_EXPORT").unwrap());
        let mut screen = None;
        if let Some(source) = std::env::var_os("D4_CARD_SCREEN") {
            let mut image = image::open(source).unwrap().into_rgba8();
            for p in image.pixels_mut() {
                p.0.swap(0, 2);
            }
            let mut locator = crate::affix_card::CardLocator::default();
            let found = locator.find::<false>(
                image.as_raw(),
                (image.width() as usize, image.height() as usize),
                image.width() as i32 * 9 / 10,
            );
            let cards = found.expect("equipment tooltip");
            let bounds = [Some(cards.hovered), cards.equipped];
            let edges = crate::affix_card::body_edges(
                &image,
                (image.width() as usize, image.height() as usize),
                bounds,
            );
            println!("located {bounds:?}, edges {edges:?}");
            assert!(edges.is_some());
            screen = Some((
                Feedback {
                    bounds,
                    body_edges: edges,
                    ..Default::default()
                },
                image.width() as i32,
                image.height() as i32,
            ));
        }
        let mut layer = Direct2DOverlay::layer(WIDTH as i32, 2304, vec![]).unwrap();
        let mut atlas = Atlas::default();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "card") {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let spec: Spec = serde_json::from_slice(&bytes).unwrap();
            let item = atlas
                .read(&bytes, (spec.revision, spec.variant, spec.index))
                .unwrap();
            unsafe {
                let layout = item.layout(&layer.dwrite_factory).unwrap();
                if let Some((feedback, width, height)) = screen {
                    let placed = super::super::target_card::target_bounds(
                        feedback,
                        width,
                        height,
                        layout.height,
                    );
                    if let Some(panel) = placed {
                        let edges = feedback.body_edges.unwrap();
                        println!("slot {} panel {panel:?}", spec.index);
                        assert!(panel.x + panel.w <= edges.left || panel.x >= edges.right);
                        assert!(!feedback.overlaps(panel));
                        let anchor = if panel.x < edges.left { edges.left_top } else { edges.right_top };
                        let rail = panel.y + (BODY_RAIL_Y * panel.w + WIDTH as i32 / 2) / WIDTH as i32;
                        println!("position check: delta={}", rail - anchor);
                    } else {
                        println!("position check: no room");
                    }
                }
                assert!(FONTS.with(|v| v.get().unwrap().is_some()));
                layer
                    .resize_surface(WIDTH as i32, layout.height as i32)
                    .unwrap();
                let bounds = RECT {
                    left: 0,
                    top: 0,
                    right: WIDTH as i32,
                    bottom: layout.height as i32,
                };
                layer.dc_target.BindDC(layer.mem_dc, &bounds).unwrap();
                let rt = &layer.d2d_rt;
                rt.BeginDraw();
                rt.Clear(None);
                item.paint(rt, &layout, &mut None).unwrap();
                rt.EndDraw(None, None).unwrap();
                use windows::Win32::Graphics::Gdi::{GetObjectW, BITMAP};
                let mut bitmap = BITMAP::default();
                assert_ne!(
                    GetObjectW(
                        layer.bitmap,
                        std::mem::size_of::<BITMAP>() as i32,
                        Some((&mut bitmap as *mut BITMAP).cast())
                    ),
                    0
                );
                let data = std::slice::from_raw_parts(
                    bitmap.bmBits as *const u8,
                    (WIDTH * layout.height * 4) as usize,
                );
                let mut img =
                    image::RgbaImage::from_raw(WIDTH, layout.height, data.to_vec()).unwrap();
                for p in img.pixels_mut() {
                    p.0.swap(0, 2);
                }
                if item.skin == "tooltip-legendary" {
                    // Sample rendered pixels, independently of layout constants.
                    let green = |y| {
                        let mut band: Vec<_> = (128..208).map(|x| img.get_pixel(x, y)[1]).collect();
                        band.sort_unstable();
                        band[40]
                    };
                    assert!(green(61) > 45 && green(70) < 25);
                    assert!(green(76) > 150);
                    let end = layout.height - 12;
                    assert!(green(end - 16) > 55 && green(end - 12) > 55);
                    assert!(green(end - 14) < 45);
                }
                img.save(path.with_extension("png")).unwrap();
            }
        }
    }
    #[test]
    fn affix_tones_survive_core_highlighting() {
        let raw = serde_json::from_value(serde_json::json!({
            "kind":"core-affix","icon":"card-enhanced","core":true,"seal":false,
            "label":"资源上限","roll":"+20","runs":[["roll-prefix","+"],["roll-master","20"],
                ["roll-quality","1"],["roll-neutral","2"],["roll-yellow","3"],["roll-lilac","4"]]
        })).unwrap();
        let row = Row::prepare(raw, 0xffa746);
        assert_eq!(row.prisms, ["prism-2533718"]);
        assert_eq!(row.effects.iter().map(|(c,_)| *c).collect::<Vec<_>>(),
            [0xbeb5a8, 0xf98f0a, 0x8b8bf6, 0xe1dfda, 0xedef13, 0xe0a8f0]);
        assert!(String::from_utf16_lossy(&row.wide).starts_with("+20"));
    }

    #[test]
    fn ink_ranges_use_utf16_offsets_and_skip_default_ink() {
        let raw = serde_json::from_value(serde_json::json!({
            "kind":"title", "icon":"", "core":false, "crit":true, "seal":false,
            "label":"", "roll":"", "runs":[["","力🎯"],["roll","12"],["gold",""],["","点"]]
        }))
        .unwrap();
        let row = Row::prepare(raw, 0xffa746);
        assert_eq!(String::from_utf16(&row.wide).unwrap(), "力🎯12点");
        assert_eq!(row.base, 0xffa746);
        assert_eq!(row.effects.len(), 1);
        let (color, range) = row.effects[0];
        assert_eq!((color, range.startPosition, range.length), (0xe1dfda, 3, 2));
    }
}
