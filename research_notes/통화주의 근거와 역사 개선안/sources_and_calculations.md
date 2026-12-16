# Notes: monetarism basis and historical improvements (2026-12-16)

## Read in the original
- Friedman 1968 pp. 11, 13-17: initial effects 2-5 years, full adjustment about two decades; 3-5% on currency plus all commercial bank deposits; footnote 2%; offset only major disturbances; lags 6-15 months.
- Bordo 2026 (whole); Nelson 2007 (pp. 8-9, 19, 28-31); Tavlas 20102 pp. 6-8, 20103 pp. 20-28 (six rules of November 1933; preferred fixed quantity; Simons 1936 moves to the price level).
- Chen et al. 2026: coin (GBP m) 1561 1.45, 1600 3.5, 1643 9, 1700 16, 1790 49; broad 1700 19, 1790 134.
- Palma 2016: real coin 12.4 (1695), 9.0 (1697). Palma 2019: coin 2m (1550) to 44m (1790), prices less than tripled.
- Munro WP 456 p. 12-13: England 174.94 (1542) to 265.26 (1553-54); Flanders +151.51% and +60.72%. WP 361, 355; 99-02: Central European silver 17,447 kg (1471-80), 52,525 kg (1531-40) a year.
- Brzezinski et al. (CEPR DP14089 v4): abstract, sections 3.1-3.2.3.
- Roberds & Velde 2014-9 section on Amsterdam: 82% average, citing Dehing & 't Hart 1997 p. 49.
- McCloskey & Nash 1984 pp. 180-183: Oxford 1618-44 11.3% a year, Namur 14%, Diest 10.9-18.1%.
- Not machine-readable: the decimals of the 1961 acceptance commission in the Bank of England scan ("It%").

## Calculations
- Price step at rest (one good): a*p*r = k(r-1), p = (D-S)/(D+S), D = r^-e, a 0.25, k 0.02, max step 0.15; glut r = S^(-1/e). e = 0.6 and 1.5.
- Anchor after 30 years: 1.03^30 = 2.43; divided by (1+y)^30.
- Years for the path to absorb an excess x: ln(1+x)/ln 1.03.
- Hoard share of idle money in a year: 1 - (1 - h(1-q))^52. This ignores new idle money and release.
- Lagged anchor: g = 1 - 0.5^(1/half-life); steady gap = weekly growth / g.

## Engine facts (codex/plan3-impl, 7107e64)
- economy/currency.rs update_rates: price_index = money_total / baseline_money_total.
- agents/finance_system.rs publish: money_total set once a year.
- stats/price_index.rs: fixed-basket Laspeyres index, separate from the anchor.
