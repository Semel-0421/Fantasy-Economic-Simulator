//! Characterize the old scans independently of the lookup implementation.
use super::*;
use crate::world::{NodeTable, RoadDistances};
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use std::path::PathBuf;

/// A week in which every entry of these tests is read.
const LATER: i32 = 100;

fn world(dir: PathBuf, seed: u64) -> Simulation {
    let source = FileDataSource::new(dir);
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_sized_start = true;
    db.config.world_prehistory_weeks = 0;
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), seed)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

fn old_turns(reach: &RoadDistances, from: i32, to: i32) -> Option<i32> {
    if from == to {
        return Some(0);
    }
    reach
        .within(from, reach.max_turns())
        .iter()
        .find(|&&(node, _)| node == to)
        .map(|&(_, turns)| turns)
}

fn full_scan(board: &RequestBoard, reach: &RoadDistances, node: i32, cap: i32) -> Vec<usize> {
    board
        .requests()
        .iter()
        .enumerate()
        .filter(|(_, q)| {
            q.open > 0 && !q.closed && old_turns(reach, node, q.node).is_some_and(|t| t <= cap)
        })
        .map(|(i, _)| i)
        .collect()
}

fn check_visible(board: &RequestBoard, sim: &Simulation, caps: &[i32]) {
    let reach = sim.context().services.get::<RoadDistances>();
    for node in 0..sim.context().services.get::<NodeTable>().count() as i32 {
        for &cap in caps {
            assert_eq!(
                board
                    .visible_from(node, reach, cap, LATER)
                    .collect::<Vec<_>>(),
                full_scan(board, reach, node, cap),
                "node={node}, cap={cap}"
            );
        }
    }
}

fn synthetic(nodes: usize) -> RequestBoard {
    let mut board = RequestBoard::default();
    // Interleave nodes in reverse order; include duplicate poster/good pairs and ended entries.
    for i in 0..nodes * 3 {
        let mut q = Request::new(NewRequest {
            poster: if i % 2 == 0 {
                Poster::Facility((i % 7) as i32)
            } else {
                Poster::Town((i % 7) as i32)
            },
            node: (nodes - 1 - i % nodes) as i32,
            good: (i % 3) as i32,
            min_grade: QualityGrade::Mid,
            quantity: 10,
            reward: 2,
            posted: 0,
            deadline: 4 + (i % 3) as i32,
        });
        match i % 5 {
            0 => {
                q.open = 0;
                q.reserved = 10;
            }
            1 => {
                q.open = 0;
                q.escrow = 0;
            }
            2 => {
                (q.open, q.escrow) = (0, 0);
                q.closed = true;
            }
            _ => {}
        }
        board.push(q);
    }
    board
}

#[test]
#[ignore = "long gate: builds a full-scale world, several seeds"]
fn visible_from_matches_the_full_scan() {
    for (dir, seed) in [
        (free_data_dir(), 1),
        (free_data_dir(), 3),
        (fullscale_data_dir(), 1),
    ] {
        let mut sim = world(dir, seed);
        let synthetic = synthetic(sim.context().services.get::<NodeTable>().count());
        check_visible(&RequestBoard::default(), &sim, &[-1, 0, 8]);
        check_visible(&synthetic, &sim, &[-1, 0, 1, 3, 8, 9]);
        for _ in 0..3 {
            sim.step().unwrap();
            check_visible(sim.world().get::<RequestBoard>(), &sim, &[0, 3, 8]);
        }
    }
}

fn check_find(board: &RequestBoard) {
    for id in -1..10 {
        assert_eq!(
            board.escrow_of(id),
            board
                .requests()
                .iter()
                .filter(|q| q.poster == Poster::Facility(id))
                .map(|q| q.escrow)
                .sum::<i64>(),
            "escrow of facility {id}"
        );
        for poster in [Poster::Facility(id), Poster::Town(id)] {
            for good in -1..5 {
                assert_eq!(
                    board.find(poster, good),
                    board.requests().iter().position(|q| {
                        q.poster == poster && q.good == good && !q.closed && !q.is_done()
                    })
                );
            }
        }
    }
    for q in board.requests() {
        assert_eq!(
            board.find(q.poster, q.good),
            board.requests().iter().position(|other| {
                other.poster == q.poster
                    && other.good == q.good
                    && !other.closed
                    && !other.is_done()
            })
        );
    }
}

#[test]
fn escrow_tracks_topups_flights_and_poster_changes() {
    let mut board = synthetic(7);
    check_find(&board);
    for r in 0..board.len() {
        board.update_request(r, |q| {
            q.escrow += 11;
            q.poster = Poster::Facility(-1);
        });
        check_find(&board);
        board.send_flight(r, 1, 0, 3);
        check_find(&board);
    }
    board.take_arrived(3);
    check_find(&board);
    board.withdraw(Poster::Facility(-1));
    check_find(&board);
    board.compact();
    check_find(&board);
}

#[test]
fn withdrawal_keeps_board_order_across_goods_and_duplicate_keys() {
    let mut board = synthetic(31);
    for poster in [Poster::Facility(0), Poster::Town(1), Poster::Facility(-1)] {
        let expected: Vec<_> = board
            .requests()
            .iter()
            .filter(|q| q.poster == poster && !q.closed && !q.is_done())
            .map(|q| Refund {
                poster: q.poster,
                payer: q.payer,
                node: q.node,
                good: q.good,
                coins: q.escrow,
                purse_part: q.purse_part,
                chest_part: q.chest_part,
                units: q.outstanding(),
                player_lot: None,
            })
            .collect();
        assert_eq!(board.withdraw(poster), expected);
        check_find(&board);
    }
}

#[test]
fn find_matches_the_full_scan() {
    let mut board = synthetic(31);
    check_find(&board);
    for r in 0..board.len() {
        board.reserve(r, 100);
        check_find(&board);
        board.deliver(r, 100);
        check_find(&board);
    }
}

#[test]
fn topups_and_flights_update_the_lookups() {
    let sim = world(free_data_dir(), 1);
    let reach = sim.context().services.get::<RoadDistances>();
    let mut board = RequestBoard::default();
    let r = board.push(Request::new(NewRequest {
        poster: Poster::Facility(0),
        node: 0,
        good: 0,
        min_grade: QualityGrade::Low,
        quantity: 10,
        reward: 2,
        posted: 0,
        deadline: 10,
    }));
    assert_eq!(board.reserve(r, 10), 10);
    assert_eq!(board.visible_from(0, reach, 0, LATER).count(), 0);
    assert_eq!(board.find(Poster::Facility(0), 0), Some(r));
    board.update_request(r, |q| {
        q.open += 3;
        q.escrow += 6;
    });
    assert_eq!(
        board.visible_from(0, reach, 0, LATER).collect::<Vec<_>>(),
        vec![r]
    );
    assert_eq!(board.send_flight(r, 3, 0, 2), Some(6));
    assert_eq!(board.visible_from(0, reach, 0, LATER).count(), 0);
    assert_eq!(board.take_arrived(2).len(), 1);
    assert_eq!(board.find(Poster::Facility(0), 0), Some(r));
    assert_eq!(board.deliver(r, 10), 20);
    assert_eq!(board.find(Poster::Facility(0), 0), None);
    board.update_request(r, |q| {
        q.open = 7;
        q.escrow = 14;
    });
    assert_eq!(board.send_flight(r, 7, 0, 3), Some(14));
    assert_eq!(board.find(Poster::Facility(0), 0), Some(r));
    assert_eq!(board.take_arrived(3).len(), 1);
    assert_eq!(board.find(Poster::Facility(0), 0), None);
    check_visible(&board, &sim, &[0, 8]);
    check_find(&board);
}

#[test]
fn index_survives_compaction_and_load() {
    let sim = world(free_data_dir(), 1);
    let mut board = synthetic(sim.context().services.get::<NodeTable>().count());
    for stage in 0..10 {
        for r in 0..board.len() {
            let delivered = if r % 2 == 0 { 100 } else { 2 };
            match stage {
                0 => {
                    board.reserve(r, 100);
                }
                1 => board.release(r, 3),
                2 => {
                    board.deliver(r, delivered);
                }
                _ => {}
            }
        }
        match stage {
            3 => {
                board.withdraw(Poster::Facility(0));
            }
            4 => {
                board.expire_due(5);
            }
            5 => {
                board.compact();
            }
            6 => {
                for r in 0..board.len() {
                    board.send_flight(r, 1, 0, 8);
                }
            }
            7 => {
                board.take_arrived(8);
            }
            8 => {
                board.expire_due(100);
                board.compact();
            }
            9 => {
                board.push(Request::new(NewRequest {
                    poster: Poster::Town(0),
                    node: 0,
                    good: 0,
                    min_grade: QualityGrade::Low,
                    quantity: 10,
                    reward: 2,
                    posted: 10,
                    deadline: 14,
                }));
            }
            _ => {}
        }
        check_visible(&board, &sim, &[-1, 0, 1, 8, 9]);
        check_find(&board);
        let mut bytes = DotNetWriter::new(Vec::new());
        board.write(&mut bytes);
        let bytes = bytes.into_inner();
        // Load into a nonempty board to catch stale indices as well as missing rebuilds.
        let mut loaded = synthetic(3);
        loaded
            .read(&mut DotNetReader::new(&bytes), board.version())
            .unwrap();
        assert_eq!(board, loaded);
        let mut saved = DotNetWriter::new(Vec::new());
        loaded.write(&mut saved);
        assert_eq!(bytes, saved.into_inner());
        check_visible(&loaded, &sim, &[0, 3, 8]);
        check_find(&loaded);
    }
}

#[test]
fn world_sweep_and_load_preserve_the_lookups() {
    let mut sim = world(free_data_dir(), 1);
    for _ in 0..8 {
        sim.step().unwrap();
        let loaded = Simulation::load(
            (*sim.context().services.database).clone(),
            (*sim.context().services.map).clone(),
            &sim.save(),
        )
        .unwrap();
        assert_eq!(sim.save(), loaded.save());
        check_visible(loaded.world().get::<RequestBoard>(), &loaded, &[0, 3, 8]);
        check_find(loaded.world().get::<RequestBoard>());
    }
}

#[test]
fn a_request_id_names_its_poster() {
    for id in [0, 1, 2, 7, 99_999] {
        for poster in [Poster::Facility(id), Poster::Town(id), Poster::Site(id)] {
            let request = request_id(poster, 4_095);
            assert_eq!(poster_for_request_id(request), poster);
            let mut w = DotNetWriter::new(Vec::new());
            let (kind, id) = poster.parts();
            let _ = (w.write_i32(kind), w.write_i32(id));
            let bytes = w.into_inner();
            let read = |version| read_poster(&mut DotNetReader::new(&bytes), version);
            assert_eq!(read(8).ok(), Some(poster));
            let is_of_old = !matches!(poster, Poster::Site(_));
            assert_eq!(
                read(7).ok(),
                is_of_old.then_some(poster),
                "an old save has no site"
            );
        }
    }
    assert_eq!(Poster::from_parts(3, 0), None);
}

/// Coins owed to a site were not in a save before version 8 either.
#[test]
fn an_old_save_owes_nothing_to_a_site() {
    for poster in [Poster::Facility(2), Poster::Town(2), Poster::Site(2)] {
        let mut board = RequestBoard::default();
        board.owed.push(Owed {
            to: Payee::Poster { poster, payer: -1 },
            coins: 5,
            node: 0,
        });
        let mut w = DotNetWriter::new(Vec::new());
        board.write_lots(&mut w);
        let bytes = w.into_inner();
        let is_read = |version| {
            let mut read = RequestBoard::default();
            let r = read.read_lots(&mut DotNetReader::new(&bytes), version);
            r.is_ok() && read == board
        };
        assert!(is_read(8));
        assert_eq!(is_read(7), !matches!(poster, Poster::Site(_)));
    }
}
