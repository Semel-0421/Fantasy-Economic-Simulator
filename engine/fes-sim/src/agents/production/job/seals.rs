//! What a workshop's batch says of its origin, and the seals its goods get (plan of the guilds, R15).
use super::ProductionJob;
use crate::agents::production::lines::INPUT_LINE;
use fes_core::GoodId;

impl ProductionJob<'_> {
    /// What is used from now on belongs to line `k`. Seed the workshop makes itself and aids are no
    /// ingredients.
    pub(super) fn begin_line(&mut self, f: usize, k: usize) {
        let lines = self.lines;
        let base = |line: usize| GoodId(lines.good[line]).base_index();
        let mut makes = self.range(f).filter(|&line| lines.is_input[line] == 0);
        let is_ingredient =
            lines.is_input[k] == INPUT_LINE && makes.all(|out| base(out) != base(k));
        self.names.begin_line(base(k), is_ingredient);
    }
}
