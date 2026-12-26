use crate::{session::Refusal, trade::Game};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

const MAGIC: &[u8] = b"FES-P4/free/2\0";
const INVALID: &str = "저장 형식이나 데이터가 맞지 않습니다.";
const IO_ERROR: &str = "저장 파일을 읽거나 쓸 수 없습니다.";

// The open file owns the OS lock. A crash releases it without a stale PID file.
pub fn lease(dir: &Path) -> std::io::Result<Option<fs::File>> {
    fs::create_dir_all(dir)?;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("profile.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(err)) => Err(err),
    }
}

pub(crate) fn exists(path: &Path) -> Result<bool, Refusal> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        _ => Err(IO_ERROR.into()),
    }
}

pub(crate) fn readable_path(path: &Path) -> Result<std::path::PathBuf, Refusal> {
    if !exists(path)?
        && let Some(stem) = path.file_stem().and_then(|stem| stem.to_str())
        && let Some(mode) = stem.strip_suffix("-p4-v2")
    {
        let previous = path.with_file_name(format!("{mode}-p4-v1.slot"));
        if exists(&previous)? {
            return Ok(previous);
        }
    }
    Ok(path.to_path_buf())
}

pub(crate) const GREETING_NODES: [&str; 2] = ["bor_n1_r2_c1_v1", "bor_n1_r2_c2_v1"];

// Optional navigation advice. Never replay these stops as commands.
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct Itinerary {
    pub stops: Vec<i32>,
    pub guards: bool,
    pub insurance: bool,
}

impl Itinerary {
    pub fn valid_for(&self, view: &Value) -> bool {
        let Some(routes) = view["atlas"]["routes"].as_array() else {
            return false;
        };
        let count = view["atlas"]["nodes"].as_array().map_or(0, Vec::len);
        (2..=count).contains(&self.stops.len())
            && view["node"] == self.stops[0]
            && (view["journey"]["active"] != true
                || view["journey"]["destination"] == self.stops[1])
            && self
                .stops
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                == self.stops.len()
            && self.stops.windows(2).all(|pair| {
                routes
                    .iter()
                    .any(|r| r["from"] == pair[0] && r["to"] == pair[1])
            })
    }
}

pub struct Snapshot {
    pub itinerary: Option<Itinerary>,
    bytes: Vec<u8>,
    pub view: Value,
}

impl Snapshot {
    pub fn capture(game: &Game, ledger: Value) -> Result<Self, String> {
        let mut view = game.view()?;
        view["ledger"] = ledger;
        Ok(Self {
            itinerary: None,
            bytes: if game.0.is_scenario() {
                Vec::new()
            } else {
                view["greetings"] = json!({});
                game.bytes()?
            },
            view,
        })
    }

    pub fn game(&self) -> Result<Game, String> {
        Game::restore(&self.bytes, self.view["large"] == true)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if exists(path)? {
            verified_body(&fs::read(path).map_err(|_| IO_ERROR)?)?;
        }
        let mut metadata = json!({
            "week": self.view["week"], "data": self.view["dataHash"],
            "ledger": self.view["ledger"], "greetings": self.view["greetings"]
        });
        if let Some(route) = &self.itinerary {
            metadata["itinerary"] = json!(route);
        }
        let meta = serde_json::to_vec(&metadata).map_err(|_| INVALID)?;
        let mut buffer = MAGIC.to_vec();
        buffer.extend((meta.len() as u32).to_le_bytes());
        buffer.extend(meta);
        buffer.extend(&self.bytes);
        buffer.extend(Sha256::digest(&buffer));
        replace(path, &buffer).map_err(|_| IO_ERROR.into())
    }

    pub fn load(path: &Path) -> Result<Self, Refusal> {
        Self::load_free(path, false).map(|(snap, _)| snap)
    }

    pub fn load_free(path: &Path, large: bool) -> Result<(Self, Game), Refusal> {
        let buffer = fs::read(path).map_err(|_| IO_ERROR)?;
        let (length, data) = verified_body(&buffer)?.split_at_checked(4).ok_or(INVALID)?;
        let (header, bytes) = data
            .split_at_checked(u32::from_le_bytes(length.try_into().unwrap()) as usize)
            .ok_or(INVALID)?;
        let meta: Value = serde_json::from_slice(header).map_err(|_| INVALID)?;
        let ledger = meta["ledger"].as_array().ok_or(INVALID)?;
        let mut game = Game::restore(bytes, large).map_err(|_| INVALID)?;
        crate::immediate::open(&mut game.0).map_err(|_| INVALID)?;
        let mut view = game.view()?;
        if meta["data"] != view["dataHash"]
            || view["week"] != meta["week"]
            || ledger
                .last()
                .is_some_and(|row| row["week"] != view["week"] || row["balance"] != view["balance"])
        {
            return Err(INVALID.into());
        }
        let mut greetings = meta.get("greetings").cloned().unwrap_or_else(|| json!({}));
        let villages: &[&str] = if large {
            &crate::session::STORY_VILLAGES
        } else {
            &GREETING_NODES
        };
        // An early walkTiles save could leave its origin greeting marked as "first".
        let ctx = game.0.context();
        let road_origin = fes_sim::views::player_place(ctx)
            .filter(|place| place.on_the_road && place.destination < 0)
            .filter(|place| {
                ledger
                    .iter()
                    .rev()
                    .find(|row| row["action"] == "walkTiles")
                    .is_some_and(|row| {
                        row["from"] == place.node
                            && row["at"] == place.node
                            && row["events"].as_array().is_some_and(|events| {
                                events.iter().any(|event| {
                                    event["kind"] == "walk" && event["tile"] == place.tile
                                })
                            })
                    })
            })
            .map(|place| {
                ctx.services
                    .get::<fes_sim::world::NodeTable>()
                    .key_of(place.node)
            });
        for (key, phase) in greetings.as_object_mut().ok_or(INVALID)? {
            if !villages.contains(&key.as_str()) {
                return Err(INVALID.into());
            }
            match phase.as_str() {
                Some("return") => {}
                Some("first")
                    if view["settlement"]["nodeKey"] == key.as_str()
                        && view["journey"]["active"] != true => {}
                Some("first") if road_origin == Some(key.as_str()) => *phase = json!("return"),
                _ => return Err(INVALID.into()),
            }
        }
        view["greetings"] = greetings;
        view["ledger"] = meta["ledger"].clone();
        Ok((
            Self {
                itinerary: serde_json::from_value(meta["itinerary"].clone()).ok(),
                bytes: game.bytes()?,
                view,
            },
            game,
        ))
    }
}

fn verified_body(buffer: &[u8]) -> Result<&[u8], Refusal> {
    let (body, digest) = buffer
        .split_at_checked(buffer.len().saturating_sub(32))
        .ok_or(INVALID)?;
    if &Sha256::digest(body)[..] != digest {
        return Err(INVALID.into());
    }
    if body.starts_with(b"FES-V44/free/") || body.starts_with(b"FES-P4/free/1\0") {
        return Err(Refusal::old_save());
    }
    body.strip_prefix(MAGIC).ok_or_else(|| INVALID.into())
}

pub(crate) fn replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn itinerary_round_trip_leaves_the_game_view_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("free-p4-v2.slot");
        let mut snap = Snapshot::capture(&Game::new().unwrap(), json!([])).unwrap();
        let next = snap.view["atlas"]["routes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|edge| edge["from"] == snap.view["node"] && edge["to"] != edge["from"])
            .unwrap();
        let stops = vec![
            snap.view["node"].as_i64().unwrap() as i32,
            next["to"].as_i64().unwrap() as i32,
        ];
        let trip = Itinerary {
            stops: stops.clone(),
            guards: true,
            insurance: false,
        };
        assert!(trip.valid_for(&snap.view));
        snap.itinerary = Some(trip);
        snap.save(&path).unwrap();
        let loaded = Snapshot::load(&path).unwrap();
        assert_eq!(loaded.view, snap.view);
        let saved = loaded.itinerary.unwrap();
        assert_eq!(saved.stops, stops);
        assert!(saved.guards && !saved.insurance);
    }

    #[test]
    fn unreadable_slot_is_not_empty() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("free-p4-v2.slot");
        assert!(!exists(&path).unwrap());
        fs::create_dir(&path).unwrap();
        assert!(exists(&path).is_err());
    }

    #[test]
    fn profile_lease_is_exclusive_until_drop() {
        let d = tempfile::tempdir().unwrap();
        let first = lease(d.path()).unwrap().unwrap();
        assert!(lease(d.path()).unwrap().is_none());
        drop(first);
        assert!(lease(d.path()).unwrap().is_some());
    }

    #[test]
    fn incompatible_metadata_and_abandoned_writes_cannot_replace_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("free-p4-v2.slot");
        let mut snap = Snapshot::capture(&Game::new().unwrap(), json!([])).unwrap();
        snap.save(&path).unwrap();
        let stored = fs::read(&path).unwrap();
        assert!(stored.starts_with(MAGIC));
        // Model termination before persist, leaving a short sibling file on disk.
        let unfinished = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        fs::write(unfinished.path(), &stored[..stored.len() / 2]).unwrap();
        assert!(Snapshot::load(unfinished.path()).is_err());
        assert_eq!(Snapshot::load(&path).unwrap().view, snap.view);
        let other = dir.path().join("other.slot");
        snap.view["dataHash"] = json!("incompatible data");
        snap.save(&other).unwrap();
        assert_eq!(String::from(Snapshot::load(&other).err().unwrap()), INVALID);
        assert_eq!(fs::read(&path).unwrap(), stored);
    }
}
