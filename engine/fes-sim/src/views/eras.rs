//! The methods a workshop of the player's can work by (era change C2).
use crate::agents::asset_prices::Refs;
use crate::agents::eras::{MethodChange, NoChange};
use crate::agents::facilities::{FacilityTable, OWNER_PLAYER};
use crate::agents::recipe_profit::{RecipeSite, Terms};
use crate::agents::research::{terms_of, Dues};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use fes_data::defs::Method;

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
    let refs = Refs {
        db,
        nodes: ctx.services.get(),
        banks: ctx.services.get(),
    };
    let row = |method: &Method| {
        let terms = terms_of(Dues::by_method(&ctx.world, refs, (f, method.era)));
        let running = method.era == facilities.method[f];
        let quote = MethodChange::quote(&ctx.world, &ctx.services, f, method.era);
        MethodView {
            era: method.era,
            running,
            gain: weekly_gain(ctx, f, *method, terms) * i64::from(WEEKS_PER_YEAR),
            royalty_permille: terms.royalty_permille,
            cost: quote.ok().map(|change| change.total()),
            blocked: quote.err().filter(|_| !running),
        }
    };
    def.methods.iter().map(row).collect()
}

/// What workshop `f` would earn a week by `method` on these `terms`, its upkeep paid.
fn weekly_gain(ctx: &SimContext, f: usize, method: Method, terms: Terms) -> i64 {
    let (db, facilities) = (&ctx.services.database, ctx.world.get::<FacilityTable>());
    let recipe = &db.recipes[method.recipe];
    let site = RecipeSite::after_change((&ctx.world, &ctx.services), (f, recipe));
    let def = &db.facilities[facilities.def_index[f] as usize];
    site.weekly_gain(def, recipe, facilities.level[f], terms)
}
