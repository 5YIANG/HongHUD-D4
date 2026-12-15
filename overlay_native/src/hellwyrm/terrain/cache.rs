//! Optional offline lookup tables. A stale or invalid cache is a miss.
//! There is no runtime write to the application directory.
use super::{Anchor, Atlas, Index, Zone};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Read};
use std::path::Path;

const BUCKETS: usize = 4 * 65536;
const MAX_BYTES: u64 = 64 * 1024 * 1024;

fn checksum(zones: &[Zone], spacing: i32, payload: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    b"hellwyrm-index-v1".hash(&mut h);
    spacing.hash(&mut h);
    for z in zones {
        z.origin.hash(&mut h);
        z.size.hash(&mut h);
        z.points.hash(&mut h);
        z.bits.hash(&mut h);
    }
    h.write(payload);
    h.finish()
}

fn encode(index: &Index, zones: &[Zone], spacing: i32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(
        12 + index.anchors.len() * 13 + (index.offsets.len() + index.ids.len()) * 4,
    );
    bytes.extend((index.anchors.len() as u32).to_le_bytes());
    for a in &index.anchors {
        bytes.extend(a.bits.to_le_bytes());
        bytes.extend(a.x.to_le_bytes());
        bytes.extend(a.y.to_le_bytes());
        bytes.push(a.zone);
    }
    for v in index.offsets.iter().chain(&index.ids) {
        bytes.extend(v.to_le_bytes());
    }
    bytes.extend(checksum(zones, spacing, &bytes).to_le_bytes());
    bytes
}

fn decode(bytes: &[u8], zones: &[Zone], spacing: i32) -> Option<Index> {
    let (data, sum) = bytes.split_last_chunk::<8>()?;
    if u64::from_le_bytes(*sum) != checksum(zones, spacing, data) {
        return None;
    }
    let (count, data) = data.split_first_chunk::<4>()?;
    let n = u32::from_le_bytes(*count) as usize;
    // Masks contain at most 8M pixels and the densest grid has stride two.
    if n > 2_097_152 {
        return None;
    }
    let (records, data) = data.split_at_checked(n * 13)?;
    let (offsets, ids) = data.split_at_checked((BUCKETS + 1) * 4)?;
    if ids.len() % 4 != 0 || ids.len() / 4 > n * 4 {
        return None;
    }
    let words = |b: &[u8]| {
        b.chunks_exact(4)
            .map(|v| u32::from_le_bytes(v.try_into().unwrap()))
            .collect::<Vec<_>>()
    };
    let offsets = words(offsets);
    if offsets[0] != 0
        || offsets[BUCKETS] as usize != ids.len() / 4
        || offsets.windows(2).any(|p| p[1] < p[0] || p[1] - p[0] > 100)
    {
        return None;
    }
    let ids = words(ids);
    if ids.iter().any(|&id| id as usize >= n) {
        return None;
    }
    let mut anchors = Vec::with_capacity(n);
    for a in records.chunks_exact(13) {
        let z = zones.get(a[12] as usize)?;
        let x = i16::from_le_bytes([a[8], a[9]]);
        let y = i16::from_le_bytes([a[10], a[11]]);
        if !(0..z.size[0]).contains(&(i32::from(x) - z.origin[0]))
            || !(0..z.size[1]).contains(&(i32::from(y) - z.origin[1]))
        {
            return None;
        }
        anchors.push(Anchor {
            bits: u64::from_le_bytes(a[..8].try_into().ok()?),
            x,
            y,
            zone: a[12],
        });
    }
    Some(Index {
        anchors,
        offsets,
        ids,
    })
}

fn file(spacing: i32) -> String {
    format!("terrain-{spacing}.idx")
}

pub(crate) fn precompute(dir: &Path) -> io::Result<()> {
    let zones = crate::hellwyrm_data::read_zones(dir)?;
    for spacing in [3, 2] {
        let index = Index::build(&zones, spacing);
        std::fs::write(dir.join(file(spacing)), encode(&index, &zones, spacing))?;
    }
    Ok(())
}

impl Atlas {
    fn cached(&self, spacing: i32) -> Option<Index> {
        let path = self.cache.as_ref()?.join(file(spacing));
        let f = std::fs::File::open(path).ok()?;
        let len = f.metadata().ok()?.len();
        if len > MAX_BYTES {
            return None;
        }
        let mut data = Vec::with_capacity(len as usize);
        f.take(MAX_BYTES).read_to_end(&mut data).ok()?;
        decode(&data, &self.zones, spacing)
    }

    pub(super) fn index(&self, spacing: i32) -> &Index {
        let slot = if spacing == 3 {
            &self.terrain
        } else {
            &self.close
        };
        slot.get_or_init(|| {
            if let Some(index) = self.cached(spacing) {
                crate::telemetry::count("hellwyrm_index_loaded");
                return index;
            }
            crate::telemetry::count("hellwyrm_index_built");
            Index::build(&self.zones, spacing)
        })
    }
}

#[test]
fn offline_index_round_trip_and_invalidation() {
    let zones = &super::atlas().zones[..1];
    let index = Index::build(zones, 3);
    let mut bytes = encode(&index, zones, 3);
    let copy = decode(&bytes, zones, 3).unwrap();
    assert_eq!(index.ids, copy.ids);
    assert_eq!(index.offsets, copy.offsets);
    assert!(index
        .anchors
        .iter()
        .zip(&copy.anchors)
        .all(|(a, b)| (a.bits, a.x, a.y, a.zone) == (b.bits, b.x, b.y, b.zone)));
    assert!(decode(&bytes, zones, 2).is_none());
    assert!(decode(&bytes, &[], 3).is_none());
    assert!(decode(&bytes[..7], zones, 3).is_none());
    bytes[4] ^= 1;
    assert!(decode(&bytes, zones, 3).is_none());
}
