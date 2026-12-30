//! Facility references held by open agreements, tax evidence and relocations.
use super::ContractTable;
use crate::agents::cargo::{merchant_holder, warehouse_holder, TitledCargoLot};
use crate::agents::facilities::rows::mark;
use crate::agents::intermediation::custody::{CarriageReturn, CustodyClaim, CustodyLedger};
use crate::agents::intermediation::partnership::{CapitalDebt, PartnershipBook};
use crate::agents::intermediation::{
    AgencyTerms, AggregateCarriage, CarriageIntake, CarriageProgress, CarriageTerms,
    CarriageTollArrear, Debt, Escrow, IntermediationState, Replacement, Shipment, SupplyTerms,
    TitleEvent,
};
use crate::agents::merchants::exits::ExitBook;
use crate::stats::Account;

pub(crate) struct FacilityRefs<'a>(&'a mut dyn FnMut(i32, &'static str));

impl FacilityRefs<'_> {
    pub(crate) fn row(&mut self, row: i32, field: &'static str) {
        (self.0)(row, field);
    }

    pub(crate) fn account(&mut self, account: Account, field: &'static str) {
        if let Account::Facility(row) = account {
            self.row(row, field);
        }
    }

    pub(crate) fn holder(&mut self, holder: i32, field: &'static str) {
        let base = warehouse_holder(0);
        if (base..merchant_holder(0)).contains(&holder) {
            self.row(holder - base, field);
        }
    }

    fn debt(&mut self, debt: &Debt, field: &'static str) {
        let Debt {
            debtor,
            creditor,
            currency: _,
            kind: _,
            accrual_turn: _,
            row: _, // Merchant carrying or working row.
            outstanding: _,
        } = debt;
        self.account(*debtor, field);
        self.account(*creditor, field);
    }
}

impl ContractTable {
    pub(crate) fn referred_facilities(&self, used: &mut [bool]) {
        self.visit_facility_refs(&mut FacilityRefs(&mut |row, _| mark(used, row)));
    }

    pub(crate) fn clear_facility(&mut self, f: usize) {
        let row = i32::try_from(f).expect("facility row fits in i32");
        debug_assert!(
            {
                let mut referred = false;
                self.visit_facility_refs(&mut FacilityRefs(&mut |id, _| referred |= id == row));
                !referred
            },
            "facility {f} still has an open agreement or tax record"
        );
        self.relocations.clear_facility_history(row);
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        let row = i32::try_from(f).expect("facility row fits in i32");
        let mut references = Vec::new();
        self.visit_facility_refs(&mut FacilityRefs(&mut |id, field| {
            if id == row {
                references.push(format!("{field}=f"));
            }
        }));
        let history = self.relocations.facility_history_dump(row);
        format!("{references:?} {history}")
    }

    fn visit_facility_refs(&self, refs: &mut FacilityRefs<'_>) {
        let Self {
            // Standing parties are group IDs or complemented merchant IDs.
            seller: _,
            buyer: _,
            from_cell: _,
            to_cell: _,
            from_node: _,
            to_node: _,
            quantity: _,
            unit_price: _,
            end_turn: _,
            prepaid: _,
            undelivered: _,
            intermediation: _,
            detailed_carriage: _, // Merchant row, node, good, valuation and losses.
            carriage_progress: _,
            aggregate_carriage: _,
            earned_freight_unpaid: _,
            company_tax,
            relocations,
            agency_shelf: _, // Contract IDs and reimbursements also tracked in custody claims.
            custody: _,
            dismissals: _, // Merchant rows.
            partnership,
            exits,
            loaded_titles, // Transient before attachment to CargoTable.
        } = self;
        let ExitBook { rows: _, estates } = exits;
        self.order_refs(refs);
        self.freight_refs(refs);
        partnership_refs(partnership, refs);
        for TitledCargoLot {
            holder,
            owner,
            units,
            good: _,
            ordinal: _,
            contract_id: _,
            replacement: _,
        } in loaded_titles
        {
            if *units > 0 {
                refs.holder(*holder, "loaded_titles.holder");
                refs.account(*owner, "loaded_titles.owner");
            }
        }
        company_tax.visit_facility_refs(refs);
        relocations.visit_facility_refs(refs);
        estates.visit_facility_refs(refs);
    }

    fn order_refs(&self, refs: &mut FacilityRefs<'_>) {
        let intermediation = &self.intermediation;
        let IntermediationState {
            next_contract_id: _,
            supply_ids: _,
            supply,
            groups: _,
            employment: _,
            membership: _,
            debts,
            escrows,
            carriage: _,
            shipments,
            agencies,
            row_trip_weeks: _,
            jurisdiction_compared_trip_weeks: _,
            opening_utilisation: _,
            loads: _,
            payroll_turn: _,
            spin_off_claims: _,        // Trade company IDs.
            liquidation_write_offs: _, // Historical defaults already posted.
            annual_merchant_openings: _,
            regime_boundaries: _,
            pending_company_exits: _, // Merchant rows and their companies.
            company_estates: _,       // Released merchant rows and their receiving groups.
        } = intermediation;
        for terms in supply.values() {
            supply_refs(terms, intermediation, refs);
        }
        for debt in debts {
            if debt.outstanding > 0 {
                refs.debt(debt, "intermediation.debts");
            }
        }
        for Escrow {
            principal,
            currency: _,
            node: _,
            balance,
        } in escrows.values()
        {
            if *balance > 0 {
                refs.account(*principal, "escrows.principal");
            }
        }
        for shipment in shipments.values() {
            shipment_refs(shipment, refs);
        }
        for terms in agencies.values() {
            agency_refs(terms, refs);
        }
    }

    fn freight_refs(&self, refs: &mut FacilityRefs<'_>) {
        let intermediation = &self.intermediation;
        let escrows = &intermediation.escrows;
        let carriage = &intermediation.carriage;
        let carriage_progress = &self.carriage_progress;
        let aggregate_carriage = &self.aggregate_carriage;
        let earned_freight_unpaid = &self.earned_freight_unpaid;
        let CustodyLedger {
            pending_rows: _, // Merchant rows.
            returns,
            claims,
        } = &self.custody;
        for (&id, terms) in carriage {
            let escrow_open = escrows.get(&id).is_some_and(|escrow| escrow.balance > 0);
            let freight_due = carriage_progress.get(&id).is_some_and(|progress| {
                [progress.dispatch, progress.replacement_dispatch]
                    .iter()
                    .any(|dispatch| earned_freight_unpaid.contains_key(dispatch))
            });
            carriage_refs(terms, escrow_open || freight_due, refs);
        }
        for (&id, progress) in carriage_progress {
            progress_refs(progress, intermediation.is_open_carriage(id), refs);
        }
        for (
            &id,
            AggregateCarriage {
                source_holder,
                origin: _,
                replacement_ready: _,
            },
        ) in aggregate_carriage
        {
            let loading = intermediation.is_open_carriage(id);
            let returning = returns.get(&id).is_some_and(original_stock_waits);
            if (loading || returning) && carriage_progress.get(&id).is_none_or(|p| !p.departed) {
                refs.holder(*source_holder, "aggregate_carriage.source_holder");
            }
        }
        for claim in claims {
            let CustodyClaim {
                contract: _,
                cause: _,
                debt,
                paid: _,
                written_off: _,
                passed: _,
            } = claim;
            if claim.remaining() > 0 {
                refs.debt(debt, "custody.claims");
            }
        }
    }
}

fn partnership_refs(partnership: &PartnershipBook, refs: &mut FacilityRefs<'_>) {
    let PartnershipBook {
        forms: _,
        stakes: _,
        accounts: _, // Merchant rows and their companies.
        capital_debts,
    } = partnership;
    for CapitalDebt {
        debtor,
        creditor,
        currency: _,
        made: _,
        taken_over: _,
        before_successor: _,
        outstanding,
    } in capital_debts
    {
        if *outstanding > 0 {
            refs.account(*debtor, "partnership.capital_debts.debtor");
            refs.account(*creditor, "partnership.capital_debts.creditor");
        }
    }
}

fn supply_refs(terms: &SupplyTerms, state: &IntermediationState, refs: &mut FacilityRefs<'_>) {
    let SupplyTerms {
        pending_legacy_close: _,
        term: _,
        shipper,
        linked_shipment: _,
        title_events,
        settled_units: _,
        advance_applied: _,
        settlements: _,
        dispatch_schedule,
        in_transit_units: _,
        unoffered_units: _,
        offered_unsent_units: _,
        closed_turn,
    } = terms;
    // A returned leg can still be on the schedule until the quarter-end sweep.
    let open = closed_turn.is_none();
    if let Some(shipper) = shipper.filter(|_| {
        open || dispatch_schedule
            .iter()
            .any(|leg| state.is_open_carriage(leg.shipment))
    }) {
        refs.account(shipper, "supply.shipper");
    }
    for TitleEvent {
        turn: _,
        lot,
        owner,
        units: _,
    } in title_events
    {
        if open || state.is_open_carriage(*lot) {
            refs.account(*owner, "supply.title_events.owner");
        }
    }
}

fn carriage_refs(terms: &CarriageTerms, freight_unsettled: bool, refs: &mut FacilityRefs<'_>) {
    let CarriageTerms {
        shipper,
        carrier,
        owner,
        custodian,
        lot: _,
        signed_units: _,
        delivered_units: _,
        losses: _,
        allowance_units: _,
        deadline_turn: _,
        replacement_deadline_turn: _,
        unit_price: _,
        freight: _,
        currency: _,
        risk: _,
        replacement,
        penalty: _,
        status: _,
        settlements: _,
        closed_turn,
    } = terms;
    if closed_turn.is_none() {
        refs.account(*shipper, "carriage.shipper");
        refs.account(*owner, "carriage.owner");
        refs.account(*custodian, "carriage.custodian");
        if let Some(Replacement {
            cause: _,
            buyer,
            funder,
            owner,
            ordered_units: _,
            delivered_units: _,
            waived_units: _,
            shipment: _,
            freight_deposited: _,
            freight_paid: _,
            freight_refunded: _,
            status: _,
        }) = replacement
        {
            refs.account(*buyer, "carriage.replacement.buyer");
            refs.account(*funder, "carriage.replacement.funder");
            refs.account(*owner, "carriage.replacement.owner");
        }
    }
    if closed_turn.is_none() || freight_unsettled {
        refs.account(*carrier, "carriage.carrier");
    }
}

fn progress_refs(progress: &CarriageProgress, open: bool, refs: &mut FacilityRefs<'_>) {
    let CarriageProgress {
        intake,
        dispatch: _,
        replacement_dispatch: _,
        departed: _,
        replacement_departed: _,
        replacement_source: _, // Node of the replacement purchase.
        fault_weeks: _,
        last_step: _,
        original_paid: _,
        original_refunded: _,
        penalties_paid: _,
        damages_paid: _,
        toll_arrears,
        late_liability: _,
    } = progress;
    if open {
        match *intake {
            CarriageIntake::FacilityInput(row) | CarriageIntake::FacilityWarehouse(row) => {
                refs.row(row, "carriage_progress.intake");
            }
            CarriageIntake::MarketShelf => {}
        }
    }
    for CarriageTollArrear { dispatch: _, debt } in toll_arrears {
        if debt.outstanding > 0 {
            refs.debt(debt, "carriage_progress.toll_arrears");
        }
    }
}

fn original_stock_waits(record: &CarriageReturn) -> bool {
    let CarriageReturn {
        close_turn: _,
        original_held,
        replacement_held: _,
        original_returned,
        replacement_returned: _,
        claim_units: _,
    } = record;
    original_held > original_returned
}

fn shipment_refs(shipment: &Shipment, refs: &mut FacilityRefs<'_>) {
    let Shipment {
        contract: _,
        lot: _,
        owner,
        facility_title,
        agency: _,
        carrying_row: _,
        weight: _,
        dispatch_turn: _,
        arrival_turn: _,
        reserved_capacity: _,
        units,
        loss_applied: _,
    } = shipment;
    // A direct shipment can still use its owner while an empty carry reaches its destination.
    if *units > 0 || shipment.direct_facility().is_some() {
        refs.account(*owner, "shipments.owner");
        if let Some(row) = facility_title {
            refs.row(*row, "shipments.facility_title");
        }
    }
}

fn agency_refs(terms: &AgencyTerms, refs: &mut FacilityRefs<'_>) {
    let AgencyTerms {
        lot: _,
        agent_row: _,
        transport_contract: _,
        shipment: _,
        carrying_row: _,
        loading: _,
        consignor,
        custodian,
        destination: _,
        eta: _,
        signed_turn: _,
        end_turn: _,
        original_units: _,
        unit_floor: _,
        minimum_units: _,
        minimum_revenue: _,
        currency: _,
        commission_permille: _,
        risk: _,
        penalty: _,
        waived: _,
        excluded_weeks: _,
        recalls: _,
        losses: _,
        cash_compensated_units: _,
        sales: _,
        commission_balance,
        penalty_balance: _, // Any live penalty is in custody.claims.
        closed_turn,
    } = terms;
    if closed_turn.is_none() || *commission_balance > 0 {
        refs.account(*consignor, "agencies.consignor");
        refs.account(*custodian, "agencies.custodian");
    }
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
