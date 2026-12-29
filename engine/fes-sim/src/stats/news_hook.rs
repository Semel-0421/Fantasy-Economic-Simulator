use super::{publish_month, ArticleKind, NewsSignal};
use crate::agents::contract_system::{SupplyContractBroken, SupplyContractSigned};
use crate::agents::merchants::MerchantBankrupt;
use crate::agents::migration_system::EmancipationEnacted;
use crate::agents::production::FacilityBankrupt;
use crate::agents::research::{EraEntered, NodeFinished, PatentKept, RightSold};
use crate::agents::subsidies::SubsidyEnacted;
use crate::agents::{AgentTable, FacilityTable, GroupTable};
use crate::economy::coinage::NO_ISSUER;
use crate::economy::debasement::Debased;
use crate::economy::emergency::{EmergencyEnded, EmergencyStarted};
use crate::economy::recoinage::{RecoinageCompleted, RecoinageStarted};
use crate::economy::standard_coin::StandardCoinChanged;
use crate::stats::fraud::FraudDetected;
use crate::world::NodeTable;
use crate::SimContext;
use fes_core::WorldLevel;
use std::any::Any;

/// N1: (continent, or `None` for the nation's own; the nation; the kind) of an event about the money
/// or the research of a nation.
fn nation_news(event: &dyn Any) -> Option<(Option<i32>, i32, ArticleKind)> {
    if let Some(e) = event.downcast_ref::<StandardCoinChanged>() {
        return Some((
            Some(e.continent),
            e.issuer,
            ArticleKind::StandardCoinChanged,
        ));
    }
    let (nation, kind) = if let Some(e) = event.downcast_ref::<Debased>() {
        (e.nation, ArticleKind::Debasement)
    } else if let Some(e) = event.downcast_ref::<RecoinageStarted>() {
        (e.nation, ArticleKind::RecoinageStarted)
    } else if let Some(e) = event.downcast_ref::<RecoinageCompleted>() {
        (e.nation, ArticleKind::RecoinageCompleted)
    } else if let Some(e) = event.downcast_ref::<EmergencyStarted>() {
        (e.nation, ArticleKind::EmergencyStarted)
    } else if let Some(e) = event.downcast_ref::<NodeFinished>() {
        (e.nation, ArticleKind::NodeFinished)
    } else if let Some(e) = event.downcast_ref::<EraEntered>() {
        (e.nation, ArticleKind::EraEntered)
    } else if let Some(e) = event.downcast_ref::<PatentKept>() {
        (e.nation, ArticleKind::PatentKept)
    } else if let Some(e) = event.downcast_ref::<RightSold>() {
        (e.nation, ArticleKind::RightSold)
    } else {
        let e = event.downcast_ref::<EmergencyEnded>()?;
        (e.nation, ArticleKind::EmergencyEnded)
    };
    Some((None, nation, kind))
}

pub(crate) fn finish_week(ctx: &mut SimContext) {
    let Some(nodes) = ctx.services.try_get::<NodeTable>() else {
        return;
    };
    let Some(groups) = ctx.world.try_get::<GroupTable>() else {
        return;
    };
    let merchants = ctx.world.try_get::<AgentTable>();
    let facilities = ctx.world.try_get::<FacilityTable>();
    let at = |node: i32, subject, kind| {
        Some(NewsSignal {
            continent: *nodes.continent.get(node as usize)?,
            subject,
            kind,
            nation: None,
        })
    };
    let group = |g: i32, kind| at(*groups.node.get(g as usize)?, Some(g), kind);
    let merchant = |m: usize, kind| {
        let agents = merchants?;
        let g = *agents.group.get(m)?;
        at(*agents.home.get(m)?, (g >= 0).then_some(g), kind)
    };
    let party = |id: i32, kind| {
        if id >= 0 {
            group(id, kind)
        } else {
            merchant((!id) as usize, kind)
        }
    };
    let first_nation = nodes.level_start(WorldLevel::Nation);
    let mut signals = Vec::new();
    for e in ctx.events.turn_log() {
        let e = e.as_ref().as_any();
        if let Some((continent, nation, kind)) = nation_news(e) {
            let home = || nodes.continent[(first_nation + nation) as usize];
            signals.push(NewsSignal {
                continent: continent.unwrap_or_else(home),
                subject: None,
                kind,
                nation: (nation != NO_ISSUER).then_some(nation),
            });
            continue;
        }
        let parties = e
            .downcast_ref::<SupplyContractSigned>()
            .map(|c| (c.seller, c.buyer, ArticleKind::Contract))
            .or_else(|| {
                e.downcast_ref::<SupplyContractBroken>()
                    .map(|c| (c.seller, c.buyer, ArticleKind::ContractBroken))
            });
        if let Some((seller, buyer, kind)) = parties {
            signals.extend(party(seller, kind));
            signals.extend(party(buyer, kind));
            continue;
        }
        let signal = if let Some(e) = e.downcast_ref::<FacilityBankrupt>() {
            // A replacement operator may already own this site when the event is delivered.
            facilities
                .and_then(|f| f.node.get(e.facility as usize))
                .and_then(|&n| at(n, None, ArticleKind::Bankruptcy))
        } else if let Some(e) = e.downcast_ref::<MerchantBankrupt>() {
            merchant(e.merchant as usize, ArticleKind::Bankruptcy)
        } else if let Some(e) = e.downcast_ref::<FraudDetected>() {
            group(e.group, ArticleKind::FraudDetected)
        } else if let Some(e) = e.downcast_ref::<SubsidyEnacted>() {
            at(e.nation, None, ArticleKind::StateDecision)
        } else if let Some(e) = e.downcast_ref::<EmancipationEnacted>() {
            at(e.nation, None, ArticleKind::StateDecision)
        } else {
            None
        };
        signals.extend(signal);
    }
    if !signals.is_empty() {
        let pending = &mut ctx.world.newspapers.pending;
        pending.extend(signals);
        pending.sort_unstable();
        pending.dedup();
    }
    publish_month(ctx);
}
