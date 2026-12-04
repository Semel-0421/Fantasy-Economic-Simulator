import { pilotScenarios, type OfferId, type PilotScenario } from './scenarios';

export const harborCapacity = 10;
export type HarborAction = 'buy' | 'sell' | OfferId;
type Shipment = { action: OfferId; quantity: number; arrival: number; payout: number | null };
export interface HarborEntry { week: number; action: HarborAction; coins: number; quantity: number; arrival?: number }

export function harborPilot(scenario: PilotScenario = pilotScenarios.harbor) {
  const { markets, offers } = scenario;
  let week = 1, cash = scenario.cash, cargo = scenario.cargo;
  let stock: number = markets[0].stock, demand: number = markets[0].demand;
  let shipment: Shipment | null = null;
  let ordered = false;
  const entries: HarborEntry[] = [];
  const quote = () => markets[week - 1]!;
  const room = () => harborCapacity - cargo - (shipment?.payout === null ? shipment.quantity : 0);

  function availableOffer(action: OfferId) {
    const offer = offers.find((item) => item.id === action && item.week === week);
    if (!offer || shipment || cash < offer.cost) return undefined;
    if (offer.kind === 'order') return !ordered && room() >= offer.quantity ? offer : undefined;
    const quantity = offer.quantity === 'all' ? cargo : offer.quantity;
    return quantity > 0 && cargo >= quantity ? offer : undefined;
  }

  function can(action: HarborAction): boolean {
    if (action === 'buy') return stock > 0 && room() > 0 && cash >= quote().buy;
    if (action === 'sell') return cargo > 0 && demand > 0;
    return availableOffer(action) !== undefined;
  }

  function trade(action: 'buy' | 'sell'): void {
    const buying = action === 'buy', delta = buying ? 1 : -1;
    const coins = buying ? -quote().buy : quote().sell;
    cash += coins;
    cargo += delta;
    stock -= delta;
    if (!buying) demand--;
    entries.push({ week, action, coins, quantity: 1 });
  }

  function act(action: HarborAction): boolean {
    if (action === 'buy' || action === 'sell') {
      if (!can(action)) return false;
      trade(action);
      return true;
    }
    const offer = availableOffer(action);
    if (!offer) return false;
    const quantity = offer.quantity === 'all' ? cargo : offer.quantity;
    const payout = offer.kind === 'sale' ? quantity * offer.price : null;
    cash -= offer.cost;
    if (offer.kind === 'sale') cargo -= quantity;
    else ordered = true;
    shipment = { action, quantity, arrival: offer.arrival, payout };
    entries.push({ week, action, coins: -offer.cost, quantity, arrival: offer.arrival });
    return true;
  }

  function advance(): boolean {
    if (week === markets.length) return false;
    week++;
    stock = quote().stock;
    demand = quote().demand;
    if (shipment && shipment.arrival === week) {
      if (shipment.payout === null) cargo += shipment.quantity;
      else {
        cash += shipment.payout;
        entries.push({ week, action: shipment.action, coins: shipment.payout, quantity: shipment.quantity });
      }
      shipment = null;
    }
    return true;
  }

  return {
    get state() { return { week, cash, cargo, stock, demand, buy: quote().buy, sell: quote().sell, shipment, entries: [...entries] }; },
    can, act, advance,
  };
}
