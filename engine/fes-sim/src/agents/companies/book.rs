//! The book of founded companies (founding design NC2, NC12, NC18, NC19).
use crate::agents::groups::{
    GroupTable, KIND_COMPANY, KIND_MERCHANT_ESTATE, KIND_PRIVATE_ENTERPRISE, KIND_STOPPED_COMPANY,
};
use crate::agents::intermediation::partnership::{Liability, StakeForm};
use crate::agents::intermediation::state::{saved_enum, saved_record, Reader, Wire, Writer};
use crate::agents::{AgentTable, NobleState};
use crate::stats::Account;
use crate::world::{Component, WorldState};
use fes_core::io::IoError;
use std::collections::{BTreeMap, BTreeSet};

saved_enum!(
    /// Kept for life: a partnership whose heirs answer for nothing stays what it was.
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    CompanyKind { 0 => General, 1 => LimitedPartnership, 2 => LimitedCompany, 3 => JointStock }
);
saved_enum!(
    /// It goes one way only.
    #[derive(PartialOrd)]
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    CompanyState { 0 => Open, 1 => WindingUp, 2 => Bankrupt }
);

saved_record!(
    /// An owner. Losses are shared by `base`; `estate_since` is the week the stake came to an
    /// estate, else -1.
    Member {
        holder: Account,
        stake: i64,
        base: i64,
        liability: Liability,
        estate_since: i32,
    }
);

saved_record!(
    /// A founded company, its members in the order they joined. `since` is the week it stopped, -1
    /// while it is open; `behind` says that it owes something late; `shares` are those of a
    /// joint-stock company.
    Company {
        kind: CompanyKind,
        form: StakeForm,
        state: CompanyState,
        since: i32,
        behind: bool,
        shares: i64,
        members: Vec<Member>,
    }
);

/// By group. An entry stays as long as its company lives, also without a member.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Companies {
    entries: BTreeMap<i32, Company>,
}

impl Companies {
    pub fn get(&self, group: i32) -> Option<&Company> {
        self.entries.get(&group)
    }

    pub(crate) fn get_mut(&mut self, group: i32) -> Option<&mut Company> {
        self.entries.get_mut(&group)
    }

    pub(super) fn remove(&mut self, group: i32) {
        self.entries.remove(&group).expect("an entry of the book");
    }

    /// By ascending group.
    pub fn iter(&self) -> impl Iterator<Item = (i32, &Company)> {
        self.entries
            .iter()
            .map(|(&group, company)| (group, company))
    }

    pub(crate) fn insert(&mut self, group: i32, company: Company) {
        self.entries.insert(group, company);
    }

    /// The company the purse is in: one at a time (NC3).
    pub fn stake_of(&self, holder: Account) -> Option<i32> {
        let is_in = |company: &Company| company.members.iter().any(|own| own.holder == holder);
        let mut own = self.iter().filter(|(_, company)| is_in(company));
        own.next().map(|(group, _)| group)
    }

    /// A purse is a member once and of one company only (NC3). An estate gets what its merchant had,
    /// which can found again and fail again.
    fn keeps_purses_apart(&self, groups: &GroupTable) -> bool {
        let mut purses = BTreeSet::new();
        self.iter().all(|(group, company)| {
            let mut holders = company.members.iter().map(|own| own.holder);
            holders.all(|holder| {
                let is_estate = kind_of(groups, holder) == Some(KIND_MERCHANT_ESTATE);
                purses.insert((is_estate.then_some(group), holder))
            })
        })
    }
}

fn kind_of(groups: &GroupTable, holder: Account) -> Option<u8> {
    match holder {
        Account::Group(group) => groups.kind.get(group as usize).copied(),
        _ => None,
    }
}

impl Company {
    pub(crate) fn open(kind: CompanyKind, members: Vec<Member>) -> Company {
        Company {
            kind,
            form: StakeForm::Closed,
            state: CompanyState::Open,
            since: -1,
            behind: false,
            shares: 0,
            members,
        }
    }

    fn fits_row(&self, groups: &GroupTable, group: i32) -> bool {
        let kind = match self.state {
            CompanyState::Open => KIND_COMPANY,
            CompanyState::WindingUp | CompanyState::Bankrupt => KIND_STOPPED_COMPANY,
        };
        let row = group as usize;
        let is_dated = match self.state {
            CompanyState::Open => self.since == -1,
            CompanyState::WindingUp | CompanyState::Bankrupt => self.since >= 0,
        };
        is_dated && groups.kind.get(row) == Some(&kind) && groups.is_player[row] == 0
    }

    /// A traded company records owners only in the share register.
    fn has_known_form(&self) -> bool {
        if self.kind == CompanyKind::JointStock {
            self.form == StakeForm::Traded && self.shares > 0 && self.members.is_empty()
        } else {
            self.form == StakeForm::Closed && self.shares == 0
        }
    }
}

impl Member {
    fn is_sound(&self, world: &WorldState, kind: CompanyKind) -> bool {
        let groups = world.get::<GroupTable>();
        let known = match self.holder {
            Account::Merchant(row) => (row as usize) < world.get::<AgentTable>().count(),
            Account::Noble(house) => (house as usize) < world.get::<NobleState>().cash.len(),
            Account::Group(group) => {
                let kind = kind_of(groups, self.holder);
                kind.is_some_and(|kind| {
                    kind == KIND_PRIVATE_ENTERPRISE || kind == KIND_MERCHANT_ESTATE
                }) && groups.is_player[group as usize] == 0
            }
            _ => false,
        };
        known && self.stake >= 0 && self.base >= 0 && self.may_answer(groups, kind)
    }

    /// Nobody answers in a limited company, and a house or an estate in none.
    fn may_answer(&self, groups: &GroupTable, kind: CompanyKind) -> bool {
        let is_shielded = match self.holder {
            Account::Noble(_) => true,
            holder => kind_of(groups, holder) == Some(KIND_MERCHANT_ESTATE),
        };
        self.liability == Liability::Limited
            || !(is_shielded || kind == CompanyKind::LimitedCompany)
    }
}

/// Whether the book and the rows of the groups fit together; asked after a load.
pub(crate) fn companies_are_sound(world: &WorldState) -> bool {
    let books = world.try_get::<Companies>().zip(world.try_get());
    let Some((book, groups)) = books else {
        return true;
    };
    let is_sound = |(group, company): (i32, &Company)| {
        let mut members = company.members.iter();
        company.fits_row(groups, group)
            && company.has_known_form()
            && members.all(|own| own.is_sound(world, company.kind))
    };
    let mut rows = (0..).zip(&groups.kind);
    rows.all(|(group, &kind)| kind != KIND_STOPPED_COMPANY || book.get(group).is_some())
        && book.iter().all(is_sound)
        && book.keeps_purses_apart(groups)
        && super::shares::valid(world, book)
}

impl Component for Companies {
    fn key(&self) -> &'static str {
        "agents.company_members"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, writer: &mut Writer) {
        self.entries.write(writer);
    }

    fn read(&mut self, reader: &mut Reader, _version: i32) -> Result<(), IoError> {
        self.entries = Wire::read(reader)?;
        Ok(())
    }
}
