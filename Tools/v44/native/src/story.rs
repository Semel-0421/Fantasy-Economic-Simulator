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
    use crate::session::Session;
    use serde_json::json;

    #[test]
    fn scenarios_hold_era_one() {
        let sim = super::start(1).unwrap();
        assert_eq!(sim.context().services.database.last_era(), 1);
    }

    fn open_chapter(id: u8) {
        let definition = super::definition(id).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut session = Session::new(dir.path().join("game.slot"));
        let hello = session.handle(
            serde_json::from_value(json!({"id":1,"version":0,"op":"hello","payload":null}))
                .unwrap(),
        );
        let reply = session.handle(
            serde_json::from_value(json!({
                "id":2,"version":hello["version"],"session":hello["session"],
                "op":"storyStart","payload":{"id":id}
            }))
            .unwrap(),
        );
        assert_eq!(reply["ok"], true, "{reply}");
        let view = &reply["value"];
        let story = &view["story"];
        assert_eq!(story["id"], id);
        assert_eq!(story["intro"], definition.intro);
        assert_eq!(story["ended"], false);
        assert_eq!(story["statement"]["weeks"], 0);
        assert_eq!(view["settlement"]["nodeKey"], definition.start_node);
        let objectives = story["objectives"].as_array().unwrap();
        assert_eq!(objectives.len(), definition.objectives.len());
        for (objective, expected) in objectives.iter().zip(definition.objectives) {
            assert_eq!(objective["id"], expected.id);
            assert_eq!(objective["done"], false);
        }
        let map = fes_data::MapDef::load(&crate::trade::scenario_definitions()).unwrap();
        let expected: std::collections::BTreeSet<_> =
            map.nodes.iter().map(|node| node.key.as_str()).collect();
        let nodes = view["atlas"]["nodes"].as_array().unwrap();
        let shown: std::collections::BTreeSet<_> = nodes
            .iter()
            .map(|node| node["name"].as_str().unwrap())
            .collect();
        assert_eq!(shown.len(), nodes.len(), "duplicate chart locations");
        assert_eq!(
            shown, expected,
            "chapter chart uses the complete authored map"
        );
        assert!(!view["goods"].as_array().unwrap().is_empty());
    }

    #[test]
    fn chapter_one_opens() {
        open_chapter(1);
    }

    #[test]
    fn chapter_two_opens() {
        open_chapter(2);
    }

    #[test]
    fn chapter_three_opens() {
        open_chapter(3);
    }
}
