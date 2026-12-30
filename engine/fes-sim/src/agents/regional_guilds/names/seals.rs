//! The seals in every store of the world: which are of a name in force, and how those of a lost one
//! come off, so that its goods are ordinary ones again.
use super::super::books::GuildBooks;
use crate::agents::cargo::CargoTable;
use crate::agents::facilities::FacilityTable;
use crate::agents::input_store::InputStore;
use crate::agents::receipts::ReceiptBook;
use crate::agents::requests::RequestBoard;
use crate::agents::ContractTable;
use crate::economy::markets::LotMark;
use crate::economy::MarketStore;
use crate::world::WorldState;
use fes_core::GoodId;

type Seals<'a> = Box<dyn Iterator<Item = (i32, LotMark)> + 'a>;

/// Every seal on goods, with the good.
fn all(world: &WorldState) -> Vec<Seals<'_>> {
    let mut stores: Vec<Seals> = Vec::new();
    if let Some(markets) = world.try_get::<MarketStore>() {
        stores.push(Box::new(markets.seals()));
    }
    if let Some(cargo) = world.try_get::<CargoTable>() {
        stores.push(Box::new(cargo.seals()));
    }
    if let Some(store) = world.try_get::<InputStore>() {
        stores.push(Box::new(store.seals()));
    }
    if let Some(board) = world.try_get::<RequestBoard>() {
        stores.push(Box::new(board.seals()));
    }
    if let Some(contracts) = world.try_get::<ContractTable>() {
        stores.push(Box::new(contracts.exits.estates.seals()));
    }
    if let Some(receipts) = world.try_get::<ReceiptBook>() {
        stores.push(Box::new(receipts.seals()));
    }
    if let Some(books) = world.try_get::<GuildBooks>() {
        stores.push(Box::new(
            books.aboard.iter().map(|goods| (goods.good, goods.mark())),
        ));
    }
    stores
}

/// Takes the seals of the names off that `lost` tells. Receipts of closed purchases keep them: they
/// say what was bought.
pub(super) fn unseal(world: &mut WorldState, lost: impl Fn(u16) -> bool + Copy) {
    world.get_mut::<MarketStore>().unseal(lost);
    world.get_mut::<CargoTable>().unseal(lost);
    if let Some(store) = world.try_get_mut::<InputStore>() {
        store.unseal(lost);
    }
    if let Some(board) = world.try_get_mut::<RequestBoard>() {
        board.unseal(lost);
    }
    if let Some(contracts) = world.try_get_mut::<ContractTable>() {
        contracts.exits.estates.unseal(lost);
    }
    let books = world.get_mut::<GuildBooks>();
    books.aboard.retain(|goods| !lost(goods.name));
}

/// Whether each saved seal is of a name in force, on the good of that name and by a workshop.
pub(crate) fn seals_are_sound(world: &WorldState) -> bool {
    let names = world
        .try_get::<GuildBooks>()
        .map_or(&[][..], |books| &books.names);
    let makers = world
        .try_get::<FacilityTable>()
        .map_or(0, FacilityTable::count);
    let is_sound = |(good, mark): (i32, LotMark)| {
        let name = names.get(usize::from(mark.name));
        name.is_some_and(|name| name.is_held() && name.good == GoodId(good).base_index())
            && (mark.maker as usize) < makers
    };
    all(world).into_iter().flatten().all(is_sound)
}
