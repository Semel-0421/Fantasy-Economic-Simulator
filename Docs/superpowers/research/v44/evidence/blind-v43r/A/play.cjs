const note=t=>fs.appendFileSync('progress.ko.md',t+'\n')
try{
if(!fs.existsSync('progress.ko.md'))note('# 자유 모드 · 현금 500 G로 시작\n27주 은행 확인 후 도시로 출발 예약. 28주 이동, 29주 도시 은행에서 사냥막 #163 42 G에 1주 매수 예약. 30주부터 단일 종목의 최근 13주 평균 대비 저가 매수, 반등 매도. 현금 75 G 확보 목표. 마지막 주 전 잔여 지분 매도 시도.\n')
let prices=fs.existsSync('prices.json')?JSON.parse(fs.readFileSync('prices.json')):[42]
for(;;){
const s=(await show()).replaceAll(',','')
const [,date,y,w,cash]=s.match(/((\d+)년차 (\d+)주)\n(\d+) G/)
const [,price]=s.match(/#163\n(\d+) 코인/)
const [,held,stock]=s.match(/매수 가능 물량\n(\d+)주 \/ (\d+)주/)
const turn=(y-1)*52+Number(w)-27
if(w==27)await snap(turn===520?'final':'year'+y)
if(turn===520){note(date+' 종료 '+cash+' G, 사냥막 '+held+'주, 시세 '+price+' G');break}
const mean=prices.reduce((a,b)=>a+b)/prices.length
let action='관망'
if(/접수 0건/.test(s)){
if(held>0&&(turn>=511||price>=mean*1.025||held>4&&price>mean))action='매도 예약'
else if(turn<508&&stock>0&&held<7&&cash-price>=75&&(price<=mean*0.98||held<3&&price<=mean&&turn%6===0))action='매수 예약'
if(action!='관망'){
await click(action)
await p.getByText('접수 1건',{exact:true}).waitFor({timeout:3500})
}
}
note(date+' · '+cash+' G · '+held+'주 보유 · '+price+' G / 평균 '+mean.toFixed(1)+' · '+action)
prices=[...prices.slice(-12),Number(price)]
fs.writeFileSync('prices.json',JSON.stringify(prices))
await click('다음 주')
await p.getByText(date,{exact:true}).first().waitFor({state:'hidden',timeout:180000})
await p.getByText(/^\d+년차 \d+주$/).first().waitFor({timeout:180000})
}
}catch(e){note(String(e));fs.writeFileSync('stop.txt',await show())}
fs.writeFileSync('screen.txt',await show())
