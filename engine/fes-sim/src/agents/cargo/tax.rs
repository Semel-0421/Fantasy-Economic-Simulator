//! Company-tax access to lot bases and title transfer at final company closure.
use super::CargoTable;
use crate::agents::AgentTable;
use crate::economy::markets::InventoryBasis;
use crate::probe::Counter;
use crate::stats::Account;
use crate::type_map::IntMap;
use crate::world::{EditLog, SettlementEdits};
use crate::SimContext;
use std::sync::OnceLock;

/// A lot by its holder and good row and its position there.
type LotPlace = ((i32, i32), usize);
pub(super) type BasisLog = EditLog<LotPlace, InventoryBasis>;

const HOLDER_ID_MASK: i32 = (1 << 28) - 1;

/// The owner of a holder's untitled goods: a warehouse's facility or a merchant row.
fn implicit_owner(holder: i32) -> Option<Account> {
    match holder >> 28 {
        1 => Some(Account::Facility(holder & HOLDER_ID_MASK)),
        2 => Some(Account::Merchant(holder & HOLDER_ID_MASK)),
        _ => None,
    }
}

fn index_lot(
    index: &mut IntMap<i32, CompanyStock>,
    key: (i32, i32),
    position: usize,
    lot: &super::CargoLot,
    destinations: &[i32],
) {
    let Some(Account::Group(group)) = lot.title() else {
        return;
    };
    let stock = index.entry(group).or_default();
    stock.places.push((key, position));
    stock.encumbered |= lot.contract_id().is_some()
        || matches!(
            implicit_owner(key.0),
            Some(Account::Merchant(row))
                if destinations.get(row as usize).is_some_and(|&at| at >= 0)
        );
}

#[derive(Default)]
struct CompanyStock {
    places: Vec<LotPlace>,
    encumbered: bool,
}

type ExitStock = OnceLock<IntMap<i32, CompanyStock>>;

impl CargoTable {
    /// Index the sorted actions after mandatory custody returns. Basis edits leave
    /// the index intact and title transfers remove the departing group's entry.
    /// Drop the index before moving lots or changing contracts or destinations.
    pub(crate) fn with_exit_stock<R>(
        ctx: &mut SimContext,
        exits: impl FnOnce(&mut SimContext) -> R,
    ) -> R {
        ctx.services.add(ExitStock::new()).expect("one exit pass");
        let result = exits(ctx);
        ctx.services.remove::<ExitStock>();
        result
    }

    /// Rebuild lazily on the next lookup, if an exit pass is active.
    pub(crate) fn drop_exit_stock(ctx: &mut SimContext) {
        if let Some(pass) = ctx.services.try_get_mut::<ExitStock>() {
            pass.take();
        }
    }

    fn exit_stock(&self, destinations: &[i32]) -> IntMap<i32, CompanyStock> {
        let mut index = IntMap::<i32, CompanyStock>::default();
        for (&key, lots) in &self.basis.0 {
            for (position, lot) in lots.iter().enumerate() {
                index_lot(&mut index, key, position, lot, destinations);
            }
        }
        index
    }

    pub(crate) fn company_stock_encumbered(ctx: &SimContext, company: i32) -> bool {
        let cargo = ctx.world.get::<Self>();
        let destinations = &ctx.world.get::<AgentTable>().destination;
        let probe = ctx.world.probe();
        let Some(pass) = ctx.services.try_get::<ExitStock>() else {
            probe.count(Counter::ExitStockScan, 1);
            return cargo.scan_encumbered(company, destinations);
        };
        let index = pass.get_or_init(|| {
            probe.count(Counter::ExitStockBuild, 1);
            probe.time("closing/cargo_index", || cargo.exit_stock(destinations))
        });
        probe.count(Counter::ExitStockLookup, 1);
        let found = index.get(&company).is_some_and(|stock| stock.encumbered);
        #[cfg(feature = "testing")]
        assert_eq!(found, cargo.scan_encumbered(company, destinations));
        found
    }

    #[cfg(feature = "testing")]
    fn titled_places(&self, seller: Account) -> impl Iterator<Item = LotPlace> + '_ {
        self.basis.0.iter().flat_map(move |(&key, lots)| {
            lots.iter()
                .enumerate()
                .filter_map(move |(i, lot)| (lot.title() == Some(seller)).then_some((key, i)))
        })
    }

    fn scan_encumbered(&self, company: i32, destinations: &[i32]) -> bool {
        let seller = Account::Group(company);
        self.basis.0.iter().any(|(&(holder, _), lots)| {
            let travelling = matches!(
                implicit_owner(holder),
                Some(Account::Merchant(row))
                    if destinations.get(row as usize).is_some_and(|&at| at >= 0)
            );
            lots.iter().any(|lot| {
                lot.title() == Some(seller) && (travelling || lot.contract_id().is_some())
            })
        })
    }

    /// Keep stock at its current holder, with the same lot order and acquisition basis.
    pub(crate) fn transfer_company_stock(
        ctx: &mut SimContext,
        company: i32,
        row: i32,
        implicit_currency: Option<i32>,
    ) {
        let seller = Account::Group(company);
        let recipient = Account::Merchant(row);
        let transfer = |lot: &mut super::CargoLot| {
            assert!(lot.contract_id().is_none());
            lot.title = Some((recipient, None));
            if lot.basis.is_some() {
                lot.basis_currency = lot.basis_currency.or(implicit_currency);
            }
        };
        let cargo = ctx.world.get_mut::<Self>();
        if let Some(index) = ctx
            .services
            .try_get_mut::<ExitStock>()
            .and_then(OnceLock::get_mut)
        {
            // A transfer removes every place of this group and adds no group title.
            let stock = index.remove(&company).unwrap_or_default();
            #[cfg(feature = "testing")]
            assert!(cargo.titled_places(seller).eq(stock.places.iter().copied()));
            for (key, position) in stock.places {
                transfer(&mut cargo.basis.0.get_mut(&key).expect("indexed cargo")[position]);
            }
        } else {
            for lot in cargo
                .basis
                .0
                .values_mut()
                .flatten()
                .filter(|lot| lot.title() == Some(seller))
            {
                transfer(lot);
            }
        }
    }

    /// Takes the stock in the company's name off its holders: holder, good and lot.
    pub(crate) fn take_company_stock(
        ctx: &mut SimContext,
        company: i32,
    ) -> Vec<(i32, i32, super::CargoLot)> {
        let of_company = |lot: &super::CargoLot| lot.title() == Some(Account::Group(company));
        let cargo = ctx.world.get::<Self>();
        let held = cargo.basis.0.iter().map(|(&key, lots)| {
            let lots = lots.iter().filter(|lot| of_company(lot));
            (key, lots.map(|lot| lot.units).sum::<i32>())
        });
        let held: Vec<_> = held.filter(|&(_, units)| units > 0).collect();
        if held.is_empty() {
            return vec![];
        }
        Self::drop_exit_stock(ctx);
        let cargo = ctx.world.get_mut::<Self>();
        let mut taken = vec![];
        for ((holder, good), units) in held {
            let lots = cargo.basis.take_where((holder, good), units, of_company);
            cargo.change_quantity(holder, good, -units);
            taken.extend(
                lots.into_iter()
                    .map(|lot| (holder, good, lot.without_title())),
            );
        }
        taken
    }

    /// The `(good, lot)` pairs `keep` accepts, in `basis_lots` order, read from the lot lists and
    /// the rows of `own_holder` without looking up every row's lots. `keep` must reject a lot
    /// without title at any holder but `own_holder` (whose implicit stock it may accept).
    pub(crate) fn lots_where(
        &self,
        own_holder: Option<i32>,
        keep: impl Fn(i32, &super::CargoLot) -> bool,
    ) -> Vec<(i32, super::CargoLot)> {
        // (row, position in the row's lots, good, lot); a list without a row is not stock.
        let mut found = Vec::new();
        self.collect_listed_lots(&keep, &mut found);
        self.collect_implicit_lots(own_holder, &keep, &mut found);
        found.sort_unstable_by_key(|&(row, position, ..)| (row, position));
        found
            .into_iter()
            .map(|(_, _, good, lot)| (good, lot))
            .collect()
    }

    fn collect_listed_lots(
        &self,
        keep: &impl Fn(i32, &super::CargoLot) -> bool,
        found: &mut Vec<(usize, usize, i32, super::CargoLot)>,
    ) {
        for (&(holder, good), lots) in &self.basis.0 {
            // The row is looked up only once a lot is kept: most entries keep none.
            let mut row = None;
            found.extend(
                lots.iter()
                    .enumerate()
                    .filter(|(_, lot)| keep(holder, lot))
                    .filter_map(|(position, lot)| {
                        let row = *row.get_or_insert_with(|| self.index.row(holder, good));
                        row.map(|row| (row, position, good, *lot))
                    }),
            );
        }
    }

    fn collect_implicit_lots(
        &self,
        own_holder: Option<i32>,
        keep: &impl Fn(i32, &super::CargoLot) -> bool,
        found: &mut Vec<(usize, usize, i32, super::CargoLot)>,
    ) {
        for &row in own_holder.map_or(&[][..], |holder| self.index.rows_of(holder)) {
            let row = row as usize;
            let (holder, good, units) = (self.holder[row], self.good[row], self.quantity[row]);
            if units <= 0 || self.basis.0.contains_key(&(holder, good)) {
                continue;
            }
            let lot = super::CargoLot::new(units, None);
            if keep(holder, &lot) {
                found.push((row, 0, good, lot));
            }
        }
    }

    /// Whether a lot of a legal owner `owns` accepts has a recorded basis.
    pub(crate) fn holds_basis(&self, owns: impl Fn(Account) -> bool) -> bool {
        self.basis.0.iter().any(|(&(holder, _), lots)| {
            lots.iter()
                .any(|lot| lot.basis.is_some() && legal_owner(holder, lot).is_some_and(&owns))
        })
    }

    /// Visit every recorded lot basis with its legal owner and basis currency.
    pub(crate) fn for_each_basis(
        &mut self,
        mut visit: impl FnMut(Account, Option<i32>, &mut InventoryBasis),
    ) {
        let log = &mut self.basis_log;
        for (&key, lots) in &mut self.basis.0 {
            for (position, lot) in lots.iter_mut().enumerate() {
                visit_lot_basis(log, key, position, lot, &mut visit);
            }
        }
    }
}

fn visit_lot_basis(
    log: &mut BasisLog,
    key: (i32, i32),
    position: usize,
    lot: &mut super::CargoLot,
    visit: &mut impl FnMut(Account, Option<i32>, &mut InventoryBasis),
) {
    let owner = legal_owner(key.0, lot);
    if let (Some(owner), Some(basis)) = (owner, &mut lot.basis) {
        let currency = lot.basis_currency;
        log.edit((key, position), basis, |basis| {
            visit(owner, currency, basis)
        });
    }
}

fn legal_owner(holder: i32, lot: &super::CargoLot) -> Option<Account> {
    let titled = lot.title.map(|(owner, _)| owner);
    titled.or_else(|| implicit_owner(holder))
}

impl SettlementEdits for CargoTable {
    type Place = LotPlace;
    type Value = InventoryBasis;

    fn edit_log(&self) -> &BasisLog {
        &self.basis_log
    }

    fn edit_log_mut(&mut self) -> &mut BasisLog {
        &mut self.basis_log
    }

    fn edited_mut(&mut self, (row, position): LotPlace) -> &mut InventoryBasis {
        let lot = &mut self.basis.0.get_mut(&row).expect("a row with lots")[position];
        lot.basis.as_mut().expect("a lot with a basis")
    }
}
