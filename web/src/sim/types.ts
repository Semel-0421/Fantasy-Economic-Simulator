// Types of everything that crosses the engine boundary. Each is inferred from a schema that
// tests/types.test.ts checks against JSON the engine writes (engine/fes-sim/tests/web_fixtures.rs),
// so a change to a Rust serde shape fails a test here. Rust i32/i64/u8 and raw Fx values are all
// plain numbers; tuples are arrays; an enum is its name or `{Name: body}` (the serde default).
import { arr, bool, type Infer, lit, num, obj, opt, str, tag, tup } from './schema';

const bankPolicy = obj({ term_margin_permille: num, loan_rate_offset_permille: num, dividend_permille: num, invest_share_permille: num });

export const playerCommandSchema = tag({
  BankTransfer: obj({ amount: num }),
  Exchange: obj({ from_continent: num, to_continent: num, amount: num }),
  TakeLoan: obj({ lender: num, amount: num }),
  RepayLoan: obj({ lender: num, amount: num }),
  Bid: obj({ facility: num, amount: num }),
  BuyBond: obj({ issuer: num, amount: num }),
  SellBond: obj({ issuer: num, amount: num }),
  MoveFacilityCash: obj({ facility: num, amount: num }),
  SetFacilityControl: obj({ facility: num, mode: num }),
  BuyFacility: obj({ facility: num, price: num, axis: num }),
  FoundCompany: obj({ headquarters: num, focus: num, cost: num }),
  ExpandFacility: obj({ facility: num }),
  RepurposeFacility: obj({ facility: num, def_key: str }),
  JoinGuild: obj({ guild: num }),
  MoveGuildHallCargo: obj({ guild: num, good: num, quantity: num, to_hall: bool }),
  ShowGoods: obj({ good: num, quantity: num }),
  TakeBackTreasure: obj({ good: num, quantity: num }),
  BuyPlot: null,
  SellPlot: null,
  BuyLicense: obj({ good: num }),
  BuyTradeLicense: obj({ kind: num }),
  BuyMiningRight: obj({ facility: num }),
  BuyShip: null,
  SellShip: null,
  Lobby: obj({ nation: num, policy: num, direction: num, amount: num, base_good: num }),
  BuildRoad: obj({ destination: num }),
  BuyShare: obj({ facility: num, count: num }),
  SellShare: obj({ facility: num, count: num }),
  BuyShortLicence: obj({ kind: num }),
  SellShort: obj({ venture: bool, asset: num, count: num }),
  CoverShort: obj({ venture: bool, asset: num, count: num }),
  BuyGoods: obj({ good: num, quantity: num, pay_from_deposit: bool }),
  SellGoods: obj({ good: num, quantity: num }),
  ConsignGoods: obj({ good: num, quantity: num }),
  WithdrawConsignment: obj({ good: num, quantity: num }),
  MoveCargo: obj({ facility: num, good: num, quantity: num, to_warehouse: bool }),
  Travel: obj({ destination: num, guards: bool, insurance: bool }),
  BuyVentureShare: obj({ venture: num, count: num }),
  SellVentureShare: obj({ venture: num, count: num }),
  TakeRequest: obj({ request: num, quantity: num }),
  SetDisclosure: obj({ group: num, method: lit('InputStock', 'BadBills', 'EarlyContractRevenue', 'FinancingAsOperating', 'InsuranceReserve', 'VentureAtCost'), amount: num }),
  SetFacilityRequests: obj({ facility: num, on: bool }),
  PrivateBankTransfer: obj({ bank: num, amount: num }),
  SetMainBank: obj({ nation: num, bank: num }),
  SendMoneyOrder: obj({ to_node: num, amount: num }),
  OpenTermDeposit: obj({ bank: num, term_weeks: num, amount: num }),
  BuyFundUnits: obj({ bank: num, coins: num }),
  BuyHoard: obj({ bank: num, coins: num }),
  SellHoard: obj({ bank: num, issuer: num, fineness: num, coins: num }),
  RedeemFundUnits: obj({ bank: num, units: num }),
  BuyBankShare: obj({ bank: num, count: num }),
  SellBankShare: obj({ bank: num, count: num }),
  SetBankPolicy: obj({ bank: num, policy: bankPolicy }),
  TakeUpRight: obj({ issuer_kind: num, issuer: num, count: num }),
});
export type PlayerCommand = Infer<typeof playerCommandSchema>;

const collateralKind = lit('Deposit', 'WarehouseCargo', 'CartCargo', 'Facility', 'Ship', 'Shares', 'Land');
const assetMarketKind = lit('Stock', 'Property', 'Venture');
const tripQuote = obj({
  route: num,
  fee: num,
  fee_continent: num,
  toll: num,
  toll_continent: num,
  makers: num,
  cargo_units: num,
  passage: num,
  guards: num,
  insurance: num,
  insurer: opt(num),
  cargo_value: num,
  encounter_chance: num,
});

const companyKind = lit('General', 'LimitedPartnership', 'LimitedCompany', 'JointStock');
/** Who can own a founded company: a house, a family or an estate, a merchant. */
const companyOwner = tag({ Noble: num, Group: num, Merchant: num });
const poster = tag({ Facility: num, Town: num, Site: num });
const take = tag({ Now: null, MembersFirst: num, TooFar: num, NoWay: null });
const edgeTurn = obj({ from: num, to: num, turn: num });
const yearOnly = obj({ year: num });
const goodsTraded = obj({ market: num, good: num, bought: bool, requested: num, filled: num, price: num, price_continent: opt(num), turn: num });
const consignmentChanged = obj({ market: num, good: num, requested: num, change: num, pending: num });

export const simEventSchema = tag({
  AuctionClosed: obj({ facility: num, won_by_player: bool, price: num, turn: num }),
  FraudDetected: obj({ group: num, turn: num }),
  /** A bank was given new capital: by an issue, or (anew) founded again after its shares were cancelled. */
  BankRecapitalised: obj({ bank: num, nation: num, anew: bool, shares: num, coins: num, turn: num }),
  BondDefaulted: obj({ group: num, turn: num }),
  BondTraded: obj({ issuer: num, face: num }),
  BuildingFinished: obj({ kind: num, place: num, turn: num }),
  BuildingLost: obj({ kind: num, place: num, turn: num }),
  CargoMoved: obj({ facility: num, good: num, to_warehouse: bool, requested: num, moved: num }),
  CoinsExchanged: obj({ from_continent: num, to_continent: num, paid: num, received: num, fee: num }),
  CompanyBankrupt: obj({ company: num, proceeds: num, paid: num, lost: num, by_members: num }),
  CompanyClosed: obj({ company: num, paid_out: num }),
  CompanyFounded: obj({ company: num, kind: companyKind, node: num, facility: num, owners: arr(tup(companyOwner, num)) }),
  PlayerEquitySale: obj({
    issuer_kind: num, issuer: num, requested: num, filled: num, continent: num, coins: num,
    account: tag({ Player: num, BankVault: num, NationalCustody: num }), credited: num, fund: opt(tup(num, num, num)),
  }),
  ConsignmentChanged: consignmentChanged,
  PlayerConsignmentSettled: obj({ market: num, good: num, filled: num, proceeds: num, operator_fee: num, continent: num, turn: num }),
  CollateralSeized: obj({ nation_node: num, kind: collateralKind, facility: num, value: num, turn: num }),
  CurrencyMinted: obj({ continent: num, year: num, coins: num }),
  Debased: obj({ nation: num, old_fineness: num, new_fineness: num, year: num }),
  EmancipationEnacted: obj({ nation: num, year: num }),
  EmergencyEnded: obj({ nation: num, kind: num, year: num }),
  EmergencyStarted: obj({ nation: num, kind: num, year: num }),
  FacilityBankrupt: obj({ facility: num, was_player_owned: bool, warehouse_claim_until: num, turn: num }),
  FacilityClosed: obj({ facility: num, turn: num }),
  FacilityExpanded: obj({ facility: num, level: num }),
  FacilityFounded: obj({ facility: num, group: num }),
  FacilityRepurposed: obj({ facility: num, def_index: num }),
  FinancialEventEnded: obj({ nation: num, kind: num, turn: num }),
  FinancialEventStarted: obj({ nation: num, kind: num, turn: num }),
  GoodsShown: obj({ node: num, good: num, quantity: num, counted: num, turn: num }),
  GoodsTraded: goodsTraded,
  /** A fund could not pay a redemption in full; one event a fund and week for the households. */
  FundRedemptionShort: obj({ bank: num, households: bool, units_asked: num, units_paid: num, turn: num }),
  GuildHallCargoMoved: obj({
    guild: num, good: num, to_hall: bool, requested: num, moved: num, source_before: num, source_after: num, destination_after: num,
  }),
  GuildJoined: obj({ guild: num, expires_turn: num, fee: num }),
  GuildMembershipExpired: obj({ guild: num, turn: num }),
  HouseholdsUpdated: yearOnly,
  IncomeTaxCollected: obj({ year: num, households: num, companies: num }),
  LicenseBought: obj({ base_good: num, nation: num, expires_turn: num, price: num }),
  LicenseExpired: obj({ base_good: num, nation: num, turn: num }),
  LoanRepaid: obj({ nation_node: num, turn: num }),
  LoanTaken: obj({ nation_node: num, amount: num, balance: num, weekly_payment: num }),
  Lobbied: obj({ nation: num, policy: num, base_good: num, direction: num, amount: num }),
  LostWarehouseCleared: obj({ facility: num, lost: arr(tup(num, num)), turn: num }),
  MarginCalled: obj({ nation_node: num, shortfall: num, sale_turn: num }),
  MarketBurst: obj({ kind: assetMarketKind, node: num, premium: num, turn: num }),
  MarketHeated: obj({ kind: assetMarketKind, node: num, premium: num, turn: num }),
  /** Principal given up in a week. bearer: 0 the national bank (bank -1), 1 a private bank's capital, 2 its time depositors. */
  LoanWrittenOff: obj({ bearer: num, nation: num, bank: num, amount: num, turn: num }),
  MerchantBankrupt: obj({ merchant: num, turn: num }),
  MerchantVehicleBought: obj({ agent: num, vehicle: num }),
  MiningRightGranted: obj({ facility: num, nation: num, metal: num, expires_turn: num, fee: num }),
  MiningRightLapsed: obj({ facility: num, nation: num, metal: num }),
  NationMinted: obj({ nation: num, continent: num, year: num, coins: num, solith: num, argen: num }),
  NobleContractBroken: obj({ vassal: num, lord: num, turn: num }),
  NpcLoanDefaulted: obj({ facility: num, merchant: num, nation_node: num, turn: num }),
  PeopleMigrated: obj({ from: num, to: num, people: num }),
  PlayerArrived: obj({ node: num, turn: num }),
  PlayerLoanPayment: obj({ lender: num, continent: num, requested: num, before: num, paid: num, after: num }),
  PlayerRequestSettled: obj({
    request: num, node: num, good: num, currency: num, units: num, gross: num, tax: num, returned: num, forfeited: num,
    turn: num, status: lit('Delivered', 'Expired', 'Withdrawn'),
  }),
  PlayerRoadWeek: obj({
    from: num, to: num, continent: num, paid: num, reserved: num, estimate: num, remaining: num,
    steps: num, weeks: num, given_up: bool, staged: bool, turn: num,
  }),
  RecoinageCompleted: obj({ nation: num, year: num }),
  RecoinageStarted: obj({ nation: num, year: num }),
  StandardCoinChanged: obj({ continent: num, issuer: num, fineness: num, year: num }),
  PolicyReviewed: obj({
    nation: num,
    year: num,
    toll_step: num,
    license_price_step: num,
    license_added: num,
    license_removed: num,
    influence: num,
  }),
  RequestExpired: obj({ poster, node: num, good: num, units: num, refunded: num, turn: num }),
  RequestFilled: obj({ poster, node: num, good: num, reward: num, turn: num }),
  RequestPosted: obj({ poster, node: num, good: num, quantity: num, reward: num, deadline: num, turn: num }),
  RoadBuilt: edgeTurn,
  RoadLost: edgeTurn,
  ShareCountChanged: obj({ issuer_kind: num, issuer: num, change: num, count: num, player_coins: num, turn: num }),
  ShipBought: obj({ price: num, continent: num, seized: bool, clearing_continent: num, cleared: num, offset: num, refund: num }),
  ShortCalled: obj({ nation: num, shortfall: num, cover_turn: num }),
  ShortsCovered: obj({ nation: num, cost: num, lent: num, turn: num }),
  StateProjectFinished: obj({ kind: num, node: num, turn: num }),
  StatisticsPublished: yearOnly,
  SubsidyEnacted: obj({ nation: num, good: num, turn: num }),
  SupplyContractBroken: obj({ seller: num, buyer: num, responsible: num, undelivered: num, unpaid: num }),
  SupplyContractSigned: obj({ seller: num, buyer: num, quantity: num, unit_price: num }),
  TripEncounter: obj({ destination: num, loss: num, loss_value: num, refund: num, turn: num }),
  TripStarted: obj({ destination: num, arrival_turn: num, paid: tripQuote, turn: num }),
  WorkGivenUp: obj({ kind: num, from: num, turn: num }),
  WorldEventStarted: obj({ definition: num, node: num, turn: num }),
  CommandApplied: obj({ command: opt(playerCommandSchema), turn: num }),
  CommandRejected: obj({ command: opt(playerCommandSchema), reason: str, turn: num }),
  Other: obj({ type_name: str }),
  /** A scripted scenario event (or a delivered scenario contract, `event` = contract id). */
  ScenarioDialog: obj({ event: str, text: str, coins: num, continent: num, turn: num }),
  ObjectiveDone: obj({ objective: str, turn: num }),
  ScenarioEnded: obj({ net_profit: num, objectives_done: num, turn: num }),
});
export type SimEventRecord = Infer<typeof simEventSchema>;

export const turnReportSchema = obj({ turn: num, events: arr(simEventSchema) });
export type TurnReport = Infer<typeof turnReportSchema>;

/** Ordered by exercise priority, each entry is [count, raw Fx price, lapse turn]. */
const rights = arr(tup(num, num, num));
/** right_price is raw Fx; change is the ShareChange of the last year, else 0. */
const holding = obj({
  venture: bool, asset: num, count: num, price: num, outstanding: num, change: num, right: num, right_price: num, rights,
});
const shareChange = obj({
  issuer_kind: num, issuer: num, group: num, change: num, turn: num, shares: num, coins: num, proceeds: num,
  loan_repaid: num, residual: num, price_before: num, holders_loss: num, short_shares: num, short_gain: num,
  short_realised: num,
});
const postings = arr(tup(str, num));
const filing = obj({
  year: num, quarter: num,
  balance: obj({
    cash: num, inputs: opt(num), receivables: num, ventures: opt(num), facilities: opt(num),
    bond_holdings: num, contract_advances: num, bonds: num, loans: num, claims_due: num,
    advances_received: num, equity: opt(num), outside_equity: opt(num),
  }),
  income: obj({ cash_received: postings, cash_paid: postings, accrued_income: postings, accrued_expense: postings }),
  cash_flow: obj({ operating: num, investing: num, financing: num, unclassified: num }),
  flags: obj({ receivables_outrun_revenue: opt(bool), input_turnover_falling: opt(bool), quarter_end_spike: opt(bool) }),
});
/** Each pair is [solith, argen]. */
const metalPair = tup(num, num);

export const viewSchemas = {
  coinage: obj({
    continents: arr(obj({
      continent: num, path_target: num, coin_supply: num, gap: num,
      issued: arr(obj({ issuer: num, fineness: num, coins: num })),
    })),
    nations: arr(obj({
      nation: num, continent: num, bullion_solith: num, bullion_argen: num, bullion_target: num,
      struck_solith: num, struck_argen: num, minted_coins: num,
    })),
  }),
  metals: obj({
    nations: arr(obj({
      nation: num, continent: num, rights: metalPair, quota: metalPair, dug: metalPair, dug_fine: metalPair,
      preempted: metalPair, released: metalPair, bought: metalPair, melted: metalPair, sold: metalPair, struck: metalPair,
      opening: metalPair, bullion: metalPair, offered: metalPair, carry: metalPair, bullion_target: num,
      spent_on_metal: num, minted_coins: num, mint_gain: num,
    })),
    continents: arr(obj({
      continent: num, price_sum: metalPair, price_weeks: metalPair, par: metalPair, brought_in: metalPair, taken_out: metalPair,
    })),
    treasure: arr(obj({ nation: num, holder_kind: num, metal: num, units: num, fine: num, wealth: num })),
    world: arr(obj({
      metal: num, start: num, outside_coins: num, dug: num, made: num,
      working_loss: num, melt_loss: num, other_out: num, struck: num,
    })),
  }),
  credibility: obj({
    nations: arr(obj({
      nation: num, continent: num, coin: num, bonus: num, fiscal: num, fiscal_score: num,
      bond_spread: num, spread_before_relief: num, national: num, custody_share: num, net_yield: num, loss_rate: num,
      behind_weeks: num, group_custody: num, player_custody: num, placeable: num, player_cut: num, debt_netted: num,
      fineness: num, deficit_years: num, clean_years: num, debased_this_year: bool, recoining: bool, recoinage_paused: bool,
      emergency_kind: num, emergency_year: num,
      bill_from_excess: num, bill_from_grant: num, bill_from_bonds: num, bill_from_wallet: num, bill_dropped: num,
      metal_receipts: num, remint_gain: num, recoin_metal: num, remint_gain_year: num, recoin_metal_year: num,
      sold_solith: num, sold_argen: num, sold_pieces: num,
    })),
    continents: arr(obj({
      continent: num, standard_issuer: num, standard_fineness: num, standard_premium: num, quality: num, trust: num,
      risk_markup: bool, over_path: num,
      rows: arr(obj({ issuer: num, fineness: num, circulating: num, hoarded: num, premium: num })),
    })),
    player_hoards: arr(obj({ continent: num, issuer: num, fineness: num, coins: num, premium: num, value: num })),
    hoard_fee_permille: num, risk_permille: num,
  }),
  consignments: arr(obj({ market: num, good: num, quantity: num, available: num, pledged: num })),
  playerBills: arr(obj({ market: num, good: num, outstanding: num, due: num, pledged: num })),
  companyFilings: arr(obj({
    group: num, owned: bool, can_adjust: bool, quarterly: opt(filing), annual: opt(filing),
    quarterly_inventory: opt(arr(obj({
      continent: num, known_units: num, unknown_units: num, group_cost: str,
      internal_margin: str, evidenced_sale_units: num, evidenced_cost_of_sales: str,
    }))),
    quarterly_inventory_losses: opt(arr(obj({
      continent: num, known_units: num, unknown_units: num, group_cost: str,
    }))),
    quarterly_intragroup_reconciliation: opt(obj({ unmatched: num, missing_basis: num })),
    quarterly_share_changes: opt(arr(shareChange)),
  })),
  newspapers: arr(obj({
    continent: num, paper: lit('Gazette', 'Optimist', 'Pessimist'), turn: num,
    articles: arr(obj({
      subject: opt(num), kind: lit('StateDecision', 'Contract', 'Bankruptcy', 'FraudDetected', 'OfficeRelease',
        'Disclosure', 'RedFlag', 'FraudRumour', 'ContractBroken', 'Debasement', 'RecoinageStarted',
        'RecoinageCompleted', 'StandardCoinChanged', 'EmergencyStarted', 'EmergencyEnded'),
      tone: lit('positive', 'neutral', 'negative'), nation: opt(num),
    })),
  })),
  chronicle: arr(obj({ kind: lit('CropFailure', 'WorkedOutMine', 'NewRoad', 'Boom'), place: num, turn: num })),
  start_mark: num,
  purse: obj({
    node: num,
    local_continent: num,
    coins: arr(num),
    travel_destination: num,
    arrival_turn: num,
    deposits: arr(num),
    loans: arr(obj({ lender: num, nation: num, balance: num, weekly_payment: num, due: num, overdue_weeks: num })),
    bonds: arr(tup(num, num)),
  }),
  cargo: obj({
    cart: arr(tup(num, num)),
    warehouses: arr(tup(num, num, num)),
    ship_owned: bool,
    ship_docked_at: num,
  }),
  contracts: arr(
    obj({
      seller: num,
      buyer: num,
      from_node: num,
      to_node: num,
      good: num,
      quantity: num,
      unit_price: num,
      end_turn: num,
      prepaid: num,
    }),
  ),
  shares: obj({ shares: arr(holding), ventures: arr(holding), shorts: arr(tup(holding, num)) }),
  licences: arr(obj({ base_good: num, nation: num, expires_turn: num })),
  /** Shares the bank the player stands in sells (empty on the road); price in coins per share. */
  exchange: arr(obj({ facility: num, name: str, node: num, price: num, held: num, room: num })),
  /** Merchant groups on the road: the node they left, where they arrive and when. */
  caravans: arr(obj({ from: num, to: num, arrival_turn: num })),
  statement: obj({
    turn: num,
    published_year: num,
    nation_total: arr(num),
    reserve_ratio: arr(num),
    loan_rate: arr(num),
    continent_total: arr(num),
    price_index: arr(num),
    inflation: arr(num),
    /** Loans owed to each lender, three a nation: the national bank, the postal bank, the trade bank. */
    lender_lent: arr(num),
    /** A nation's two private banks together: time deposits owed, fund value, capital. */
    term_deposits: arr(num),
    fund_value: arr(num),
    bank_capital: arr(num),
    records: arr(tup(num, arr(num))),
  }),
  /**
   * The bank counters of the player's node and every private bank (two a nation: group kind 9
   * postal, 10 trade). A bank id is its group id, -1 for none; `lender` is the id loan commands take. Rates
   * and prices are raw Fx. lending: 0 open, 1 credit crunch, 2 resting. share_event: 0 none,
   * else the kind of the share count change of the last year.
   */
  privateBanks: obj({
    here: obj({
      node: num,
      nation: num,
      national_branch: bool,
      national_open: bool,
      custody: num,
      policy_rate: num,
      policy_room: num,
      policy_refused: str,
      postal: num,
      trade: num,
      postal_branch: bool,
      trade_branch: bool,
      post_office: bool,
      main_bank: num,
      pay_bank: opt(num),
      order_fee_permille: num,
      order_destinations: arr(num),
    }),
    banks: arr(
      obj({
        bank: num,
        kind: num,
        nation: num,
        lender: num,
        capital: num,
        book_capital: num,
        share_price: num,
        shares_outstanding: num,
        share_event: num,
        holders: arr(tup(num, num)),
        last_dividend: num,
        share_cap: num,
        loan_rate: num,
        lendable: num,
        loans_out: num,
        lending: num,
        under_floor_weeks: num,
        loan_room: num,
        loan_refused: str,
        demand_deposits: num,
        terms: arr(tup(num, num)),
        term_lent_permille: num,
        buckets: arr(tup(num, num, num)),
        fund_value: num,
        fund_units: num,
        unit_value: num,
        fund_fee_permille: num,
        guarantee_reserve: num,
        guaranteed_face: num,
        policy: bankPolicy,
        policy_min: bankPolicy,
        policy_max: bankPolicy,
        player: obj({
          deposit: num,
          term_deposits: arr(tup(num, num)),
          units: num,
          units_value: num,
          shares: num,
          right: num,
          right_price: num,
          rights,
          last_dividend: num,
          orders: arr(tup(num, num)),
        }),
      }),
    ),
  }),
  /** Price is raw Fx (whole coins << 16); offer is what traders pay per unit on a sale, in coins. */
  market: obj({ quotes: arr(obj({ good: num, price: num, stock: num, offer: num })) }),
  /** Levels: 0 continent, 1 nation, 2 region, 3 city, 4 village. Terrain: 0 road, 1 mountain, 2 river, 3 sea. */
  map: obj({
    nodes: arr(obj({ id: num, key: str, name: str, level: num, parent: num, continent: num, tags: arr(str) })),
    routes: arr(obj({ from: num, to: num, turns: num, terrain: num })),
  }),
  goods: arr(obj({ id: num, key: str, base_price: num })),
  /**
   * The request board as the player sees it: the requests within reach (id is stable across weeks;
   * poster_kind 0 a facility, 1 a town, 2 a building site), the lot the player holds (same fields as a scenario
   * contract, reward a coin per unit, plus the bond) and the player's facilities with their
   * posting switch.
   */
  requests: obj({
    requests: arr(
      obj({ id: num, node: num, good: num, min_grade: num, open: num, reward: num, deadline: num, turns_away: num, poster_kind: num, guild: num, take }),
    ),
    lot: opt(obj({ id: num, good: num, quantity: num, node: num, reward: num, deadline_week: num, bond: num, barred: num })),
    facilities: arr(obj({ facility: num, node: num, on: bool })),
  }),
  /** The scenario results statement (null in free mode); coins of the start continent. */
  results: opt(
    obj({
      revenue: num,
      costs: obj({ purchases: num, travel: num, protection: num, losses: num, other: num }),
      net_profit: num,
      start_coins: num,
      end_coins: num,
      /** Shares at the exchange's price and bonds at face; net_profit = end_coins + holdings - start_coins. */
      holdings: num,
      weeks: num,
    }),
  ),
  /** The running scenario's title, opening text and length in weeks (null in free mode). */
  scenario: opt(obj({ id: str, title: str, intro: str, weeks: num })),
  objectives: arr(obj({ id: str, text: str, done: bool, done_week: num })),
  scenario_contracts: arr(
    obj({
      id: str,
      good: num,
      quantity: num,
      node: num,
      reward: num,
      deadline_week: num,
      text: str,
      accepted: bool,
      delivered: bool,
      expired: bool,
    }),
  ),
} as const;

/** The position once this week's queued commands and this one apply. */
export const commandPreviewSchema = obj({
  error: opt(obj({ code: str, args: arr(tup(str, num)), text: str })),
  purse: viewSchemas.purse,
  cargo: viewSchemas.cargo,
  stock: arr(tup(num, num)),
  consignments: viewSchemas.consignments,
  trades: arr(goodsTraded),
  consignment_changes: arr(consignmentChanged),
});

export type CommandPreview = Infer<typeof commandPreviewSchema>;
export type TradeFill = Infer<typeof goodsTraded>;
export type ConsignmentChange = Infer<typeof consignmentChanged>;
export type ViewName = keyof typeof viewSchemas;
export type Views = { [K in ViewName]: Infer<(typeof viewSchemas)[K]> };

/** `{result: "Ok"}` or `{result: "Error", message}` as the engine's `preview` returns it. */
export type CommandResult = { result: 'Ok' } | { result: 'Error'; message: string };
