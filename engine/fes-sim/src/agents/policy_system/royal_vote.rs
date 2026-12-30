//! How the kings and their nobles vote in the national review (dispositions design G8, G15).
use super::{Review, Votes};
use crate::agents::discontent;
use crate::agents::dispositions::{Dispositions, Ruling};
use crate::agents::investing::permille;
use crate::agents::local_rule::{tax_years, LocalRule};
use crate::agents::money_ledger::raw_state_excess;
use crate::agents::policy::PolicyState;
use crate::agents::NobleState;
use crate::clock::WEEKS_PER_YEAR;
use std::collections::BTreeSet;

/// Up (1), down (-1) or neither, for the tolls and for the price and number of licences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stance {
    pub tolls: i64,
    pub licences: i64,
}

/// What a nation's rulers look at before they vote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoteFacts {
    pub treasury_at_target: bool,
    /// Whether the nation's cities are discontent on the mean.
    pub restless: bool,
    /// What tolls and licences brought the treasury and tax the king's house, in the year that
    /// ended and in the one before.
    pub income: (i64, i64),
    /// The way the nation's extractors voted last; 0 before their first vote.
    pub last_dir: i8,
    pub own_step: i32,
    /// The toll steps of the continent's other nations: their sum and count.
    pub other_steps: (i64, i64),
}

impl VoteFacts {
    fn extractors_dir(&self) -> i8 {
        let (income, before) = self.income;
        match self.last_dir {
            0 => 1,
            dir if income > before => dir,
            dir => -dir,
        }
    }
}

/// What a ruler of this type wants in the light of `facts`.
pub fn stance(kind: Ruling, facts: VoteFacts) -> Stance {
    let both = |dir| Stance {
        tolls: dir,
        licences: dir,
    };
    match kind {
        Ruling::Improver if facts.treasury_at_target => both(-1),
        Ruling::Improver => Stance {
            tolls: i64::from(!facts.restless),
            licences: 1,
        },
        Ruling::Extractor => both(i64::from(facts.extractors_dir())),
        Ruling::Matcher => {
            let (sum, count) = facts.other_steps;
            Stance {
                tolls: (sum - count * i64::from(facts.own_step)).signum(),
                licences: 0,
            }
        }
    }
}

impl Votes {
    pub(super) fn count_ruler(&mut self, nation: usize, weight: i64, stance: Stance) {
        self.total[nation] += weight;
        self.tolls[nation] += stance.tolls * weight;
        self.prices[nation] += stance.licences * weight;
        self.all_goods[nation] += stance.licences * weight;
    }
}

impl Review<'_> {
    /// Every noble by what it placed with the state, then the splendid (`count_pot`), then each king
    /// by a part of all the others together. All look at the steps the last review left.
    pub(super) fn count_rulers(&mut self, votes: &mut Votes, home: &mut [i64]) {
        let nations = votes.total.len();
        let nation_of = |city| self.nation_of(city);
        let rules = &self.config.regional;
        let restless = discontent::restless(self.world, self.nodes, rules, nation_of);
        let tax = tax_years(self.world);
        let facts_of = |n| self.facts_of(n, &restless, &tax);
        let facts: Vec<VoteFacts> = (0..nations).map(facts_of).collect();
        let types = self.world.get::<Dispositions>();
        for house in self.world.get::<NobleState>().houses(self.nodes) {
            let (nation, voice) = (self.nation_of(house), self.voice_of(house));
            if nation >= 0 && voice > 0 && house != self.king_of(nation as usize) {
                let n = nation as usize;
                votes.count_ruler(n, voice, stance(types.ruler(house), facts[n]));
            }
        }
        let weight = self.config.dispositions.weight_permille;
        for (n, &facts) in facts.iter().enumerate() {
            self.count_pot(n, facts, votes, home);
            let kind = types.ruler(self.king_of(n));
            votes.count_ruler(n, permille(votes.total[n], weight), stance(kind, facts));
        }
        let dirs = facts.iter().map(VoteFacts::extractors_dir).collect();
        self.world.get_mut::<LocalRule>().vote_dir = dirs;
    }

    fn king_of(&self, nation: usize) -> i32 {
        self.banks.nation_node(self.nodes, nation as i32)
    }

    /// `restless` by nation; `tax` by node, as `tax_years` gives it.
    fn facts_of(&self, n: usize, restless: &BTreeSet<i32>, tax: &[(i64, i64)]) -> VoteFacts {
        let rule = self.world.get::<LocalRule>();
        let (tax, tax_before) = tax[self.king_of(n) as usize];
        let steps = &self.world.get::<PolicyState>().toll_step;
        let continent = |n: usize| self.nodes.continent[self.king_of(n) as usize];
        let others = (0..steps.len()).filter(|&m| m != n && continent(m) == continent(n));
        let (nodes, banks) = (self.nodes, self.banks);
        VoteFacts {
            treasury_at_target: raw_state_excess(self.world, nodes, banks, self.config, n as i32)
                >= 0,
            restless: restless.contains(&(n as i32)),
            income: (
                rule.gate_income_year[n] + tax,
                rule.gate_income_last[n] + tax_before,
            ),
            last_dir: rule.vote_dir[n],
            own_step: steps[n],
            other_steps: others.fold((0, 0), |(sum, count), m| {
                (sum + i64::from(steps[m]), count + 1)
            }),
        }
    }

    /// What a house had placed with its state on the average of the year and what it gave, at the
    /// weight of lobbying.
    fn voice_of(&self, house: i32) -> i64 {
        let (rule, house) = (self.world.get::<LocalRule>(), house as usize);
        let placed = rule.placed_sum[house] / i64::from(WEEKS_PER_YEAR);
        let weight = self.config.influence_lobby_weight;
        weight.mul_int(placed + rule.gifts_year[house])
    }
}
