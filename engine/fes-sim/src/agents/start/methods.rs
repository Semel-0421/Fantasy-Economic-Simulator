//! The method every type starts with on a continent (era change B1): the newest of the era in use,
//! or the newest that needs no input nobody there can make.
use super::spawn::is_site;
use crate::world::NodeTable;
use fes_core::QualityGrade;
use fes_data::database::GameDatabase;
use fes_data::defs::{FacilityDef, Method};

/// By continent and type; a function of the data and the map alone.
pub(crate) struct StartMethods {
    types: usize,
    methods: Vec<Method>,
}

impl StartMethods {
    pub(crate) fn new(db: &GameDatabase, nodes: &NodeTable) -> Self {
        let continents = 0..nodes.continent_count();
        let settled = continents.flat_map(|c| Continent::new(db, nodes, c).settle());
        Self {
            types: db.facilities.len(),
            methods: settled.collect(),
        }
    }

    pub(crate) fn of(&self, continent: i32, def: i32) -> Method {
        self.methods[continent as usize * self.types + def as usize]
    }

    /// The methods a type starts with on any continent, the oldest first.
    pub(crate) fn of_type(&self, def: i32) -> Vec<Method> {
        let of_type = self.methods.iter().skip(def as usize).step_by(self.types);
        let mut methods: Vec<Method> = of_type.copied().collect();
        methods.sort_unstable_by_key(|method| method.era);
        methods.dedup();
        methods
    }
}

/// One continent while its methods settle.
struct Continent<'a> {
    db: &'a GameDatabase,
    /// The types that find a site there.
    types: Vec<&'a FacilityDef>,
    /// By type.
    methods: Vec<Method>,
}

impl<'a> Continent<'a> {
    fn new(db: &'a GameDatabase, nodes: &NodeTable, continent: i32) -> Self {
        let here = |&n: &i32| nodes.continent[n as usize] == continent;
        let has_site = |def: &&FacilityDef| {
            (0..nodes.count() as i32)
                .filter(here)
                .any(|n| is_site(def, nodes, n))
        };
        let newest = db.facilities.iter().map(|def| def.method(db.era()));
        Self {
            db,
            types: db.start_types().filter(has_site).collect(),
            methods: newest.collect(),
        }
    }

    /// Takes types back to older methods until none that knows a way around wants what is missing.
    fn settle(mut self) -> Vec<Method> {
        loop {
            let made = self.made();
            let around = |def: &&FacilityDef| {
                let method = self.around(def, &made)?;
                Some((def.index as usize, method))
            };
            let back: Vec<_> = self.types.iter().filter_map(around).collect();
            if back.is_empty() {
                return self.methods;
            }
            for (def, method) in back {
                self.methods[def] = method;
            }
        }
    }

    /// By base good: whether a type here makes it. One that wants what is missing and knows no way
    /// around makes nothing.
    fn made(&self) -> Vec<bool> {
        let mut makers = self.types.clone();
        loop {
            let mut made = vec![false; self.db.good_count() / QualityGrade::COUNT];
            let recipes = makers.iter().map(|def| self.method(def).recipe);
            for line in recipes.flat_map(|recipe| &self.db.recipes[recipe].outputs) {
                made[line.good.base_index() as usize] = true;
            }
            let before = makers.len();
            makers.retain(|def| {
                let mut missing = self.missing(self.method(def), &made);
                missing.all(|good| self.without(def, good).is_some())
            });
            if makers.len() == before {
                return made;
            }
        }
    }

    fn method(&self, def: &FacilityDef) -> Method {
        self.methods[def.index as usize]
    }

    fn missing<'m>(&self, method: Method, made: &'m [bool]) -> impl Iterator<Item = i32> + 'm
    where
        'a: 'm,
    {
        let inputs = self.db.recipes[method.recipe].inputs.iter();
        let goods = inputs.map(|line| line.good.base_index());
        goods.filter(|&good| !made[good as usize])
    }

    /// The newest method before the present one that does without `good`.
    fn without(&self, def: &FacilityDef, good: i32) -> Option<Method> {
        let present = self.method(def).era;
        let older = def.methods.iter().rev().filter(|m| m.era < present);
        let needs = |method: &Method| {
            let inputs = &self.db.recipes[method.recipe].inputs;
            inputs.iter().any(|line| line.good.base_index() == good)
        };
        older.copied().find(|method| !needs(method))
    }

    /// The older method that does without the first missing input for which there is one.
    fn around(&self, def: &FacilityDef, made: &[bool]) -> Option<Method> {
        self.missing(self.method(def), made)
            .find_map(|good| self.without(def, good))
    }
}
