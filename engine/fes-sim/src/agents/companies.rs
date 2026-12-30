//! Companies founded by merchants, houses and families: an ordinary group row and an entry in the
//! book, which says whose the company is and whether it still works (founding design NC2, NC30).
//! A company without an entry has no owner and is older than the world in play, or the state's gift.
mod book;

pub(crate) use book::companies_are_sound;
pub use book::{Companies, Company, CompanyKind, CompanyState, Member};
