use fes_sim::client::protocol::{decimal_i64, decimal_u64, receipt_date, Batch, Reply, WireError};

// Free play, data/free, ordered queue A then B. Call 11 is not an order reference.
const VECTOR: &str = "510000000100070000000b0000001a0000000200000001000000010000000000200002000100010000000c0000002a000000ffffffff040000000200010000001100000005000000ffffffffffffdfff0300ec9d80";

fn vector() -> Vec<u8> {
    (0..VECTOR.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&VECTOR[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn contract_round_trip() {
    let bytes = vector();
    let mut request = Reply::new(7, 11);
    let batch = request.receive(&bytes, Some(1)).unwrap();
    assert_eq!(batch.seed, 9_007_199_254_740_993);
    assert_eq!(
        (batch.state_turn, batch.revision, batch.base),
        (26, 2, Some(1))
    );
    assert_eq!(batch.map, vec![(42, -1, 4)]);
    assert_eq!(
        batch.table,
        vec![(5, -9_007_199_254_740_993, "은".to_owned())]
    );
    assert_eq!(batch.encode().unwrap(), bytes);
    assert_eq!(request.receive(&bytes, Some(1)), Err(WireError::Request));
    assert_eq!(
        Reply::new(8, 11).receive(&bytes, Some(1)),
        Err(WireError::Session)
    );
    assert_eq!(
        Reply::new(7, 12).receive(&bytes, Some(1)),
        Err(WireError::Request)
    );
    for base in [None, Some(0)] {
        assert_eq!(
            Reply::new(7, 11).receive(&bytes, base),
            Err(WireError::Refresh)
        );
    }
    let full = Batch {
        base: None,
        ..batch
    };
    assert_eq!(
        Reply::new(7, 11).receive(&full.encode().unwrap(), Some(3)),
        Err(WireError::StaleRevision)
    );
    assert_eq!(
        Reply::new(7, 11)
            .receive(&full.encode().unwrap(), None)
            .unwrap(),
        full
    );
}

#[test]
fn reject_before_publication() {
    let bytes = vector();
    let mut request = Reply::new(7, 11);
    for n in 0..bytes.len() {
        assert!(request.receive(&bytes[..n], Some(1)).is_err());
    }
    for (offset, value) in [
        (4, 2),
        (34, 3),
        (36, 2),
        (38, 255),
        (42, 13),
        (58, 1),
        (60, 255),
        (64, 18),
        (80, 255),
        (82, 255),
    ] {
        let mut bad = bytes.clone();
        bad[offset] = value;
        let expected = if offset == 4 {
            WireError::Version
        } else {
            WireError::Invalid
        };
        assert_eq!(
            request.receive(&bad, Some(1)),
            Err(expected),
            "offset {offset}"
        );
    }
    let mut extra = bytes.clone();
    extra.push(0);
    extra[0] += 1;
    assert!(request.receive(&extra, Some(1)).is_err());
    assert!(request.receive(&bytes, Some(1)).is_ok());
    assert_eq!(
        decimal_i64("-9007199254740993").unwrap(),
        -9_007_199_254_740_993
    );
    assert_eq!(
        decimal_u64("9007199254740993").unwrap(),
        9_007_199_254_740_993
    );
    assert!(decimal_u64("18446744073709551616").is_err());
    for bad in ["1.5", "01", "-0", "9223372036854775808"] {
        assert!(decimal_i64(bad).is_err());
    }
}

#[test]
fn dates_follow_execution() {
    for (turn, y, w, cy, cw) in [
        (0, 1, 1, 1, 2),
        (12, 1, 13, 1, 14),
        (25, 1, 26, 1, 27),
        (51, 1, 52, 2, 1),
    ] {
        let date = receipt_date(turn, None).unwrap();
        assert_eq!(
            (date.execution, date.close_turn, date.current),
            ((y, w), turn + 1, (cy, cw))
        );
    }
    assert_eq!(receipt_date(33, Some(33)).unwrap().scenario_week, Some(1));
    assert!(receipt_date(32, Some(33)).is_err());
}
