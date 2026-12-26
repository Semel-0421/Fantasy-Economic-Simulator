use super::{io, BTreeMap, Reader, SimError, Wire, Writer};
use crate::stats::office::MetalYears;
use crate::views::{
    ContinentCoinage, ContinentMetals, IssuedRow, MetalsView, NationMetals, TreasureTotal,
    WorldMetal,
};

impl<T: Wire, const N: usize> Wire for [T; N] {
    const MIN_BYTES: usize = N * T::MIN_BYTES;
    fn write(&self, w: &mut Writer) -> io::Result<()> {
        self.iter().try_for_each(|item| item.write(w))
    }
    fn read(r: &mut Reader) -> Result<Self, SimError> {
        let items = (0..N).map(|_| T::read(r)).collect::<Result<Vec<_>, _>>()?;
        Ok(items
            .try_into()
            .unwrap_or_else(|_| unreachable!("N items were read")))
    }
}
wire_struct!(MetalYears {
    preempted: BTreeMap<usize,[i64;2]>,
    baseline: Vec<NationMetals>,
    published: MetalsView,
    supply: Vec<ContinentCoinage>
});

wire_struct!(MetalsView {
    nations: Vec<NationMetals>,
    continents: Vec<ContinentMetals>,
    treasure: Vec<TreasureTotal>,
    world: Vec<WorldMetal>,
});

wire_struct!(NationMetals {
    nation: i32,
    continent: i32,
    rights: [i32; 2],
    quota: [i64; 2],
    dug: [i64; 2],
    dug_fine: [i64; 2],
    preempted: [i64; 2],
    released: [i64; 2],
    bought: [i64; 2],
    melted: [i64; 2],
    sold: [i64; 2],
    struck: [i64; 2],
    opening: [i64; 2],
    bullion: [i64; 2],
    offered: [i64; 2],
    carry: [i64; 2],
    bullion_target: i64,
    spent_on_metal: i64,
    minted_coins: i64,
    mint_gain: i64,
});

wire_struct!(ContinentMetals {
    continent: i32,
    price_sum: [i64; 2],
    price_weeks: [i32; 2],
    par: [i64; 2],
    brought_in: [i64; 2],
    taken_out: [i64; 2],
});

wire_struct!(TreasureTotal {
    nation: i32,
    holder_kind: u8,
    metal: u8,
    units: i64,
    fine: i64,
    wealth: i64,
});

wire_struct!(WorldMetal {
    metal: u8,
    start: i64,
    outside_coins: i64,
    dug: i64,
    made: i64,
    working_loss: i64,
    melt_loss: i64,
    other_out: i64,
    struck: i64,
});

wire_struct!(ContinentCoinage {
    continent: i32,
    path_target: i64,
    coin_supply: i64,
    gap: i64,
    issued: Vec<IssuedRow>,
});

wire_struct!(IssuedRow {
    issuer: i32,
    fineness: i32,
    coins: i64,
});
