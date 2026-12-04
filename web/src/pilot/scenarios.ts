export type Place = 'market' | 'guild' | 'dock';
export type OfferId = 'ship' | 'guild' | 'redirect' | 'detour' | 'pass' | 'credit';

interface Quote { buy: number; sell: number; stock: number; demand: number }
type Visit = Record<Place | 'title', string>;
interface Offer {
  id: OfferId;
  place: Place;
  name: string;
  week: number;
  arrival: number;
  cost: number;
}

export type PilotOffer = Offer & (
  { kind: 'order'; quantity: number } |
  { kind: 'sale'; quantity: number | 'all'; price: number }
);

export interface PilotScenario {
  title: string;
  mapLabel: string;
  good: string;
  unit: string;
  cash: number;
  cargo: number;
  places: Record<Place, { name: string; art: string }>;
  visits: readonly Visit[];
  markets: readonly [Quote, ...Quote[]];
  offers: readonly PilotOffer[];
}

const harborPlaces = {
  market: { name: '시장', art: 'facilities/bakery.png' },
  guild: { name: '길드', art: 'map/towns/city.png' },
  dock: { name: '부두', art: 'map/caravans/boat.png' },
} as const;

const harborWeeks = [
  { title: '정기선 결항', market: '제빵사는 다음 주에 쓸 밀가루가 부족하다고 합니다.', guild: '서기가 이웃 제분소의 공동 주문을 받습니다. 3주차에 도착합니다.', dock: '정기선은 결항했습니다. 작은 배에 네 포대 자리가 남았습니다.' },
  { title: '평소 장날', market: '제빵사는 평소 수량을 주문합니다. 진열대에도 밀가루가 들어왔습니다.', guild: '오늘은 공동 주문이 없습니다.', dock: '선적표에는 정기 운항만 적혀 있습니다.' },
  { title: '경쟁 상단의 입항 예고', market: '지금은 재고가 적습니다. 제빵사는 내주 배가 들어오면 더 많은 밀가루를 구할 수 있다고 합니다.', guild: '서기는 이웃 마을에 밀가루를 사겠다는 상인이 있다고 알려 줍니다.', dock: '경쟁 상단의 배가 4주차에 도착할 예정입니다. 내주 항구 재고가 늘어날 전망입니다.' },
  { title: '밀가루 입고', market: '경쟁 상단의 배가 도착했습니다. 늘어난 재고로 시세가 내렸습니다.', guild: '서기가 지난 주문과 운송 내역을 마감했습니다.', dock: '정기선이 다시 들어왔습니다.' },
] as const;

export const pilotScenarios = {
  harbor: {
    title: '밀가루가 끊긴 항구', mapLabel: '항구 지도', good: '밀가루', unit: '포대', cash: 100, cargo: 0,
    places: harborPlaces,
    visits: harborWeeks,
    markets: [
      { buy: 12, sell: 11, stock: 2, demand: 3 },
      { buy: 11, sell: 10, stock: 8, demand: 4 },
      { buy: 13, sell: 12, stock: 2, demand: 2 },
      { buy: 8, sell: 7, stock: 12, demand: 8 },
    ],
    offers: [
      { id: 'ship', kind: 'order', place: 'dock', name: '소형선 주문', week: 1, cost: 34, quantity: 4, arrival: 2 },
      { id: 'guild', kind: 'order', place: 'guild', name: '공동 주문', week: 1, cost: 52, quantity: 8, arrival: 3 },
      { id: 'redirect', kind: 'sale', place: 'guild', name: '이웃 마을 위탁 판매', week: 3, cost: 8, quantity: 'all', price: 9, arrival: 4 },
    ],
  },
  road: {
    title: '폭우 뒤의 목재길', mapLabel: '고갯마을 지도', good: '목재', unit: '묶음', cash: 26, cargo: 6,
    places: {
      market: { name: '제재소 앞 장터', art: 'facilities/sawmill.png' },
      guild: { name: '운송 길드', art: 'map/towns/village.png' },
      dock: { name: '길목', art: 'map/caravans/cart.png' },
    },
    visits: [
      { title: '나무다리가 떠내려갔다', market: '장터에는 목재가 많습니다. 서쪽 공사장은 지금 목재를 더 비싸게 삽니다.', guild: '공사장의 긴급 단가는 2주차까지입니다. 이후 일반 단가로도 거래할 수 있습니다.', dock: '우회로는 열려 있습니다. 운임이 비싸지만 내주 공사장에 닿습니다. 다리는 내주에 복구될 예정입니다.' },
      { title: '다리가 다시 열렸다', market: '저장 공간이 모자란 제재소가 목재를 내놓았습니다.', guild: '예약한 우회 수레가 공사장에 도착하는 주입니다. 복구된 길로 새 화물도 보낼 수 있습니다.', dock: '다리가 열렸습니다. 낮은 운임으로 내주 공사장까지 보낼 수 있습니다.' },
      { title: '공사장 납품 정산', market: '마을 목재 수요가 돌아왔습니다. 남은 화물은 여기에서도 팔 수 있습니다.', guild: '정상 경로 납품 대금이 들어오는 주입니다.', dock: '두 길 모두 통행할 수 있습니다.' },
    ],
    markets: [
      { buy: 9, sell: 7, stock: 7, demand: 6 },
      { buy: 7, sell: 6, stock: 8, demand: 4 },
      { buy: 11, sell: 10, stock: 4, demand: 8 },
    ],
    offers: [
      { id: 'detour', kind: 'sale', place: 'dock', name: '우회로로 공사장 납품', week: 1, cost: 24, quantity: 'all', price: 13, arrival: 2 },
      { id: 'pass', kind: 'sale', place: 'dock', name: '복구된 길로 공사장 납품', week: 2, cost: 6, quantity: 'all', price: 12, arrival: 3 },
    ],
  },
  credit: {
    title: '공방의 외상 장부', mapLabel: '공방 거리 지도', good: '철 도구', unit: '상자', cash: 16, cargo: 4,
    places: {
      market: { name: '공구 장터', art: 'facilities/ironmonger.png' },
      guild: { name: '장인 길드', art: 'map/towns/city.png' },
      dock: { name: '수리 공방', art: 'facilities/toolsmith.png' },
    },
    visits: [
      { title: '도구는 필요하지만 현금이 없다', market: '장터 상인은 지금 현금으로 네 상자를 매입할 수 있습니다.', guild: '서기가 공방의 수리 대금이 3주차에 들어올 예정이라는 장부를 확인해 줍니다.', dock: '공방 주인은 철 도구 네 상자가 필요합니다. 지금 넘기면 3주차에 더 높은 단가로 지급하겠다고 합니다.' },
      { title: '좋은 매입 기회가 생겼다', market: '새 상단이 공구를 싸게 풀었습니다. 현금을 쓸 수 있다면 사서 다음 주 재판매할 수 있습니다.', guild: '외상 계약은 다음 주 정산됩니다. 그 전까지는 그 대금을 거래에 쓸 수 없습니다.', dock: '수리 작업이 진행 중입니다. 공방은 새 외상 주문을 받지 않습니다.' },
      { title: '공방 수리 대금 입금', market: '지난주보다 철 도구 시세가 올랐습니다.', guild: '외상 계약으로 넘긴 도구의 대금이 오늘 정산됩니다.', dock: '공방의 수리 일이 끝났습니다.' },
      { title: '다음 장날', market: '공구 시세가 평소 수준으로 돌아왔습니다.', guild: '지난 정산은 장부에서 확인할 수 있습니다.', dock: '공방은 일반 주문을 받고 있습니다.' },
    ],
    markets: [
      { buy: 13, sell: 11, stock: 3, demand: 4 },
      { buy: 6, sell: 5, stock: 8, demand: 2 },
      { buy: 13, sell: 12, stock: 3, demand: 8 },
      { buy: 10, sell: 9, stock: 7, demand: 6 },
    ],
    offers: [
      { id: 'credit', kind: 'sale', place: 'dock', name: '공방에 외상 판매', week: 1, cost: 0, quantity: 4, price: 15, arrival: 3 },
    ],
  },
} satisfies Record<string, PilotScenario>;

export type PilotId = keyof typeof pilotScenarios;
