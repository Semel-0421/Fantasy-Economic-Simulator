//! DEC-139: which facilities count against `investment.max_per_node`. The node-level behaviour is
//! tested next to the investor (`agents/investment/cap_tests.rs`).
use fes_core::IndustryTier;
use fes_sim::agents::investment::counts_toward_node_cap;

#[test]
fn primary_does_not_count_toward_the_cap() {
    assert!(!counts_toward_node_cap(IndustryTier::Primary));
    assert!(counts_toward_node_cap(IndustryTier::Secondary));
    assert!(counts_toward_node_cap(IndustryTier::Tertiary));
}
