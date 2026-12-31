const assert=require('node:assert/strict')
const fs=require('node:fs')
const vm=require('node:vm')

const window={english:true,v44Money:{format:value=>value+' silver'}}
vm.runInNewContext(fs.readFileSync(__dirname+'/counter-audit.js','utf8'),{window})
const audit=window.createCounterAudit({atlas:{area:(_level,id)=>'Place '+id},number:String})

const guild={kind:'MoveGuildHallCargo',audit:{requested:10,moved:3,sourceBefore:3,sourceAfter:0,destinationAfter:6,toHall:true}}
assert.match(audit.summary(guild),/Requested 10.*Moved 3.*remaining 0/i)
const ship={kind:'BuyShip',audit:{price:'400002',continent:0,seized:true,clearingContinent:1,cleared:'300000',offset:'100000',refund:'200000'}}
assert.match(audit.details(ship),/Place 0 · 400002 silver.*Place 1 · 100000 silver.*Place 1 · 200000 silver/s)
const sale={kind:'SellCompanyShare',audit:{coins:'100',continent:1,filled:'2',destination:'fund',account:3,credited:'100',fundAmount:'100',fundUnits:'10'}}
assert.match(audit.details(sale),/Fund #3.*100 silver.*10 units/s)
const bank={kind:'SellBankShare',audit:{...sale.audit,requested:'3'}}
assert.match(audit.details(bank),/Requested.*3.*Shares sold.*2.*Fund #3.*100 silver.*10 units/s)
assert.doesNotMatch(audit.summary(bank),/Wallet credit/)
for(const [destination,label] of [['bank','Bank account'],['national','National custody account']]){
  const deposit={...bank,audit:{...bank.audit,destination,account:4,credited:'85',fundAmount:null,fundUnits:null}}
  assert.match(audit.summary(deposit),new RegExp(label+' #4.*Account credit.*85 silver.*Wallet credit.*15 silver'))
}
const zero={...bank,audit:{...bank.audit,destination:'none',coins:'0',credited:'0',fundAmount:null,fundUnits:null}}
assert.match(audit.summary(zero),/Shares sold 2.*Sale proceeds.*0 silver/)
assert.doesNotMatch(audit.summary(zero),/Destination|Wallet|Fund|Account credit/)
assert.match(audit.ship({state:'docked',dock:12}),/data-ship-dock data-node="12"/)
const travelled={state:'docked',dock:12,voyage:true}
for(const passage of ['0','1','300']){
  const ledger=[{action:'travel',destination:12,passage},{action:'advance'}]
  assert.equal(audit.ship(travelled,ledger).includes('At sea'),passage==='0')
}
const paired={...travelled,parallelLand:true}
for(const way of [undefined,'land','water']){
  const ledger=[{action:'travel',destination:12,passage:'0',way}]
  assert.equal(audit.ship(paired,ledger).includes('At sea'),way==='water')
}
assert.equal(audit.target(ship),'Seized ship')
const repayment={kind:'RepayLoan',audit:{requested:'1500',paid:'1000',before:'1000',after:'0',continent:0}}
assert.match(audit.details(repayment,true),/Expected payment/)
assert.match(audit.details(repayment),/>Payment</)
const road={kind:'BuildRoad',audit:{from:1,to:2,estimate:'10000',paid:'1411',reserved:'402',remaining:'5000',staged:true,weeks:2,steps:1,continent:0}}
assert.match(audit.details(road),/10000 silver.*1411 silver.*402 silver.*1 week.*5000 silver/s)
assert.match(audit.ship({state:'sailing',dock:null}),/At sea/)
assert.doesNotMatch(audit.ship({state:'seized',dock:12}),/data-node/)
