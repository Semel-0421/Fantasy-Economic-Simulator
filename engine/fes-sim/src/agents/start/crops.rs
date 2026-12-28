//! What the fields hold on turn 0, on the basis `start::demand` sizes the regions by: a recipe's
//! output at the facility's level, without efficiency, specialty or aid.
use crate::agents::investment::output_scale;
use crate::agents::production::seasonal_output;
use crate::agents::FacilityTable;
use crate::clock::WEEKS_PER_YEAR;
use crate::economy::markets::InventoryBasis;
use crate::seasons::calendar::{released, Calendar};
use crate::seasons::crops::{SeasonNow, StandingCrops};
use crate::world::WorldState;
use fes_data::database::GameDatabase;

/// The opening crop's cost is a known 0, so a crop that joins it keeps its own.
const FREE: Option<InventoryBasis> = Some(InventoryBasis::FREE);

pub(crate) fn seed(world: &mut WorldState, calendar: &Calendar, db: &GameDatabase) {
    let (facilities, crops) = world.get2_mut::<FacilityTable, StandingCrops>();
    for f in 0..facilities.count() {
        let def = facilities.def_index[f];
        let Some(good) = seasonal_output(db, def) else {
            continue;
        };
        let node = facilities.node[f];
        let season = SeasonNow::at(calendar, node, good, 0).expect("a seasonal good");
        let since = -calendar.last_start(node, good, 0).expect("a seasonal good");
        let scale = output_scale(facilities.level[f], &db.config);
        let outputs = &db.recipes[db.facilities[def as usize].method(db.era()).recipe].outputs;
        let weekly = outputs
            .iter()
            .map(|out| (out.good.0, scale.mul_int(i64::from(out.quantity))));
        for (good, units) in weekly.clone().filter(|_| since < season.length) {
            crops.grow(f, good, units * i64::from(WEEKS_PER_YEAR), FREE);
        }
        if since == 0 {
            continue; // the job begins the harvest this turn
        }
        crops.begin(f, season.harvest, 1000);
        for (good, units) in weekly {
            if since < season.length {
                let target = units * i64::from(WEEKS_PER_YEAR);
                crops.take(f, good, released(target, season.length, since));
            }
            crops.grow(f, good, units * i64::from(since), FREE);
        }
    }
}

/// Weeks a seasonal facility must pay for before its next season has ended.
pub(crate) fn weeks_to_season_end(calendar: &Calendar, node: i32, good: i32) -> i32 {
    let next = calendar.weeks_to_next_start(node, good, 0).unwrap_or(0);
    let length = SeasonNow::at(calendar, node, good, 0).map_or(0, |s| s.length);
    next + length
}
