use super::{publish_month, ArticleKind, NewsSignal};
use crate::agents::contract_system::{SupplyContractBroken, SupplyContractSigned};
use crate::agents::merchants::MerchantBankrupt;
use crate::agents::migration_system::EmancipationEnacted;
use crate::agents::policy_system::MintingPolicyChanged;
use crate::agents::production::FacilityBankrupt;
use crate::agents::subsidies::SubsidyEnacted;
use crate::agents::{AgentTable, FacilityTable, GroupTable};
use crate::stats::fraud::FraudDetected;
use crate::world::NodeTable;
use crate::SimContext;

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
    let mut signals = Vec::new();
    for e in ctx.events.turn_log() {
        let e = e.as_ref().as_any();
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
        } else if let Some(e) = e.downcast_ref::<MintingPolicyChanged>() {
            Some(NewsSignal {
                continent: e.continent,
                subject: None,
                kind: ArticleKind::StateDecision,
            })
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
