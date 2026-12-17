eval(fs.readFileSync("next.js","utf8"))
state.history??=[[71,72,78,65,84]]
state.index??=0
state.basis??=71
state.entry??=4
while(!fs.existsSync("pause2")){
let s=await screen(),n=state.turn(s)
if(n===520){await shot("final");state.log(s.split('\n').slice(3,6).join(' '));break}
let prices=Array.from(s.replaceAll(',','').matchAll(/#[0-4]\n(\d+) 코인/g),m=>+m[1])
if(prices.length!==5)throw Error(s.slice(0,160))
let cash=+s.replaceAll(',','').match(/현지 현금\n(\d+)/)[1]
let holdings=()=>+s.match(/매수 가능 물량\n(\d+)주/)[1]
let h=holdings(),i=state.index,offer=prices[i]
let recent=state.history.slice(-3),rank=prices.map((x,j)=>x<=cash?x/recent[0][j]:0)
let best=rank.indexOf(Math.max(...rank))
let action="상승 대기"
if(h>0){
action='보유'
if(offer<recent.at(-1)[i] || n-state.entry>=35 || n===519){
await click(745,470);await key("Control+a");await p.keyboard.type(String(h));await click(805,560)
action="매도 "+h
}
}else if(prices[best]<=cash&&(rank[best]>1.02&&n<519)){
state.index=i=best
await click(340,258+i*61)
s=await screen()
if(holdings())throw Error("unexpected shares")
await click(886,474);await click(690,560)
state.entry=n;state.basis=prices[i]
action="매수 최대"
}
if(action.startsWith("매")){
await wait(500)
if(!(await screen()).includes("접수 1건"))throw Error((await screen()).slice(-150))
}
state.history.push(prices)
await state.next('시세 '+prices.join('/')+' · #'+i+' '+action+' · 기준가 '+state.basis)
}
