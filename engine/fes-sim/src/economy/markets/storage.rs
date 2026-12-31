//! Storage liability accrues at weekly boundaries and is reduced only by collected coins or write-off.

use super::commissions::PERMILLE;
use super::lots::{decode_owner, is_sovereign, owner_key, ShelfCustody};
use super::MarketStore;
use crate::agents::{ContractTable, GroupTable};
use crate::clock::SimClock;
use crate::error::SimError;
use crate::stats::{Account, Accrual, TransferKind};
use crate::world::WorldState;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StorageBalance {
    operator: i32,
    scaled: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StorageKey {
    pub(crate) market: i32,
    owner: Account,
    pub(crate) payer: Account,
    agency: Option<i32>,
}

impl StorageKey {
    fn for_lot(market: i32, owner: Account, custody: Option<ShelfCustody>) -> Self {
        Self {
            market,
            owner,
            payer: custody.map_or(owner, |agency| agency.custodian),
            agency: custody.map(|agency| agency.contract),
        }
    }

    fn valid_custody(self, contracts: Option<&ContractTable>) -> bool {
        self.agency.is_none_or(|id| {
            contracts
                .and_then(|c| c.intermediation.agencies.get(&id))
                .is_some_and(|terms| {
                    (terms.consignor, terms.custodian, terms.destination)
                        == (self.owner, self.payer, self.market)
                })
        })
    }

    fn read(r: &mut DotNetReader, version: i32) -> Result<Self, IoError> {
        let market = r.read_i32()?;
        let owner = decode_owner(r.read_u8()?, r.read_i32()?)?;
        let agency = if version >= 12 { r.read_i32()? } else { -1 };
        if agency < -1 {
            return Err(IoError::InvalidLength);
        }
        if agency == -1 {
            return Ok(Self::for_lot(market, owner, None));
        }
        let custodian = decode_owner(r.read_u8()?, r.read_i32()?)?;
        if custodian == owner {
            return Err(IoError::InvalidLength);
        }
        Ok(Self::for_lot(
            market,
            owner,
            Some(ShelfCustody {
                contract: agency,
                custodian,
            }),
        ))
    }

    fn write_custody(self, w: &mut DotNetWriter<Vec<u8>>, version: i32) {
        if version < 12 {
            return;
        }
        w.write_i32(self.agency.unwrap_or(-1)).unwrap();
        if self.agency.is_some() {
            let (tag, id) = owner_key(self.payer).expect("a valid custodian");
            w.write_u8(tag).unwrap();
            w.write_i32(id).unwrap();
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct StorageBook {
    last_turn: Option<i32>,
    balances: BTreeMap<StorageKey, StorageBalance>,
}

#[cfg(feature = "probe")]
impl StorageBook {
    pub(super) fn census(&self, census: &mut crate::probe::census::Census) {
        census.count("markets.storage_balances", self.balances.len());
    }
}

impl MarketStore {
    pub(crate) fn storage_enabled(&self) -> bool {
        self.storage_permille_per_week > 0
    }

    pub(crate) fn has_storage_charges(&self) -> bool {
        self.storage_enabled() || !self.storage.balances.is_empty()
    }

    /// All actions in a turn share its week number. Only goods still held at the end of the
    /// turn spend a full week in storage; removing goods during the week leaves prior debt intact.
    pub(crate) fn assess_storage_week(
        &mut self,
        turn: i32,
        operator_at: impl Fn(i32, Account) -> Option<Account>,
    ) -> Result<Vec<(i32, Account, i64)>, SimError> {
        if !self.storage_enabled() || self.storage.last_turn.is_some_and(|last| last >= turn) {
            return Ok(Vec::new());
        }
        let mut additions = BTreeMap::new();
        for (cell, lot) in self.titled_lots() {
            let market = self.market_for_cell(cell);
            if is_sovereign(lot.owner) {
                continue;
            }
            let key = StorageKey::for_lot(market, lot.owner, lot.agency);
            let Some(Account::Group(operator)) = operator_at(market, key.payer) else {
                continue;
            };
            if key.payer == Account::Group(operator) || lot.intake_price == 0 {
                continue;
            }
            let charge = i128::from(lot.intake_price)
                * i128::from(lot.units)
                * i128::from(self.storage_permille_per_week);
            let balance = additions.entry(key).or_insert(StorageBalance {
                operator,
                scaled: 0,
            });
            balance.scaled += charge;
        }

        let mut accrued = Vec::new();
        for (&key, balance) in &mut additions {
            let previous = self.storage.balances.get(&key);
            if previous.is_some_and(|previous| previous.operator != balance.operator) {
                return Err(SimError::Invalid("Storage creditor changed.".into()));
            }
            let old = previous.map_or(0, |previous| previous.scaled);
            balance.scaled += old;
            let whole = i64::try_from(balance.scaled / PERMILLE).map_err(|_| {
                SimError::Invalid("Storage liability exceeds the coin range.".into())
            })?;
            let added = whole - (old / PERMILLE) as i64;
            if added > 0 {
                accrued.push((key.market, key.payer, added));
            }
        }
        self.storage.balances.extend(additions);
        self.storage.last_turn = Some(turn);
        Ok(accrued)
    }

    /// What the seller owes the market's operator after some weeks.
    #[cfg(test)]
    pub(crate) fn owe_storage(&mut self, cell: usize, seller: Account, operator: i32, coins: i64) {
        let key = StorageKey::for_lot(self.market_for_cell(cell), seller, None);
        let balance = StorageBalance {
            operator,
            scaled: 0,
        };
        let balance = self.storage.balances.entry(key).or_insert(balance);
        balance.scaled += i128::from(coins) * PERMILLE;
        self.storage.last_turn.get_or_insert(0);
    }

    pub(crate) fn storage_owed(&self, cell: usize, seller: Account) -> i64 {
        self.storage_owed_for(cell, seller, None)
    }

    pub(crate) fn storage_owed_for(
        &self,
        cell: usize,
        seller: Account,
        custody: Option<ShelfCustody>,
    ) -> i64 {
        if self.storage.balances.is_empty() {
            return 0;
        }
        let key = StorageKey::for_lot(self.market_for_cell(cell), seller, custody);
        self.storage
            .balances
            .get(&key)
            .map_or(0, |balance| (balance.scaled / PERMILLE) as i64)
    }

    pub(crate) fn record_storage_payment(&mut self, cell: usize, seller: Account, paid: i64) {
        self.record_storage_payment_for(cell, seller, None, paid);
    }

    pub(crate) fn record_storage_payment_for(
        &mut self,
        cell: usize,
        seller: Account,
        custody: Option<ShelfCustody>,
        paid: i64,
    ) {
        if paid == 0 {
            return;
        }
        let key = StorageKey::for_lot(self.market_for_cell(cell), seller, custody);
        self.pay_storage_balance(key, paid);
    }

    /// Use the original key: an agency may pay for somebody else's goods.
    pub(crate) fn pay_storage_balance(&mut self, key: StorageKey, paid: i64) {
        let balance = self
            .storage
            .balances
            .get_mut(&key)
            .expect("storage balance");
        assert!(paid > 0 && i128::from(paid) * PERMILLE <= balance.scaled);
        balance.scaled -= i128::from(paid) * PERMILLE;
        if balance.scaled == 0 {
            self.storage.balances.remove(&key);
        }
    }

    pub(super) fn has_storage_debt(&self, seller: Account) -> bool {
        self.storage_claims()
            .any(|(_, owner, _, _)| owner == seller)
    }

    pub(crate) fn storage_claims(&self) -> impl Iterator<Item = (i32, Account, Account, i64)> + '_ {
        self.storage_dues()
            .map(|(key, operator, amount)| (key.market, key.payer, operator, amount))
    }

    pub(crate) fn storage_dues(&self) -> impl Iterator<Item = (StorageKey, Account, i64)> + '_ {
        self.storage.balances.iter().filter_map(|(&key, balance)| {
            let amount = (balance.scaled / PERMILLE) as i64;
            (amount > 0).then_some((key, Account::Group(balance.operator), amount))
        })
    }

    /// The agencies whose storage fees are still owed.
    pub(crate) fn agencies_owing_storage(&self) -> impl Iterator<Item = i32> + '_ {
        self.storage.balances.keys().filter_map(|key| key.agency)
    }

    /// Drops what an ended agency owes under a coin: no sale is left to pay it.
    pub(super) fn drop_agency_rests(&mut self, id: i32) {
        let rest = |key: &StorageKey, balance: &StorageBalance| {
            key.agency == Some(id) && balance.scaled < PERMILLE
        };
        self.storage.balances.retain(|key, owed| !rest(key, owed));
    }

    pub(super) fn remove_market_fee_account(&mut self, seller: Account) -> Vec<(i32, i64)> {
        self.close_commission_account(seller);
        let mut debts = Vec::new();
        self.storage.balances.retain(|key, balance| {
            if key.payer != seller {
                return true;
            }
            let debt = (balance.scaled / PERMILLE) as i64;
            if debt > 0 {
                debts.push((balance.operator, debt));
            }
            false
        });
        debts
    }

    /// What `from` owes for its own lots is owed by `to`, which takes them over. Only a lot in an
    /// agency has another payer than its owner (`StorageKey::for_lot`).
    pub(crate) fn move_storage_debts(&mut self, from: Account, to: Account) {
        let balances = &mut self.storage.balances;
        let moved = |key: &StorageKey| (key.owner, key.payer, key.agency) == (from, from, None);
        let keys: Vec<_> = balances.keys().copied().filter(moved).collect();
        for key in keys {
            let owed = balances.remove(&key).expect("a key just read");
            let taken = StorageKey::for_lot(key.market, to, None);
            let balance = balances.entry(taken).or_insert(StorageBalance {
                operator: owed.operator,
                scaled: 0,
            });
            // The first wholesaler of the node: groups keep their index, a wholesaler its kind and
            // node, and a save with another operator is refused.
            assert_eq!(balance.operator, owed.operator, "one operator a market");
            balance.scaled += owed.scaled;
        }
    }

    /// Retire the old seller's account only once its estate is ready for slot reuse.
    pub(crate) fn close_market_fee_account(world: &mut WorldState, seller: Account) {
        let week = world.get::<SimClock>().turn;
        let debts = world.get_mut::<Self>().remove_market_fee_account(seller);
        for (operator, amount) in debts {
            world.journal.accrue(Accrual {
                week,
                payer: Account::Group(operator),
                payee: seller,
                amount,
                kind: TransferKind::WriteOff,
            });
        }
    }

    pub(super) fn validate_storage_owners(
        &self,
        turn: i32,
        groups: Option<&GroupTable>,
        contracts: Option<&ContractTable>,
        owner_currency: impl Fn(Account) -> Option<i32>,
    ) -> Result<(), SimError> {
        if self.storage.last_turn.is_some_and(|last| last > turn) {
            return Err(SimError::Invalid(
                "Storage assessed in a future week.".into(),
            ));
        }
        for (key, balance) in &self.storage.balances {
            let StorageKey {
                market,
                owner,
                payer,
                ..
            } = *key;
            if is_sovereign(owner)
                || is_sovereign(payer)
                || owner_currency(owner).is_none()
                || owner_currency(payer).is_none()
                || !key.valid_custody(contracts)
                || groups.and_then(|groups| groups.market_operator(market))
                    != Some(balance.operator)
            {
                return Err(SimError::Invalid(format!(
                    "Invalid storage counterparties for {owner:?} at market {market}."
                )));
            }
        }
        Ok(())
    }
}

impl StorageBook {
    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>, version: i32) {
        w.write_i32(self.last_turn.unwrap_or(-1)).unwrap();
        w.write_u32(self.balances.len() as u32).unwrap();
        for (key, balance) in &self.balances {
            let (tag, id) = owner_key(key.owner).expect("a real goods owner");
            w.write_i32(key.market).unwrap();
            w.write_u8(tag).unwrap();
            w.write_i32(id).unwrap();
            key.write_custody(w, version);
            w.write_i32(balance.operator).unwrap();
            w.write_u64(balance.scaled as u128 as u64).unwrap();
            w.write_u64((balance.scaled >> 64) as u64).unwrap();
        }
    }

    pub(super) fn read(
        r: &mut DotNetReader,
        markets: &MarketStore,
        version: i32,
    ) -> Result<Self, IoError> {
        let turn = r.read_i32()?;
        let count = r.read_u32()? as usize;
        if turn < -1 || count > r.remaining() / 29 || (count > 0 && turn == -1) {
            return Err(IoError::InvalidLength);
        }
        let mut balances = BTreeMap::new();
        for _ in 0..count {
            let key = StorageKey::read(r, version)?;
            let operator = r.read_i32()?;
            let low = i128::from(r.read_u64()?);
            let scaled = (i128::from(r.read_u64()?) << 64) | low;
            if markets
                .market_cell_count
                .get(key.market as usize)
                .is_none_or(|&n| n <= 0)
                || operator < 0
                || key.payer == Account::Group(operator)
                || scaled <= 0
                || scaled / PERMILLE > i128::from(i64::MAX)
                || balances
                    .insert(key, StorageBalance { operator, scaled })
                    .is_some()
            {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(Self {
            last_turn: (turn >= 0).then_some(turn),
            balances,
        })
    }
}

impl StorageKey {
    fn row_accounts(&self) -> [Account; 2] {
        let Self {
            market: _,
            owner,
            payer,
            agency: _,
        } = self;
        [*owner, *payer]
    }
}

impl StorageBook {
    pub(super) fn storage_row_accounts(&self) -> impl Iterator<Item = Account> + '_ {
        let Self {
            last_turn: _,
            balances,
        } = self;
        balances.keys().flat_map(StorageKey::row_accounts)
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn dump_row_accounts(&self, account: Account, dump: &mut String) {
        use std::fmt::Write;

        for (key, balance) in &self.balances {
            if key.row_accounts().contains(&account) {
                writeln!(dump, "storage {key:?}: {balance:?}").unwrap();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::MarketStore;
    use super::{ShelfCustody, StorageBalance, StorageKey, PERMILLE};
    use crate::stats::Account;
    use crate::world::Component;
    use fes_core::io::{DotNetReader, DotNetWriter};

    fn reloaded(market: &MarketStore) -> MarketStore {
        let mut writer = DotNetWriter::new(Vec::new());
        market.write(&mut writer);
        let mut loaded = MarketStore::new(1, 1, 1);
        loaded.market_cell_count[0] = 1;
        loaded.storage_permille_per_week = 1;
        loaded
            .read(
                &mut DotNetReader::new(&writer.into_inner()),
                market.version(),
            )
            .unwrap();
        loaded
    }

    fn assert_unpaid_storage_survives_reload(
        loaded: &mut MarketStore,
        seller: Account,
        operator: Account,
    ) {
        let appointed = |_, _| Some(operator);
        assert!(loaded.has_storage_debt(seller));
        loaded.storage_permille_per_week = 0;
        assert_eq!(loaded.storage_owed(0, seller), 1);
        assert_eq!(
            loaded.storage_claims().collect::<Vec<_>>(),
            [(0, seller, operator, 1)]
        );
        loaded.record_storage_payment(0, seller, 1);
        assert_eq!(loaded.storage_owed(0, seller), 0);
        loaded.storage_permille_per_week = 1;
        assert!(loaded.consign_owned(0, seller, 1));
        assert_eq!(
            loaded.assess_storage_week(1, appointed).unwrap(),
            [(0, seller, 1)]
        );
        assert_eq!(loaded.storage_owed(0, seller), 1);
    }

    #[test]
    fn storage_accrues_at_week_boundary_and_preserves_unpaid_balance() {
        let seller = Account::Facility(1);
        let operator = Account::Group(1);
        let appointed = |_, _| Some(operator);
        let mut market = MarketStore::new(1, 1, 1);
        market.market_cell_count[0] = 1;
        market.price[0] = 500;
        market.storage_permille_per_week = 1;
        assert!(market.consign_owned(0, seller, 5));
        assert!(market.consign_owned(0, operator, 10));
        assert_eq!(market.withdraw_owned(0, seller, 2), 2);
        assert_eq!(market.storage_owed(0, seller), 0);
        assert_eq!(
            market.assess_storage_week(0, appointed).unwrap(),
            [(0, seller, 1)]
        );
        assert_eq!(market.storage_owed(0, operator), 0);
        assert!(market.assess_storage_week(0, appointed).unwrap().is_empty());
        assert_eq!(market.withdraw_owned(0, seller, 3), 3);

        let mut loaded = reloaded(&market);
        assert_unpaid_storage_survives_reload(&mut loaded, seller, operator);
    }

    #[test]
    fn the_fees_of_own_lots_move_and_those_of_an_agency_stay() {
        let [from, to, custodian] = [1, 2, 3].map(Account::Merchant);
        let agency = ShelfCustody {
            contract: 5,
            custodian,
        };
        let mut market = MarketStore::new(2, 1, 1);
        let keys = [
            StorageKey::for_lot(0, from, None),
            StorageKey::for_lot(1, from, None),
            StorageKey::for_lot(0, from, Some(agency)),
            StorageKey::for_lot(0, to, None),
        ];
        for (at, key) in keys.into_iter().enumerate() {
            assert_eq!(key.payer == key.owner, key.agency.is_none());
            let balance = StorageBalance {
                operator: 7 + key.market,
                scaled: 600 + at as i128,
            };
            market.storage.balances.insert(key, balance);
        }
        assert!(market.agencies_owing_storage().eq([agency.contract]));
        market.move_storage_debts(from, to);
        let left: Vec<_> = market.storage.balances.iter().collect();
        let left: Vec<_> = left
            .iter()
            .map(|(k, b)| (**k, b.operator, b.scaled))
            .collect();
        let abroad = StorageKey::for_lot(1, to, None);
        assert_eq!(
            left,
            [(keys[2], 7, 602), (keys[3], 7, 1203), (abroad, 8, 601)]
        );
    }

    /// Nothing accrues or is sold for an ended agency any more: a rest under a coin can never be
    /// paid, while whole coins stay a debt of the custodian.
    #[test]
    fn an_ended_agency_leaves_no_rest_under_a_coin() {
        let [owner, custodian] = [1, 2].map(Account::Merchant);
        let agency = |contract| ShelfCustody {
            contract,
            custodian,
        };
        let mut market = MarketStore::new(1, 1, 1);
        for (contract, scaled) in [(5, PERMILLE - 1), (6, PERMILLE), (7, 1)] {
            let key = StorageKey::for_lot(0, owner, Some(agency(contract)));
            let balance = StorageBalance {
                operator: 7,
                scaled,
            };
            market.storage.balances.insert(key, balance);
        }
        for ended in [5, 6] {
            assert_eq!(market.release_agency(0, ended), 0);
        }
        assert!(market.agencies_owing_storage().eq([6, 7]));
        assert_eq!(market.storage_owed_for(0, owner, Some(agency(6))), 1);
    }

    #[test]
    fn storage_refuses_sovereign_rows() {
        let noble = Account::Noble(0);
        let mut market = MarketStore::new(1, 1, 1);
        let mut groups = crate::agents::GroupTable::default();
        let operator = groups.add_wholesaler(0);
        let balance = StorageBalance {
            operator,
            scaled: 1,
        };
        let ordinary = super::StorageKey {
            market: 0,
            owner: Account::Merchant(1),
            payer: Account::Merchant(1),
            agency: None,
        };
        market.storage.balances.insert(ordinary, balance);
        assert!(market
            .validate_storage_owners(0, Some(&groups), None, |_| Some(0))
            .is_ok());
        market.storage.balances.clear();
        for (owner, payer) in [
            (noble, noble),
            (Account::Merchant(1), Account::BankReserve(0)),
        ] {
            let key = super::StorageKey {
                market: 0,
                owner,
                payer,
                agency: None,
            };
            market.storage.balances.insert(key, balance);
            assert!(market
                .validate_storage_owners(0, Some(&groups), None, |_| Some(0))
                .is_err());
            market.storage.balances.clear();
        }
    }

    /// Two wholesalers at a node: storage is owed to the first alone.
    #[test]
    fn storage_is_owed_to_the_markets_operator() {
        let mut groups = crate::agents::GroupTable::default();
        let [first, second] = [(); 2].map(|()| groups.add_wholesaler(0));
        let abroad = groups.add_wholesaler(1);
        for (operator, accepted) in [(first, true), (second, false), (abroad, false)] {
            let mut market = MarketStore::new(1, 1, 1);
            let key = super::StorageKey::for_lot(0, Account::Merchant(1), None);
            let balance = StorageBalance {
                operator,
                scaled: 1,
            };
            market.storage.balances.insert(key, balance);
            let checked = market.validate_storage_owners(0, Some(&groups), None, |_| Some(0));
            assert_eq!(checked.is_ok(), accepted, "{operator}");
        }
    }
}
