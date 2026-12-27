//! Plan 4c package C1b: state bonds as tax receipts drawn forward.

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::DataError;

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let k = &mut c.fiscal;
    k.expect_keep_permille = r.long("fiscal.expect_keep_permille", k.expect_keep_permille)?;
    k.pledge_permille = r.long("fiscal.pledge_permille", k.pledge_permille)?;
    if [k.expect_keep_permille, k.pledge_permille]
        .iter()
        .any(|share| !(0..=1000).contains(share))
    {
        return Err(bad(
            "config.csv: fiscal.expect_keep_permille and fiscal.pledge_permille must be 0..=1000 permille.",
        ));
    }
    Ok(())
}
