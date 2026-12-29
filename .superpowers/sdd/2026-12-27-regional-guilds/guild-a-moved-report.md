# Report: guild package A on the repaired P4b

Tested: `claude/guild-a-moved` at `452e511d`, in a worktree and a build folder of its own. **Nothing was changed there and nothing was pushed there.** My session may push to its own branch only, so this report stands on `claude/relaxed-rubin-2zlkts`; take it over if you want it on the review head.

**Result: the move is sound. One test is red, and it is red on P4b alone too.**

**The red test: `investment::margin_tests::the_higher_grade_is_priced_at_the_town`** (289,381 for 406,981)

- It is red at `2e019296` as well, without any guild commit (`margin_tests` there: 5 run, 1 failed).
- Cause: `ed53c53e`, "A recipe without an aid is weighed once". `RecipeSite` now asks `!recipe.aids.is_empty()` before it weighs the run with an aid. The test gives its recipe an aid of quality **and an empty list of aids**, and expects the share of the higher grade for nothing.
- The rule looks right to me: a recipe that names no aid has none. The scene of the test is what no longer fits. It belongs to P4b, so I left it.
- Proposal, tried in the worktree and taken back (`margin_tests` 5 run, 5 passed): the recipe keeps its aids, each costs 1 at its nearest market, and the expected margin is less by that sum.

```diff
-    (recipe.aid_kind, recipe.inputs, recipe.aids) = (AidKind::Quality, vec![], vec![]);
-    let made = i64::from(recipe.outputs[0].quantity);
+    (recipe.aid_kind, recipe.inputs) = (AidKind::Quality, vec![]);
+    let (made, aids) = (i64::from(recipe.outputs[0].quantity), recipe.aids.clone());
@@ after the price of `better` is set
+    for line in &aids {
+        let cell = nearest(&v, line.good.0);
+        v.markets().price[cell] = 1;
+    }
+    let aid: i64 = aids.iter().map(|line| i64::from(line.quantity)).sum();
+    assert!(aid > 0, "a recipe without an aid has none of its share");
@@
-    let expected = made * net - wage + moved * (up_net - net);
+    let expected = made * net - wage + moved * (up_net - net) - aid;
```

**The places you changed by hand:** I read `founding.rs`, `repurpose`, `RepurposeFacility::apply`, `found_facility`, `open_producer`, `Opening::open`, `facilities.rs` and `insurance_guild`. I found no fault. Every way that opens a workshop in play goes through `founding::found`; the table's own `add` and `change_use` are not in a build without tests, and the client, which is such a build, compiles.

**Checks**

- The eleven and all places of your point 2 (whole modules, `investment`, `subsidies` and `state_projects` too): 226 run, 225 passed, 1 failed (above). The eleven are green.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- Client: tests with `guild` 2 run, 2 passed; fmt and `clippy --tests -- -D warnings` clean. `clippy --all-targets` needs the built `dist` and was not run.

**Not run:** the whole suite, the first day of a world (`start::`; its history founds workshops by the same way, green on my branch, not tried on this tree), the full map, the client's other tests.
