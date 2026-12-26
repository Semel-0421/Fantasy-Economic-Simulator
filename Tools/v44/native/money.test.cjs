const assert=require('node:assert/strict')
const test=require('node:test')
const {format,cash,parse,marked}=require('./money.js')

test('gold and silver formatting is exact in both languages',()=>{
  for(const [amount,ko,en] of [
    [0,'0 실버','0 silver'],
    [99,'99 실버','99 silver'],
    [100,'1 골드','1 gold'],
    [5030,'50 골드 30 실버','50 gold 30 silver'],
    [50000,'500 골드','500 gold'],
    [-5030,'-50 골드 30 실버','-50 gold 30 silver'],
    ['9223372036854775807','92,233,720,368,547,758 골드 7 실버','92,233,720,368,547,758 gold 7 silver']
  ]){
    assert.equal(format(amount,false),ko)
    assert.equal(format(amount,true),en)
    assert.equal(parse(ko,-9223372036854775808n),String(amount))
    assert.equal(parse(en,-9223372036854775808n),String(amount))
  }
  assert.equal(format('50301234',true,10000),'50 gold 30.1234 silver')
  assert.equal(marked('주당 -100.0001 코인',false),'주당 -1 골드 0.0001 실버')
  assert.equal(parse('50 gold 100 silver'),null)
  assert.equal(parse('99 실버',100),null)
  assert.equal(parse('92233720368547758 gold 8 silver'),null)
  assert.equal(parse('100'),null)
  assert.equal(parse('0 silver',0),'0')
})

test('cash on hand always shows both denominations in both languages',()=>{
  for(const [amount,ko,en] of [
    [50000,'500골드 0실버','500 gold 0 silver'],
    [30,'0골드 30실버','0 gold 30 silver'],
    [0,'0골드 0실버','0 gold 0 silver'],
    [-30,'-0골드 30실버','-0 gold 30 silver']
  ]){
    assert.equal(cash(amount,false),ko)
    assert.equal(cash(amount,true),en)
  }
  assert.equal(format(50000,false),'500 골드')
  assert.equal(format(30,true),'30 silver')
})
