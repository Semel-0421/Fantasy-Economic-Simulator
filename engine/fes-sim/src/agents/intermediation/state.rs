use super::interest::{owable, MOST_OWED};
use crate::clock::WEEKS_PER_QUARTER;
use crate::stats::Account;
use crate::world::UndoList;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

pub(crate) type Reader<'a> = DotNetReader<'a>;
pub(crate) type Writer = DotNetWriter<Vec<u8>>;

pub(crate) trait Wire: Sized {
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
integer!(u32, read_u32, write_u32);
integer!(i64, read_i64, write_i64);
integer!(u64, read_u64, write_u64);

impl<A: Wire, B: Wire> Wire for (A, B) {
    fn write(&self, writer: &mut Writer) {
        self.0.write(writer);
        self.1.write(writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        Ok((A::read(reader)?, B::read(reader)?))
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
            Self::CompanyTaxHold(id) => (13, id),
            Self::RelocationCash(id) => (14, id),
            Self::NationalCustody(id) => (15, id),
            Self::BankVault(id) => (16, id),
            Self::BankTerm(id) => (17, id),
            Self::BankFund(id) => (18, id),
            Self::BankGuarantee(id) => (19, id),
            Self::PostalTransit(id) => (20, id),
            Self::HouseholdHoard(id) => (21, id),
            Self::PlayerHoard(id) => (22, id),
            Self::DebtFund(id) => (23, id),
            Self::CrownPurse(id) => (24, id),
            Self::PoorChest(id) => (25, id),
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
            13 => Self::CompanyTaxHold(id),
            14 => Self::RelocationCash(id),
            15 => Self::NationalCustody(id),
            16 => Self::BankVault(id),
            17 => Self::BankTerm(id),
            18 => Self::BankFund(id),
            19 => Self::BankGuarantee(id),
            20 => Self::PostalTransit(id),
            21 => Self::HouseholdHoard(id),
            22 => Self::PlayerHoard(id),
            23 => Self::DebtFund(id),
            24 => Self::CrownPurse(id),
            25 => Self::PoorChest(id),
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

fn write_items<T: Wire>(items: &[T], writer: &mut Writer) {
    i32::try_from(items.len())
        .expect("saved obligations count")
        .write(writer);
    for item in items {
        item.write(writer);
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn write(&self, writer: &mut Writer) {
        write_items(self, writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        (0..read_count(reader)?).map(|_| T::read(reader)).collect()
    }
}

impl<T: Wire> Wire for UndoList<T> {
    fn write(&self, writer: &mut Writer) {
        write_items(self, writer);
    }

    fn read(reader: &mut Reader) -> Result<Self, IoError> {
        Vec::read(reader).map(Self::from)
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
    ($(#[$meta:meta])* $name:ident {
        $($(#[$note:meta])* $field:ident : $ty:ty),+ $(,)?
        $(; $($extension:ident : $extension_ty:ty),+ $(,)?)?
    }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name {
            $($(#[$note])* pub $field: $ty,)+
            $($(pub $extension: $extension_ty,)+)?
        }

        impl Wire for $name {
            fn write(&self, writer: &mut Writer) {
                $(self.$field.write(writer);)+
            }

            fn read(reader: &mut Reader) -> Result<Self, IoError> {
                Ok(Self {
                    $($field: <$ty>::read(reader)?,)+
                    $($($extension: <$extension_ty>::default(),)+)?
                })
            }
        }
    };
}

macro_rules! saved_enum {
    ($(#[$meta:meta])* $name:ident { $($tag:literal => $variant:ident),+ $(,)? }) => {
        $(#[$meta])*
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

pub(crate) use {saved_enum, saved_record};

saved_enum!(DebtKind {
    0 => Wage, 1 => Toll, 2 => Tax, 3 => SpinOff, 4 => AdvanceRefund,
    5 => Shipper, 6 => Consignor, 7 => TaxRefund,
    8 => EmployerUpkeep, 9 => EmployerRouteFee, 10 => SeveranceTax,
    11 => OwnUpkeep, 12 => OwnRouteFee, 13 => Claim,
    14 => Commission, 15 => AnnualTax,
});

impl DebtKind {
    /// Annual shares are already split. Only quarterly Tax has an allotment ledger.
    pub(crate) fn collection_kind(self) -> Self {
        match self {
            Self::AnnualTax => Self::Tax,
            other => other,
        }
    }
}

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

saved_enum!(
    /// Why a member is marked to leave its company.
    DismissalCause {
        0 => Wage, 1 => Loss, 2 => Stall, 3 => Idle, 4 => Loan, 5 => Bill, 6 => CompanyStopped,
    }
);
saved_record!(
    /// V06/V53 arrears history and the latched obligation to release a row.
    Dismissal {
        employer: i32,
        weeks: i32,
        last_week: i32,
        reserve_only_weeks: i32,
        trigger: Option<i32>,
        pending: bool,
        cause: DismissalCause,
    }
);

impl Dismissal {
    pub(crate) fn write_all(values: &BTreeMap<i32, Self>, writer: &mut Writer) {
        values.write(writer);
    }

    pub(crate) fn read_all(reader: &mut Reader) -> Result<BTreeMap<i32, Self>, IoError> {
        let values = BTreeMap::<i32, Self>::read(reader)?;
        if values.iter().any(|(&row, value)| {
            row < 0
                || value.employer < 0
                || value.last_week < 0
                || value.weeks < 0
                || !(0..=value.weeks).contains(&value.reserve_only_weeks)
                || value
                    .trigger
                    .is_some_and(|turn| !(0..=value.last_week).contains(&turn))
                || (value.trigger.is_none() && (value.pending || value.weeks == 0))
        }) {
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
saved_record!(
    /// A transition at a quarter's opening turn.
    RegimeBoundary {
        previous: TaxRegime,
        current: TaxRegime,
    }
);
saved_record!(
    /// An ordinary exit to retry at a later quarterly opening, keyed by its row.
    PendingCompanyExit {
        company: i32,
        receiver: Option<i32>,
        purchase: bool,
    }
);
saved_record!(
    /// The released row and receiver of a memberless company's eventual sweep.
    CompanyEstate {
        row: i32,
        receiver: i32,
    }
);
saved_record!(
    /// An interest-free V10 receivable measured in the signed currency.
    SpinOffClaim {
        id: i32,
        creditor: i32,
        debtor: i32,
        currency: i32,
        original_principal: i64,
        outstanding_principal: i64,
        last_serviced_quarter: Option<i32>,
        closed: bool,
    }
);

impl SpinOffClaim {
    /// P6 caps ordinary service by both after-tax profit and post-senior cash.
    pub fn quarterly_due(&self, quarter: i32, after_tax_profit: i64, cash: i64) -> i64 {
        if !self.can_service(quarter) {
            return 0;
        }
        self.outstanding_principal
            .min(after_tax_profit)
            .min(cash)
            .max(0)
    }

    /// Record the actual principal paid once, including a quarter with zero payment.
    pub fn service_quarter(&mut self, quarter: i32, paid: i64) -> bool {
        if !self.can_service(quarter) || !self.reduce_principal(paid) {
            return false;
        }
        self.last_serviced_quarter = Some(quarter);
        true
    }

    fn can_service(&self, quarter: i32) -> bool {
        !self.closed && quarter >= 0 && self.last_serviced_quarter.is_none_or(|last| last < quarter)
    }

    /// V50 set-off against a creditor's transfer price, in the claim currency.
    pub fn set_off(&mut self, transfer_price: i64) -> i64 {
        let offset = self.closing_due(transfer_price);
        self.reduce_principal(offset);
        offset
    }

    /// V51 closing service uses the cash remaining after the senior ranks.
    pub fn closing_due(&self, cash: i64) -> i64 {
        self.outstanding_principal.min(cash).max(0)
    }

    pub fn record_closing_payment(&mut self, paid: i64) -> bool {
        self.reduce_principal(paid)
    }

    /// Return the residual for the write-off record and extinguish it once.
    pub fn write_off(&mut self) -> i64 {
        let residual = self.outstanding_principal;
        self.reduce_principal(residual);
        residual
    }

    fn reduce_principal(&mut self, amount: i64) -> bool {
        if !(0..=self.outstanding_principal).contains(&amount) {
            return false;
        }
        self.outstanding_principal -= amount;
        self.closed = self.outstanding_principal == 0;
        true
    }

    fn valid(&self, debtor: i32) -> bool {
        self.debtor == debtor
            && self.debtor >= 0
            && self.creditor >= 0
            && self.creditor != self.debtor
            && self.currency >= 0
            && self.original_principal > 0
            && (0..=self.original_principal).contains(&self.outstanding_principal)
            && self
                .last_serviced_quarter
                .is_none_or(|quarter| quarter >= 0)
            && self.closed == (self.outstanding_principal == 0)
    }
}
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
    /// The damages and the delay penalty an open carriage could not pay when it settled. What is
    /// due of them follows from the terms; only the interest that ran up is kept here.
    #[derive(Copy)]
    LateLiability {
        since: i32,
        damages_interest: i64,
        penalty_interest: i64,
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
        toll_arrears: Vec<CarriageTollArrear>;
        // Written at the end of the contract table since version 16.
        late_liability: Option<LateLiability>,
    }
);

impl LateLiability {
    pub(crate) fn since(week: i32) -> Self {
        Self {
            since: week,
            damages_interest: 0,
            penalty_interest: 0,
        }
    }
}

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
            late_liability: None,
        }
    }

    /// The late liability, begun in `week` if there is none. Its interest stops where it and what
    /// is due of the damages or the penalty reach `MOST_OWED`.
    pub(crate) fn late_with(&self, week: i32, (damages, penalty): (i64, i64)) -> LateLiability {
        let late = self.late_liability;
        let late = late.unwrap_or_else(|| LateLiability::since(week));
        let within = |interest: i64, due: i64| interest.min((MOST_OWED - due.max(0)).max(0));
        LateLiability {
            damages_interest: within(late.damages_interest, damages),
            penalty_interest: within(late.penalty_interest, penalty),
            ..late
        }
    }

    /// Whether the units missing at the end of the contract were settled in coins: paid, or owed
    /// late. No replacement comes after that.
    pub(crate) fn charged(&self) -> bool {
        self.late_liability.is_some() || self.damages_paid > 0 || self.penalties_paid > 0
    }

    /// Whether the row of an own leg closed at `closed` still has its empty return to finish.
    pub(crate) fn returns_empty(&self, closed: i32) -> bool {
        self.departed && self.last_step.is_none_or(|step| step <= closed)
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
    /// Read from saves before version 16 only: an unpaid commission is a debt of the consignor.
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
        payroll_turn: Option<i32>;
        // Later section versions write these after the legacy extension.
        spin_off_claims: BTreeMap<i32, SpinOffClaim>,
        liquidation_write_offs: Vec<Debt>,
        annual_merchant_openings: BTreeMap<i32, i32>,
        regime_boundaries: BTreeMap<(i32, i32), RegimeBoundary>,
        pending_company_exits: BTreeMap<i32, PendingCompanyExit>,
        company_estates: BTreeMap<i32, CompanyEstate>,
    }
);

impl IntermediationState {
    /// Whether an open carriage or agency names `account`, or its goods are under way.
    pub(crate) fn binds(&self, account: Account) -> bool {
        self.carriage.values().any(|terms| {
            terms.closed_turn.is_none()
                && [terms.shipper, terms.owner, terms.carrier, terms.custodian].contains(&account)
        }) || self.agencies.values().any(|terms| {
            terms.closed_turn.is_none() && [terms.consignor, terms.custodian].contains(&account)
        }) || self
            .shipments
            .values()
            .any(|leg| leg.owner == account && leg.units > 0)
    }

    pub(crate) fn is_open_carriage(&self, id: i32) -> bool {
        self.carriage
            .get(&id)
            .is_some_and(|terms| terms.closed_turn.is_none())
    }

    pub fn create_spin_off_claim(
        &mut self,
        debtor: i32,
        creditor: i32,
        currency: i32,
        principal: i64,
    ) -> Option<i32> {
        let claim = SpinOffClaim {
            id: self.next_contract_id,
            creditor,
            debtor,
            currency,
            original_principal: principal,
            outstanding_principal: principal,
            last_serviced_quarter: None,
            closed: false,
        };
        if !claim.valid(debtor) || self.spin_off_claims.contains_key(&debtor) {
            return None;
        }
        let id = self.allocate_contract_id();
        self.spin_off_claims.insert(debtor, claim);
        Some(id)
    }

    pub fn record_regime_boundary(
        &mut self,
        group: i32,
        turn: i32,
        previous: TaxRegime,
        current: TaxRegime,
    ) -> bool {
        let boundary = RegimeBoundary { previous, current };
        if !valid_regime_boundary(group, turn, &boundary)
            || self
                .regime_boundaries
                .range((group, 0)..=(group, i32::MAX))
                .next_back()
                .is_some_and(|(&(_, last_turn), last)| {
                    last_turn >= turn || last.current != previous
                })
        {
            return false;
        }
        self.regime_boundaries.insert((group, turn), boundary);
        true
    }

    pub fn regime_at(&self, group: i32, turn: i32) -> Option<TaxRegime> {
        if let Some((_, boundary)) = self
            .regime_boundaries
            .range((group, i32::MIN)..=(group, turn))
            .next_back()
        {
            return Some(boundary.current);
        }
        self.regime_boundaries
            .range((group, turn)..=(group, i32::MAX))
            .next()
            .map(|(_, boundary)| boundary.previous)
    }

    /// Drops the boundaries that only a turn before `turn` can ask for: of those reached by then,
    /// each group keeps its last.
    pub(crate) fn prune_regimes(&mut self, turn: i32) {
        let mut kept = None;
        let mut superseded = Vec::new();
        for &(group, from) in self.regime_boundaries.keys().filter(|key| key.1 <= turn) {
            let earlier = kept.replace((group, from));
            superseded.extend(earlier.filter(|key| key.0 == group));
        }
        for key in superseded {
            self.regime_boundaries.remove(&key);
        }
    }

    pub(crate) fn write_succession(&self, writer: &mut Writer) {
        self.spin_off_claims.write(writer);
        self.regime_boundaries.write(writer);
        self.liquidation_write_offs.write(writer);
        self.annual_merchant_openings.write(writer);
        self.pending_company_exits.write(writer);
        self.company_estates.write(writer);
    }

    pub(crate) fn read_succession(&mut self, reader: &mut Reader) -> Result<(), IoError> {
        self.spin_off_claims = Wire::read(reader)?;
        self.regime_boundaries = Wire::read(reader)?;
        self.liquidation_write_offs = Wire::read(reader)?;
        self.annual_merchant_openings = Wire::read(reader)?;
        self.pending_company_exits = Wire::read(reader)?;
        self.company_estates = Wire::read(reader)?;
        if self.pending_company_exits.iter().any(|(&row, exit)| {
            row < 0
                || exit.company < 0
                || exit
                    .receiver
                    .is_some_and(|group| group < 0 || group == exit.company)
        }) || self.company_estates.iter().any(|(&company, estate)| {
            company < 0 || estate.row < 0 || estate.receiver < 0 || estate.receiver == company
        }) {
            return Err(IoError::InvalidLength);
        }
        if self.liquidation_write_offs.iter().any(|debt| {
            !matches!(debt.debtor, Account::Group(group) if group >= 0)
                || debt.currency < 0
                || debt.outstanding <= 0
                || debt.accrual_turn < 0
        }) {
            return Err(IoError::InvalidLength);
        }
        let mut ids = std::collections::BTreeSet::new();
        if self.spin_off_claims.iter().any(|(&debtor, claim)| {
            !claim.valid(debtor)
                || !(0..self.next_contract_id).contains(&claim.id)
                || self.has_contract(claim.id)
                || self.shipments.contains_key(&claim.id)
                || !ids.insert(claim.id)
        }) {
            return Err(IoError::InvalidLength);
        }
        let mut prior = None;
        for (&(group, turn), boundary) in &self.regime_boundaries {
            if !valid_regime_boundary(group, turn, boundary)
                || prior.is_some_and(|(last_group, current)| {
                    group == last_group && current != boundary.previous
                })
            {
                return Err(IoError::InvalidLength);
            }
            prior = Some((group, boundary.current));
        }
        Ok(())
    }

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
                .any(|debt| !owable(debt.outstanding) || debt.currency < 0)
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

fn valid_regime_boundary(group: i32, turn: i32, boundary: &RegimeBoundary) -> bool {
    group >= 0
        && turn >= 0
        && turn % WEEKS_PER_QUARTER == 0
        && boundary.previous != boundary.current
}
