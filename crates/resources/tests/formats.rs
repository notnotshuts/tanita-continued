use resources::*;
use std::sync::Arc;
const TOC: &[u8] = include_bytes!("data/Resource.toc");
fn id(frame: u32) -> Id {
    Id {
        directory: hash("Forest"),
        frame: Some(frame),
        kind: 4,
    }
}
#[test]
fn packed_and_raw() {
    let a = Archive::open("tests/data").unwrap();
    assert_eq!(id(1).path().unwrap(), "art/b34100d8/1.rgn");
    let first = a
        .load(Id {
            frame: None,
            ..id(1)
        })
        .unwrap();
    assert_eq!(first, a.load(id(2)).unwrap());
    assert_eq!(points(&first).unwrap(), [[0., 0.], [2., 0.], [0., 3.]]);
    assert!(a.load(id(3)).is_err());
    let worker = Loader::new(a, 32).unwrap();
    let load = |i| worker.request(id(i)).unwrap().recv().unwrap().unwrap();
    let held = load(1);
    assert!(Arc::ptr_eq(&held, &load(1)));
    assert_eq!(held, load(2));
    assert!(!Arc::ptr_eq(&held, &load(1)));
}
#[test]
fn textures() {
    let t = texture(include_bytes!("data/red.dds")).unwrap();
    assert_eq!(t.bounds, [3, 2]);
    assert_eq!(t.pixels.get_pixel(0, 0).0, [255, 0, 0, 255]);
    let mut buf = std::io::Cursor::new(Vec::new());
    t.pixels
        .write_to(&mut buf, image::ImageFormat::Png)
        .unwrap();
    assert_eq!(texture(buf.get_ref()).unwrap().pixels, t.pixels);
}
#[test]
fn truncated() {
    for i in 0..TOC.len() {
        assert!(Index::parse(&TOC[..i]).is_err());
    }
    let mut bad = TOC.to_vec();
    bad[24] = 0;
    assert!(Index::parse(&bad).is_err());
    assert!(points(b"RGN0\xff\xff\xff\xff").is_err());
    let idx = Index::parse(TOC).unwrap();
    let entry = idx.entry(id(1)).unwrap();
    let mut data = vec![0; entry.packed as usize];
    data[2..6].fill(255);
    assert!(entry.decode(&data).is_err());
}
#[test]
fn mutation_fuzz() {
    let mut seed = 0x5eed_u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize
    };
    let rgn = Archive::open("tests/data").unwrap().load(id(1)).unwrap();
    let seeds = [TOC, rgn.as_slice(), include_bytes!("data/red.dds")];
    for _ in 0..20000 {
        let mut data = seeds[next() % 3].to_vec();
        for _ in 0..=next() % 6 {
            let i = next() % data.len();
            data[i] ^= next() as u8;
        }
        data.truncate(next() % (data.len() + 1));
        let _ = Index::parse(&data);
        let _ = points(&data);
        let _ = texture(&data);
    }
}
#[test]
fn streams() {
    assert!(matches!(
        parse(3, b"RIFF\x04\0\0\0WAVE".to_vec()),
        Ok(Asset::Wave(_))
    ));
    assert!(matches!(parse(6, b"OggS\0".to_vec()), Ok(Asset::Ogg(_))));
    assert!(parse(2, include_bytes!("data/red.dds").to_vec()).is_err());
    assert!(matches!(
        parse(5, b"RGN0\0\0\0\0".to_vec()),
        Ok(Asset::Points(_))
    ));
}

#[test]
fn original_sdk_without_end_marker() {
    let encoded = include_bytes!("data/legacy.lzma1");
    let index = Index::parse(TOC).unwrap();
    let mut entry = index.entry(id(1)).unwrap().clone();
    entry.packed = encoded.len() as u32;
    let expected = Archive::open("tests/data").unwrap().load(id(2)).unwrap();
    assert_eq!(entry.decode(encoded).unwrap(), expected);
}
