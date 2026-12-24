use super::{holder_owns, legal_title, CargoBasis, CargoLot, CargoOrigin, CargoTable};
use crate::stats::Account;

impl CargoLot {
    /// Attach the carriage contract and legal owner to a physical lot.
    /// Pass `replacement` for replacement cargo so a repeat raid can be distinguished.
    pub fn with_carriage_title(mut self, owner: Account, contract: i32, replacement: bool) -> Self {
        assert!(legal_title(owner) && contract >= 0);
        self.title = Some((owner, Some(contract)));
        self.replacement = replacement;
        self
    }

    /// The owner's uncommitted title, as `CargoTable::add_titled_lot` gives it without a contract.
    pub(crate) fn with_open_title(mut self, owner: Account) -> Self {
        assert!(legal_title(owner));
        self.title = Some((owner, None));
        self
    }

    /// A newly signed shipment begins at this loading node, retaining the acquisition basis.
    pub(crate) fn with_loading_node(mut self, node: i32) -> Self {
        self.origin = Some(CargoOrigin::Loaded(node));
        self
    }

    pub(crate) fn with_dispatch_node(mut self, node: i32) -> Self {
        self.origin = Some(CargoOrigin::Dispatched(node));
        self
    }

    /// Keep the cargo owner's title and cost after handover.
    pub(crate) fn with_delivery_title(mut self, owner: Account) -> Self {
        assert!(legal_title(owner));
        self.title = Some((owner, None));
        self.replacement = false;
        self.origin = None;
        self
    }

    /// A lot whose owner is kept beside it, off any hold.
    pub(crate) fn without_title(mut self) -> Self {
        self.title = None;
        self.replacement = false;
        self.origin = None;
        self
    }

    /// The legal title if it is explicit. Legacy stock inherits its holder's title.
    pub fn title(self) -> Option<Account> {
        self.title.map(|(owner, _)| owner)
    }

    /// The contract bucket used by carriage and raid allocation.
    pub fn contract_id(self) -> Option<i32> {
        self.title.and_then(|(_, contract)| contract)
    }

    /// A group's or a facility's own goods, carried without a contract.
    pub(crate) fn is_direct_load(&self) -> bool {
        self.contract_id().is_none()
            && matches!(self.title(), Some(Account::Group(_) | Account::Facility(_)))
    }

    /// True on the replacement leg, even when the owner is the same as on the original.
    pub fn is_replacement(self) -> bool {
        self.replacement
    }
}

impl CargoBasis {
    /// Read one physical good row in FIFO order, including implicit stock from older saves.
    pub(crate) fn lots(&self, key: (i32, i32), total: i32) -> impl Iterator<Item = CargoLot> + '_ {
        let lots = self.0.get(&key);
        let implicit = (lots.is_none() && total > 0).then(|| CargoLot::new(total, None));
        lots.into_iter().flatten().copied().chain(implicit)
    }

    /// Remove a bucket's units from a detached job row, keeping the remaining lots in FIFO order.
    pub(crate) fn take_carriage(
        &mut self,
        key: (i32, i32),
        total: &mut i32,
        contract: Option<i32>,
        units: i32,
    ) -> Vec<CargoLot> {
        let available: i32 = self
            .lots(key, *total)
            .filter(|lot| lot.contract_id() == contract)
            .map(|lot| lot.units)
            .sum();
        assert!((0..=available).contains(&units), "carriage cargo quantity");
        let taken = self.take_where(key, units, |lot| lot.contract_id() == contract);
        *total -= units;
        taken
    }
}

impl CargoTable {
    pub(crate) fn take_carriage_leg(
        &mut self,
        holder: i32,
        good: i32,
        contract: i32,
        replacement: bool,
        units: i32,
    ) -> Vec<CargoLot> {
        let lots = self.basis.take_where((holder, good), units, |lot| {
            lot.contract_id() == Some(contract) && lot.is_replacement() == replacement
        });
        assert_eq!(lots.iter().map(|lot| lot.units).sum::<i32>(), units);
        self.change_quantity(holder, good, -units);
        lots
    }

    /// Takes every direct load off the holder, with its good.
    pub(crate) fn take_direct_loads(&mut self, holder: i32) -> Vec<(i32, CargoLot)> {
        let mut loads = Vec::new();
        for (good, total) in self.collect(holder) {
            let lots = self.basis.lots((holder, good), total);
            let units = lots.filter(CargoLot::is_direct_load);
            let units = units.map(|lot| lot.units).sum();
            let taken = self
                .basis
                .take_where((holder, good), units, CargoLot::is_direct_load);
            self.change_quantity(holder, good, -units);
            loads.extend(taken.into_iter().map(|lot| (good, lot)));
        }
        loads
    }

    /// Uncommitted stock titled to this shipper, including stock that inherits the holder's title.
    pub(crate) fn available_title(&self, holder: i32, good: i32, owner: Account) -> i32 {
        self.available_title_lots(holder, good, owner)
            .map(|lot| lot.units)
            .sum()
    }

    pub(crate) fn available_title_lots(
        &self,
        holder: i32,
        good: i32,
        owner: Account,
    ) -> impl Iterator<Item = CargoLot> + '_ {
        self.basis
            .lots((holder, good), self.quantity_of(holder, good))
            .filter(move |lot| available_title(*lot, holder, owner))
    }

    pub(crate) fn take_available_title(
        &mut self,
        holder: i32,
        good: i32,
        owner: Account,
        units: i32,
    ) -> Vec<CargoLot> {
        assert!((0..=self.available_title(holder, good, owner)).contains(&units));
        let taken = self.basis.take_where((holder, good), units, |lot| {
            available_title(*lot, holder, owner)
        });
        self.change_quantity(holder, good, -units);
        taken
    }

    /// Remove units from one contract bucket of a good. `None` selects uncontracted units.
    /// The returned lots retain title, replacement identity and their proportional basis.
    pub fn take_carriage(
        &mut self,
        holder: i32,
        good: i32,
        contract: Option<i32>,
        units: i32,
    ) -> Vec<CargoLot> {
        let mut total = self.quantity_of(holder, good);
        let taken = self
            .basis
            .take_carriage((holder, good), &mut total, contract, units);
        self.change_quantity(holder, good, -units);
        taken
    }
}

fn available_title(lot: CargoLot, holder: i32, owner: Account) -> bool {
    lot.contract_id().is_none()
        && lot
            .title()
            .map_or_else(|| holder_owns(holder, owner), |title| title == owner)
}
