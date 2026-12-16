use super::*;
use crate::economy::pricing::market_view;
use crate::views;
use fes_core::NodeId;

pub(super) fn view(sim: &Simulation, scenario: &Value, p: &Value) -> Result<Value> {
    let ctx = sim.context();
    match field(p, "name")? {
        "market" => {
            let node: i32 = decode(&p["arg"])?;
            if node as usize >= ctx.services.map.nodes.len() {
                return Err(InvalidRequest);
            }
            let quotes:Vec<_>=market_view(sim,NodeId(node)).quotes.iter().map(|q|json!({
            "good":q.good.0,"price":q.price,"stock":q.stock,"offer":views::sell_offer(ctx,(q.price.raw()>>16) as i32)
            })).collect();
            legacy(json!({"quotes":quotes}))
        }
        "purse" => legacy(views::purse(ctx)),
        "cargo" => legacy(views::cargo(ctx)),
        "consignments" => legacy(views::consignments(ctx)),
        "playerBills" => legacy(views::player_bills(ctx)),
        "contracts" => legacy(views::contracts(ctx)),
        "shares" => legacy(views::shares(ctx)),
        "licences" => legacy(views::licences(ctx)),
        "exchange" => legacy(views::exchange(ctx)),
        "caravans" => legacy(views::caravans(ctx)),
        "companyFilings" => legacy(views::company_filings(ctx)),
        "newspapers" => legacy(views::newspapers(ctx)),
        "statement" => legacy(views::statement(ctx)),
        "map" => legacy(views::map(ctx)),
        "goods" => legacy(views::goods(ctx)),
        "requests" => legacy(views::requests(ctx)),
        "chronicle" => legacy(views::chronicle(ctx)),
        "start_mark" => legacy(ctx.world.get::<crate::world::StartMark>().turn),
        "results" => legacy(sim.statement()),
        "objectives" => legacy(sim.objectives()),
        "scenario_contracts" => legacy(sim.scenario_contracts()),
        "scenario" => Ok(scenario.clone()),
        name => Err(Rejected(format!("Unknown view '{name}'."))),
    }
}
