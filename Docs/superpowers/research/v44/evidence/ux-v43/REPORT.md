# V43 live frontend

Run Play-V43.cmd with Node.js on Windows. Close the console to stop the loopback server. [Screens](gallery.html) · [Korean report](REPORT.ko.md) · [Counts](analysis.json).

The standalone build reuses V41 artwork, styles and interaction patterns with the V42 Rust WASM binary, engine CSV files and scenario definitions. No V41 simulation or fabricated market history runs. The topology drawing is schematic. Hiring, rankings and the facility management workflow are disabled. Some engine commands have no corresponding screen. This is separate from the current refactoring tree and Tauri. Goods settle on step, travel advances automatically and equity execution prices can change.

One blind browser agent completed 520 weekly advances from turn 26 to 546. The recorded 1,678 clicks include 469 shop paging clicks. Final cash was 13,647 G with 10 units on consignment. The score was 53/80. The V39 reading and click estimate is 116.75 minutes, excluding deliberation and engine waits. Run node analyse.cjs to audit the trace.

The agent stayed on its initial page. Separate checks cover the first scenario sale, share and bond purchase, deposits and withdrawals, a loan request, free save and restore, travel preview and selection recovery. The later fixes have no second decade run. Selling securities, all licence outcomes and longer loan repayment need further coverage. See check3.log, bankcheck.log, story2.log and return.log.
