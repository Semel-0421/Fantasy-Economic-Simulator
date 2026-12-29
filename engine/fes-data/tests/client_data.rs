//! The native client embeds the data files by name and is built apart from this workspace, so a
//! new file is easily forgotten there.
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use std::collections::BTreeSet;
use std::path::Path;

fn shipped(folder: &Path) -> BTreeSet<String> {
    let entries = std::fs::read_dir(folder).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    names.filter(|name| name.ends_with(".csv")).collect()
}

/// The names in the client's `data_set!`.
fn embedded() -> BTreeSet<String> {
    let client = free_data_dir().join("../../Tools/v44/native/src/trade.rs");
    let source = std::fs::read_to_string(client).unwrap();
    let (_, list) = source.split_once("macro_rules! data_set").unwrap();
    let (list, _) = list.split_once("\n}").unwrap();
    let names = list.split('"').filter(|name| name.ends_with(".csv"));
    names.map(str::to_string).collect()
}

#[test]
fn the_client_embeds_every_data_file() {
    assert_eq!(embedded(), shipped(&free_data_dir()), "free");
    assert_eq!(embedded(), shipped(&fullscale_data_dir()), "fullscale");
}
