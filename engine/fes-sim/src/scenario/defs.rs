//! A scenario as written in its data file (`data/scenarios/*.ron`, format in that folder's README).
//! Places and goods are named by key; `resolve` turns them into indices of a built world.

/// One scenario.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ScenarioDef {
    pub id: String,
    pub title: String,
    /// Shown when the scenario opens, before the first week.
    #[cfg_attr(feature = "serde", serde(default))]
    pub intro: String,
    pub seed: u64,
    /// Node key where the player starts.
    pub start_node: String,
    /// Coins in the start node's currency.
    pub start_coins: i64,
    /// The scenario ends after this many weeks.
    pub weeks: i32,
    /// The first goods bought sell for 1.5 times the price paid, anywhere, until the first sale
    /// (spec 5.3).
    #[cfg_attr(feature = "serde", serde(default))]
    pub protected_opening: bool,
    /// Buyer cash earmarked from the start node's national state enterprise before warm-up.
    #[cfg_attr(feature = "serde", serde(default))]
    pub opening_buyer_hold: Option<OpeningBuyerHold>,
    /// Weeks the world runs before the player arrives, so markets hold stock at week 0.
    #[cfg_attr(feature = "serde", serde(default))]
    pub warmup_weeks: i32,
    /// Existing facility stock placed on the starting market shelf after warm-up.
    #[cfg_attr(feature = "serde", serde(default))]
    pub starting_stock: Option<StartingStock>,
    /// Licences are sold at every town of a nation, not only at its core towns.
    #[cfg_attr(feature = "serde", serde(default))]
    pub licences_anywhere: bool,
    /// Goods that need the nation's licence to be sold there, from the start (special goods,
    /// spec 5.5; the shipped data lists none).
    #[cfg_attr(feature = "serde", serde(default))]
    pub licensed: Vec<LicensedGood>,
    pub objectives: Vec<ObjectiveDef>,
    pub events: Vec<EventDef>,
}

/// Buyer funding for a protected opening, in the start node's currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OpeningBuyerHold {
    pub coins: i64,
    pub currency: i32,
}

/// A facility named by what it is. The build finds its row: the world's row numbers move with
/// every change of data or rules.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FacilityKey {
    /// Node key of its place.
    pub node: String,
    /// Its key in `facilities.csv`.
    pub kind: String,
    /// Its level when the player arrives, where the text needs one.
    #[cfg_attr(feature = "serde", serde(default))]
    pub level: Option<i32>,
}

impl std::fmt::Display for FacilityKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "'{}' at '{}'", self.kind, self.node)?;
        self.level
            .map_or(Ok(()), |level| write!(f, " of level {level}"))
    }
}

/// The start market offers at least `units` of the good (middle grade) when the player arrives. What
/// it lacks comes from the shelves of the makers on the continent, the nearest first; no unit is made.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct StartingStock {
    /// What makes the good: a key in `facilities.csv`.
    pub maker: String,
    pub good: String,
    pub units: i32,
}

/// A base good (key) whose sale in a nation (node key) needs that nation's licence.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LicensedGood {
    pub good: String,
    pub nation: String,
}

/// A target shown to the player; done once its goal holds at the end of a week.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ObjectiveDef {
    pub id: String,
    pub text: String,
    pub goal: Goal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Goal {
    /// The statement's net profit reaches this many coins.
    NetProfit(i64),
    /// The scenario contract with this id was delivered.
    ContractDone(String),
    /// The cart holds at least `quantity` of the good.
    Holds { good: String, quantity: i32 },
    /// The player stands at `node` after the scripted event `after` has fired (a return trip).
    BackAt { node: String, after: String },
}

/// A scripted event: fires once, when its trigger holds or at its fallback week, whichever is first.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EventDef {
    pub id: String,
    pub trigger: Trigger,
    /// The week it fires anyway; required for every trigger except `Week`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub fallback_week: Option<i32>,
    pub effects: Vec<Effect>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Trigger {
    /// At the end of this week (weeks played since the start).
    Week(i32),
    /// The player stands at this node (not travelling).
    PlayerAt(String),
    /// The cart holds at least `quantity` of the good.
    Holds { good: String, quantity: i32 },
    /// The scenario contract with this id was delivered.
    ContractDone(String),
    /// Only the fallback week fires it.
    Never,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Effect {
    /// A message to the player.
    Dialog(String),
    /// A delivery request the player may accept: bring `quantity` of `good` to `node` by
    /// `deadline_week` for `reward` coins (in the start currency).
    OfferContract {
        id: String,
        good: String,
        quantity: i32,
        node: String,
        reward: i64,
        deadline_week: i32,
        text: String,
    },
    /// The player's next trip from `from` to `to` meets robbers who take `loss_permille` of the
    /// cart unless guards ride along (insurance refunds as for any encounter).
    Raid {
        from: String,
        to: String,
        loss_permille: i32,
    },
    /// The good's category is worth `percent`% at the node's markets for `weeks` weeks (a market
    /// modifier on value, as a world event makes).
    PriceShock {
        node: String,
        good: String,
        percent: i32,
        weeks: i32,
        text: String,
    },
    /// A company's cash changes by `percent`% (its share price follows its value).
    CompanyNews {
        facility: FacilityKey,
        percent: i32,
        text: String,
    },
    /// The company wins `coins` of orders: its cash rises by that much, paid by the households of
    /// its node (its share price follows its value).
    CompanyOrders {
        facility: FacilityKey,
        coins: i64,
        text: String,
    },
    /// The company pays `per_share` coins on each share the player holds, from the facility's
    /// cash, then its group's.
    Dividend {
        facility: FacilityKey,
        per_share: i64,
        text: String,
    },
    /// Announces bonds of an issuer (the bond desk's issuer number) for the player to buy.
    BondIssue { issuer: i32, text: String },
    /// Pays a coupon of `percent`% of the face of the issuer's bonds the player holds, from the
    /// issuer (a nation's bank reserve, or a company group's cash), in the issuer's coin.
    Coupon {
        issuer: i32,
        percent: i32,
        text: String,
    },
    /// Grants the licence for `good` in the nation `nation` (node key) for a year.
    LicenceOffer {
        good: String,
        nation: String,
        text: String,
    },
}

impl Effect {
    /// The company the effect is about.
    pub fn company(&self) -> Option<&FacilityKey> {
        match self {
            Self::CompanyNews { facility, .. }
            | Self::CompanyOrders { facility, .. }
            | Self::Dividend { facility, .. } => Some(facility),
            _ => None,
        }
    }
}

impl ScenarioDef {
    /// Checks what a world is not needed for: every trigger but `Week` has a fallback week.
    pub fn validate(&self) -> Result<(), String> {
        if self.warmup_weeks < 0 {
            return Err(format!("Scenario '{}' needs warmup_weeks >= 0.", self.id));
        }
        if self.weeks <= 0 {
            return Err(format!("Scenario '{}' needs weeks > 0.", self.id));
        }
        if self
            .opening_buyer_hold
            .is_some_and(|hold| !self.protected_opening || hold.coins <= 0 || hold.currency < 0)
        {
            return Err(format!(
                "Scenario '{}' needs a protected opening, positive buyer hold and valid currency.",
                self.id
            ));
        }
        if self
            .starting_stock
            .as_ref()
            .is_some_and(|stock| stock.units <= 0)
        {
            return Err(format!(
                "Scenario '{}' needs positive starting stock.",
                self.id
            ));
        }
        for e in &self.events {
            if !matches!(e.trigger, Trigger::Week(_)) && e.fallback_week.is_none() {
                return Err(format!("Event '{}' needs a fallback_week.", e.id));
            }
        }
        super::contract_text::validate(self)
    }

    /// Parses a scenario data file (RON; an `Option` field takes a bare value).
    #[cfg(feature = "scenario")]
    pub fn parse(text: &str) -> Result<Self, String> {
        let def: Self = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
            .from_str(text)
            .map_err(|e| e.to_string())?;
        def.validate()?;
        Ok(def)
    }
}
