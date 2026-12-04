import { describe, expect, it } from 'vitest';
import { harborPilot } from '../src/pilot/harbor-model';
import { pilotScenarios } from '../src/pilot/scenarios';

describe('harbor pilot', () => {
  it('lets a player buy and sell without opening a story', () => {
    const pilot = harborPilot();
    expect(pilot.act('buy')).toBe(true);
    expect(pilot.state).toMatchObject({ week: 1, cash: 88, cargo: 1, stock: 1 });
    pilot.advance();
    expect(pilot.act('sell')).toBe(true);
    expect(pilot.state).toMatchObject({ week: 2, cash: 98, cargo: 0, stock: 9 });
  });

  it('settles the two supply offers at their quoted times and prices', () => {
    const ship = harborPilot();
    const guild = harborPilot();
    expect(ship.act('ship')).toBe(true);
    expect(guild.act('guild')).toBe(true);
    expect(ship.act('guild')).toBe(false);
    expect(ship.state).toMatchObject({ cash: 66, cargo: 0 });
    expect(guild.state).toMatchObject({ cash: 48, cargo: 0 });
    ship.advance();
    guild.advance();
    expect(ship.state.cargo).toBe(4);
    expect(guild.state.cargo).toBe(0);
    guild.advance();
    expect(guild.state.cargo).toBe(8);
  });

  it('changes the decision when a rival is due, then settles a redirected cargo once', () => {
    const pilot = harborPilot();
    expect(pilot.act('guild')).toBe(true);
    pilot.advance();
    pilot.advance();
    expect(pilot.state).toMatchObject({ week: 3, cargo: 8, stock: 2 });
    expect(pilot.act('ship')).toBe(false);
    expect(pilot.act('redirect')).toBe(true);
    expect(pilot.act('redirect')).toBe(false);
    expect(pilot.state).toMatchObject({ cash: 40, cargo: 0 });
    pilot.advance();
    expect(pilot.state).toMatchObject({ week: 4, cash: 112, cargo: 0, stock: 12 });
    expect(pilot.advance()).toBe(false);
    expect(pilot.state.cash).toBe(112);
  });

  it('rejects excess stock and counts reserved cargo against capacity', () => {
    const pilot = harborPilot();
    expect(pilot.act('sell')).toBe(false);
    expect(pilot.act('guild')).toBe(true);
    expect(pilot.act('buy')).toBe(true);
    expect(pilot.act('buy')).toBe(true);
    expect(pilot.act('buy')).toBe(false);
    expect(pilot.state).toMatchObject({ cash: 24, cargo: 2, stock: 0 });
    pilot.advance();
    expect(pilot.act('buy')).toBe(false);
  });

  it('cannot clear an entire bulk shipment at the last pre-arrival price', () => {
    const pilot = harborPilot();
    pilot.act('guild');
    pilot.advance();
    pilot.advance();
    expect(pilot.act('sell')).toBe(true);
    expect(pilot.act('sell')).toBe(true);
    expect(pilot.act('sell')).toBe(false);
    expect(pilot.state).toMatchObject({ cargo: 6, demand: 0 });
    pilot.advance();
    expect(pilot.state).toMatchObject({ sell: 7, demand: 8 });
  });
});

describe('other trade pilots', () => {
  it('gives each market week a visit and all offers time to settle', () => {
    for (const scenario of Object.values(pilotScenarios)) {
      expect(scenario.visits.length).toBe(scenario.markets.length);
      for (const offer of scenario.offers) {
        expect(offer.arrival).toBeGreaterThan(offer.week);
        expect(offer.arrival).toBeLessThanOrEqual(scenario.markets.length);
      }
    }
  });

  it('lets the player pay for fast road access or wait for a cheaper route', () => {
    const fast = harborPilot(pilotScenarios.road);
    const slow = harborPilot(pilotScenarios.road);
    expect(fast.act('detour')).toBe(true);
    expect(fast.state).toMatchObject({ cash: 2, cargo: 0 });
    fast.advance();
    expect(fast.state.cash).toBe(80);
    expect(slow.act('pass')).toBe(false);
    slow.advance();
    expect(slow.act('pass')).toBe(true);
    expect(slow.state).toMatchObject({ cash: 20, cargo: 0 });
    slow.advance();
    expect(slow.state.cash).toBe(92);
  });

  it('exchanges the immediate proceeds of a sale for a larger delayed payment', () => {
    const spot = harborPilot(pilotScenarios.credit);
    const credit = harborPilot(pilotScenarios.credit);
    for (let i = 0; i < 4; i++) expect(spot.act('sell')).toBe(true);
    expect(spot.state.cash).toBe(60);
    expect(credit.act('credit')).toBe(true);
    expect(credit.act('credit')).toBe(false);
    expect(credit.state).toMatchObject({ cash: 16, cargo: 0 });
    credit.advance();
    expect(credit.state.cash).toBe(16);
    credit.advance();
    expect(credit.state.cash).toBe(76);
    credit.advance();
    expect(credit.state.cash).toBe(76);
  });

  it('lets the timing of a cash sale change how much the player can reinvest next week', () => {
    const spot = harborPilot(pilotScenarios.credit);
    const credit = harborPilot(pilotScenarios.credit);
    for (let i = 0; i < 4; i++) spot.act('sell');
    credit.act('credit');
    spot.advance();
    credit.advance();
    for (let i = 0; i < 8; i++) expect(spot.act('buy')).toBe(true);
    expect(credit.act('buy')).toBe(true);
    expect(credit.act('buy')).toBe(true);
    expect(credit.act('buy')).toBe(false);
    expect(spot.state.cargo).toBe(8);
    expect(credit.state.cargo).toBe(2);
  });

  it('does not promise a fixed-quantity contract after the player sells part of its cargo', () => {
    const pilot = harborPilot(pilotScenarios.credit);
    expect(pilot.act('sell')).toBe(true);
    expect(pilot.act('credit')).toBe(false);
    expect(pilot.state).toMatchObject({ cash: 27, cargo: 3 });
  });
});
