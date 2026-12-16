//! Shared validation for desktop availability and overlay loading.
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
pub struct Zone {
    pub name: String,
    pub points: Vec<[i32; 2]>,
    pub waypoints: Vec<[i32; 2]>,
    pub origin: [i32; 2],
    pub size: [i32; 2],
    #[serde(skip)]
    pub bits: Vec<u8>,
}

// Never mix files across versions. Prefer a valid local override, then packaged data.
pub fn load(home: &Path, data: &Path) -> std::io::Result<Vec<Zone>> {
    match read_zones(&home.join("hellwyrm")) {
        Ok(zones) => Ok(zones),
        Err(local) => match read_zones(&data.join("hellwyrm")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(local),
            other => other,
        },
    }
}

pub fn read_zones(dir: &std::path::Path) -> std::io::Result<Vec<Zone>> {
    use std::io::{Error, ErrorKind, Read};
    let invalid = || Error::new(ErrorKind::InvalidData, "地图数据格式或长度不正确");
    let read = |name: &str, limit: u64| -> std::io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        std::fs::File::open(dir.join(name))?
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(invalid());
        }
        Ok(bytes)
    };
    let mut zones: Vec<Zone> =
        serde_json::from_slice(&read("zones.json", 128 * 1024)?).map_err(|_| invalid())?;
    if !(1..=16).contains(&zones.len()) {
        return Err(invalid());
    }
    let masks = read("terrain.bin", 1024 * 1024)?;
    let mut remaining = masks.as_slice();
    for z in &mut zones {
        let [w, h] = z.size;
        let [x, y] = z.origin;
        if !(64..=4096).contains(&w)
            || !(64..=4096).contains(&h)
            || !(0..=8192).contains(&x)
            || !(0..=8192).contains(&y)
            || z.name.trim().is_empty()
            || z.name.len() > 128
            || z.name.contains(char::is_control)
            || !(1..=256).contains(&z.points.len())
            || z.waypoints.len() > 32
            || z.points
                .iter()
                .chain(&z.waypoints)
                .any(|&[u, v]| !(x..x + w).contains(&u) || !(y..y + h).contains(&v))
        {
            return Err(invalid());
        }
        let (bits, rest) = remaining
            .split_at_checked(((w * h) as usize).div_ceil(8))
            .ok_or_else(invalid)?;
        z.bits = bits.to_vec();
        remaining = rest;
    }
    if !remaining.is_empty() {
        return Err(invalid());
    }
    Ok(zones)
}

#[cfg(test)]
#[test]
fn map_pack_is_validated_and_never_mixed_with_overrides() {
    use std::fs;
    let root = std::env::temp_dir().join(format!(
        "honghud-pack-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let home = root.join("home");
    let data = root.join("data");
    let local = home.join("hellwyrm");
    let pack = data.join("hellwyrm");
    fs::create_dir_all(&local).unwrap();
    fs::create_dir_all(&pack).unwrap();
    let json = r#"[{"name":"zone","origin":[0,0],"size":[64,64],"points":[[1,1]],"waypoints":[]}]"#;
    fs::write(local.join("zones.json"), json).unwrap();
    fs::write(pack.join("terrain.bin"), [1u8; 512]).unwrap();
    assert!(load(&home, &data).is_err());
    fs::write(pack.join("zones.json"), json).unwrap();
    fs::write(local.join("terrain.bin"), [0u8; 511]).unwrap();
    assert_eq!(load(&home, &data).unwrap()[0].bits[0], 1);
    fs::write(local.join("terrain.bin"), [2u8; 512]).unwrap();
    assert_eq!(load(&home, &data).unwrap()[0].bits[0], 2);
    fs::remove_dir_all(root).unwrap();
}
