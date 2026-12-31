//! Detail is fetched from the authorized filing when the player opens it.
use fes_sim::{SimContext, views};
use serde_json::{Value, json};

pub(super) fn filing(ctx: &SimContext, payload: &Value) -> Option<Value> {
    let group = usize::try_from(payload["group"].as_u64()?).ok()?;
    let year = payload["year"].as_i64()?;
    let quarter = payload["quarter"].as_u64()?;
    let filing = views::company_filings(ctx)
        .into_iter()
        .find(|filing| filing.group == group)?;
    let report = if quarter == 0 {
        filing
            .annual
            .into_iter()
            .chain(filing.quarterly)
            .find(|s| i64::from(s.year) == year && s.quarter == 0)?
    } else {
        filing
            .quarterly
            .filter(|s| i64::from(s.year) == year && u64::from(s.quarter) == quarter)?
    };
    Some(json!({
        "kind": "filing", "group": group, "year": year, "quarter": quarter,
        "owned": filing.owned, "statement": exact(report),
        "inventory": (quarter != 0).then(|| exact(filing.quarterly_inventory)),
        "losses": (quarter != 0).then(|| exact(filing.quarterly_inventory_losses)),
        "reconciliation": (quarter != 0).then(|| exact(filing.quarterly_intragroup_reconciliation)),
        "shares": (quarter != 0).then(|| exact(filing.quarterly_share_changes))
    }))
}

pub(crate) fn exact(value: impl serde::Serialize) -> Value {
    fn stringify(value: &mut Value) {
        match value {
            Value::Number(n) => *value = Value::String(n.to_string()),
            Value::Array(items) => items.iter_mut().for_each(stringify),
            Value::Object(fields) => fields.values_mut().for_each(stringify),
            _ => {}
        }
    }
    let mut value = serde_json::to_value(value).expect("serializable public report");
    stringify(&mut value);
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_amounts_round_trip_as_decimal_strings() {
        assert_eq!(
            exact(
                json!({"value": i64::MAX, "pair": [i64::MIN, 0], "missing": null, "active": false})
            ),
            json!({"value": "9223372036854775807", "pair": ["-9223372036854775808", "0"], "missing": null, "active": false})
        );
    }
}
