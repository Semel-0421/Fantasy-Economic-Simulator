//! Coin credibility, fiscal credit and national credibility per nation, and the standard coin per
//! continent (Plan 4c; section `economy.credibility`, version 4). The formulas are in
//! `credibility_math`; this file holds the state and the yearly step of V3 and V4.
use super::coinage::{nations_of, Coinage, COIN_LIMIT, NO_ISSUER};
use super::credibility_math::{fiscal_score, step_base, step_coin_base};
use super::year_figures::{self, YearFigures};
use super::{read_i32s, read_i64s, write_i32s, write_i64s, CurrencyState};
use crate::agents::PurseState;
use crate::world::{Component, WorldState};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_data::SimulationConfig;

/// `Credibility::recoining` of a nation that buys in its debased coin, and of one a deficit year
/// stopped (R6).
pub const RECOINING: u8 = 1;
pub const RECOIN_PAUSED: u8 = 2;

/// Per nation and per continent; every ratio is whole permille (1000 = 1.0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credibility {
    // per nation index
    /// Coin credibility (V1): base 0..=1000 and clean-record bonus 0..=100.
    pub base: Vec<i64>,
    pub bonus: Vec<i64>,
    /// Fiscal credit (V1).
    pub fiscal: Vec<i64>,
    /// The fineness the nation mints at, permille.
    pub fineness: Vec<i32>,
    pub deficit_years: Vec<i32>,
    pub sound_years: Vec<i32>,
    pub clean_years: Vec<i32>,
    /// R1 to R6: 0 none, `RECOINING` or `RECOIN_PAUSED`.
    pub recoining: Vec<u8>,
    /// 0 none, 1 war, 2 disaster.
    pub emergency_kind: Vec<u8>,
    pub emergency_weeks_left: Vec<i32>,
    /// Set as each week begins to `emergency_weeks_left > 0` and held for the whole week.
    pub in_emergency_this_week: Vec<u8>,
    /// Written by the credit system each week once it has served the bonds.
    pub behind_now: Vec<u8>,
    /// The year-end copy of `behind_now` (V2a).
    pub behind_at_year_end: Vec<u8>,
    /// Set by a debasement at a new year; read and cleared by `update_credibility` at the next (V2).
    pub debased_this_year: Vec<u8>,
    /// The year-end snapshot (V0, V2): the wallet's excess and target, the debt ratio.
    pub year_end_excess: Vec<i64>,
    pub year_end_target: Vec<i64>,
    pub year_end_debt_ratio: Vec<i64>,
    /// Cumulative, for statistics.
    pub remint_gain: Vec<i64>,
    pub recoin_metal: Vec<i64>,
    /// Emergency bills by source (X3, SC11): the wallet's excess, the crown's grant, bonds, the
    /// wallet under its target, and what was dropped.
    pub bill_excess: Vec<i64>,
    pub bill_granted: Vec<i64>,
    pub bill_bonds: Vec<i64>,
    pub bill_wallet: Vec<i64>,
    pub bill_dropped: Vec<i64>,
    /// The most coins one sale of state bonds this year could have raised within its room and did
    /// not, because the buyers had too little; 0 again once the new year's debasement is decided.
    pub unsold_bonds: Vec<i64>,
    /// Pieces the nation and its crown sold, and the coins the crown received for its own.
    pub pieces_sold: Vec<i64>,
    pub crown_sales: Vec<i64>,
    /// 5.1b: national credibility (E5) and the year's custody share (E3).
    pub national: Vec<i64>,
    pub custody_share: Vec<i64>,
    /// What that custody share was fixed from (E3).
    pub last_net_yield: Vec<i64>,
    pub last_loss_rate: Vec<i64>,
    /// The year's sums, cleared at the new year.
    pub entrusted_sum: Vec<i64>,
    pub entrusted_weeks: Vec<i32>,
    pub term_written_off: Vec<i64>,
    pub term_principal_sum: Vec<i64>,
    /// Weekly sums of the count (spec section 6): group custody counted, player custody counted,
    /// placeable money counted, player custody cut by the cap, debt netted, and weeks behind.
    pub group_custody_sum: Vec<i64>,
    pub player_custody_sum: Vec<i64>,
    pub placeable_sum: Vec<i64>,
    pub player_cut_sum: Vec<i64>,
    pub debt_netted_sum: Vec<i64>,
    pub behind_weeks: Vec<i32>,
    /// The same sums for the year just ended, as weekly averages (weeks behind as a count).
    pub last_group_custody: Vec<i64>,
    pub last_player_custody: Vec<i64>,
    pub last_placeable: Vec<i64>,
    pub last_player_cut: Vec<i64>,
    pub last_debt_netted: Vec<i64>,
    pub last_behind_weeks: Vec<i32>,
    /// The running totals as the year began, and what the year before added to them.
    pub year_start: Vec<YearFigures>,
    pub last_year: Vec<YearFigures>,
    // per continent
    pub standard_issuer: Vec<i32>,
    pub standard_fineness: Vec<i32>,
    pub quality: Vec<i64>,
    /// S3b, for exchange rates.
    pub trust: Vec<i64>,
    /// H5, fixed for the year.
    pub risk_markup: Vec<u8>,
    pub start_supply: Vec<i64>,
    pub standard_minted: Vec<i64>,
    pub extra_pieces: Vec<i64>,
}

impl Credibility {
    /// Every nation fully credible at the standard fineness; every continent's money at 1.0.
    pub fn new(nations: usize, continents: usize, standard: i32) -> Self {
        let n64 = || vec![0i64; nations];
        let n32 = || vec![0i32; nations];
        let n8 = || vec![0u8; nations];
        Self {
            base: vec![1000; nations],
            bonus: n64(),
            fiscal: vec![1000; nations],
            fineness: vec![standard; nations],
            deficit_years: n32(),
            sound_years: n32(),
            clean_years: n32(),
            recoining: n8(),
            emergency_kind: n8(),
            emergency_weeks_left: n32(),
            in_emergency_this_week: n8(),
            behind_now: n8(),
            behind_at_year_end: n8(),
            debased_this_year: n8(),
            year_end_excess: n64(),
            year_end_target: n64(),
            year_end_debt_ratio: n64(),
            remint_gain: n64(),
            recoin_metal: n64(),
            bill_excess: n64(),
            bill_granted: n64(),
            bill_bonds: n64(),
            bill_wallet: n64(),
            bill_dropped: n64(),
            unsold_bonds: n64(),
            pieces_sold: n64(),
            crown_sales: n64(),
            national: n64(),
            custody_share: n64(),
            last_net_yield: n64(),
            last_loss_rate: n64(),
            entrusted_sum: n64(),
            entrusted_weeks: n32(),
            term_written_off: n64(),
            term_principal_sum: n64(),
            group_custody_sum: n64(),
            player_custody_sum: n64(),
            placeable_sum: n64(),
            player_cut_sum: n64(),
            debt_netted_sum: n64(),
            behind_weeks: n32(),
            last_group_custody: n64(),
            last_player_custody: n64(),
            last_placeable: n64(),
            last_player_cut: n64(),
            last_debt_netted: n64(),
            last_behind_weeks: n32(),
            year_start: vec![YearFigures::default(); nations],
            last_year: vec![YearFigures::default(); nations],
            standard_issuer: vec![NO_ISSUER; continents],
            standard_fineness: vec![standard; continents],
            quality: vec![1000; continents],
            trust: vec![1000; continents],
            risk_markup: vec![0; continents],
            start_supply: vec![0; continents],
            standard_minted: vec![0; continents],
            extra_pieces: vec![0; continents],
        }
    }

    pub fn nation_count(&self) -> usize {
        self.base.len()
    }

    /// Coin credibility: base + bonus.
    pub fn coin(&self, nation: usize) -> i64 {
        self.base[nation] + self.bonus[nation]
    }

    /// World start: each continent's standard is the row of its lowest-numbered nation (S1), or
    /// the issuer −1 with none (S5); the start supply is kept for D4.
    pub fn set_up(&mut self, supply: &[i64], nation_continent: &[i32]) {
        for (c, &coins) in supply.iter().enumerate() {
            self.start_supply[c] = coins;
            self.standard_issuer[c] = nations_of(nation_continent, c)
                .first()
                .map_or(NO_ISSUER, |&n| n as i32);
        }
    }

    fn i64_columns(&self) -> [&Vec<i64>; 38] {
        [
            &self.base,
            &self.bonus,
            &self.fiscal,
            &self.year_end_excess,
            &self.year_end_target,
            &self.year_end_debt_ratio,
            &self.remint_gain,
            &self.recoin_metal,
            &self.bill_excess,
            &self.bill_granted,
            &self.bill_bonds,
            &self.bill_wallet,
            &self.bill_dropped,
            &self.unsold_bonds,
            &self.pieces_sold,
            &self.crown_sales,
            &self.national,
            &self.custody_share,
            &self.last_net_yield,
            &self.last_loss_rate,
            &self.entrusted_sum,
            &self.term_written_off,
            &self.term_principal_sum,
            &self.group_custody_sum,
            &self.player_custody_sum,
            &self.placeable_sum,
            &self.player_cut_sum,
            &self.debt_netted_sum,
            &self.last_group_custody,
            &self.last_player_custody,
            &self.last_placeable,
            &self.last_player_cut,
            &self.last_debt_netted,
            &self.quality,
            &self.trust,
            &self.start_supply,
            &self.standard_minted,
            &self.extra_pieces,
        ]
    }

    fn i64_columns_mut(&mut self) -> [&mut Vec<i64>; 38] {
        [
            &mut self.base,
            &mut self.bonus,
            &mut self.fiscal,
            &mut self.year_end_excess,
            &mut self.year_end_target,
            &mut self.year_end_debt_ratio,
            &mut self.remint_gain,
            &mut self.recoin_metal,
            &mut self.bill_excess,
            &mut self.bill_granted,
            &mut self.bill_bonds,
            &mut self.bill_wallet,
            &mut self.bill_dropped,
            &mut self.unsold_bonds,
            &mut self.pieces_sold,
            &mut self.crown_sales,
            &mut self.national,
            &mut self.custody_share,
            &mut self.last_net_yield,
            &mut self.last_loss_rate,
            &mut self.entrusted_sum,
            &mut self.term_written_off,
            &mut self.term_principal_sum,
            &mut self.group_custody_sum,
            &mut self.player_custody_sum,
            &mut self.placeable_sum,
            &mut self.player_cut_sum,
            &mut self.debt_netted_sum,
            &mut self.last_group_custody,
            &mut self.last_player_custody,
            &mut self.last_placeable,
            &mut self.last_player_cut,
            &mut self.last_debt_netted,
            &mut self.quality,
            &mut self.trust,
            &mut self.start_supply,
            &mut self.standard_minted,
            &mut self.extra_pieces,
        ]
    }

    fn i32_columns(&self) -> [&Vec<i32>; 10] {
        [
            &self.fineness,
            &self.deficit_years,
            &self.sound_years,
            &self.clean_years,
            &self.emergency_weeks_left,
            &self.entrusted_weeks,
            &self.behind_weeks,
            &self.last_behind_weeks,
            &self.standard_issuer,
            &self.standard_fineness,
        ]
    }

    fn i32_columns_mut(&mut self) -> [&mut Vec<i32>; 10] {
        [
            &mut self.fineness,
            &mut self.deficit_years,
            &mut self.sound_years,
            &mut self.clean_years,
            &mut self.emergency_weeks_left,
            &mut self.entrusted_weeks,
            &mut self.behind_weeks,
            &mut self.last_behind_weeks,
            &mut self.standard_issuer,
            &mut self.standard_fineness,
        ]
    }

    fn u8_columns(&self) -> [&Vec<u8>; 7] {
        [
            &self.recoining,
            &self.emergency_kind,
            &self.in_emergency_this_week,
            &self.behind_now,
            &self.behind_at_year_end,
            &self.debased_this_year,
            &self.risk_markup,
        ]
    }

    fn u8_columns_mut(&mut self) -> [&mut Vec<u8>; 7] {
        [
            &mut self.recoining,
            &mut self.emergency_kind,
            &mut self.in_emergency_this_week,
            &mut self.behind_now,
            &mut self.behind_at_year_end,
            &mut self.debased_this_year,
            &mut self.risk_markup,
        ]
    }

    /// Ratios within their ranges, trust 1..=1000, quality and finenesses above 0, sums and counts
    /// not negative, the standard issuer a nation or −1.
    fn valid(&self) -> bool {
        let nations = self.nation_count() as i32;
        let permille = |v: &[i64]| v.iter().all(|x| (0..=1000).contains(x));
        let flags = self
            .u8_columns()
            .iter()
            .enumerate()
            .all(|(i, c)| c.iter().all(|&f| f <= if i <= 1 { 2 } else { 1 }));
        let of_the_total = |(last, start): (&YearFigures, &YearFigures)| last.within(start);
        permille(&self.base)
            && self.bonus.iter().all(|b| (0..=100).contains(b))
            && permille(&self.fiscal)
            && permille(&self.national)
            && permille(&self.custody_share)
            && self.fineness.iter().all(|&f| f > 0)
            && self.standard_fineness.iter().all(|&f| f > 0)
            && self.trust.iter().all(|t| (1..=1000).contains(t))
            && self.quality.iter().all(|&q| q > 0)
            && permille(&self.year_end_debt_ratio)
            && [
                &self.entrusted_sum,
                &self.term_written_off,
                &self.term_principal_sum,
                &self.group_custody_sum,
                &self.player_custody_sum,
                &self.placeable_sum,
                &self.player_cut_sum,
                &self.debt_netted_sum,
                &self.last_net_yield,
                &self.last_loss_rate,
                &self.last_group_custody,
                &self.last_player_custody,
                &self.last_placeable,
                &self.last_player_cut,
                &self.last_debt_netted,
                &self.remint_gain,
                &self.recoin_metal,
                &self.bill_excess,
                &self.bill_granted,
                &self.bill_bonds,
                &self.bill_wallet,
                &self.bill_dropped,
                &self.unsold_bonds,
                &self.year_end_target,
                &self.pieces_sold,
                &self.crown_sales,
                &self.start_supply,
                &self.standard_minted,
                &self.extra_pieces,
            ]
            .iter()
            .all(|c| c.iter().all(|&v| v >= 0))
            && flags
            && self
                .last_year
                .iter()
                .zip(&self.year_start)
                .all(of_the_total)
            && self
                .emergency_kind
                .iter()
                .zip(&self.emergency_weeks_left)
                .all(
                    // An emergency has a kind while it has weeks left.
                    |(&kind, &weeks)| (kind != 0) == (weeks > 0),
                )
            && self
                .standard_issuer
                .iter()
                .all(|&i| (NO_ISSUER..nations).contains(&i))
            && [
                &self.deficit_years,
                &self.sound_years,
                &self.clean_years,
                &self.emergency_weeks_left,
                &self.entrusted_weeks,
                &self.behind_weeks,
                &self.last_behind_weeks,
            ]
            .iter()
            .all(|c| c.iter().all(|&v| v >= 0))
    }
}

/// On load: D4, coin supply is the start supply, the standard coins minted and the extra pieces, at
/// most `COIN_LIMIT` and all of it in the ledger; the extra pieces are the gains of the continent's
/// nations (D3); no nation strikes, and no row is, finer than the
/// standard.
pub(crate) fn validate_supply(ctx: &crate::SimContext) -> Result<(), crate::SimError> {
    let Some(cred) = ctx.world.try_get::<Credibility>() else {
        return Ok(());
    };
    let supply = &ctx.world.get::<CurrencyState>().coin_supply;
    let made = |c: usize| {
        i128::from(cred.start_supply[c])
            + i128::from(cred.standard_minted[c])
            + i128::from(cred.extra_pieces[c])
    };
    let standard = ctx
        .services
        .database
        .config
        .currency_standard_fineness_permille;
    let coinage = ctx.world.get::<Coinage>();
    let booked = |c: usize| -> i128 { coinage.rows(c as i32).map(|row| i128::from(row.2)).sum() };
    let purses = ctx.world.get::<PurseState>();
    let mut gains = vec![0i128; supply.len()];
    for (n, &gain) in cred.remint_gain.iter().enumerate() {
        gains[purses.continent_of(n) as usize] += i128::from(gain);
    }
    let accounted = |c: usize| {
        let coins = i128::from(supply[c]);
        supply[c] <= COIN_LIMIT
            && made(c) == coins
            && booked(c) == coins
            && gains[c] == i128::from(cred.extra_pieces[c])
    };
    let mut finenesses = cred.fineness.iter().chain(&coinage.ledger_fineness);
    if !(0..supply.len()).all(accounted) || finenesses.any(|&f| f > standard) {
        return Err(crate::SimError::Invalid(
            "The coin supply is not what the mints struck and booked, or a coin is over the standard."
                .into(),
        ));
    }
    if !year_figures::valid(&ctx.world) {
        return Err(crate::SimError::Invalid(
            "A year began with more than the nation's figures of now.".into(),
        ));
    }
    Ok(())
}

/// V3, V4, and the deficit count of V0: the step of the yearly order D0 after the emergency draw.
/// Reads the year-end snapshot; the coin base rises only in a year that did not begin with a
/// debasement, and the flag is cleared.
pub fn update_credibility(world: &mut WorldState, config: &SimulationConfig) {
    let k = &config.credibility;
    let cred = world.get_mut::<Credibility>();
    for n in 0..cred.nation_count() {
        if cred.year_end_excess[n] < 0 {
            cred.deficit_years[n] += 1;
            cred.sound_years[n] = 0;
        } else {
            cred.deficit_years[n] = 0;
            cred.sound_years[n] += 1;
        }
        let behind = cred.behind_at_year_end[n] != 0;
        let target = fiscal_score(cred.year_end_debt_ratio[n], cred.deficit_years[n], behind);
        cred.fiscal[n] = step_base(cred.fiscal[n], target, k.rise_permille, k.fall_permille);
        let debased = cred.debased_this_year[n] != 0;
        if !debased {
            cred.base[n] = step_coin_base(
                cred.base[n],
                false,
                k.rise_permille,
                k.debase_fall_permille,
                k.coin_floor_permille,
            );
        }
        cred.debased_this_year[n] = 0;
        if !debased && cred.base[n] >= 1000 {
            cred.clean_years[n] += 1;
            cred.bonus[n] = (cred.bonus[n] + k.bonus_step_permille).min(100);
        } else {
            cred.clean_years[n] = 0;
        }
    }
}

/// Called from agent setup right after `set_up_coinage`.
pub fn set_up_credibility(world: &mut WorldState) {
    if world.try_get::<Credibility>().is_none() {
        return;
    }
    let purses = world.get::<PurseState>();
    let nation_continent: Vec<i32> = (0..purses.nation_count)
        .map(|n| purses.continent_of(n))
        .collect();
    let supply = world.get::<CurrencyState>().coin_supply.clone();
    world
        .get_mut::<Credibility>()
        .set_up(&supply, &nation_continent);
}

impl Component for Credibility {
    fn key(&self) -> &'static str {
        "economy.credibility"
    }

    fn version(&self) -> i32 {
        4
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for column in self.i64_columns() {
            write_i64s(w, column);
        }
        for rows in [&self.year_start, &self.last_year] {
            write_i64s(w, &YearFigures::flatten(rows));
        }
        for column in self.i32_columns() {
            write_i32s(w, column);
        }
        for column in self.u8_columns() {
            let wide: Vec<i32> = column.iter().map(|&f| i32::from(f)).collect();
            write_i32s(w, &wide);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if version != 4 {
            return Err(IoError::InvalidLength);
        }
        for column in self.i64_columns_mut() {
            read_i64s(r, column)?;
        }
        for rows in [&mut self.year_start, &mut self.last_year] {
            let mut values = YearFigures::flatten(rows);
            read_i64s(r, &mut values)?;
            *rows = YearFigures::unflatten(&values);
        }
        for column in self.i32_columns_mut() {
            read_i32s(r, column)?;
        }
        for column in self.u8_columns_mut() {
            let mut wide = vec![0i32; column.len()];
            read_i32s(r, &mut wide)?;
            if wide.iter().any(|&f| !(0..=255).contains(&f)) {
                return Err(IoError::InvalidLength);
            }
            *column = wide.iter().map(|&f| f as u8).collect();
        }
        if !self.valid() {
            return Err(IoError::InvalidLength);
        }
        Ok(())
    }
}
