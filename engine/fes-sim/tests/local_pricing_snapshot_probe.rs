use fes_core::testing::{fixtures_dir,flat_free_data_dir};
use fes_data::{database::GameDatabase, FileDataSource, MapDef};
use fes_sim::{Simulation, System, economy::{MarketStore,pricing::PricingSystem}, replay::StepFile};
use fes_save::{read_save,write_save};
#[test]
fn compare_snapshots() {
    let source=FileDataSource::new(flat_free_data_dir());
    let db=GameDatabase::load(&source).unwrap();
    let map=MapDef::load(&source).unwrap();
    let mut total=0;
    for t in [0,1,3,51,52,53,103,104] {
        let step=StepFile::read(&fixtures_dir().join(format!("runs/Default_Seed1_ThirtyYears/steps/turn_{t}.bin.gz"))).unwrap();
        let (header,mut sections)=read_save(&step.save).unwrap();
        let pp=step.records.iter().position(|r| r.label=="system:economy.pricing").unwrap();
        for r in &step.records[..pp] {
            for s in &r.sections { *sections.iter_mut().find(|old| old.key==s.key).unwrap()=s.clone(); }
        }
        let mut sim=Simulation::load(db.clone(),map.clone(),&write_save(&header,&sections)).unwrap();
        PricingSystem::default().execute(sim.context_mut()).unwrap();
        for s in &step.records[pp].sections { *sections.iter_mut().find(|old| old.key==s.key).unwrap()=s.clone(); }
        let expected=Simulation::load(db.clone(),map.clone(),&write_save(&header,&sections)).unwrap();
        let got=sim.world().get::<MarketStore>(); let want=expected.world().get::<MarketStore>();
        assert_eq!(got.price.len(),want.price.len());
        let price=got.price.iter().zip(&want.price).filter(|(x,y)|x!=y).count();
        let stock=got.stock.iter().zip(&want.stock).filter(|(x,y)|x!=y).count();
        println!("turn {t} cells {} different prices {price} stocks {stock}",got.price.len());
        total+=price+stock;
    }
    assert_eq!(total,0);
}
