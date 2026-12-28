//! The methods a workshop of the player's can work by (era change C2).
use crate::agents::eras::{MethodChange, NoChange};
use crate::agents::facilities::{FacilityTable, OWNER_PLAYER};
use crate::agents::production::lines::GoodsUsed;
use crate::agents::recipe_profit::{RecipeSite, Terms};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use fes_data::defs::Method;
use std::borrow::Cow;

/// One method of a workshop's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MethodView {
    pub era: u8,
    /// Whether the workshop works by it now.
    pub running: bool,
    /// What the workshop would earn with it in a year at today's prices.
    pub gain: i64,
    /// What a year of it owes the holder of its right, of the usual worth of all it makes.
    pub royalty_permille: i64,
    /// Works and machines; `None` while something stands against the change.
    pub cost: Option<i64>,
    pub blocked: Option<NoChange>,
}

/// The methods of the player's own `facility`, oldest first; none for anyone else's.
pub fn method_view(ctx: &SimContext, facility: i32) -> Vec<MethodView> {
    let (db, facilities) = (&ctx.services.database, ctx.world.get::<FacilityTable>());
    let own = |&f: &usize| facilities.owner.get(f) == Some(&OWNER_PLAYER);
    let Some(f) = usize::try_from(facility).ok().filter(own) else {
        return Vec::new();
    };
    let def = &db.facilities[facilities.def_index[f] as usize];
    let row = |method: &Method| {
        let running = method.era == facilities.method[f];
        let quote = MethodChange::quote(&ctx.world, &ctx.services, f, method.era);
        MethodView {
            era: method.era,
            running,
            gain: weekly_gain(ctx, f, *method) * i64::from(WEEKS_PER_YEAR),
            royalty_permille: 0, // every open method is free as yet
            cost: quote.ok().map(|change| change.total()),
            blocked: quote.err().filter(|_| !running),
        }
    };
    def.methods.iter().map(row).collect()
}

/// What workshop `f` would earn a week by `method`, its upkeep paid.
fn weekly_gain(ctx: &SimContext, f: usize, method: Method) -> i64 {
    let (db, facilities) = (&ctx.services.database, ctx.world.get::<FacilityTable>());
    let (node, recipe) = (facilities.node[f], &db.recipes[method.recipe]);
    let here = (0..facilities.count()).filter(|&row| facilities.node[row] == node);
    let rows: Vec<i32> = here.map(|row| row as i32).collect();
    let used = GoodsUsed::after_change(db, facilities, &rows, (f, recipe));
    let reads = (&ctx.world, &ctx.services);
    let site = RecipeSite::new(reads, db, (node, ctx.turn()), Cow::Owned(used));
    let def = &db.facilities[facilities.def_index[f] as usize];
    site.weekly_gain(def, recipe, facilities.level[f], Terms::PLAIN)
}
