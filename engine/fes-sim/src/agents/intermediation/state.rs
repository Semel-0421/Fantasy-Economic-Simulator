use crate::stats::Account;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

pub(super) type Reader<'a> = DotNetReader<'a>;
pub(super) type Writer = DotNetWriter<Vec<u8>>;

pub(super) trait Wire: Sized {
    fn write(&self, writer: &mut Writer);
    fn read(reader: &mut Reader) -> Result<Self, IoError>;
}

macro_rules! integer {
    ($ty:ty, $read:ident, $write:ident) => {
        impl Wire for $ty {
            fn write(&self, writer: &mut Writer) {
                writer.$write(*self).expect("writing to Vec");
            }

            fn read(reader: &mut Reader) -> Result<Self, IoError> {
                reader.$read()
            }
        }
    };
}

integer!(u8, read_u8, write_u8);
integer!(i32, read_i32, write_i32);
integer!(i64, read_i64, write_i64);
integer!(u64, read_u64, write_u64);

impl Wire for (i32, i32) {
    fn write(&self, writer: &mut Writer) {
        self.0.write(writer);
        self.1.write(writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        Ok((i32::read(reader)?, i32::read(reader)?))
    }
}

impl Wire for bool {
    fn write(&self, writer: &mut Writer) {
        u8::from(*self).write(writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        match u8::read(reader)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(IoError::InvalidLength),
        }
    }
}

impl Wire for Account {
    fn write(&self, writer: &mut Writer) {
        let (tag, id) = match *self {
            Self::Households(id) => (0u8, id),
            Self::Merchant(id) => (1, id),
            Self::Facility(id) => (2, id),
            Self::Group(id) => (3, id),
            Self::Venture(id) => (4, id),
            Self::Noble(id) => (5, id),
            Self::Player(id) => (6, id),
            Self::Float(id) => (7, id),
            Self::BankReserve(id) => (8, id),
            Self::InternationalReserve(id) => (9, id),
            Self::RequestEscrow(id) => (10, id),
            Self::Genesis => (11, 0),
            Self::ContractEscrow(id) => (12, id),
        };
        tag.write(writer);
        id.write(writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        let tag = u8::read(reader)?;
        let id = i32::read(reader)?;
        Ok(match tag {
            0 => Self::Households(id),
            1 => Self::Merchant(id),
            2 => Self::Facility(id),
            3 => Self::Group(id),
            4 => Self::Venture(id),
            5 => Self::Noble(id),
            6 => Self::Player(id),
            7 => Self::Float(id),
            8 => Self::BankReserve(id),
            9 => Self::InternationalReserve(id),
            10 => Self::RequestEscrow(id),
            11 if id == 0 => Self::Genesis,
            12 => Self::ContractEscrow(id),
            _ => return Err(IoError::InvalidLength),
        })
    }
}

impl<T: Wire> Wire for Option<T> {
    fn write(&self, writer: &mut Writer) {
        self.is_some().write(writer);
        if let Some(value) = self {
            value.write(writer);
        }
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        bool::read(reader)?.then(|| T::read(reader)).transpose()
    }
}

pub(crate) fn read_count(reader: &mut Reader) -> Result<usize, IoError> {
    let count = usize::try_from(reader.read_i32()?).map_err(|_| IoError::InvalidLength)?;
    if count > reader.remaining() {
        return Err(IoError::UnexpectedEof);
    }
    Ok(count)
}

impl<T: Wire> Wire for Vec<T> {
    fn write(&self, writer: &mut Writer) {
        i32::try_from(self.len())
            .expect("saved obligations count")
            .write(writer);
        for item in self {
            item.write(writer);
        }
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        (0..read_count(reader)?).map(|_| T::read(reader)).collect()
    }
}

impl<K: Wire + Ord, V: Wire> Wire for BTreeMap<K, V> {
    fn write(&self, writer: &mut Writer) {
        i32::try_from(self.len())
            .expect("saved obligations count")
            .write(writer);
        for (key, value) in self {
            key.write(writer);
            value.write(writer);
        }
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        let mut map = Self::new();
        for _ in 0..read_count(reader)? {
            let key = K::read(reader)?;
            if map.insert(key, V::read(reader)?).is_some() {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(map)
    }
}

macro_rules! saved_record {
    ($(#[$meta:meta])* $name:ident { $($field:ident : $ty:ty),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name {
            $(pub $field: $ty,)+
        }

        impl Wire for $name {
            fn write(&self, writer: &mut Writer) {
                $(self.$field.write(writer);)+
            }

            fn read(reader: &mut Reader) -> Result<Self, IoError> {
                Ok(Self { $($field: <$ty>::read(reader)?,)+ })
            }
        }
    };
}

macro_rules! saved_enum {
    ($name:ident { $($tag:literal => $variant:ident),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($variant,)+ }

        impl Wire for $name {
            fn write(&self, writer: &mut Writer) {
                let tag: u8 = match self { $(Self::$variant => $tag,)+ };
                tag.write(writer);
            }

            fn read(reader: &mut Reader) -> Result<Self, IoError> {
                match u8::read(reader)? {
                    $($tag => Ok(Self::$variant),)+
                    _ => Err(IoError::InvalidLength),
                }
            }
        }
    };
}

pub(super) use {saved_enum, saved_record};

saved_enum!(DebtKind {
    0 => Wage, 1 => Toll, 2 => Tax, 3 => SpinOff, 4 => AdvanceRefund,
    5 => Shipper, 6 => Consignor, 7 => TaxRefund,
    8 => EmployerUpkeep, 9 => EmployerRouteFee, 10 => SeveranceTax,
});
saved_record!(Debt {
    debtor: Account,
    creditor: Account,
    currency: i32,
    kind: DebtKind,
    accrual_turn: i32,
    row: Option<i32>,
    outstanding: i64,
});
saved_record!(Employment { employer: i32, pre_hire_group: Option<i32> });

saved_record!(
    /// V06/V53 arrears history and the latched obligation to release a row.
    Dismissal {
        employer: i32,
        weeks: i32,
        last_week: i32,
        reserve_only_weeks: i32,
        trigger: Option<i32>,
        pending: bool,
    }
);

impl Dismissal {
    pub(crate) fn write_all(values: &BTreeMap<i32, Self>, writer: &mut Writer) {
        values.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<BTreeMap<i32, Self>, IoError> {
        let values = BTreeMap::<i32, Self>::read(reader)?;
        if values.is_empty()
            || values.iter().any(|(&row, value)| {
                row < 0
                    || value.employer < 0
                    || value.last_week < 0
                    || value.weeks < 0
                    || !(0..=value.weeks).contains(&value.reserve_only_weeks)
                    || value
                        .trigger
                        .is_some_and(|turn| !(0..=value.last_week).contains(&turn))
                    || (value.trigger.is_none() && (value.pending || value.weeks == 0))
            })
        {
            return Err(IoError::InvalidLength);
        }
        Ok(values)
    }
}

saved_record!(MembershipChange {
    turn: i32,
    previous_group: i32
});
saved_enum!(TaxRegime { 0 => Annual, 1 => Quarterly });
saved_record!(GroupMetadata {
    headquarters: i32,
    tax_regime: TaxRegime,
    regime_effective_quarter: i32,
});
saved_record!(Escrow {
    principal: Account,
    currency: i32,
    node: i32,
    balance: i64,
});
saved_enum!(DeliveryTerm { 0 => SupplierCarries, 1 => BuyerCarries });
saved_record!(TitleEvent {
    turn: i32,
    lot: i32,
    owner: Account,
    units: i32
});
saved_record!(Settlement {
    turn: i32,
    currency: i32,
    units: i32,
    payment: i64,
    refund: i64,
    damages: i64,
    penalty: i64,
});
saved_record!(SupplyDispatch {
    shipment: i32,
    dispatch_turn: i32,
    units: i32
});
saved_record!(
    #[derive(Default)]
    SupplyTerms {
        pending_legacy_close: bool,
        term: Option<DeliveryTerm>,
        shipper: Option<Account>,
        linked_shipment: Option<i32>,
        title_events: Vec<TitleEvent>,
        settled_units: i32,
        advance_applied: i64,
        settlements: Vec<Settlement>,
        dispatch_schedule: Vec<SupplyDispatch>,
        in_transit_units: i32,
        unoffered_units: i32,
        offered_unsent_units: i32,
        closed_turn: Option<i32>,
    }
);
saved_enum!(LossCause { 0 => Raid, 1 => Spoilage, 2 => Late });
saved_record!(Loss {
    cause: LossCause,
    units: i32
});
saved_enum!(SettlementStatus { 0 => Open, 1 => Replacement, 2 => Closed });
saved_record!(
    #[derive(Default)]
    RiskTerms {
        allowance_permille: i32,
        replacement_weeks: i32,
        weekly_penalty_permille: i32,
        agency_penalty_permille: i32,
        deadline_margin: i32,
        agency_weeks: i32,
    }
);
saved_record!(Replacement {
    cause: LossCause,
    buyer: Account,
    funder: Account,
    owner: Account,
    ordered_units: i32,
    delivered_units: i32,
    waived_units: i32,
    shipment: Option<i32>,
    freight_deposited: i64,
    freight_paid: i64,
    freight_refunded: i64,
    status: SettlementStatus,
});
saved_record!(CarriageTerms {
    shipper: Account,
    carrier: Account,
    owner: Account,
    custodian: Account,
    lot: i32,
    signed_units: i32,
    delivered_units: i32,
    losses: Vec<Loss>,
    allowance_units: i32,
    deadline_turn: i32,
    replacement_deadline_turn: i32,
    unit_price: i64,
    freight: i64,
    currency: i32,
    risk: RiskTerms,
    replacement: Option<Replacement>,
    penalty: i64,
    status: SettlementStatus,
    settlements: Vec<Settlement>,
    closed_turn: Option<i32>,
});
saved_record!(
    /// The destination price and its conversion into the principal currency at the deadline.
    DeadlineValue {
        unit_price: i64,
        currency: i32,
        to_principal_raw: i64,
    }
);
saved_record!(
    /// One detailed dispatch, keyed by carriage contract ID.
    CarriageAssignment {
        row: i32,
        destination: i32,
        good: i32,
        deadline_value: Option<DeadlineValue>,
        replacement_losses: Vec<Loss>,
    }
);

impl CarriageAssignment {
    pub(crate) fn write_all(rows: &BTreeMap<i32, Self>, writer: &mut Writer) {
        rows.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<BTreeMap<i32, Self>, IoError> {
        BTreeMap::read(reader)
    }
}

/// A receiving store agreed by the shipper. A shelf explicitly authorizes consignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarriageIntake {
    FacilityInput(i32),
    FacilityWarehouse(i32),
    MarketShelf,
}

impl Wire for CarriageIntake {
    fn write(&self, writer: &mut Writer) {
        match *self {
            Self::FacilityInput(id) => {
                0u8.write(writer);
                id.write(writer);
            }
            Self::FacilityWarehouse(id) => {
                1u8.write(writer);
                id.write(writer);
            }
            Self::MarketShelf => 2u8.write(writer),
        }
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        match u8::read(reader)? {
            0 => Ok(Self::FacilityInput(i32::read(reader)?)),
            1 => Ok(Self::FacilityWarehouse(i32::read(reader)?)),
            2 => Ok(Self::MarketShelf),
            _ => Err(IoError::InvalidLength),
        }
    }
}

saved_record!(
    /// An unpaid carriage toll keeps its own dispatch association until cash is paid.
    CarriageTollArrear {
        dispatch: i32,
        debt: Debt,
    }
);

saved_record!(
    /// The signed intake, stable dispatch IDs and cumulative detailed-settlement state.
    CarriageProgress {
        intake: CarriageIntake,
        dispatch: i32,
        replacement_dispatch: i32,
        departed: bool,
        replacement_departed: bool,
        replacement_source: Option<i32>,
        fault_weeks: i32,
        last_step: Option<i32>,
        original_paid: i64,
        original_refunded: i64,
        penalties_paid: i64,
        damages_paid: i64,
        toll_arrears: Vec<CarriageTollArrear>,
    }
);

impl CarriageProgress {
    pub fn new(intake: CarriageIntake, dispatch: i32, replacement_dispatch: i32) -> Self {
        Self {
            intake,
            dispatch,
            replacement_dispatch,
            departed: false,
            replacement_departed: false,
            replacement_source: None,
            fault_weeks: 0,
            last_step: None,
            original_paid: 0,
            original_refunded: 0,
            penalties_paid: 0,
            damages_paid: 0,
            toll_arrears: Vec::new(),
        }
    }

    pub(crate) fn write_all(rows: &BTreeMap<i32, Self>, writer: &mut Writer) {
        rows.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<BTreeMap<i32, Self>, IoError> {
        BTreeMap::read(reader)
    }

    pub(crate) fn write_unpaid_freight(rows: &BTreeMap<i32, i64>, writer: &mut Writer) {
        rows.write(writer);
    }

    pub(crate) fn read_unpaid_freight(reader: &mut Reader) -> Result<BTreeMap<i32, i64>, IoError> {
        BTreeMap::read(reader)
    }
}
saved_record!(Shipment {
    contract: i32,
    lot: i32,
    owner: Account,
    facility_title: Option<i32>,
    agency: Option<i32>,
    carrying_row: i32,
    weight: i64,
    dispatch_turn: i32,
    arrival_turn: i32,
    reserved_capacity: i64,
    units: i32,
    loss_applied: i32,
});

impl Shipment {
    pub(crate) const DIRECT_FACILITY: i32 = -1;

    pub(crate) fn direct_facility(&self) -> Option<i32> {
        self.facility_title
            .filter(|_| self.contract == Self::DIRECT_FACILITY)
    }
}

saved_record!(AggregateCarriage {
    source_holder: i32,
    origin: i32,
    replacement_ready: Option<i32>,
});

impl AggregateCarriage {
    pub(crate) fn write_all(rows: &BTreeMap<i32, Self>, writer: &mut Writer) {
        rows.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<BTreeMap<i32, Self>, IoError> {
        BTreeMap::read(reader)
    }
}
saved_enum!(LoadingState { 0 => Pending, 1 => Loaded, 2 => Unloaded });
saved_record!(AgencySale {
    turn: i32,
    units: i32,
    gross: i64,
    commission: i64
});
saved_record!(AgencyTerms {
    lot: i32,
    agent_row: i32,
    transport_contract: Option<i32>,
    shipment: Option<i32>,
    carrying_row: Option<i32>,
    loading: LoadingState,
    consignor: Account,
    custodian: Account,
    destination: i32,
    eta: i32,
    signed_turn: i32,
    end_turn: i32,
    original_units: i32,
    unit_floor: i64,
    minimum_units: i32,
    minimum_revenue: i64,
    currency: i32,
    commission_permille: i32,
    risk: RiskTerms,
    penalty: i64,
    waived: bool,
    excluded_weeks: Vec<i32>,
    recalls: i32,
    losses: Vec<Loss>,
    cash_compensated_units: i32,
    sales: Vec<AgencySale>,
    commission_balance: i64,
    penalty_balance: i64,
    closed_turn: Option<i32>,
});
saved_record!(AgencyShelf {
    good: i32,
    arrived: Option<i32>,
    returned: i32,
    storage_withheld: i64,
    reimbursement_due: i64,
    reimbursement_paid: i64,
});

impl AgencyShelf {
    pub(crate) fn write_all(rows: &BTreeMap<i32, Self>, writer: &mut Writer) {
        rows.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<BTreeMap<i32, Self>, IoError> {
        BTreeMap::read(reader)
    }
}
saved_record!(
    #[derive(Default)]
    TripWeeks {
        current: i64,
        previous: i64,
        observed: bool
    }
);
saved_record!(OpeningUtilisation {
    numerator: i64,
    denominator: i64
});
saved_record!(LoadAssignment {
    employer: i32,
    load: i32
});

saved_record!(
    /// The versioned extension of the existing contract table.
    #[derive(Default)]
    IntermediationState {
        next_contract_id: i32,
        supply_ids: Vec<i32>,
        supply: BTreeMap<i32, SupplyTerms>,
        groups: BTreeMap<i32, GroupMetadata>,
        employment: BTreeMap<i32, Employment>,
        membership: BTreeMap<i32, Vec<MembershipChange>>,
        debts: Vec<Debt>,
        escrows: BTreeMap<i32, Escrow>,
        carriage: BTreeMap<i32, CarriageTerms>,
        shipments: BTreeMap<i32, Shipment>,
        agencies: BTreeMap<i32, AgencyTerms>,
        row_trip_weeks: BTreeMap<i32, TripWeeks>,
        jurisdiction_compared_trip_weeks: BTreeMap<i32, TripWeeks>,
        opening_utilisation: BTreeMap<i32, OpeningUtilisation>,
        loads: BTreeMap<i32, LoadAssignment>,
        payroll_turn: Option<i32>,
    }
);

impl IntermediationState {
    pub fn allocate_contract_id(&mut self) -> i32 {
        let id = self.next_contract_id;
        self.next_contract_id = id.checked_add(1).expect("contract ID space exhausted");
        id
    }

    pub fn has_contract(&self, id: i32) -> bool {
        self.supply.contains_key(&id)
            || self.carriage.contains_key(&id)
            || self.agencies.contains_key(&id)
    }

    pub(crate) fn write_extension(&self, writer: &mut Writer) {
        self.write(writer);
    }

    pub(crate) fn read_extension(
        reader: &mut Reader,
        supply_count: usize,
    ) -> Result<Self, IoError> {
        let state = Self::read(reader)?;
        let unique_ids: std::collections::BTreeSet<_> = state
            .supply
            .keys()
            .chain(state.carriage.keys())
            .chain(state.agencies.keys())
            .copied()
            .collect();
        if state.next_contract_id < 0
            || unique_ids.len() != state.supply.len() + state.carriage.len() + state.agencies.len()
            || unique_ids
                .iter()
                .any(|id| !(0..state.next_contract_id).contains(id))
            || state.supply_ids.len() != supply_count
            || state
                .supply_ids
                .iter()
                .any(|id| !state.supply.contains_key(id))
            || state
                .supply_ids
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != supply_count
            || state
                .debts
                .iter()
                .any(|debt| debt.outstanding <= 0 || debt.currency < 0)
            || state.escrows.iter().any(|(&id, escrow)| {
                !state.has_contract(id)
                    || escrow.balance < 0
                    || escrow.currency < 0
                    || escrow.node < 0
            })
            || state.shipments.iter().any(|(&dispatch, shipment)| {
                if let Some(facility) = shipment.direct_facility() {
                    dispatch < 0
                        || dispatch >= state.next_contract_id
                        || state.has_contract(dispatch)
                        || shipment.lot != dispatch
                        || facility < 0
                        || shipment.owner != Account::Facility(facility)
                        || shipment.agency.is_some()
                        || shipment.carrying_row < 0
                        || shipment.dispatch_turn >= shipment.arrival_turn
                        || shipment.units < 0
                        || shipment.loss_applied < 0
                        || !(0..=shipment.weight).contains(&shipment.reserved_capacity)
                } else {
                    !state.has_contract(shipment.contract)
                }
            })
            || state
                .agencies
                .values()
                .filter_map(|agency| agency.transport_contract)
                .any(|id| !state.carriage.contains_key(&id))
        {
            return Err(IoError::InvalidLength);
        }
        Ok(state)
    }
}
