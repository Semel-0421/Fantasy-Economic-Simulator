# Question on R16: is the premium part of the price?

R15 does not wait for this; I go on with it. **R16 needs your answer to point 1.**

**1. The design is silent.** PN5 says how high the premium is, the plan says that "the premium goes to the owner of the lot in the same payment". Neither says whether these are taken from it:

- the luxury tax of the households,
- the commission of the shop: the market operator's (`preview_commission`) and the dealer's of an agency (`agency::settle_sale`, from `gross`).

**My proposal: the premium is part of the price.** One payment, one goods record with `units x price x (1000 + premium) / 1000`. The luxury tax, both commissions and company tax are then taken from the full amount, and the owner of the lot gets the rest, as with any sale.

- The luxury tax is a tax on what is paid for a luxury, and the premium is paid for one.
- Every way a shop sells takes its deductions from the value of the goods record already. With one value nothing can be deducted twice or forgotten. A premium beside the price needs a payment of its own, and company tax, books and dues must then learn of it.
- Noble houses pay no luxury tax today; that stays so.

The other way: tax and commissions from the shelf price only, the whole premium to the owner. It favours the owner by the tax rate and the commission of the premium, and it needs the second payment.

The price in the shop does not move by the premium in either case: `price` stays, and what the price of next week is reckoned from counts units, not coins.

**2. How I read the plan where two names of one good stand on one shelf.** I build this unless you object: the wish is one for the good, so the stock is that of all names of the good together, and each name's highest premium is that of its own guild. The cheaper name is then the one of the open guild.

**For R15, settled without a question**

- *Which methods count for "may be named".* The era design, section 12, answers it: "a recipe of the loaded era" becomes "a method the nation has finished". It asks the research of the nation, never a workshop, and a name once possible stays so.
- *What counts as "down to the raw good".* The figures in PN2 hold only if a raw good must be a specialty of the region; that a farm could stand there is not enough. With that reading I get your figures from the data of the full map, exactly: era 1: 0 to 4, median 1, 16 of 50 without; era 2: 0 to 10, 4, one; era 3: 0 to 14, 5; era 4: 0 to 19, 6. With the wider reading era 1 leaves 9 regions without, not 16.
