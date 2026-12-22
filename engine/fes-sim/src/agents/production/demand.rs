//! This week's unmet input demand of the production facilities, by cell (a service: production
//! writes it every week before the merchants read it, so it is never saved).
use super::job::FacilityLack;
use crate::context::Services;

#[derive(Debug, Default)]
pub struct FacilityDemand {
    /// By cell, then dearest cap first; one entry per short facility line.
    lacks: Vec<FacilityLack>,
}

impl FacilityDemand {
    /// Replaces last week's demand with this week's.
    pub(crate) fn publish(services: &mut Services, mut lacks: Vec<FacilityLack>) {
        lacks.sort_by_key(|lack| (lack.cell, std::cmp::Reverse(lack.cap)));
        match services.try_get_mut::<Self>() {
            Some(demand) => demand.lacks = lacks,
            None => services
                .add(Self { lacks })
                .expect("facility demand is added once"),
        }
    }

    /// The facility lacks of `cell`, dearest cap first.
    pub(crate) fn at(&self, cell: usize) -> &[FacilityLack] {
        let cell = cell as i32;
        let start = self.lacks.partition_point(|lack| lack.cell < cell);
        let end = self.lacks.partition_point(|lack| lack.cell <= cell);
        &self.lacks[start..end]
    }

    /// Units the facilities lack in `cell` this week.
    pub fn lacked(&self, cell: usize) -> i64 {
        self.at(cell).iter().map(|lack| lack.units).sum()
    }

    /// Units the facilities that lack an input in `cell` can still take (`FacilityLack::room`).
    pub fn room(&self, cell: usize) -> i64 {
        self.at(cell).iter().map(|lack| lack.room).sum()
    }

    /// The cells with any lack, ascending.
    pub(crate) fn cells(&self) -> impl Iterator<Item = usize> + '_ {
        self.lacks
            .chunk_by(|a, b| a.cell == b.cell)
            .map(|run| run[0].cell as usize)
    }
}
