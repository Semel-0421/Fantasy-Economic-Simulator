const {test}=require('node:test')
const assert=require('node:assert/strict')
const fs=require('node:fs'),vm=require('node:vm')

function setup(){
  let offers=[]
  const listing={html(rows){offers=rows;return rows.map(r=>r.city).join('')},chosen(){return offers[0]},bind(){}}
  const createJourney=vm.runInNewContext(fs.readFileSync(require.resolve('./journey.js'),'utf8')+'\ncreateJourney',{
    window:{v44Money:require('./money.js')},createListing:()=>listing
  })
  const stage={querySelector:()=>({})}
  const trips=createJourney({stage,atlas:{place:String},button:(id,text)=>'<button id="'+id+'">'+text+'</button>',
    icon:()=>'',label:r=>String(r.good),number:String,byId:()=>({focus(){}})})
  return {trips,stage}
}

test('request status comes from the engine board while the retained node still points at town',()=>{
  const {trips,stage}=setup()
  const request={id:5,city:'Old Market',node:2,turnsAway:1,reward:10,deadline:9,good:1}
  const view={node:0,week:5,journey:{active:false},atlas:{routes:[]},goods:[],
    board:{onTheRoad:true,requests:[],lot:null}}
  trips.board(view)
  assert.match(stage.innerHTML,/이동 중에는 수락할 수 없습니다/)
  assert.doesNotMatch(stage.innerHTML,/previewTake/)
  trips.board({...view,holdings:{cart:[{good:1,qty:'3'}]},board:{...view.board,lot:{...request,qty:1,bond:2}}})
  assert.match(stage.innerHTML,/진행 중인 계약/)
  assert.match(stage.innerHTML,/Old Market/)
  assert.match(stage.innerHTML,/수레 보유량 · 3/)
})

test('weekly walking shows the engine allowance and the projected remainder',()=>{
  const {trips}=setup()
  assert.match(trips.walkStatus({leftPermille:742,queuedSteps:[],queuedLeftPermille:742}),/남은 시간 74\.2%/)
  const queued=trips.walkStatus({leftPermille:742,queuedSteps:[18,7],queuedLeftPermille:0})
  assert.match(queued,/대기 중인 도보 이동 · 18 → 7/)
  assert.match(queued,/대기 이동 후 남은 시간 0%/)
})
