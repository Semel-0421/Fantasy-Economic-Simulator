#!/usr/bin/env python3
"""Model check of 2026-12-23-merchant-exits-design.md (section 11 names this file).

Plain Python 3, standard library only, fixed seeds, no engine code:
    python3 Docs/superpowers/specs/2026-12-23-merchant-exits-model.py

1. Recomputes the worked examples and asserts the stated sums.
2. Runs random sequences of all rules of Part E and of the bankruptcy that follows,
   and asserts the properties of section 11 after every step.
3. Drives a row out of every state of section 9 when nothing good ever happens to it.
4. Removes one rule at a time and requires that the checks of 2 fail.

Limits: one currency; one company at a time; whole lots; no spin-off claim, no aggregate mode,
no storage, no guarantor; dealer bids and market prices are random numbers.
"""
import random
import sys
from collections import Counter

RANKS = ("wage", "client", "tax", "oper", "loan", "capital")  # 2, 3, 4, 6, 7, 8 of section 6.4
REMOVED = set()  # part 4: names of rules that are switched off
SEEN = Counter()  # property -> sequences that exercised it
TOUCHED = set()


def check(name, ok, *detail):
    TOUCHED.add(name)
    if not ok:
        raise AssertionError(name, *detail)


def split(total, weights):
    """Largest remainder, row order for ties, equal parts when every weight is 0."""
    if not weights:
        return []
    if not sum(weights):
        weights = [1] * len(weights)
    whole = sum(weights)
    parts = [total * w // whole for w in weights]
    order = sorted(range(len(parts)), key=lambda i: -(total * weights[i] % whole))
    for i in order[: total - sum(parts)]:
        parts[i] += 1
    return parts


class Debt:
    def __init__(self, kind, amount, tag=None, creditor=None, old=False, age=0):
        self.kind, self.amount, self.tag = kind, amount, tag
        self.creditor, self.old, self.age = creditor, old, age
        self.debtor, self.lost = None, False  # used for what a former partner owes its company

    def cut(self, amount):
        self.amount -= amount
        return Debt(self.kind, amount, None, self.creditor, self.old, self.age)


class Lot:
    def __init__(self, cost, market):
        self.cost, self.market = cost, market

    value = property(lambda s: min(s.cost, s.market))


def total(debts):
    return sum(d.amount for d in debts)


def value(lots):
    return sum(lot.value for lot in lots)


class Party:
    """Anything that holds coins. Coins move only through `move`."""

    def __init__(self, coins=0):
        self.coins = coins


def move(payer, payee, amount):
    check("no balance and no saved figure below zero", 0 <= amount <= payer.coins, amount)
    payer.coins -= amount
    payee.coins += amount


class World(Party):
    """Households, treasury, banks, clients and dealers, with the record of every debt."""

    def __init__(self):
        super().__init__(10**9)
        self.accrued, self.paid, self.written = Counter(), Counter(), Counter()

    def owe(self, debts, kind, amount, **more):
        if amount:
            self.accrued[kind] += amount
            debts.append(Debt(kind, amount, **more))

    def pay(self, payer, debt, amount):
        if debt.creditor:
            debt.creditor.receive_own(payer, amount)
        else:
            move(payer, self, amount)
        debt.amount -= amount
        self.paid[debt.kind] += amount

    def cancel(self, debt, amount):
        debt.amount -= amount
        self.paid[debt.kind] += amount

    def write_off(self, debt):
        self.written[debt.kind] += debt.amount
        debt.amount = 0


class Estate(Party):
    def __init__(self, world, group):
        super().__init__()
        self.world, self.group, self.lots, self.batches = world, group, [], []

    def receive_own(self, payer, amount):
        move(payer, self, amount)
        self.pay_out()

    def pay_out(self):
        for claims in self.batches:
            pay_ranked(self.world, self, claims, recovered=True)
        self.batches = [c for c in self.batches if total(c)]
        if not self.batches:
            move(self, self.group, self.coins)


def pay_ranked(world, payer, debts, recovered=False):
    """Section 6.4: rank by rank; pro rata inside the ranks of the loan and of capital debts."""
    for kind in RANKS:
        same = [d for d in debts if d.kind == kind and d.amount]
        pot = min(payer.coins, total(same))
        if kind in ("loan", "capital"):
            parts = split(pot, [d.amount for d in same])
        else:
            parts, left = [], pot
            for debt in sorted(same, key=lambda d: -d.age):
                parts.append(min(left, debt.amount))
                left -= parts[-1]
            same.sort(key=lambda d: -d.age)
        for debt, part in zip(same, parts):
            if recovered:
                world.written[debt.kind] -= part
            world.pay(payer, debt, part)
            if debt.tag:
                debt.tag.A += part


class Row(Party):
    def __init__(self, coins=0, S=0, S0=None, A=0, K=0, F=0, Z=0, X=0, lots=(), vehicle=0, bid=None,
                 own=(), partner=True, share=500):
        super().__init__(coins)
        self.S, self.S0 = S, S if S0 is None else S0
        self.A, self.K, self.F, self.Z, self.X = A, K, F, Z, X
        self.lots = [Lot(x, x) if isinstance(x, int) else x for x in lots]
        self.vehicle, self.bid = vehicle, vehicle if bid is None else bid
        self.own, self.partner, self.share = list(own), partner, share
        self.company, self.marked, self.dormant, self.falls = None, False, False, 0
        self.group, self.estate, self.former = Party(), None, None

    @property
    def D(self):
        tagged = [d for d in self.company.debts if d.tag is self] if self.company else []
        return total(self.own) + total(tagged)

    @property
    def cover(self):  # N of section 5.3
        return self.coins + self.F + self.Z + value(self.lots) - self.A - self.D

    @property
    def own_left(self):  # K*
        return min(self.K, max(0, self.cover + self.X))

    @property
    def profit(self):  # P
        return self.coins + self.F - self.A - self.K - self.D

    @property
    def loss(self):  # L
        return self.A + self.D - self.F - self.coins - self.Z - sum(x.cost for x in self.lots)

    @property
    def holding(self):  # h
        return self.coins + self.Z + value(self.lots) + self.vehicle - total(self.own)

    def receive_own(self, payer, amount):
        """A distribution, or a capital debt paid back: the row's own money (5.7)."""
        if self.company and amount:
            if "X" not in REMOVED:
                self.X = max(0, self.own_left - self.cover)
            before = self.own_left
            self.K += amount
            move(payer, self, amount)
            check("own money paid to a member stays its own", self.own_left == before + amount)
        else:
            move(payer, self, amount)

    def clear_account(self):
        self.S = self.S0 = self.A = self.K = self.F = self.X = 0
        for debt in self.company.debts:
            debt.tag = None if debt.tag is self else debt.tag
        self.company, self.marked = None, False


class Company(Party):
    def __init__(self, world, coins=0, rows=(), W=100, wage=0, ceiling=5, limit=3, reserve=0):
        super().__init__(coins)
        self.world, self.rows, self.debts, self.lots = world, [], [], []
        self.claims = []  # what former partners owe (F15), kept after a write-off for recoveries
        self.W, self.wage, self.ceiling, self.limit, self.reserve = W, wage, ceiling, limit, reserve
        self.deposits = self.tax_due = self.Z = self.receivable = 0
        self.heir = None
        for row in rows:
            self.join(row)

    def join(self, row):
        row.company = self
        self.rows.append(row)

    def owe(self, kind, amount, **more):
        self.world.owe(self.debts, kind, amount, **more)

    def receive_own(self, payer, amount):
        move(payer, self, amount)

    # -- figures of 5.3, 5.5 and 5.7 -------------------------------------------------------------
    partners = property(lambda s: [r for r in s.rows if r.partner])
    capital = property(lambda s: [d for d in s.debts if d.kind == "capital" and d.amount])
    due = property(lambda s: [d for d in s.debts if d.kind != "capital" and d.amount])
    expected = property(lambda s: total(d for d in s.claims if not d.lost))

    @property
    def equity(self):  # E
        rows = sum(r.holding - r.own_left for r in self.rows)
        return (self.coins + value(self.lots) + self.Z + rows + self.expected - total(self.debts)
                - self.deposits - self.tax_due)

    @property
    def gain(self):  # G
        return self.equity - sum(r.S for r in self.partners)

    def parts(self, gain=None):
        """C of every partner; the parts add up to E."""
        gain = self.gain if gain is None else gain
        by_stake = gain >= 0 or "S0" in REMOVED
        weights = [r.S if by_stake else r.S0 for r in self.partners]
        sign = 1 if gain >= 0 else -1
        return [r.S + sign * x for r, x in zip(self.partners, split(abs(gain), weights))]

    @property
    def free(self):
        return max(0, self.coins - self.wage - total(self.due))

    @property
    def payable(self):
        if "deposits" in REMOVED:
            return self.free
        return max(0, self.coins - self.wage - total(self.due) - self.deposits - self.tax_due)

    def left_after(self, amount=0):
        """Distributable coins if `amount` went to the partners first; may be negative."""
        parts = dict(zip(self.partners, split(amount, [r.S for r in self.partners])))
        if "lack" in REMOVED:
            parts = {}
        kept = sum(max(0, self.W - r.coins - parts.get(r, 0)) for r in self.rows)
        return self.payable - amount - kept - self.reserve * self.wage

    distributable = property(lambda s: max(0, s.left_after()))

    # -- 5.4 -------------------------------------------------------------------------------------
    def outlay(self, row, amount):
        """The company pays a cost of the row: capital."""
        paid = min(amount, self.coins)
        move(self, self.world, paid)
        row.A += paid
        return paid

    def return_capital(self, row, limit):
        amount = min(row.A, max(0, limit))
        move(row, self, amount)
        row.A -= amount
        return amount

    def call(self):
        """Every open debt of the company except capital debts."""
        profits, gain = [r.profit for r in self.rows], self.gain
        worth = self.worth()
        need = max(0, total(self.due) - self.coins)
        for row in self.rows:
            need -= self.return_capital(row, min(need, row.coins - row.own_left))
        if "unshared" not in REMOVED:
            for row in self.rows:
                amount = min(need, max(0, row.coins - row.A - row.own_left))
                move(row, self, amount)
                row.F += amount
                need -= amount
        first = split(need, [r.S0 for r in self.partners])
        for limits in (first, None):
            for i, row in enumerate(self.partners):
                amount = min(need, limits[i] if limits else need, row.own_left, row.coins)
                move(row, self, amount)
                row.K -= amount
                row.S += amount
                need -= amount
        pay_ranked(self.world, self, self.due)
        check("a call changes neither P nor E - sum of S",
              [r.profit for r in self.rows] == profits, profits)
        check("a call changes neither P nor E - sum of S", self.gain == gain, self.gain, gain)
        if self.due:
            left = self.coins + sum(r.coins if r.partner else max(0, r.coins - r.own_left)
                                    for r in self.rows)
            check("a debt stays open only when no coin is left", left == 0, left)
        if gain < 0:
            check("who paid a call bears no larger part of a deficit", self.worth() == worth)

    def worth(self):
        """What each member would leave with now: C + K*, or K* without a stake."""
        parts = iter(self.parts())
        return [r.own_left + (next(parts) if r.partner else 0) for r in self.rows]

    def top_up(self):
        for row in self.rows:
            amount = min(self.W - row.coins, self.ceiling * self.W - row.A, self.free)
            if amount > 0 and not row.marked:
                move(self, row, amount)
                row.A += amount
            check("a member below W is topped up while there are coins and room",
                  row.marked or row.coins >= self.W or not self.free
                  or row.A >= self.ceiling * self.W)

    def levy(self, buffer, permille):
        for row in self.rows:
            amount = max(0, min(row.own_left, row.coins) - buffer) * permille // 1000
            before, equity = row.own_left, self.equity
            move(row, self.world, amount)
            row.K -= amount
            check("the levy takes own capital only",
                  row.own_left == before - amount and self.equity == equity)

    # -- 5.6 and 5.7 -----------------------------------------------------------------------------
    def settle(self):
        equity, given = self.equity, 0
        for row in self.rows:
            profit, own, e = row.profit, row.own_left, 0
            if profit > 0:
                e = row.share * profit // 1000
                row.K += profit - e
                row.X = 0
                given += profit - e
            back = min(row.A, row.F)
            row.A -= back
            row.F -= back
            amount = max(0, e - row.F)
            row.F = max(0, row.F - e)
            move(row, self, amount)
            self.return_capital(row, row.coins - max(self.W, row.own_left))
            if "two passes" in REMOVED:
                self.pay_unshared([row])
            check("a settlement gives a row its working share and nothing else",
                  row.own_left == own + max(0, profit - e) if profit > 0 else row.own_left == own)
            if profit > 0:
                check("coins + F = A + K + D after a positive profit", row.profit == 0)
        if "two passes" not in REMOVED:
            self.pay_unshared(self.rows)
        check("a settlement gives a row its working share and nothing else",
              self.equity == equity - given, self.equity, equity, given)

    def pay_unshared(self, rows):
        for row in rows:
            amount = min(row.F, self.payable)
            move(self, row, amount)
            row.F -= amount
            self.check_kept(amount)

    def check_kept(self, amount):
        if amount:
            check("no payment out of deposits, tax due or wages",
                  self.coins >= self.deposits + self.tax_due + self.wage + total(self.due))

    def pay_capital_debts(self):
        while self.capital and self.distributable:
            debt = self.capital[0]
            amount = min(debt.amount, self.distributable)
            equity = self.equity
            self.world.pay(self, debt, amount)
            self.check_kept(amount)
            check("a capital debt paid leaves E as it was", self.equity == equity)

    def distribute(self):
        """The largest B that leaves what the rows lack to W after it."""
        low, high = 0, max(0, min(self.gain, self.payable))
        while low < high:
            middle = (low + high + 1) // 2
            low, high = (middle, high) if self.left_after(middle) >= 0 else (low, middle - 1)
        amount = low if self.left_after() >= 0 else 0
        worth, equity = self.worth(), self.equity
        if amount:
            for row, part in zip(self.partners, split(amount, [r.S for r in self.partners])):
                row.receive_own(self, part)
            self.check_kept(amount)
            check("a payout changes the form of what a partner owns, not the sum",
                  self.equity == equity - amount
                  and all(abs(a - b) <= 1 for a, b in zip(worth, self.worth())))
            if "lack" not in REMOVED:
                amount += self.distribute()  # a coin that rounding left
        return amount

    def check_after_opening(self):
        check("no distributable coins above the sum of stakes after an opening",
              min(max(0, self.gain), self.distributable) == 0, self.gain, self.distributable)
        check("no open capital debt beside distributable coins after an opening",
              not self.capital or not self.distributable)
        check("no open F beside payable coins after an opening",
              not self.payable or not any(r.F for r in self.rows))

    # -- 5.8 -------------------------------------------------------------------------------------
    def leave(self, row, group_pays=True, blocked=False):
        """`row` has settled. Returns what it left with, for the examples."""
        self.return_capital(row, row.coins - row.own_left)
        self.call()
        last = len(self.rows) == 1
        if last and not blocked:
            self.assess()
            self.call()
        uncounted = self.uncounted(row)
        due = own = row.own_left
        successor = last and total(self.old) and self.brings() >= 0
        if row.partner:
            due += self.parts(self.gain + uncounted)[self.partners.index(row)]
        part, equity = due - own, self.equity
        others = [w for r, w in zip(self.rows, self.worth()) if r is not row]
        remaining = [r for r in self.rows if r is not row]
        if last and blocked:
            return self.retain(row, due)
        claim = taken = priced = severance = cancelled = short = passed = 0
        if last:
            row.lots += self.lots
            self.lots = []
            cancelled, taken = self.close_books(row, total(self.old) - uncounted)
            passed = self.pass_claims(row, row)
        elif due >= row.holding:
            paid = min(due - row.holding, self.payable)
            move(self, row, paid)
            self.check_kept(paid)
            claim = due - row.holding
            self.owe("capital", claim, creditor=row)
        else:
            self.hand_over(row, due)
            cancelled, taken = self.take_over(row, row.holding - due)
            excess = row.holding - cancelled - due
            priced = min(excess, max(0, row.holding - cancelled))
            short = excess - priced
            if short and "deficit" not in REMOVED:
                TOUCHED.add("op:former partner owes its deficit")
                self.world.owe(row.own, "capital", short, creditor=self)
                row.own[-1].debtor = row
                self.claims.append(row.own[-1])
            if group_pays:
                move(self.world, self, priced)  # the receiving group stands outside the model
            else:
                severance = priced
        if "F" in REMOVED and not row.partner:
            self.owe("capital", row.F, creditor=row)
            claim += row.F
        if short:
            now = self.equity - (row.holding - row.own_left)  # as if the row had gone
            check("a leaver cannot shed a deficit by leaving",
                  now == equity - part - severance, now, equity, part, severance)
        check("a leaver gets C + K* and nothing twice",
              row.holding + claim + passed - cancelled - priced == due,
              row.holding, claim, passed, cancelled, priced, due)
        if successor:
            check("a successor loses nothing to a debt older than its takeover",
                  row.holding + passed - cancelled + min(0, row.bid - row.vehicle) >= own)
        self.rows.remove(row)
        heir_needed = row.partner and self.rows and not self.partners
        row.clear_account()
        if last:
            check("a closed company leaves nothing behind",
                  not (self.coins or self.debts or self.lots or self.deposits or self.tax_due))
        elif heir_needed:
            check("a leaver takes nothing from those who stay",
                  self.equity == -uncounted - severance, self.equity, uncounted, severance)
            self.succeed()
        elif not uncounted:
            now, slack = self.worth(), severance + len(remaining)
            check("a leaver takes nothing from those who stay",
                  sum(now) == sum(others) - severance
                  and all(b - len(remaining) <= a <= b + slack for a, b in zip(others, now)),
                  others, now, severance)
        return claim, taken, priced

    def hand_over(self, row, due):
        """What the leaver owes: its coins, then lots that no loan has as collateral."""
        move(row, self, min(row.coins, max(0, row.holding - due)))
        if not any(d.kind == "loan" for d in row.own):
            for lot in list(row.lots):
                if 0 < lot.value <= row.holding - due:
                    row.lots.remove(lot)
                    self.lots.append(lot)

    old = property(lambda s: [d for d in s.debts if d.old and d.amount])

    def take_over(self, row, amount):
        """Debts by rank for a partner. A claim of the leaver itself is set off, for anyone."""
        cancelled = taken = 0
        for debt in [d for d in self.capital if d.creditor is row]:
            part = min(debt.amount, amount - cancelled)
            self.world.cancel(debt, part)
            cancelled += part
            TOUCHED.add("op:claim of a leaver set off")
        if row.partner:
            for kind in RANKS:
                for debt in [d for d in self.debts if d.kind == kind and not d.old]:
                    part = min(debt.amount, amount - cancelled - taken)
                    if part:
                        if debt.tag and "tag" not in REMOVED:
                            debt.tag.A += part  # as if the company had paid it
                        row.own.append(debt.cut(part))
                        taken += part
        self.debts = [d for d in self.debts if d.amount]
        return cancelled, taken

    def uncounted(self, row):
        """The part of capital debts older than the takeover that no property covers."""
        old = total(self.old)
        if not old or not row.partner or "old" in REMOVED:
            return 0
        return old - min(old, max(0, self.brings()))

    def brings(self):
        """What the company's property brings above its other debts, vehicles at the dealer's bid."""
        return self.equity + total(self.old) + sum(min(0, r.bid - r.vehicle) for r in self.rows)

    def close_books(self, row, limit):
        """Last member: everything left passes to it, old capital debts at most up to `limit`."""
        cancelled, passing = 0, []
        for debt in self.debts:
            keep = debt.amount
            if debt.old:
                TOUCHED.add("op:capital debt older than a takeover at closure")
                keep = min(keep, limit)
                limit -= keep
            if debt.creditor is row:
                self.world.cancel(debt, keep)
                cancelled += keep
            else:
                passing.append(debt.cut(keep))
            self.world.write_off(debt)  # what no property covers: the former partner's loss
        taken, self.debts = total(passing), []
        move(self, row, self.coins)
        for debt in passing:
            debt.old = False
            if debt.kind == "capital":
                self.world.pay(row, debt, min(debt.amount, row.coins))
        row.own += [d for d in passing if d.amount]
        return cancelled, taken

    def pass_claims(self, heir, holder):
        """The claims on former partners go to the last member, or to its estate."""
        passed = 0
        for debt in self.claims:
            if debt.debtor is heir:  # debtor and creditor are one: the debt ends
                if debt.lost:
                    debt.amount = 0
                else:
                    self.world.cancel(debt, debt.amount)
            else:
                debt.creditor = holder
                passed += 0 if debt.lost else debt.amount
        heir.own = [d for d in heir.own if d.amount]
        self.claims = []
        return passed

    def succeed(self):
        heir = self.rows[0]
        heir.partner, heir.S, heir.S0 = True, 0, 0
        for debt in self.capital:
            debt.old = True

    def assess(self):
        self.owe("tax", self.tax_due)
        self.tax_due = 0
        if len(self.rows) <= 1 and self.deposits and (not self.rows or self.rows[0].marked):
            self.owe("client", self.deposits)
            self.deposits = 0

    def retain(self, row, due):
        """N4: the company cannot close yet. Coins and lots are handed over, debts stay here."""
        self.hand_over(row, due)
        self.rows.remove(row)
        row.clear_account()
        self.heir, self.falls = row, row.falls
        row.former = self
        return 0, 0, 0

    def finish(self, received):
        """The last receivable has ended: pay, then pass goods and debts together."""
        move(self.world, self, received)
        self.owe("client", self.deposits)
        self.owe("tax", self.tax_due)
        self.deposits = self.tax_due = 0
        pay_ranked(self.world, self, self.debts)
        self.debts = [d for d in self.debts if d.amount]
        check("a retained company pays first, and goods and debts pass together",
              not self.debts or self.coins == 0)
        heir, lots, self.lots = self.heir, self.lots, []
        if heir.falls > self.falls:
            debts, self.debts = self.debts, []
            for debt in debts:
                self.world.written[debt.kind] += debt.amount
            heir.estate.lots += lots
            heir.estate.batches.insert(0, debts)
            move(self, heir.estate, self.coins)
            self.pass_claims(heir, heir.estate)
            heir.estate.pay_out()
        else:
            heir.lots += lots
            self.close_books(heir, value(lots) + self.expected)
            self.pass_claims(heir, heir)
        heir.former = None


# -- Part B, for the rows that left ---------------------------------------------------------------
def fall(world, row, claims_owned, rng):
    """Bankruptcy completes in one step (6.3 to 6.6)."""
    row.estate = row.estate or Estate(world, row.group)
    if any(d.kind == "loan" for d in row.own):
        for lot in [x for x in row.lots if rng.random() < 0.5]:
            row.lots.remove(lot)
            move(world, row, lot.market)
            for debt in [d for d in row.own if d.kind == "loan"]:
                world.pay(row, debt, min(debt.amount, row.coins, lot.market))
    for lot in [x for x in row.lots if rng.random() < 0.5]:
        row.lots.remove(lot)
        move(world, row, lot.market)
    if rng.random() < 0.5:
        move(world, row, row.bid)
        row.vehicle = row.bid = 0
    move(world, row, row.Z)
    row.Z = 0
    pay_ranked(world, row, row.own)
    open_debts = [d for d in row.own if d.amount]
    check("a bankrupt pays with its last coin before a debt ends",
          not open_debts or row.coins == 0)
    for debt in open_debts:
        world.written[debt.kind] += debt.amount
        company = debt.creditor if isinstance(debt.creditor, Company) else None
        equity = company.equity if company else 0
        debt.lost = True
        if company:
            TOUCHED.add("op:deficit of a former partner written off")
            check("a deficit written off is a loss of the company then, once",
                  company.equity == equity - debt.amount)
    if open_debts:
        row.estate.batches.append(open_debts)
    row.estate.lots += row.lots
    if row.vehicle:
        row.estate.lots.append(Lot(row.vehicle, row.bid))
    for debt in claims_owned:
        debt.creditor = row.estate
    row.own, row.lots, row.vehicle, row.bid = [], [], 0, 0
    row.falls += 1
    move(row, row.group, row.coins)
    row.dormant = row.group.coins < 100
    if not row.dormant:
        move(row.group, row, 100)
    row.estate.pay_out()


# -- random sequences -----------------------------------------------------------------------------
class Sequence:
    OPS = ("trade", "trade", "trade", "cost", "loan", "freight", "aside", "vehicle", "deposit",
           "debt", "week", "week", "week", "opening", "opening", "prices", "outside", "outside")

    def __init__(self, seed):
        self.rng = rng = random.Random(seed)
        self.world = world = World()
        self.outsiders, self.companies = [], []
        rows = []
        for i in range(rng.randint(1, 5)):
            coins, lots = rng.randint(0, 200), self.new_lots()
            row = Row(coins, lots=lots, vehicle=rng.choice([0, 60, 100]), partner=i == 0
                      or rng.random() < 0.7, share=rng.choice([300, 500, 700]))
            row.bid = row.vehicle * rng.randint(0, 10) // 10
            row.group = Party(rng.choice([0, 80, 300]))
            row.A = coins + sum(x.cost for x in lots)
            row.S = row.S0 = row.A + row.vehicle if row.partner else 0
            rows.append(row)
        rng.shuffle(rows)
        self.company = Company(world, rng.randint(0, 400), rows, W=100, wage=rng.choice([0, 5, 20]),
                               reserve=rng.choice([0, 2]), limit=rng.choice([1, 3]))
        for row in self.company.partners[:1]:
            row.S = row.S0 = row.S + self.company.coins
        self.companies.append(self.company)
        self.everyone = rows
        self.sum = self.coins()

    def new_lots(self):
        pick = self.rng
        return [Lot(c, c * pick.randint(3, 15) // 10) for c in
                (pick.randint(5, 80) for _ in range(pick.choice([0, 0, 1, 2])))]

    def coins(self):
        parties = [self.world, *self.companies, *self.everyone]
        parties += [r.group for r in self.everyone]
        parties += [r.estate for r in self.everyone if r.estate]
        return sum(p.coins for p in parties)

    def run(self, steps):
        for _ in range(steps):
            op = self.rng.choice(self.OPS)
            getattr(self, op)()
            TOUCHED.add("op:" + op)
            self.check_all()

    # -- events ----------------------------------------------------------------------------------
    def a_row(self):
        return self.rng.choice(self.company.rows) if self.company.rows else None

    def trade(self):
        row, rng = self.a_row(), self.rng
        if not row:
            return
        if row.lots and rng.random() < 0.6:
            lot = row.lots.pop(rng.randrange(len(row.lots)))
            move(self.world, row, max(0, lot.cost * rng.choice([0, 5, 9, 13, 20, 30]) // 10))
        elif row.coins:
            cost = rng.randint(1, row.coins)
            move(row, self.world, cost)
            row.lots.append(Lot(cost, cost * rng.randint(3, 15) // 10))

    def cost(self):
        """Upkeep, toll or damage: the row, else the company, else a tagged debt."""
        row = self.a_row()
        if row:
            due = self.rng.randint(1, 60)
            paid = min(due, row.coins)
            move(row, self.world, paid)
            due -= paid + self.company.outlay(row, due - paid)
            self.company.owe(self.rng.choice(["oper", "client"]), due, tag=row)

    def loan(self):
        row = self.a_row()
        if row and not row.own:
            amount = self.rng.randint(1, 60)
            self.world.owe(row.own, "loan", amount)
            move(self.world, row, amount)
        elif row:
            debt = row.own[0]
            self.world.pay(row, debt, min(debt.amount, row.coins))
            row.own = [d for d in row.own if d.amount]

    def freight(self):
        row = self.a_row()
        if row:
            amount = self.rng.randint(1, 200)
            move(self.world, self.company, amount)
            row.F += amount

    def aside(self):
        row = self.a_row()
        if row and row.Z:
            back = self.rng.choice([row.Z, row.Z, 0])
            move(self.world, row, back)
            row.Z = 0
        elif row:
            row.Z = self.rng.randint(0, row.coins)
            move(row, self.world, row.Z)

    def vehicle(self):
        row, rng = self.a_row(), self.rng
        if not row:
            return
        if not row.vehicle and row.coins:
            price = rng.randint(1, row.coins)
            if price > row.A:
                TOUCHED.add("op:vehicle above A")
            profit, own, equity = row.profit, row.own_left, self.company.equity
            move(row, self.world, price)
            back = min(row.A, price)
            row.A -= back
            row.F += price - back
            row.vehicle, row.bid = price, price * rng.randint(0, 10) // 10
            check("a delivered vehicle is no loss of the row",
                  (row.profit, row.own_left, self.company.equity) == (profit, own, equity))
        elif rng.random() < 0.3:
            move(self.world, row, row.bid)
            row.A += row.bid
            row.vehicle = row.bid = 0
        else:
            row.vehicle = row.vehicle * 9 // 10
            row.bid = min(row.bid, row.vehicle)

    def deposit(self):
        company, rng = self.company, self.rng
        if not company.rows:
            return
        if not company.deposits:
            company.deposits = rng.randint(1, 150)
            move(self.world, company, company.deposits)
        elif rng.random() < 0.5:
            company.deposits -= rng.randint(0, company.deposits)
        else:
            TOUCHED.add("op:deposit refunded")
            paid = min(company.deposits, company.coins)
            move(company, self.world, paid)
            company.owe("client", company.deposits - paid)
            company.deposits = 0

    def debt(self):
        if self.company.rows:
            self.company.owe(self.rng.choice(["wage", "tax", "client"]), self.rng.randint(1, 250))
            if self.rng.random() < 0.5:
                self.company.tax_due += self.rng.randint(0, 40)
            self.company.call()

    def prices(self):
        for owner in [*self.companies, *self.everyone]:
            for lot in owner.lots:
                lot.market = lot.cost * self.rng.randint(3, 15) // 10

    def week(self):
        company = self.company
        if company.rows:
            company.owe("wage", company.wage)
            company.call()
            company.levy(self.rng.choice([0, 50]), 100)
            for row in company.rows:
                if row.loss >= company.limit * company.W:
                    row.marked = True
                    TOUCHED.add("op:dismissal at the limit")
            company.top_up()

    def opening(self):
        company, rng = self.company, self.rng
        if not company.rows:
            return
        company.settle()
        for row in list(company.rows):
            if row.marked or rng.random() < 0.15:
                self.exit(row)
        if company.rows:
            company.assess()
            company.call()
            if "two passes" not in REMOVED:
                company.pay_unshared(company.rows)
            company.pay_capital_debts()
            company.distribute()
            company.check_after_opening()
            self.hire()

    def exit(self, row):
        company, rng = self.company, self.rng
        last = len(company.rows) == 1
        row.marked = True
        blocked = last and rng.random() < 0.4
        kind = "with" if row.partner else "without"
        TOUCHED.add(f"op:member leaves {kind} a stake")
        taken = company.leave(row, group_pays=rng.random() < 0.7, blocked=blocked)[1]
        if blocked:
            TOUCHED.add("op:company retained")
        elif last:
            TOUCHED.add(f"op:closure {'with' if taken else 'without'} a deficit")
        self.outsiders.append(row)
        if last:
            self.start_again()

    def start_again(self):
        """A new company, so that long sequences go on; its partners are rows that left."""
        self.company = Company(self.world, 0, [], W=100, wage=5, limit=1)
        self.companies.append(self.company)
        for row in list(self.outsiders):
            if self.enter(row, True) and len(self.company.rows) == 3:
                break

    def enter(self, row, partner):
        book = row.coins + sum(x.cost for x in row.lots) + row.vehicle - total(row.own)
        if book < 0 or row.dormant or row.former or row.Z:
            return False
        self.outsiders.remove(row)
        row.partner = partner
        row.A = max(0, row.coins + sum(x.cost for x in row.lots) - total(row.own))
        row.S = row.S0 = book if partner else 0
        self.company.join(row)
        return True

    def hire(self):
        for row in list(self.outsiders):
            price = row.coins + sum(x.cost for x in row.lots) + row.vehicle - total(row.own)
            if self.rng.random() < 0.3 and 0 <= price <= self.company.payable:
                if self.enter(row, False):
                    TOUCHED.add("op:paid hire")
                    move(self.company, row.group, price)
                    return

    def outside(self):
        """Rows on their own account, their estates and retained companies."""
        world, rng = self.world, self.rng
        for row in list(self.outsiders):
            if row.dormant:
                move(world, row.group, 40)
                if row.group.coins >= 100:
                    move(row.group, row, 100)
                    row.dormant = False
            elif row.own:
                row.own.sort(key=lambda d: -d.age)
                for debt in row.own:
                    debt.age += 3
                    world.pay(row, debt, min(debt.amount, row.coins))
                row.own = [d for d in row.own if d.amount]
                if any(d.age >= 5 for d in row.own):
                    TOUCHED.add("op:bankruptcy of a former member")
                    owned = [d for c in self.companies for d in c.debts if d.creditor is row]
                    owned += [d for r in self.everyone for d in r.own if d.creditor is row]
                    owned += [d for r in self.everyone if r.estate for b in r.estate.batches
                              for d in b if d.creditor is row]
                    fall(world, row, owned, rng)
        for row in self.everyone:
            if row.estate and row.estate.lots and rng.random() < 0.5:
                move(world, row.estate, row.estate.lots.pop().market)
                row.estate.pay_out()
        for company in self.companies:
            if company.heir and company.heir.former is company and rng.random() < 0.3:
                TOUCHED.add("op:retained company closes")
                company.finish(rng.randint(0, 100))

    # -- after every step ------------------------------------------------------------------------
    def check_all(self):
        check("coins are conserved", self.coins() == self.sum, self.coins() - self.sum)
        for row in self.everyone:
            figures = (row.coins, row.S, row.S0, row.A, row.K, row.F, row.X, row.Z, row.vehicle)
            check("no balance and no saved figure below zero", min(figures) >= 0, figures)
        company, world = self.company, self.world
        check("no balance and no saved figure below zero",
              min(company.coins, company.deposits, company.tax_due) >= 0)
        if company.rows:
            check("a company always has a partner", company.partners)
            check("the parts C add up to E", sum(company.parts()) == company.equity)
            check("K* lies between 0 and K",
                  all(0 <= r.own_left <= r.K for r in company.rows))
            gain, base = company.gain, sum(r.S0 for r in company.partners)
            if gain < 0 and base:
                for row, part in zip(company.partners, company.parts()):
                    check("who paid a call bears no larger part of a deficit",
                          row.S - part <= -(gain * row.S0 // base), row.S - part, gain)
        live = [d for c in self.companies for d in c.debts]
        live += [d for r in self.everyone for d in r.own]
        dead = [d for r in self.everyone if r.estate for b in r.estate.batches for d in b]
        for kind in RANKS:
            still = total(d for d in live if d.kind == kind)
            check("every debt is paid, open or written off, once",
                  world.accrued[kind] == world.paid[kind] + world.written[kind] + still, kind)
            check("every debt is paid, open or written off, once",
                  total(d for d in dead if d.kind == kind) <= world.written[kind], kind)


def run_sequences(count, steps, first=0):
    for seed in range(first, first + count):
        TOUCHED.clear()
        try:
            Sequence(seed).run(steps)
        except AssertionError as fault:
            fault.args += (f"seed {seed}",)
            raise
        SEEN.update(TOUCHED)


# -- section 9: a row to which nothing good happens -----------------------------------------------
QUARTER, BANKRUPT, STALL, IDLE, LOAN, BILL, EXIT_WAIT, RESTART_WAIT = 13, 5, 13, 26, 26, 13, 13, 52
WAGE_WEEKS = 13  # placeholder for labor_forced_dismissal_weeks


class Life:
    """Waits and limits of 5.8 and 6 only. No income, no bid, no shelf room, no funding."""

    def __init__(self, turn=1, **state):
        self.turn = turn
        self.member = self.marked = self.held = self.goods = self.custody = self.dormant = False
        self.no_wage = self.past_limit = self.group_pays = self.upkeep = self.top_up = False
        self.road = self.wait = self.stall = self.idle = self.wage = self.age = 0
        self.loan = self.pays = self.since = 0
        self.credit = None
        self.works = self.fell = False
        self.__dict__.update(state)

    def week(self):
        self.turn += 1
        if self.turn % QUARTER == 0 and self.marked and not self.stuck:
            self.member = self.marked = False
            self.upkeep = True
        if self.road:
            self.road -= 1
        elif self.held or self.goods or self.custody:
            self.wait += 1
            if self.wait >= EXIT_WAIT:  # 6.2: the estate holds what is left as custodian
                self.held = self.goods = self.custody = False
        if self.credit:
            self.loan += 1
        late = self.credit and self.loan > {"loan": LOAN, "bill": BILL}[self.credit]
        if self.member:
            self.wage += self.no_wage
            if not self.stuck:
                self.stall += not self.top_up and not self.works
                self.idle += not self.works
            self.marked |= (late or self.past_limit or self.wage > WAGE_WEEKS
                            or self.stall >= STALL or self.idle >= IDLE)
        elif self.dormant:
            self.since += 1
            self.dormant = not (self.group_pays and self.since >= RESTART_WAIT)
        else:
            self.age += self.upkeep
            self.age -= bool(self.pays and self.turn % self.pays == 0 and self.age)
            if (late or self.age >= BANKRUPT) and not self.stuck:
                self.fell, self.dormant = True, not self.group_pays
                self.age, self.credit, self.upkeep = 0, None, False

    stuck = property(lambda s: s.road or s.held or s.goods or s.custody)


def member(row):
    return row.member


def standing(row):
    return not row.fell


STATES = (  # state of section 9, start, still in it, latest week (+ 13: the next opening)
    ("Member at 0 coins, group has no free coins", dict(member=True), member, STALL + 13),
    ("Member at the ceiling with goods nobody buys", dict(member=True), member, STALL + 13),
    ("Member past the loss limit", dict(member=True, past_limit=True, works=True), member,
     1 + 13),
    ("Member with coins that does not work", dict(member=True, top_up=True), member, IDLE + 13),
    ("Company that cannot pay", dict(member=True, no_wage=True, works=True), member,
     WAGE_WEEKS + 1 + 13),
    ("Former partner with taken-over debts", dict(upkeep=True), standing, BANKRUPT),
    ("Member with an old loan overdue", dict(member=True, credit="loan", works=True), standing,
     LOAN + 1 + 13 + 1),
    ("Member with an old bill overdue", dict(member=True, credit="bill", works=True), standing,
     BILL + 1 + 13 + 1),
    ("Direct hire at 0 coins", dict(member=True, no_wage=True, works=True), member,
     WAGE_WEEKS + 1 + 13),
    ("Member marked, arrival held at a full shelf", dict(member=True, marked=True, held=True),
     member, EXIT_WAIT + 13),
    ("Dismissal pending on custody or movement", dict(member=True, marked=True, custody=True),
     member, EXIT_WAIT + 13),
    ("Own account at 0 coins, unpaid upkeep or toll", dict(upkeep=True), standing, BANKRUPT),
    ("Own account, pays only now and then", dict(upkeep=True, pays=2), standing,
     2 * BANKRUPT),
    ("Own account, loan overdue", dict(credit="loan"), standing, LOAN + 1),
    ("Own account, bill overdue", dict(credit="bill"), standing, BILL + 1),
    ("Bankrupt, travelling", dict(age=5, upkeep=True, road=6), standing, 6),
    ("Bankrupt, held at a full shelf", dict(age=5, upkeep=True, road=6, held=True), standing,
     6 + EXIT_WAIT),
    ("Bankrupt, with client goods", dict(age=5, upkeep=True, goods=True), standing, EXIT_WAIT),
    ("Bankrupt, group short", dict(age=5, upkeep=True), standing, 1),
    ("Dormant, then funded", dict(dormant=True, group_pays=True), lambda r: r.dormant,
     RESTART_WAIT),
)


def check_states():
    for name, start, inside, latest in STATES:
        for turn in range(1, 1 + QUARTER):
            row, weeks = Life(turn, **start), 0
            while inside(row):
                row.week()
                weeks += 1
                check("a row leaves every state of section 9 in time", weeks <= latest, name, weeks)
    return len(STATES)


# -- the worked examples --------------------------------------------------------------------------
def same(name, got, want):
    if got != want:
        raise AssertionError(name, "got", got, "stated", want)


def firm(coins, *rows, debts=(), **more):
    world = World()
    company = Company(world, coins, rows, **more)
    for kind, amount in debts:
        company.owe(kind, amount)
    return company


def state(row):
    return row.coins, row.A, row.K, row.F


def example_1():
    a, b = Row(180, S=300, A=100), Row(100, S=100, A=100)
    c = firm(200, a, b)
    c.settle()
    same(1, (state(a), c.coins, c.equity), ((100, 60, 40, 0), 280, 440))
    same(1, (c.distribute(), c.coins, state(a), state(b)),
         (40, 240, (130, 60, 70, 0), (110, 100, 10, 0)))


def example_2():
    a = Row(50, S=300, A=100)
    c = firm(200, a)
    c.top_up()
    same(2, (c.coins, state(a), a.profit), (150, (100, 150, 0, 0), -50))
    c.settle()
    same(2, (c.equity, c.distribute()), (250, 0))
    a.coins += 90
    c.settle()
    same(2, (state(a), c.coins, c.equity), ((100, 80, 20, 0), 240, 320))
    same(2, (c.distribute(), c.coins, a.coins, a.K), (20, 220, 120, 40))


def example_3():
    a = Row(10, S=100, A=100, lots=[90])
    c = firm(90, a)
    c.top_up()
    same(3, state(a), (100, 190, 0, 0))
    a.lots, a.coins = [], 210
    same(3, a.profit, 20)
    c.settle()
    same(3, state(a), (100, 90, 10, 0))
    b = Row(100, S=40, A=40, own=[Debt("loan", 60)])
    c = firm(0, b)
    same(3, b.profit, 0)
    c.world.pay(b, b.own[0], 60)
    same(3, (b.coins, b.profit), (40, 0))


def example_4():
    for wages, left, end in ((260, 0, ((5, 0, 5, 0), (15, 0, 15, 0), 345, 115)),
                             (300, 20, ((0, 0, 0, 0), (0, 0, 0, 0), 350, 130))):
        a, b = Row(150, S=300, A=100, K=50), Row(130, S=100, A=100, K=30)
        c = firm(0, a, b, debts=[("wage", wages)])
        c.call()
        same(4, (total(c.debts), (state(a), state(b), a.S, b.S)), (left, end))


def example_5():
    a = Row(160, S=100, A=100)
    c = firm(0, a)
    c.owe("oper", 30, tag=a)
    same(5, a.profit, 30)
    c.settle()
    same(5, (state(a), c.coins), ((100, 55, 15, 0), 60))
    c.call()
    same(5, (a.A, a.D, a.coins), (85, 0, 100))


def example_6():
    a, b = Row(30, S=165, A=230, K=40, lots=[70]), Row(100, S=165, A=100)
    c = firm(0, a, b, limit=1)
    same(6, (a.loss, a.own_left, c.equity), (130, 0, 200))
    c.settle()
    c.leave(a)
    same(6, (a.coins, value(a.lots), c.equity, c.coins), (30, 70, 100, 0))
    same(6, firm(0, Row(60, A=300, lots=[250])).rows[0].loss, -10)


def example_7():
    a = Row(100, S=300, A=230)
    c = firm(70, a)
    move(c.world, c, 300)
    a.F = 300
    same(7, a.profit, 170)
    c.settle()
    same(7, (state(a), c.coins, c.equity), ((85, 0, 85, 0), 385, 385))
    same(7, (c.distribute(), c.coins, a.coins), (85, 300, 170))


def example_8():
    a, b = Row(S=300, vehicle=50, bid=35), Row(S=100, vehicle=30, bid=20)
    c = firm(0, a, b, debts=[("wage", 200), ("tax", 40)])
    same(8, (c.equity, c.parts()), (-160, [-120, -40]))
    c.leave(a)
    same(8, [(d.kind, d.amount) for d in a.own], [("wage", 170)])
    c.leave(b)
    same(8, [(d.kind, d.amount) for d in b.own], [("wage", 30), ("tax", 40)])
    for row in (a, b):
        move(c.world, row, row.bid)
        pay_ranked(c.world, row, row.own)
    same(8, [d.amount for d in a.own + b.own], [135, 10, 40])


def example_9():
    a = Row(160, S=100, A=100)
    c = firm(0, a, debts=[("wage", 160)])
    c.call()
    same(9, (state(a), total(c.debts), a.profit), ((0, 0, 0, 60), 0, 60))
    c.settle()
    same(9, (state(a), c.equity), ((0, 0, 30, 30), -30))


def example_10():
    a, b = Row(300, S=100, K=300), Row(100, S=100, A=100)
    c = firm(100, a, b)
    same(10, c.equity, 200)
    a.coins -= 200
    same(10, (a.own_left, c.equity), (100, 200))
    c.leave(b)
    same(10, (c.coins, a.coins, b.coins), (100, 100, 100))


def example_11():
    a, b = Row(80, S=100, K=80), Row(S=100)
    c = firm(0, a, b, debts=[("wage", 200)])
    c.call()
    same(11, (a.S, b.S, a.S0, c.equity, c.gain), (180, 100, 100, -120, -400))
    same(11, c.parts(), [-20, -100])
    same(11, round(180 - 400 * 180 / 280), -77)


def example_12():
    a = Row(160, S=0, A=60, K=100, partner=False)
    c = firm(0, a, Row(S=100))
    same(12, a.profit, 0)
    a.coins, a.Z = 60, 100
    same(12, a.own_left, 100)
    a.Z, a.vehicle, a.bid, a.A, a.F = 0, 100, 100, 0, 40
    same(12, (a.profit, a.own_left, a.holding), (0, 100, 160))
    same("12, leaving (N2)", (c.leave(a)[0], a.coins, a.vehicle, c.coins), (0, 0, 100, 60))


def example_13():
    a, b = Row(100, S=300, A=150), Row(100, S=300, A=100)
    c = firm(500, a, b)
    same(13, (c.equity, c.gain), (700, 100))
    c.settle()
    same(13, c.distribute(), 100)
    same(13, (c.equity, a.own_left, b.own_left, a.X), (600, 50, 50, 50))
    c.check_after_opening()
    c.settle()
    same("13, next opening", (c.equity, a.own_left, b.own_left, a.coins), (600, 50, 50, 100))


def example_14():
    a, b = Row(S=100), Row(S=100, A=200, lots=[200])
    c = firm(80, a, b)
    c.deposits = 80
    same(14, (c.equity, c.parts()), (200, [100, 100]))
    same("14 (N3)", (c.leave(a)[0], a.coins, c.coins), (100, 0, 80))
    same("14 (N3), those who stay", (c.equity, c.parts()), (100, [100]))


def example_15():
    for fallen in (False, True):
        a = Row(S=100)
        c = firm(0, a, debts=[("wage", 100)])
        c.lots = [Lot(100, 100)]
        c.leave(a, blocked=True)
        same("15 (N4)", (a.own, a.lots, total(c.debts)), ([], [], 100))
        if fallen:
            a.falls, a.estate = 1, Estate(c.world, a.group)
        c.finish(30)
        if fallen:
            move(c.world, a.estate, 90)
            a.estate.lots = []
            a.estate.pay_out()
            same("15 (N4), estate", (a.group.coins, a.own, a.lots), (20, [], []))
        else:
            same("15 (N4)", (total(a.own), value(a.lots), a.coins), (70, 100, 0))


def example_16():
    a, b = Row(S=100), Row(80, K=80, vehicle=100, bid=40, partner=False)
    c = firm(0, a, b)
    same("16 (T2)", c.leave(a)[0], 100)
    same("16 (T2)", (b.partner, c.equity), (True, 0))
    c.leave(b)
    same("16 (T2)", (b.coins, b.vehicle, b.own, a.coins), (40, 100, [], 40))


def example_17():
    """F15 [User 12-23]: a deposit of 80 is spent, one of two partners leaves with nothing."""
    for name in ("deposit", "tax"):
        for earns in (True, False):
            a, b = Row(S=100), Row(S=100)
            c = firm(0, a, b)
            c.deposits, c.tax_due = (80, 0) if name == "deposit" else (0, 80)
            same("17", (c.equity, c.parts()), (-80, [-40, -40]))
            same("17, exit", c.leave(a), (0, 0, 0))
            same("17, exit", ([(d.kind, d.amount) for d in a.own], c.equity, c.parts()),
                 ([("capital", 40)], -40, [-40]))
            if earns:
                move(c.world, a, 40)
                c.world.pay(a, a.own[0], 40)
                same("17, paid", (a.coins, total(a.own), c.coins, c.equity), (0, 0, 40, -40))
            else:
                fall(c.world, a, [], random.Random(0))
                same("17, bankrupt", (a.own, c.world.written["capital"], c.equity, c.parts()),
                     ([], 40, -80, [-80]))


def example_levy():
    a = Row(500, A=100, K=400, partner=False)
    c = firm(0, a, Row(S=1))
    c.levy(300, 100)
    same("5.9", (a.K, a.coins, a.A), (390, 490, 100))
    a = Row(300, A=100, K=400, partner=False)
    c = firm(0, a, Row(S=1))
    c.levy(300, 100)
    same("5.9, after a loss", (a.own_left, a.coins), (200, 300))


def example_bankruptcy():
    world, row = World(), Party(5)
    debts, cargo = [Debt("oper", 30, age=5), Debt("oper", 10, age=4)], 60
    loan, bill = Debt("loan", 200), Debt("loan", 40)
    world.pay(world, loan, cargo)
    pay_ranked(world, row, debts + [loan, bill])
    same("6.7", [d.amount for d in debts + [loan, bill]], [25, 10, 140, 40])
    row.coins = 45
    pay_ranked(world, row, debts + [loan, bill])
    same("6.7", [d.amount for d in debts + [loan, bill]], [0, 0, 132, 38])
    row.coins = 50 - 38
    pay_ranked(world, row, [loan])
    same("6.7", (loan.amount, row.coins), (120, 0))
    row, weeks = Party(30), [Debt("oper", 10, age=a) for a in (5, 4, 3, 2, 1)]
    pay_ranked(world, row, weeks)
    same("6.7, a row that can pay", [d.amount for d in weeks], [0, 0, 0, 10, 10])


EXAMPLES = [f for name, f in list(globals().items()) if name.startswith("example_")]
RULES = (("X", "N1: the loss carried when a payout lands"),
         ("F", "N2: F ends when a member without a stake leaves"),
         ("deposits", "N3: deposits and tax due are not paid out"),
         ("old", "T2: an old capital debt counts at most at what the property brings"),
         ("two passes", "T3: rows pay in before the company pays out"),
         ("lack", "the payout counts what rows lack to W after it"),
         ("tag", "a tagged debt that a leaver takes over raises A"),
         ("unshared", "M1: a call reaches unshared coins"),
         ("S0", "M3: a deficit is shared by S0"),
         ("deficit", "F15: what a leaver owes beyond what it holds is its own debt"))


def main(count=6000, steps=40):
    for example in EXAMPLES:
        example()
    print(f"worked examples: {len(EXAMPLES)} recomputed, every stated sum holds")
    states = check_states()
    print(f"section 9: {states} states, 13 start weeks each, all left in time")
    run_sequences(count, steps)
    print(f"random sequences: {count} of {steps} steps, seeds 0 to {count - 1}")
    for name in sorted(n for n in SEEN if not n.startswith("op:")):
        print(f"  ok in {SEEN[name]:5} sequences: {name}")
    print("events in those sequences:")
    for name in sorted(n for n in SEEN if n.startswith("op:")):
        print(f"  {SEEN[name]:5} {name[3:]}")
    print("one rule removed at a time, the checks must fail:")
    for rule, text in RULES:
        REMOVED.add(rule)
        try:
            run_sequences(count, steps)
        except AssertionError as fault:
            print(f"  fails as it must ({fault.args[-1]}, {fault.args[0]}): {text}")
        else:
            sys.exit(f"NOT DETECTED: {text}")
        REMOVED.clear()


if __name__ == "__main__":
    main()
