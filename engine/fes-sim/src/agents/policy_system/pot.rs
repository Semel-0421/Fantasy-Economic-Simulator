//! What the splendid gain in the national review (splendour design SV1 to SV4).
use super::{stance, Review, VoteFacts, Votes};
use crate::agents::dispositions::Dispositions;
use crate::agents::splendour::voice::{pot_parts, shown};
use crate::agents::splendour::Host;
use crate::agents::GroupTable;
use crate::commands::facility::player_company;

impl Review<'_> {
    /// Shares out a part of the voice of all counted so far in the nation, by what each showed in the
    /// year. `home` takes what a group weighs in the nation of its seat.
    pub(super) fn count_pot(
        &self,
        n: usize,
        facts: VoteFacts,
        votes: &mut Votes,
        home: &mut [i64],
    ) {
        let types = self.world.get::<Dispositions>();
        let player = player_company(self.world.get::<GroupTable>());
        let (hosts, years) = shown(self.world, self.services, n as i32);
        let voice = self.config.splendour.voice_permille;
        let parts = pot_parts(votes.total[n], &years, voice);
        for (host, part) in hosts.into_iter().zip(parts) {
            match host {
                Host::House(node) => {
                    votes.count_ruler(n, part, stance(types.ruler(node), facts));
                }
                Host::Owner(group) => self.count_firm((group, n), part, votes, home),
                Host::Player(_) => self.count_firm((player, n), part, votes, home),
                Host::Place(_) => {}
            }
        }
    }

    /// A firm that holds nothing in the nation abstains.
    fn count_firm(
        &self,
        (group, nation): (i32, usize),
        part: i64,
        votes: &mut Votes,
        home: &mut [i64],
    ) {
        if self.is_home(group, nation as i32) {
            home[group as usize] += part;
        }
        match self.holding_of(group, nation as i32) {
            Some(holding) => self.cast(holding, part, votes),
            None => votes.total[nation] += part,
        }
    }
}
