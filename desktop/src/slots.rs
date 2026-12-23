//! One checksummed file per fixed slot. The lock spans generation check and replacement.
use fes_sim::client::transport::validate_record;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "INVALID_SLOT";

fn path(root: &Path, slot: &Value) -> Result<PathBuf> {
    match slot.as_str() {
        Some(name @ ("Auto" | "Manual1" | "Manual2" | "Manual3")) => {
            Ok(root.join(format!("{name}.fes")))
        }
        _ => Err(INVALID),
    }
}

pub fn read(root: &Path, slot: &Value) -> Result<Value> {
    match fs::read(path(root, slot)?) {
        Ok(bytes) => decode(&bytes, slot),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Value::Null),
        Err(_) => Err(INVALID),
    }
}

fn decode(bytes: &[u8], slot: &Value) -> Result<Value> {
    let (digest, data) = bytes.split_at_checked(32).ok_or(INVALID)?;
    if &Sha256::digest(data)[..] != digest {
        return Err(INVALID);
    }
    let text = std::str::from_utf8(data).map_err(|_| INVALID)?;
    let record: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
    if &record["slot"] != slot || !validate_record(text) {
        return Err(INVALID);
    }
    Ok(record)
}

pub fn publish(
    root: &Path,
    mut record: Value,
    seed: &Value,
    before_replace: impl FnOnce(),
) -> Result<()> {
    let target = path(root, &record["slot"])?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("slots.lock"))
        .map_err(|_| INVALID)?;
    lock.try_lock().map_err(|_| "BUSY")?;
    let previous = read(root, &record["slot"])?;
    let generation = if previous.is_null() {
        "0"
    } else {
        previous["generation"].as_str().ok_or(INVALID)?
    };
    if record["expected"] != generation {
        return Err("STALE_SLOT");
    }
    record["mapSeed"] = seed.clone();
    record["savedAt"] = json!(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| INVALID)?
            .as_millis()
    );
    let mut tmp = tempfile::NamedTempFile::new_in(root).map_err(|_| INVALID)?;
    let data = serde_json::to_vec(&record).map_err(|_| INVALID)?;
    tmp.write_all(&Sha256::digest(&data)).map_err(|_| INVALID)?;
    tmp.write_all(&data).map_err(|_| INVALID)?;
    tmp.as_file().sync_all().map_err(|_| INVALID)?;
    decode(&fs::read(tmp.path()).map_err(|_| INVALID)?, &record["slot"])?;
    before_replace();
    tmp.persist(target).map_err(|_| INVALID)?;
    Ok(())
}
