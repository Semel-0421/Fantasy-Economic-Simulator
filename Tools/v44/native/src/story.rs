use fes_sim::{Simulation, SimulationBuilder, scenario::ScenarioDef};
use serde_json::{Value, json};

pub(crate) fn definition(id: u8) -> Result<ScenarioDef, String> {
    let source = match id {
        1 => include_str!("../../../../data/scenarios/s1_first_venture.ron"),
        2 => include_str!("../../../../data/scenarios/s2_shares_and_bonds.ron"),
        3 => include_str!("../../../../data/scenarios/s3_licences_abroad.ron"),
        _ => return Err("Unknown scenario".into()),
    };
    ScenarioDef::parse(source)
}

pub fn intro(id: u8) -> String {
    definition(id).map(|def| def.intro).unwrap_or_default()
}

pub fn start(id: u8) -> Result<Simulation, String> {
    let def = definition(id)?;
    SimulationBuilder::from_data(&crate::trade::scenario_definitions(), 1)
        .and_then(|builder| builder.scenario(def).build())
        .map_err(|err| err.to_string())
}

pub fn view(sim: &Simulation) -> Value {
    let Some(statement) = sim.statement() else {
        return Value::Null;
    };
    json!({
        "ended": sim.scenario_ended(),
        "statement": statement,
        "objectives": sim.objectives(),
        "contracts": sim.scenario_contracts(),
    })
}

pub fn messages(report: &fes_sim::TurnReport) -> Value {
    Value::Array(
        report
            .events
            .iter()
            .filter_map(|e| match e {
                fes_sim::SimEventRecord::ScenarioDialog {
                    text, coins, turn, ..
                } => Some(json!({"text":text,"coins":coins.to_string(),"turn":turn})),
                _ => None,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_chapters_open() -> Result<(), String> {
        for id in 1..=3 {
            let g = crate::trade::Game(super::start(id)?);
            let v = g.view()?;
            assert_eq!(v["story"]["ended"], false);
            assert!(!v["story"]["objectives"].as_array().unwrap().is_empty());
            assert!(v["atlas"]["nodes"].as_array().unwrap().len() > 1000);
            println!(
                "Chapter {id} node {} week {} goods {}",
                v["node"],
                v["week"],
                v["goods"].as_array().unwrap().len()
            );
        }
        Ok(())
    }
}
