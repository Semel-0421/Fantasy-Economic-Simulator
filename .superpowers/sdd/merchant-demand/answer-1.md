# Answer to the BLOCKED question (from the lead, 2026-12-22)

Decision: **option A**, derived by the lead from the approved wholesaler design (`Docs/superpowers/specs/2026-12-09-wholesaler-design.md`: delivery is not a sale; a consignor is paid when a buyer takes the units and bears price and spoilage on the rest) and from the user's decision that merchants must count the demand of every factory and production facility. No new dealer is founded (B makes new agents and needs capital from somewhere: a rule nobody decided). The request-board pricing of C belongs to the request-board repair lane and is not changed here; note it in the report as found.

Build:
1. Where the destination cell has no dealer to sell to, or the dealer pays less, a detailed merchant may consign its own load in the cell, by the same path aggregate flows use for merchant-owned lots. It is paid when a facility (or any buyer) takes the units at the shelf price; unsold units stay on the shelf under its title, with the storage, spoilage and tax rules lots already have. No new money, no second purchase path.
2. The merchant values such a trip at no more than the facilities' caps (your `FacilityLack`), for no more than the units lacked, less the charges a consigned lot bears; it must not value units beyond the lack.
3. The shelf price of the consigned lot follows the cell's existing price rule. If the inflated price of an empty cell would stop the facilities from buying what the merchant brings (price above their cap), say so with numbers and stop with a question; do not change the price rule on your own.
4. Keep the dealer half you built. Commit in sensible steps.
5. A merchant must not pile up unsold consigned stock: when it weighs a trip it counts what already lies unsold in that cell under any merchant's title against the lack.
6. Tests as in the brief's step 4 (now including a destination without a dealer), the property tests, one test shown red without the change, then the 60-week probe of step 5.

Report as in the brief; append a section `## After answer 1`. Last line `END OF REPORT` (or `BLOCKED` with the question).
