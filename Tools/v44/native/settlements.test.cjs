const {test}=require('node:test')
const assert=require('node:assert/strict')
const vm=require('node:vm'),fs=require('node:fs')

function formatter(window){
  const create=vm.runInNewContext(fs.readFileSync(require.resolve('./settlements.js'),'utf8')+'\ncreateSettlements',{window})
  return create({money:n=>n+'s',number:String,label:r=>r.name,site:(_,i)=>'N'+i,wallet:(_,i)=>'C'+i})
}

test('weekly entries expose the actual amounts, loss, deadlines and payment currency',()=>{
  const window={}
  const format=formatter(window)
  const rows=[
    {kind:'request',status:'Delivered',request:2,units:'4',gross:'43',tax:'2',returned:'4',forfeited:'0',name:'Salt',currency:0},
    {kind:'request',status:'Expired',request:9,units:'5',gross:'0',tax:'0',returned:'0',forfeited:'6',name:'Rice',currency:0},
    {kind:'consignment',filled:'2',name:'Wool',proceeds:'9007199254740993',fee:'1',node:4,currency:1},
    {kind:'cover',node:3,cost:'8',lent:'6',currency:1},
    {kind:'loan',node:7,shortfall:'18',deadline:12,currency:1},
    {kind:'expiry',facility:4,lost:[{name:'Silk',units:12}]},
    {kind:'road',from:2,to:4,paid:'9',reserved:'-8',remaining:'15',steps:2,weeks:4,currency:1,staged:true}
  ]
  const v={week:10,ledger:[{orderWeek:9,settlements:rows},{orderWeek:10}]}
  const html=format.book(v)
  for(const re of [/실수령.*41s/,/보증금 몰수.*6s/,/Wool.*C1.*9007199254740993s/,/대출 전환.*6s/,
    /12주차/,/Silk.*12/,/예치.*-8s/])assert.match(html,re)
  window.english=true
  assert.doesNotMatch(format.book(v),/[가-힣]/)
  assert.equal(format.book({ledger:[]}), '')
})

test('a bid above the closing price can fail and a former owner need not have bid',()=>{
  const window={}
  const format=formatter(window)
  const auction={kind:'auction',facility:8,won:false,bid:'100',price:'80',node:2,currency:1}
  const v={ledger:[{orderWeek:9,settlements:[auction,{...auction,facility:9,bid:'0'}]}]}
  const ko=format.book(v)
  assert.match(ko,/미낙찰.*내 입찰 C1 100s.*낙찰가 C1 80s/)
  assert.match(ko,/>경매 종료<.*시설 #9/)
  window.english=true
  const en=format.book(v)
  assert.match(en,/Bid unsuccessful.*My bid C1 100s.*Closing price C1 80s/)
  assert.match(en,/>Auction closed<.*Facility #9/)
  assert.equal(en.match(/My bid/g).length,1)
})
