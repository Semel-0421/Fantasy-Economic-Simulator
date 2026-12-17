import init,{WasmSim} from './pkg/fes_wasm.js'
const ready=init()
let sim,week0,scenario,bankNode,branch
const csv=['config','eras','events','facilities','goods','history_events','map_nodes','map_routes','market_profiles','recipes','specialties']
const scenarios=['','s1_first_venture','s2_shares_and_bonds','s3_licences_abroad']
const read=async f=>{const r=await fetch(f);if(!r.ok)throw Error(f);return r.text()}
const view=(key,arg)=>sim.view(key,arg)
function state(full=false){
 const turn=sim.turn(),purse=view('purse')
 if(bankNode!==purse.node){
  bankNode=purse.node
  branch=sim.preview_queued({BankTransfer:{amount:1}}).error!=='There is no bank branch here.'
 }
 const data={turn,purse,branch,market:view('market',purse.node),scenario,week0}
 for(const name of ['cargo','exchange','licences','caravans','requests','consignments','playerBills','shares'])data[name]=view(name)
 data.ops=view('operations')
 if(full){data.map=view('map');data.goods=view('goods')}
 if(scenario){data.objectives=view('objectives');data.contracts=view('scenario_contracts');data.results=null}
 return data
}
async function run(op,arg){
 await ready
 if(op==='start'){
  const id=arg.id
  const files=Object.fromEntries(await Promise.all(csv.map(async n=>[n+'.csv',await read((id?'fullscale/':'data/')+n+'.csv')])))
  const game=id?WasmSim.new_scenario(files,await read('scenarios/'+scenarios[id]+'.ron')):arg.bytes?WasmSim.load(files,arg.bytes):new WasmSim(files,BigInt(arg.seed))
  sim?.free();bankNode=null;sim=game;scenario=view('scenario');week0=sim.turn()
  return state(true)
 }
 if(op==='next'){
  const report=sim.step()
  const events=report.events.filter(e=>typeof e==='object'&&Object.keys(e).some(k=>['CommandApplied','CommandRejected','PlayerArrived','GoodsTraded','PlayerConsignmentSettled','ConsignmentChanged','BondTraded','LicenseBought','LicenseExpired','LoanTaken','LoanRepaid'].includes(k)))
  return {...state(),events,dialogs:report.events.flatMap(e=>e.ScenarioDialog?[e.ScenarioDialog]:[]),results:scenario&&report.events.some(e=>e.ScenarioEnded)?view('results'):null}
 }
 if(op==='accept'){sim.accept_contract(arg);return state()}
 if(op==='preview')return sim.preview_queued(arg)
 if(op==='queue'){
  const preview=sim.preview_queued(arg)
  if(preview.error!=null)throw Error(preview.error)
  sim.queue(arg);return true
 }
 if(op==='save')return sim.save()
 if(op==='view')return view(arg)
 throw Error(op)
}
self.onmessage=async({data:{id,op,arg}})=>{
 try{postMessage({id,value:await run(op,arg)})}
 catch(e){postMessage({id,error:e.message||String(e)})}
}
