//! Deterministic terrain for CI. Local image replays can opt into their matching atlas.
use super::*;

pub(super) fn zones() -> Vec<Zone> {
    if let Some(path) = std::env::var_os("D4_HELLWYRM_ATLAS") {
        return read_zones(std::path::Path::new(&path)).expect("invalid test atlas");
    }
    [41, 44, 38, 36, 52, 35, 23]
        .into_iter()
        .enumerate()
        .map(|(i, count)| {
            let mut state = i as u32 + 1;
            let mut next = || {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                (state >> 24) as i32 - 128
            };
            // Smooth independent fields at two scales give both clearings and narrow paths.
            const W: usize = 768;
            let field: Vec<_> = (0..W * W).map(|_| next()).collect();
            let sample = |x: usize, y: usize, step: usize| {
                let a = x / step + (y / step) * W;
                let (u, v) = ((x % step) as i32, (y % step) as i32);
                let d = step as i32;
                let row = |j: usize| field[j] * (d - u) + field[j + 1] * u;
                (row(a) * (d - v) + row(a + W) * v) / (d * d)
            };
            let mut bits = vec![0; W * W / 8];
            for j in 0..W * W {
                let (x, y) = (j % W, j / W);
                if sample(x, y, 10) * 2 + sample(x, y, 5) > 12 {
                    bits[j / 8] |= 1 << (j % 8);
                }
            }
            Zone {
                name: format!("test-{i}"),
                origin: [0, 0],
                size: [W as i32; 2],
                points: (0..count)
                    .map(|n| [138 + n % 8 * 70, 160 + n / 8 * 72])
                    .collect(),
                waypoints: Vec::new(),
                bits,
            }
        })
        .collect()
}

#[test]
fn invalid_or_incomplete_masks_are_rejected() {
    let dir = std::env::temp_dir().join(format!(
        "test-hellwyrm-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let zones = dir.join("zones.json");
    let terrain = dir.join("terrain.bin");
    let mut z = serde_json::json!([{"name":"test", "origin":[0,0],"size":[64,64],"points":[[10,15]],"waypoints":[]}]);
    std::fs::write(&zones, z.to_string()).unwrap();
    for bytes in [511, 513] {
        std::fs::write(&terrain, vec![0u8; bytes]).unwrap();
        assert!(read_zones(&dir).is_err());
    }
    std::fs::write(&terrain, vec![255u8; 512]).unwrap();
    assert!(read_zones(&dir).unwrap()[0].dark(10, 15));
    z[0]["points"][0][0] = 64.into();
    std::fs::write(&zones, z.to_string()).unwrap();
    assert!(read_zones(&dir).is_err());
    std::fs::remove_file(zones).unwrap();
    std::fs::remove_file(terrain).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn compact_index_preserves_search_order() {
    let atlas = atlas();
    for spacing in [3, 2] {
        let start = std::time::Instant::now();
        let index = Index::build(&atlas.zones, spacing);
        let elapsed = start.elapsed();
        let mut old = vec![Vec::<u32>::new(); 4 * 65536];
        for (id, a) in index.anchors.iter().enumerate() {
            for k in keys(a.bits) {
                old[k].push(id as u32);
            }
        }
        for (k, bucket) in old.iter().enumerate() {
            assert_eq!(index.bucket(k), &bucket[..bucket.len().min(100)]);
        }
        let before = old.capacity() * std::mem::size_of::<Vec<u32>>()
            + old.iter().map(|v| v.capacity() * 4).sum::<usize>();
        let after = (index.offsets.capacity() + index.ids.capacity()) * 4;
        eprintln!("spacing={spacing} build={elapsed:?} bucket_bytes={before}->{after}");
        assert!(after < before);
    }
}
