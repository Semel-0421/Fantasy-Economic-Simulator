//! Public construction reports and the player's displays of splendour.
use crate::{session::Refusal, trade};
use fes_data::defs::GoodTags;
use fes_sim::{
    PlayerCommand, SimContext, SimEventRecord, Simulation,
    agents::player::PlayerState,
    commands::support::{known_good, nodes},
    views,
    world::{NodeBanks, TileWorks, WorkHolder},
};
use serde_json::{Value, json};

const INVALID: &str = "전시할 품목과 수량을 확인하세요.";
const MISSING_RESULT: &str = "전시 수량을 확인할 수 없습니다.";

pub fn settlement(town: &views::SettlementView) -> Value {
    let chest = town.chest.map(|chest| {
        json!({
            "coins":trade::amount(chest.coins),"room":trade::amount(chest.room),
            "given":trade::amount(chest.given),"paid":trade::amount(chest.paid)
        })
    });
    let show = town.splendour;
    json!({
        "chest":chest,
        "splendour":{"perThousand":trade::amount(show.per_thousand),"rank":show.rank,"peers":show.peers}
    })
}

pub fn works(ctx: &SimContext, base_keys: &[Option<&str>]) -> Value {
    let db = &ctx.services.database;
    let works = ctx
        .world
        .try_get::<TileWorks>()
        .into_iter()
        .flat_map(TileWorks::sites);
    let sites: Vec<_> = views::sites(ctx)
        .into_iter()
        .zip(works)
        .map(|(site,(work, open))| {
            let lacks: Vec<_> = site
                .lacks
                .iter()
                .filter_map(|&(base, quantity)| {
                    let key = base_keys.get(base as usize).copied().flatten()?;
                    Some(json!({"good":base,"key":key,"quantity":quantity}))
                })
                .collect();
            let mut row = json!({
                "kind":site.kind,"place":site.place,"holder":site.holder,"steps":site.steps,
                "weeks":site.weeks,"rest":site.rest,"unknownMaterials":lacks.len()!=site.lacks.len(),
                "lacks":lacks
            });
            if work.holder == WorkHolder::Player && work.kind.is_on_road() {
                row["road"] = json!({"destination":work.to,"continent":nodes(ctx).continent[work.from as usize],
                    "estimate":open.price.to_string(),"remaining":open.promised().to_string()});
            }
            row
        })
        .collect();
    let player = ctx.world.get::<PlayerState>();
    let at = (!player.is_travelling()
        && ctx
            .services
            .get::<NodeBanks>()
            .nation_of(nodes(ctx), player.node)
            >= 0)
        .then_some(player.node);
    let choices: Vec<_> = views::cargo(ctx)
        .cart
        .into_iter()
        .filter_map(|(good, quantity)| {
            if at.is_none() || !known_good(ctx, good) {
                return None;
            }
            let command = PlayerCommand::ShowGoods { good, quantity: 1 }.into_command();
            if command.validate(ctx).reject().is_some() {
                return None;
            }
            let def = &db.goods[good as usize];
            let treasure = def.tags.has(GoodTags::TREASURE);
            Some(json!({"good":good,"key":def.key(),"quantity":quantity,"treasure":treasure}))
        })
        .collect();
    let held: Vec<_> = views::on_show(&ctx.world)
        .into_iter()
        .map(|row| {
            json!({
                "place":row.place,"good":row.good,"quantity":row.quantity,
                "key":db.goods[row.good as usize].key()
            })
        })
        .collect();
    json!({"sites":sites,"show":{"place":at,"choices":choices,"held":held}})
}

pub(crate) fn show_command(payload: &Value) -> Result<PlayerCommand, &'static str> {
    if payload.as_object().ok_or(INVALID)?.len() != 3 {
        return Err(INVALID);
    }
    let field = |key: &str| {
        payload[key]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or(INVALID)
    };
    let good = field("good")?;
    let quantity = field("quantity")?;
    if good < 0 || quantity <= 0 {
        return Err(INVALID);
    }
    match payload["kind"].as_str() {
        Some("ShowGoods") => Ok(PlayerCommand::ShowGoods { good, quantity }),
        Some("TakeBackTreasure") => Ok(PlayerCommand::TakeBackTreasure { good, quantity }),
        _ => Err(INVALID),
    }
}

pub fn operate(game: &mut Simulation, payload: &Value, commit: bool) -> Result<Value, Refusal> {
    let requested = show_command(payload)?;
    let (good, quantity, taking_back) = match requested {
        PlayerCommand::ShowGoods { good, quantity } => (good, quantity, false),
        PlayerCommand::TakeBackTreasure { good, quantity } => (good, quantity, true),
        _ => return Err(INVALID.into()),
    };
    let cmd = requested.clone().into_command();
    if let Some(reason) = game.preview(cmd.as_ref()).reject() {
        return Err(reason.into());
    }
    let ctx = game.context();
    let place = ctx.world.get::<PlayerState>().node;
    let def = &ctx.services.database.goods[good as usize];
    let treasure = def.tags.has(GoodTags::TREASURE);
    let key = def.key();
    let before = trade::holding(&views::cargo(ctx), good);
    let projected = game.preview_queued(cmd.as_ref());
    if let Some(reason) = projected.error {
        return Err(reason.into());
    }
    let after = trade::holding(&projected.cargo, good);
    let filled = if taking_back {
        after - before
    } else {
        before - after
    };
    if !(1..=quantity).contains(&filled) {
        return Err(MISSING_RESULT.into());
    }

    let mut row = json!({
        "action":"show","kind":payload["kind"],"good":good,"key":key,"place":place,
        "quantity":quantity,"filled":filled,"treasure":treasure,"balance":trade::amount(trade::cash(&projected.purse)?)
    });
    if commit {
        let report = crate::counter::run_week(game, requested)?;
        if !taking_back {
            let shown = report
                .events
                .iter()
                .find_map(|event| match event {
                    SimEventRecord::GoodsShown(shown)
                        if shown.node == place && shown.good == good =>
                    {
                        Some(shown)
                    }
                    _ => None,
                })
                .ok_or(MISSING_RESULT)?;
            row["filled"] = json!(shown.quantity);
        }
        row["messages"] = crate::story::messages(&report);
    }
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_preview_reports_partial_fill_without_moving_goods() -> Result<(), String> {
        use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};

        let mut fixture = trade::Game::new()?;
        let place = fixture.0.context().world.get::<PlayerState>().node;
        crate::region_tests::visit(&mut fixture, place, |ctx| {
            let key = ctx
                .services
                .database
                .goods
                .iter()
                .enumerate()
                .find(|&(id, def)| known_good(ctx, id as i32) && def.tags.has(GoodTags::TREASURE))
                .expect("a first-era treasure")
                .0 as i32;
            ctx.world
                .get_mut::<CargoTable>()
                .add_with_basis(PLAYER_CART, key, 2, None);
        })?;
        let mut game = fixture.0;
        crate::immediate::open(&mut game)?;
        let key = views::cargo(game.context())
            .cart
            .iter()
            .find(|(good, _)| {
                game.context().services.database.goods[*good as usize]
                    .tags
                    .has(GoodTags::TREASURE)
            })
            .expect("treasure loaded")
            .0;
        let turn = game.turn();
        let order = json!({"kind":"ShowGoods","good":key,"quantity":3});
        let result = operate(&mut game, &order, false).expect("a valid display preview");
        assert_eq!(result["place"], place);
        assert_eq!(result["quantity"], 3);
        assert_eq!(result["filled"], 2);
        assert_eq!(result["treasure"], true);
        assert_eq!(game.turn(), turn);
        assert_eq!(trade::holding(&views::cargo(game.context()), key), 2);
        assert!(views::on_show(game.world()).is_empty());
        let shown = operate(&mut game, &order, true)?;
        assert_eq!(shown["filled"], 2);
        assert_eq!(game.turn(), turn + 1);
        crate::immediate::open(&mut game)?;
        let recall = json!({"kind":"TakeBackTreasure","good":key,"quantity":3});
        assert_eq!(operate(&mut game, &recall, false)?["filled"], 2);
        assert_eq!(views::on_show(game.world())[0].quantity, 2);
        assert_eq!(operate(&mut game, &recall, true)?["filled"], 2);
        assert_eq!(game.turn(), turn + 2);
        assert!(views::on_show(game.world()).is_empty());
        Ok(())
    }

    #[test]
    fn show_command_accepts_only_supported_orders_and_positive_units() {
        assert_eq!(
            show_command(&json!({"kind":"ShowGoods","good":0,"quantity":2})),
            Ok(PlayerCommand::ShowGoods {
                good: 0,
                quantity: 2
            })
        );
        assert_eq!(
            show_command(&json!({"kind":"TakeBackTreasure","good":4,"quantity":1})),
            Ok(PlayerCommand::TakeBackTreasure {
                good: 4,
                quantity: 1
            })
        );
        for bad in [
            json!({"kind":"ShowGoods","good":-1,"quantity":1}),
            json!({"kind":"ShowGoods","good":0,"quantity":0}),
            json!({"kind":"ShowGoods","good":0,"quantity":2147483648_u64}),
            json!({"kind":"ShowGoods","good":0,"quantity":"1"}),
            json!({"kind":"ShowGoods","good":0,"quantity":1,"place":99}),
            json!({"kind":"BuildRoad","good":0,"quantity":1}),
        ] {
            assert!(show_command(&bad).is_err(), "{bad}");
        }
    }
}
