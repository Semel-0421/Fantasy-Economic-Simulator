use fes_core::io::DotNetWriter;
use fes_save::{
    read_save, world_hash, write_save, RawSection, SaveError, SaveHeader, FORMAT_VERSION,
};

#[test]
fn strings_use_seven_bit_lengths() {
    let mut w = DotNetWriter::new(Vec::new());
    w.write_string(&"a".repeat(200)).unwrap();
    let out = w.into_inner();
    assert_eq!(&out[..2], &[0xC8, 0x01]);
    assert_eq!(out.len(), 202);
}

#[test]
fn rejects_damaged_input() {
    let header = SaveHeader {
        format_version: FORMAT_VERSION,
        data_hash: 0,
        seed: 1,
        turn: 0,
    };
    let section = RawSection {
        key: "core.clock".into(),
        version: 1,
        bytes: vec![7],
    };
    let bytes = write_save(&header, std::slice::from_ref(&section));
    assert_eq!(read_save(&bytes).unwrap(), (header, vec![section]));
    let mut bad_magic = bytes.clone();
    bad_magic[0] ^= 0xFF;
    assert!(read_save(&bad_magic).is_err());

    let mut bad_version = bytes.clone();
    bad_version[4..8].copy_from_slice(&1i32.to_le_bytes());
    assert_eq!(
        read_save(&bad_version),
        Err(SaveError::UnsupportedFormat(1))
    );

    // First section: key length byte at 32, key, version i32, length i32.
    let key_len = bytes[32] as usize;
    let len_at = 33 + key_len + 4;
    let mut past_end = bytes.clone();
    past_end[len_at..len_at + 4].copy_from_slice(&i32::MAX.to_le_bytes());
    assert!(read_save(&past_end).is_err());
    past_end[len_at..len_at + 4].copy_from_slice(&(-1i32).to_le_bytes());
    assert!(read_save(&past_end).is_err());

    for n in 0..bytes.len() {
        assert!(read_save(&bytes[..n]).is_err(), "prefix {n}");
    }
}

#[test]
fn world_hash_orders_keys_by_utf16_units() {
    use fes_core::io::FnvSink;
    // UTF-8 byte order puts U+FF61 first; UTF-16 code unit order puts U+1D504 (D835 DD04) first.
    let sec = |k: &str| RawSection {
        key: k.to_string(),
        version: 1,
        bytes: vec![7],
    };
    let (a, b) = (sec("\u{FF61}"), sec("\u{1D504}"));
    let mut w = DotNetWriter::new(FnvSink::new());
    for s in [&b, &a] {
        w.write_string(&s.key).unwrap();
        w.write_i32(s.version).unwrap();
        w.write_bytes(&s.bytes).unwrap();
    }
    let expected = w.into_inner().hash();
    assert_eq!(world_hash(&[a.clone(), b.clone()]), expected);
    assert_eq!(world_hash(&[b, a]), expected);
}

#[test]
fn world_hash_ignores_save_only_statistics() {
    let clock = RawSection {
        key: "core.clock".into(),
        version: 1,
        bytes: vec![7],
    };
    let stats = RawSection {
        key: "stats.history".into(),
        version: 1,
        bytes: vec![13],
    };
    let expected = world_hash(std::slice::from_ref(&clock));
    assert_eq!(world_hash(&[clock, stats]), expected);
}

#[test]
fn read_bool_accepts_any_nonzero() {
    let mut r = fes_core::io::DotNetReader::new(&[0, 1, 2, 255]);
    let got: Vec<bool> = (0..4).map(|_| r.read_bool().unwrap()).collect();
    assert_eq!(got, [false, true, true, true]);
}
