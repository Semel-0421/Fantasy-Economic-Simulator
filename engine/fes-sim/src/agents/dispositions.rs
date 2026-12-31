//! `agents.dispositions`: which strategy each participant follows (dispositions design 7.1). A type
//! is drawn once from the world seed and the row, and stays for the life of the row.
use super::columns::{read_col, read_list, write_col};
use super::groups::{
    GroupTable, KIND_CARRIER, KIND_CLOSED_COMPANY, KIND_COMPANY_ESTATE, KIND_GUILD,
    KIND_TRADE_BANK, KIND_TRADING_COMPANY, KIND_WHOLESALER,
};
use super::merchants::traits::personality_of;
use super::AgentTable;
use crate::world::{Component, WorldState};
use fes_core::det::det_hash;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{DetRandom, Fx};
use fes_data::config::DispositionRules;

/// How savings are placed: with the trend, for value, or never in shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Investing {
    Trend,
    Value,
    Safe,
}

/// How a house rules its land, and a king his nation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ruling {
    Improver,
    Extractor,
    Matcher,
}

impl Investing {
    const ALL: [Self; 3] = [Self::Trend, Self::Value, Self::Safe];
}

impl Ruling {
    const ALL: [Self; 3] = [Self::Improver, Self::Extractor, Self::Matcher];
}

/// A group without a choice of its own, or the player's.
pub const NO_TYPE: u8 = u8::MAX;
/// A group whose type `Dispositions::fit` has still to draw.
const UNDRAWN: u8 = NO_TYPE - 1;
const TYPES: u8 = 3;

const HOUSEHOLDS: &str = "agents.dispositions.households";
const HOUSE: &str = "agents.dispositions.house";
const RULING: &str = "agents.dispositions.ruling";
const WHOLESALER: &str = "agents.dispositions.wholesaler";
const BANK: &str = "agents.dispositions.bank";
const GUILD: &str = "agents.dispositions.guild";
const CRAFT: &str = "agents.dispositions.craft";
const FIRM: &str = "agents.dispositions.firm";
/// A firm that no merchant of this world founded: cautious, normal and bold by thirds.
const THIRDS: [i64; 3] = [333, 334, 333];

/// The type of `row`, by the types' shares in permille.
pub fn draw(seed: u64, stream: &str, row: i32, shares: &[i64]) -> u8 {
    let roll = DetRandom::for_key(seed, 0, det_hash::of(stream), row, 0).next_fx01();
    let ends = shares.iter().scan(0, |end, share| {
        *end += share;
        Some(Fx::from_permille(*end))
    });
    ends.take_while(|&end| roll >= end).count() as u8
}

/// The stream and the shares a group is drawn by; `None` for a kind without a choice.
fn choice<'a>(
    groups: &GroupTable,
    group: usize,
    rules: &'a DispositionRules,
) -> Option<(&'static str, &'a [i64])> {
    match groups.kind[group] {
        _ if groups.is_craft_guild(group) => Some((CRAFT, &rules.craft)),
        KIND_WHOLESALER => Some((WHOLESALER, &rules.wholesaler)),
        KIND_TRADE_BANK => Some((BANK, &rules.bank)),
        KIND_GUILD => Some((GUILD, &rules.guild)),
        KIND_TRADING_COMPANY | KIND_CARRIER => Some((FIRM, &THIRDS)),
        _ => None,
    }
}

/// How many types a kind of group knows. A firm that closes keeps its founder's.
fn types_of(kind: u8) -> u8 {
    match kind {
        KIND_WHOLESALER | KIND_GUILD => 2,
        KIND_TRADE_BANK | KIND_TRADING_COMPANY | KIND_CARRIER | KIND_COMPANY_ESTATE
        | KIND_CLOSED_COMPANY => 3,
        _ => 0,
    }
}

/// Version 1. The king is the row of his nation's node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dispositions {
    /// Per node: how its households place their savings.
    pub household: Vec<u8>,
    /// Per node: how the house seated there places its own.
    pub house: Vec<u8>,
    /// Per node: how that house rules.
    pub ruling: Vec<u8>,
    /// Per group: thin or stock for a wholesaler; expander, prudent or matcher for a trade bank;
    /// undercutter or cartel for a merchant guild; open or closed for a craft guild; cautious, normal
    /// or bold for a trading company or carrier.
    pub style: Vec<u8>,
}

impl Dispositions {
    pub fn households(&self, node: i32) -> Investing {
        Investing::ALL[usize::from(self.household[node as usize])]
    }

    pub fn house(&self, node: i32) -> Investing {
        Investing::ALL[usize::from(self.house[node as usize])]
    }

    pub fn ruler(&self, node: i32) -> Ruling {
        Ruling::ALL[usize::from(self.ruling[node as usize])]
    }

    /// `None` for a group without a type.
    pub fn style(&self, group: i32) -> Option<u8> {
        let style = self.style.get(group as usize).copied();
        style.filter(|&style| style < UNDRAWN)
    }

    /// May name a row before `fit` has seen it.
    pub fn set_style(&mut self, group: i32, style: u8) {
        let rows = self.style.len().max(group as usize + 1);
        self.style.resize(rows, UNDRAWN);
        self.style[group as usize] = style;
    }

    /// Whether every group has a style its kind knows, or none; asked after a load.
    pub(crate) fn styles_are_sound(&self, groups: &GroupTable) -> bool {
        let known = |(group, &style): (usize, &u8)| {
            style >= UNDRAWN || style < types_of(groups.kind[group])
        };
        self.style.len() <= groups.count() && self.style.iter().enumerate().all(known)
    }

    /// Draws every row added since the last call.
    pub fn fit(&mut self, seed: u64, nodes: usize, groups: &GroupTable, rules: &DispositionRules) {
        for (column, stream, shares) in [
            (&mut self.household, HOUSEHOLDS, &rules.household_investing),
            (&mut self.house, HOUSE, &rules.house_investing),
            (&mut self.ruling, RULING, &rules.ruling),
        ] {
            let new = column.len()..nodes;
            column.extend(new.map(|node| draw(seed, stream, node as i32, shares)));
        }
        self.style.resize(groups.count(), UNDRAWN);
        for (group, style) in self.style.iter_mut().enumerate() {
            if *style == UNDRAWN {
                let choice = choice(groups, group, rules);
                *style = match choice.filter(|_| groups.is_player[group] == 0) {
                    Some((stream, shares)) => draw(seed, stream, group as i32, shares),
                    None => NO_TYPE,
                };
            }
        }
    }
}

impl Component for Dispositions {
    fn key(&self) -> &'static str {
        "agents.dispositions"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for column in [&self.household, &self.house, &self.ruling, &self.style] {
            write_col(w, column);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        let mut known = true;
        for column in [&mut self.household, &mut self.house, &mut self.ruling] {
            read_col(r, column)?;
            known &= column.iter().all(|&kind| kind < TYPES);
        }
        read_list(r, &mut self.style)?;
        known.then_some(()).ok_or(IoError::InvalidLength)
    }
}

/// `Dispositions::fit` over the world's groups.
pub(crate) fn draw_new(world: &mut WorldState, seed: u64, nodes: usize, rules: &DispositionRules) {
    let (types, groups) = world.get2_mut::<Dispositions, GroupTable>();
    types.fit(seed, nodes, groups, rules);
}

/// A company of the merchant in `row`, whose character it keeps.
pub(crate) fn found_firm(world: &mut WorldState, row: i32, kind: u8, home: i32) -> i32 {
    let founder = world.get::<AgentTable>().trait_id[row as usize];
    let company = world.get_mut::<GroupTable>().add(kind, home, -1, 0, false);
    let types = world.get_mut::<Dispositions>();
    types.set_style(company, personality_of(founder));
    company
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::groups::{KIND_COMPANY, KIND_STATE_ENTERPRISE};
    use crate::agents::merchants::traits::{trait_of, AGGRESSIVE, CAUTIOUS, PEDDLER};

    #[test]
    fn draws_keep_their_shares() {
        let shares = [300, 200, 500];
        let mut seen = [0i64; 3];
        for row in 0..10_000 {
            seen[draw(7, HOUSEHOLDS, row, &shares) as usize] += 1;
        }
        for (n, share) in seen.iter().zip(shares) {
            assert!((n / 10 - share).abs() <= 20, "{seen:?}");
        }
        assert!((0..1_000).all(|row| draw(7, GUILD, row, &[0, 1000]) == 1));
    }

    fn groups(kinds: &[u8]) -> GroupTable {
        let mut groups = GroupTable::default();
        for &kind in kinds {
            groups.add(kind, 0, -1, 0, false);
        }
        groups
    }

    #[test]
    fn a_draw_hangs_on_seed_stream_and_row_only() {
        let shares = [400, 300, 300];
        let forward: Vec<u8> = (0..200).map(|row| draw(7, RULING, row, &shares)).collect();
        let mut back: Vec<u8> = (0..200)
            .rev()
            .map(|row| draw(7, RULING, row, &shares))
            .collect();
        back.reverse();
        assert_eq!(forward, back);
        let other = |seed, stream| (0..200).map(move |row| draw(seed, stream, row, &shares));
        assert!(!other(8, RULING).eq(forward.iter().copied()));
        assert!(!other(7, HOUSE).eq(forward.iter().copied()));

        let rules = DispositionRules::default();
        let kinds = [KIND_WHOLESALER, KIND_COMPANY, KIND_GUILD, KIND_TRADE_BANK].repeat(20);
        let (mut at_once, mut in_steps) = (Dispositions::default(), Dispositions::default());
        at_once.fit(7, 90, &groups(&kinds), &rules);
        for rows in [10, 11, 80] {
            in_steps.fit(7, 90, &groups(&kinds[..rows]), &rules);
        }
        assert_eq!(at_once, in_steps);
    }

    #[test]
    fn a_firm_keeps_its_founders_style_when_rows_are_drawn_later() {
        let mut groups = groups(&[KIND_GUILD, KIND_CARRIER, KIND_CARRIER]);
        let mut types = Dispositions::default();
        types.set_style(1, AGGRESSIVE as u8);
        assert_eq!(types.style(0), None, "not drawn yet");
        types.fit(7, 4, &groups, &DispositionRules::default());
        assert_eq!(types.style(1), Some(AGGRESSIVE as u8));
        assert!(types.style(0).is_some() && types.style(2).is_some());
        // Its trade may change, its founder does not.
        groups.kind[1] = KIND_TRADING_COMPANY;
        types.fit(7, 4, &groups, &DispositionRules::default());
        assert_eq!(types.style(1), Some(AGGRESSIVE as u8));
    }

    #[test]
    fn the_player_and_kinds_without_a_choice_have_no_type() {
        let mut groups = groups(&[KIND_COMPANY, KIND_STATE_ENTERPRISE]);
        let own = groups.add(KIND_GUILD, 0, -1, 0, true);
        let mut types = Dispositions::default();
        types.fit(7, 4, &groups, &DispositionRules::default());
        assert_eq!(types.style, vec![NO_TYPE; 3]);
        assert_eq!((types.style(own), types.style(99)), (None, None));
    }

    #[test]
    fn a_new_firm_takes_the_character_of_its_founder() {
        let mut sim = crate::stats::journal_tests::fixture();
        let world = &mut sim.context_mut().world;
        for (row, personality) in [(0, CAUTIOUS), (1, AGGRESSIVE)] {
            world.get_mut::<AgentTable>().trait_id[row] = trait_of(personality, PEDDLER);
            let firm = found_firm(world, row as i32, KIND_CARRIER, 0);
            let groups = world.get::<GroupTable>();
            assert_eq!(groups.count(), firm as usize + 1);
            assert_eq!(groups.kind[firm as usize], KIND_CARRIER);
            let style = world.get::<Dispositions>().style(firm);
            assert_eq!(style, Some(personality as u8));
        }
    }
}
