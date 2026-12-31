function createCounter({stage,button,byId,safe,number,label,atlas,stalls}){
  const walkIn={
    BankTransfer:'national',TakeLoan:'national',RepayLoan:'national',Exchange:'international',
    BuyPlot:'land',SellPlot:'land',BuyShip:'shipbroker',SellShip:'shipbroker',
    BuyBond:'national',SellBond:'national',
    BuyShare:'exchange',SellShare:'exchange',BuyVentureShare:'exchange',SellVentureShare:'exchange',
    BuyCompanyShare:'exchange',SellCompanyShare:'exchange',
    BuyShortLicence:'exchange',SellShort:'exchange',CoverShort:'exchange'
  }
  const groups=[
    ['위탁·길드','ConsignGoods','WithdrawConsignment','JoinGuild','MoveGuildHallCargo'],
    ['은행·환전','BankTransfer','Exchange','TakeLoan','RepayLoan','BuyHoard','SellHoard'],
    ['토지·선박','BuyPlot','SellPlot','BuyShip','SellShip'],
    ['면허·정책','BuyLicense','BuyTradeLicense','Lobby','BuildRoad'],
    ['경매·공시','Bid','SetDisclosure'],
    ['채권·주식','BuyBond','SellBond','BuyShare','SellShare','BuyCompanyShare','SellCompanyShare','TakeUpRight'],
    ['선단·공매도','BuyVentureShare','SellVentureShare','BuyShortLicence','SellShort','CoverShort'],
    ['자산·부채'],['마을 안내']
  ]
  // '3주' is three shares here and three weeks elsewhere, so English needs it said.
  const rate=bps=>number(bps/100)+'%'
  const shares=n=>number(n)+(window.english?' share'+(String(n)==='1'?'':'s'):'주')
  const money=(value,scale=1)=>window.v44Money.format(value,false,scale)
  const cash=window.v44Money.cash
  const language=(ko,en)=>window.english?en:ko
  const companyOp=op=>op==='BuyCompanyShare'||op==='SellCompanyShare'
  const companyName=id=>language('상회 #','Company #')+number(id)
  const companyTitle=op=>op==='BuyCompanyShare'?language('상회 주식 매수','Buy company shares'):language('상회 주식 매도','Sell company shares')
  const companyNote=op=>op==='BuyCompanyShare'?
    language('상장 대륙의 은행 지점이나 통합 거래소에서 거래합니다.','Trade at a bank branch on the listing continent or at a unified exchange.'):
    language('가계의 매수 자금에 따라 일부만 체결될 수 있습니다.','Depending on households’ available funds, only part of the order may fill.')
  const companyMoney=n=>window.v44Money.format(n,Boolean(window.english))
  const companyShares=n=>{
    const count=BigInt(n)
    return count.toLocaleString(window.english?'en-US':'ko-KR')+language('주',count===1n?' share':' shares')
  }
  function companyTarget(target,showPrice=true){
    const match=/^상회 #(\d+) · 주당 (\d+) · 보유 (\d+)주$/.exec(target)
    if(!match)return safe(target)
    const [,id,price,held]=match
    return [companyName(Number(id)),showPrice?language('주당 ','Per share ')+companyMoney(price):'',
      language('보유 ','Held ')+companyShares(held)].filter(Boolean).join(' · ')
  }
  const monetaryOps=new Set(['BankTransfer','Exchange','TakeLoan','RepayLoan','Lobby','Bid','SetDisclosure',
    'BuyBond','SellBond','PrivateBankTransfer','OpenTermDeposit','SendMoneyOrder','BuyFundUnits','BuyHoard','SellHoard'])
  const hoardOp=op=>op==='BuyHoard'||op==='SellHoard'
  const roadStatus='<p role="status">이동을 마친 뒤 신청할 수 있습니다.</p>'
  const fieldName=field=>safe(String(field??'').replace(/\(코인\)$/,''))
  const rowValue=row=>monetaryOps.has(row.kind)?money(row.value):number(row.value)
  const nation=i=>atlas.area(1,Number(i))
  const text=(s,kind)=>window.v44Money.marked(safe(s),false)
    .replace(/(\d+)주(?= · 주당 약)/g,(_,n)=>shares(n))
    // A licence names its nation by node id, every other row by nation order.
    .replace(/국가 (\d+)(?= · (교역|판매) #)/,(_,id)=>atlas.area(null,Number(id)))
    .replace(/(대륙|국가) (\d+)/g,(_,kind,i)=>atlas.area(kind==='국가'?1:0,Number(i)))
    .replace(/(우편환 · )(.+?)( #\d+)/,(_,a,name,id)=>a+atlas.place(name.replaceAll('&lt;','<').replaceAll('&amp;','&'))+id)
    .replace(/^(.+?)(?= 방면)/,name=>atlas.place(name))
    .replace(' · 교역 #-1',' · 교역').replace(' · 교역 #-2',' · 대륙 간 교역')
    .replace(/[a-z_]+@(low|mid|high|best)\b/g,name=>label({name}))
    .replace(/(품목 |면허 대상 )([a-z_]+)/g,(_,prefix,key)=>prefix+safe(window.names43?.goodName(key)??key))
    .replace(/(현금|예금|대출 잔액|납부 예정액|잔액|보유 액면|거래 액면|주당 상환|지불|수령|수수료|회비|비용|최소 예금) (-?[0-9]+|—)(?: → (-?[0-9]+|—))?(?=$| · )/g,
      (_,name,before,after)=>{
        const amount=name==='현금'?cash:money
        return name+' '+(before==='—'?before:amount(before))+(after==null?'':' → '+(after==='—'?after:amount(after)))
      })
    .replace(/(주당|보유) (-?[0-9]+)(?=$| · )/g,
      (piece,name,value)=>name==='주당'?name+' '+money(value):kind==='Exchange'?name+' '+cash(value):piece)
    .replace(/환산액 10,000당/g,'환산액 '+money(10000)+'당')
  const banking=window.v44Banking
  const audit=window.createCounterAudit?.({atlas,number})
  const bankMoney=(value,scale=1)=>window.v44Money.format(value,Boolean(window.english),scale)
  const line=(ko,en,value)=>'<dt>'+language(ko,en)+'</dt><dd>'+value+'</dd>'
  const week=n=>language(number(n)+'주차','Week '+number(n))
  const fundUnits=n=>number(n)+language('좌',String(n)==='1'?' unit':' units')
  let group,op,page,choice,visit,ticket,placeKey
  function reset(index=0){group=index;op=groups[group]?.[1];page=0;choice=0;visit=null;ticket=null;placeKey=null}
  function back(toCity=false){
    if(!visit || toCity && visit.list)return false
    if(!visit.list)visit.list=true
    else {({group,op,page,choice,ticket}=visit);visit=null}
    return true
  }
  const reason=code=>safe(window.gamePort.reasonText?.(code)??'현재 이용할 수 없습니다.')
  const bankName=b=>!b?'—':(b.postal?'우편은행':'무역은행')+' #'+number(b.bank)
  function lender(id,banks=[]){
    if(id>=0)return '국립은행 #'+number(id)
    const bank=banks.find(b=>b.lender===id)
    return bank?bankName(bank):'민간은행 #'+number(-id-1)
  }
  const bankNotes={
    SendMoneyOrder:'수수료가 함께 차감됩니다. 다음 주부터 목적지 우체국에서 수령할 수 있습니다.',
    OpenTermDeposit:'만기 전에는 인출할 수 없습니다. 실제 이자는 은행의 대출 운용 실적에 따라 달라집니다.',
    BuyFundUnits:'한도 내에서 매수할 수 있는 정수 좌수만 매수합니다.',
    RedeemFundUnits:'펀드의 지급 여력에 따라 일부만 환매되거나 전액이 남을 수 있습니다.',
    SellBankShare:'현지 매수 자금이 부족하면 남은 주식은 계속 보유합니다.',
    TakeUpRight:'먼저 만료되는 권리부터 행사합니다. 발행 대륙의 현금과 보유 한도에 따라 수량이 줄어들 수 있습니다.',
    SetBankPolicy:'정책 값은 천분율(‰) 단위입니다.'
  }
  function orderTitle(item){
    if((item.account||item.mainAccount)&&banking)return language('주거래 계좌 지정','Set main account')+' · '+
      banking.accountLabel(item.account??item.mainAccount)
    if(item.bankPolicy||item.op==='SetBankPolicy'&&Array.isArray(item.current))return language('은행 정책 변경','Change bank policy')
    if(item.stockTrade)return (item.op??item.kind)==='BuyBankShare'?language('은행주 매수','Buy bank shares'):language('은행주 매도','Sell bank shares')
    return text(item.title)
  }

  const stockTrade=item=>item.stockTrade?banking?.stockTrade(item.stockTrade,atlas.area,(item.op??item.kind)==='SellBankShare'):''
  function bankOrderInfo(item){
    if(item.account||item.mainAccount)return banking?.accountNote(item.account??item.mainAccount)
    if(item.stockTrade)return [stockTrade(item),
      (item.op??item.kind)==='SellBankShare'?language(bankNotes.SellBankShare,'If local demand is insufficient, unsold shares remain in your portfolio.'):''].filter(Boolean).join(' · ')
    return (item.op??item.kind)==='SetBankPolicy'?language(bankNotes.SetBankPolicy,'Policy values are in parts per thousand (‰).'):
      bankNotes[item.op??item.kind]??''
  }

  function loanWarnings(v){
    return (v.loanMargin??[]).map(m=>'<p class="loanMargin" role="status"><b>'+
      language('대출 담보 부족','Loan collateral shortfall')+'</b> · '+atlas.area(0,m.continent)+' · '+bankMoney(m.shortfall)+
      '<br>'+(v.week>m.saleWeek?language('담보 처분 기한 경과 · '+week(m.saleWeek),
        'Liquidation deadline passed · '+week(m.saleWeek)):
        language('담보 처분 예정 '+week(m.saleWeek),'Liquidation scheduled for week '+number(m.saleWeek)))+'</p>').join('')
  }

  function orderForm(b,post){
    const rows=banking?banking.tickets(b,post):b.orders?.map((item,index)=>({item,index}))
    if(!rows?.length)return '<p>이 은행에서 지금 신청할 수 있는 업무가 없습니다.</p>'
    const choices=rows.map(({item,index})=>`<option value="${index}"${item===ticket?' selected':''}>${orderTitle(item)}</option>`).join('')
    return `<form><label>${post?'우편환':'은행 업무'}<select id="bankOrder" data-bank="${b.bank}">${choices}</select></label>
      <div id="bankInput"></div>${button('previewCounter','미리보기')}</form>`
  }
  const amountHelp='<small id="amountHelp">10골드 25실버처럼 단위까지 적으세요.</small>'
  function orderInput(item,margin){
    ticket=item
    const limit=banking?.withdrawal(item,margin)
    const hint=limit?.note??bankOrderInfo(item)
    if(item.op==='SetBankPolicy'&&Array.isArray(item.min)){
      byId('previewCounter').disabled=false
      byId('bankInput').innerHTML=banking.policyFields(item)+'<p>'+safe(hint)+'</p>'
      return
    }
    if(banking)byId('previewCounter').disabled=!!limit?.blocked
    const policy=item.op==='SetBankPolicy'
    const range=policy?' · '+item.min+'~'+item.max:''
    const attrs=monetaryOps.has(item.op)?`aria-describedby="amountHelp" data-money-minimum="${item.min??1}" placeholder="${window.v44Money.format(item.min??1)}"`:
      `inputmode="${policy?'text':'numeric'}" maxlength="19" pattern="${policy?'-?[0-9]+':'[1-9][0-9]*'}"`
    const input=item.field&&!limit?.blocked?`<label>${safe(item.field+range)}
      <input id="units" type="text" ${attrs} required></label>`:''
    byId('bankInput').innerHTML=input+(input&&monetaryOps.has(item.op)?amountHelp:'')+(hint?'<p>'+safe(hint)+'</p>':'')
  }
  function capitalReport(b){
    if(!b.capitalReport)return ''
    const {bookCapital,demandDeposits,buckets,guaranteeReserve,guaranteedFace}=b.capitalReport
    const maturity=buckets.map(([end,idle,lent])=>week(Number(end)+1)+' · '+
      language('대기 ','Idle ')+bankMoney(idle)+' · '+language('대출 중 ','Lent ')+bankMoney(lent)).join('<br>')
    return '<details><summary>'+language('은행 건전성','Bank financial position')+'</summary><dl>'+
      line('장부자본','Book capital',bankMoney(bookCapital))+
      line('요구불예금','Demand deposits',bankMoney(demandDeposits))+
      line('만기 구간','Term deposit maturities',maturity||'—')+
      line('보증 준비금','Guarantee reserve',bankMoney(guaranteeReserve))+
      line('보증 잔액','Outstanding guarantees',bankMoney(guaranteedFace))+'</dl></details>'
  }

  function bankEquity(b){
    if(!b.equity)return ''
    const {outstanding,limit,remaining,holders}=b.equity
    const name=h=>({
      player:language('나','You'),treasury:language('국고','Treasury'),
      households:language('가계','Households'),other:language('기타 주주','Other shareholders')
    })[h.kind]
    return line('발행 주식','Outstanding shares',shares(outstanding))+
      line('개인 보유 한도','Personal holding limit',shares(limit))+
      line('남은 매수 한도','Remaining purchase limit',shares(remaining))+
      line('주주','Shareholders',holders.map(h=>name(h)+' · '+shares(h.count)).join('<br>')||'—')
  }

  function bankDetails(v,menu,onRoad){
    const banks=v.privateBanks
    if(!banks[choice])choice=0
    const b=banks[choice]
    const options=banks.map((x,i)=>`<option value="${i}" ${i===choice?'selected':''}>${nation(x.nation)} · ${bankName(x)}${x.main?' (주거래)':''}</option>`).join('')
    const unitPrice=raw=>bankMoney(raw,10000)
    const list=(rows,amount)=>rows.map(([end,n,price])=>`${number(Number(end)+1)}주차 · ${amount(n)}${price==null?'':' · 주당 '+unitPrice(price)}`).join('<br>')||'없음'
    const refusal={
      "This bank's loan is not repaid yet.":'이 은행에서 받은 대출을 먼저 상환하세요.',
      'A credit crunch: the bank makes no new loans.':'신용 경색으로 신규 대출을 중단했습니다.'
    }[b.refused]??'현재 이 은행에서 대출을 받을 수 없습니다.'
    const branch=onRoad?language('이동 중','Traveling'):b.branch?language('현지 지점 있음','Local branch'):
      b.local?language('현지 지점 없음','No branch here'):language('다른 국가','Bank in another nation')
    const h=v.bankHere
    const branchNames=h?[h.nationalBranch&&'국립은행',h.postalBranch&&'우편은행',h.tradeBranch&&'무역은행',h.postOffice&&'우체국'].filter(Boolean):[]
    const selectedNation=v.shareIncome?.find(r=>r.nation===b.nation)
    const credit=b.credit,margin=b.margin
    const post=visit?.post && h?.postal===b.bank
    const offices=!onRoad&&stalls&&banking?.offices(v).filter(o=>o.bank===b)
    const hasDesk=offices?.length||(!onRoad&&stalls&&b.orders?.some(item=>item.stockTrade?.market==='unified'))
    function showDesk(item){
      if(!hasDesk)return
      if(item?.stockTrade?.market==='unified'){
        byId('bankDesk').innerHTML=stalls.render(v,'exchange')
        return
      }
      const mail=post||item?.op==='SendMoneyOrder'
      const office=offices?.find(o=>mail?o.key==='post':o.key!=='post')
      byId('bankDesk').innerHTML=office?stalls.render(v,office.key):''
    }
    const transfers=b.transfers?.length?'<dt>수령 대기 우편환</dt><dd>'+b.transfers.map(([id,n])=>'목적지 #'+number(id)+' · '+money(n)).join('<br>')+'</dd>':''
    const left=post?`<h2 class="postOffice">우체국 · ${atlas.place(v.city)}</h2>
      <p>${bankName(b)}</p><dl><dt>수수료율</dt><dd>${number(h.orderFeePermille)}‰</dd>
      <dt>송금 목적지 수</dt><dd>${number(h.destinations.length)}</dd>${transfers}</dl>`:`
      <h2>민간은행</h2><label>은행 선택 <select id="privateBank">${options}</select></label>
      <p>${branch}</p>
      ${b.mainAccount&&banking?'<p>'+language('주거래 계좌','Main account')+' · '+banking.accountLabel(b.mainAccount)+'</p>':''}
      ${!onRoad&&h?.nation>=0?`<details><summary>현지 금융 정보</summary><p>현지 창구 · ${branchNames.join(' · ')||'없음'}</p>
      ${h.payBank==null?'':`<p>상품 결제 계좌 · ${lender(h.payBank,banks)}</p>`}
      ${h.nationalBranch?`<p>국립은행 · 예금 ${money(h.custody)} · 정책 대출 금리 ${rate(h.policyRateBps)} · 대출 가능액 ${money(h.policyRoom)}${h.nationalOpen?'':' · 상회 필요'}</p>`:''}
      ${h.postOffice?`<p>우편환 · 수수료율 ${number(h.orderFeePermille)}‰ · 목적지 ${number(h.destinations.length)}곳</p>`:''}</details>`:''}
      <dl><dt>보통예금</dt><dd>${money(b.deposit)}</dd>
      <dt>대출 잔액</dt><dd>${money(b.debt??'0')}</dd>
      ${onRoad?'':`<dt>대출 가능액</dt><dd>${money(b.loanRoom)}</dd>`}
      ${b.loan?.due==null?'':line('이번 납부 예정액','Payment due now',bankMoney(b.loan.due))}
      ${b.loan?`<dt>주당 상환</dt><dd>${money(b.loan.weekly)} · 연체 ${number(b.loan.overdue)}주</dd>`:''}
      <dt>정기예금 만기</dt><dd>${list(b.terms,money)}</dd>
      ${transfers}</dl>
      ${loanWarnings(v)}${capitalReport(b)}
      ${!onRoad&&b.branch&&b.refused?'<p>'+safe(refusal)+'</p>':''}
      <details><summary>대출 · 증거금 조건</summary><dl>
      ${credit?`<dt>대출 금리</dt><dd>${rate(credit.loanRateBps)}</dd><dt>대출 여력</dt><dd>${money(credit.lendable)}</dd>
      <dt>신용 잔액</dt><dd>${money(credit.outstanding)}</dd><dt>대출 상태</dt><dd>${['대출 가능','신용 경색','자본 기준 미달'][credit.lending]??'—'}${credit.underFloorWeeks?' · '+number(credit.underFloorWeeks)+'주':''}</dd>`:''}
      ${b.advertised?`<dt>공시 정기예금 금리</dt><dd>${b.advertised.map(([weeks,bps])=>number(weeks)+'주 · '+rate(bps)).join('<br>')||'없음'}</dd>
      <dt>정기예금 대출 운용 비율</dt><dd>${number(b.termLentPermille)}‰</dd>`:''}
      ${margin?`<dt>증거금 조건</dt><dd>신용 비중 ${number(margin.creditShare)}‰ · 레버리지 한도 ${number(margin.leverage)}‰
      <br>추가 증거금 기준 ${number(margin.call)}‰ · ${number(margin.weeks)}주
      <br>담보인정비율 ${number(margin.ltv)}‰</dd>`:''}
      </dl></details>`
    stage.innerHTML=`<section class="paper counterList bankDetails" tabindex="0">${menu}${left}</section>
      <section class="paper counterForm bankDetails" tabindex="0">${hasDesk?'<div id="bankDesk"></div>':''}${onRoad?roadStatus:orderForm(b,post)}
      ${post?'':`<details><summary>펀드 · 은행주</summary>
      <dl><dt>펀드 총액</dt><dd>${bankMoney(b.fundValue)}</dd>
      ${b.fund?line('총 좌수','Outstanding fund units',fundUnits(b.fund.units))+
        line('좌당 순자산가치','Net asset value per unit',unitPrice(b.fund.unitPriceE4)):''}
      <dt>수수료율</dt><dd>${number(b.feePermille)}‰</dd>
      <dt>보유 좌수</dt><dd>${number(b.units)}좌</dd>
      <dt>평가액</dt><dd>${money(b.unitsValue)}</dd>
      ${b.sharePriceE4==null?'':'<dt>은행주 기준가</dt><dd>'+unitPrice(b.sharePriceE4)+'</dd>'}
      <dt>보유 은행주</dt><dd>${shares(b.shares)}</dd>${bankEquity(b)}
      <dt>최근 수령 배당</dt><dd>${money(b.dividend)}</dd>
      ${selectedNation?`<dt>올해 주식 소득</dt><dd>${money(selectedNation.income)}</dd><dt>현재 주식 소득세</dt><dd>${money(selectedNation.tax)}</dd>`:''}
      <dt>신주인수권 만료</dt><dd>${list(b.rights,shares)}</dd></dl></details>`}</section>`
    const order=byId('bankOrder')
    if(!onRoad&&order){
      const reserve=v.shortBook?.margins?.find(m=>m.bank===b.bank)
      order.onchange=()=>{
        const item=b.orders[Number(order.value)]
        orderInput(item,reserve)
        showDesk(item)
      }
      order.onchange()
    }else showDesk()
    if(post)return
    byId('privateBank').onchange=e=>{
      choice=Number(e.target.value)
      render(v,'privateBank')
    }
  }
  function town(v,menu,focus){
    const places=v.settlement?.places??[]
    const options=places.map(({key,kind,ownedByPlayer},i)=>{
      const id=Number(key.split(':')[1])
      const facility=kind==='facility'&&v.holdings.facilities.find(f=>f.id===id)
      const name=facility?(window.names43?.facilityName(facility.key)??facility.key):{bank:'국립은행',guild:'길드',land:'토지',facility:'시설'}[kind]
      return `<option value="${i}">${safe(name)}${kind==='land'?'':' #'+number(id)}${ownedByPlayer?' · 보유 중':''}</option>`
    }).join('')
    stage.innerHTML=`<section class="paper counterList">${menu}<h2>마을 안내</h2>
      <p>${!v.settlement?'이동을 마친 뒤 마을을 확인하세요.':v.settlement.market?'시장 있음':'시장 없음'}</p></section>
      <section class="paper counterForm">${options?`<label>장소 선택<select id="place">${options}</select></label>
      <div id="placeActions"></div>`:'이용할 장소가 없습니다.'}</section>`
    if(!places.length) return byId('group').focus()
    const select=byId('place')
    select.value=String(Math.max(0,places.findIndex(p=>p.key===placeKey)))
    select.onchange=()=>{
      const place=places[Number(select.value)]
      placeKey=place.key
      const id=Number(place.key.split(':')[1])
      const kind=place.kind==='bank'?'national':place.kind
      const counter=stalls?.render(v,kind,id)??''
      const actions=place.actions.map(({action,code})=>{
        const [task,title]={deposit:['BankTransfer','입금'],withdraw:['BankTransfer','출금'],buyFacility:['BuyFacility','시설 매입'],
          joinGuild:['JoinGuild','길드 가입·갱신'],buyPlot:['BuyPlot','토지 매입'],sellPlot:['SellPlot','토지 매각']}[action]
        const index=v.actions.find(a=>a.op===task)?.options.findIndex(x=>task==='BankTransfer'?!!x.negative===(action==='withdraw'):
          task!=='JoinGuild'||x.args.guild===id)??-1
        const target=task==='BuyFacility'?(v.holdings.facilities.some(f=>f.id===id&&f.ask!=null)?`id="visitFacility" data-facility="${id}"`:''):
          index<0?'':`data-task="${task}" data-index="${index}"`
        const why=code?reason(code):target?'':'현재 창구에서 신청할 수 없습니다.'
        return `<p><button class="btn" ${why?'disabled':target}>${title}</button> ${why}</p>`
      }).join('')||'<p>이곳에서 신청할 업무가 없습니다.</p>'
      byId('placeActions').innerHTML=counter+actions
    }
    select.onchange()
    const back=focus==='visitFacility' && byId(focus)
    ;(back||select).focus()
  }
  function shareSaleSummary(sale,compact=false){
    const en=Boolean(window.english)
    const amount=value=>window.v44Money.format(value,en)
    const kept=sale.remaining?(en?'Kept '+shares(sale.remaining)+' unsold':'미체결 '+shares(sale.remaining)+' 보유 유지'):''
    const proceeds=atlas.area(0,sale.continent)+(en?' proceeds ':' 수령액 ')+amount(sale.coins)
    if(compact){
      const sold=en?'Sold '+number(sale.filled)+' of '+shares(sale.requested):shares(sale.requested)+' 중 '+shares(sale.filled)+' 매도'
      return ['#'+sale.facility,sold,kept,proceeds].filter(Boolean).join(' · ')
    }
    return [
      (en?'Requested ':'신청 ')+shares(sale.requested),(en?'Filled ':'체결 ')+shares(sale.filled),
      (en?'Company ':'회사 ')+shares(sale.toGroup),(en?'Households ':'가계 ')+shares(sale.toHouseholds),
      kept,(en?'Per share ':'주당 ')+amount(sale.price),proceeds
    ].filter(Boolean).join(' · ')
  }
  function companyNotice(trade){
    return language('주간 정산 전후 보유 수량','Holdings before and after weekly settlement')+' · '+
      companyShares(trade.before)+' → '+companyShares(trade.after)
  }
  function summary(row){
    const audited=audit?.summary(row)
    if(companyOp(row.kind))return [companyTitle(row.kind),language('주문 전','Before order'),companyTarget(row.target),
      row.value==null?'':language('신청 ','Requested ')+companyShares(row.value),
      audited,(row.companyTrade?companyNotice(row.companyTrade):'')].filter(Boolean).join(' · ')
    const position=['SellVentureShare','SellShort','CoverShort'].includes(row.kind)
    const listing=position||['BuyShare','BuyVentureShare','SellShare'].includes(row.kind)
    return [orderTitle(row),listing?'주문 전':'',audit?.target(row)??text(row.target,row.kind),row.shareSale?shareSaleSummary(row.shareSale):
      audited||(row.value!=null?fieldName(row.field)+' '+rowValue(row):''),
      banking?.policyChanges(row.bankPolicy,true),stockTrade(row),
      position&&row.detail?'주간 정산 전후':'',row.detail&&!audited?text(row.detail):'',row.position?text(row.position):'',
      row.closedLot!=null?'계약 종료 #'+row.closedLot:''].filter(Boolean).join(' · ')
  }
  function projection(s){
    const line=text(s)
    return (window.translateEnglish?.(line)??line).replace(/(\d) (골드|실버|gold\b|silver\b)/g,'$1\u00a0$2')
  }
  function receipt(row,instant){
    if(companyOp(row.kind)){
      const quote=row.companyQuote
      const inCurrency=(continent,amount)=>atlas.area(0,continent)+' · '+companyMoney(amount)
      const changes=quote?.changes.map(change=>{
        const coins=BigInt(change.coins)
        const debit=coins<0n
        const caption=debit?language('예상 지불액','Projected debit'):row.kind==='SellCompanyShare'?
          language('예상 수령액','Projected proceeds'):language('예상 입금액','Projected credit')
        return `<dt>${caption}</dt><dd>${inCurrency(change.continent,debit?-coins:coins)}</dd>`
      }).join('')??''
      return `<h3>${companyTitle(row.kind)}</h3><p>${companyTarget(row.target,!quote)}</p>
      <dl><dt class="shareCost">${language('신청 수량','Requested')}</dt><dd>${companyShares(row.value)}</dd>
      <dt>${language('현재 거점 현금','Cash at this settlement')}</dt><dd>${companyMoney(row.before)}</dd>
      ${quote?.unitPrice==null?'':`<dt>${language('주당 가격','Per share')}</dt><dd>${inCurrency(quote.priceContinent,quote.unitPrice)}</dd>`}
      ${changes}
      ${quote?`<dt>${quote.includesQueued?language('대기 주문과 이 주문 처리 직후 예상 현금','Projected cash after queued orders and this order'):
        language('주문 직후 예상 현금','Projected cash after order')}</dt><dd>${inCurrency(quote.cashContinent,quote.cashAfter)}</dd>`:''}</dl>
      ${audit?.details(row,true)??''}
      ${row.companyTrade?`<p>${companyNotice(row.companyTrade)}</p>`:
        row.kind==='SellCompanyShare'?`<p>${companyNote(row.kind)}</p>`:''}
      <p>${language('확정하면 한 주가 진행됩니다. 정산 후 보유 수량은 장부에 기록됩니다.',
        'Confirm to advance one week. Holdings after settlement are recorded in the ledger.')}</p>`
    }
    const audited=audit?.details(row,true)
    const orderInfo=row.bank!=null?bankOrderInfo(row):''
    return `<h3>${orderTitle(row)}</h3><p>${audit?.target(row)??text(row.target,row.kind)}</p>
      <dl>${row.value==null||audited?'':'<dt>'+fieldName(row.field)+'</dt><dd>'+rowValue(row)+'</dd>'}
      <dt>현재 거점 현금</dt><dd>${cash(row.before)}</dd>
      ${row.paymentContinent==null?'':`<dt>단가 통화</dt><dd>${atlas.area(0,row.priceContinent)}</dd>
      <dt class="payment shareCost">지불 합계</dt><dd>${atlas.area(0,row.paymentContinent)} · ${window.v44Money.columns(row.total)}
      ${row.priceContinent===row.paymentContinent?'':'<small>환전 비용 포함</small>'}</dd>
      <dt>주문 직후 예상 현금</dt><dd>${cash(row.cashAfterOrder)}</dd>`}</dl>
      ${banking?.fill(row,true)??''}${audited??''}${banking?.policyChanges(row.bankPolicy)??''}
      ${row.shareSale?'<p>'+shareSaleSummary(row.shareSale)+'</p>':''}
      ${!hoardOp(row.kind)||row.total==null?'':`<p>가격 ${money(row.price)} · 수수료 ${money(row.fee)}<br>
      ${row.kind==='BuyHoard'?'지불 합계 ':'수령 합계 '}${money(row.total)}
      · 주문 직후 예상 현금 ${cash(row.cashAfterOrder)}</p>`}
      ${row.kind==='TakeUpRight'&&row.bank==null?'<p>발행 대륙 지갑에서 납입합니다. 실제 인수량은 잔액과 보유 한도에 따라 달라집니다.</p>':''}
      ${row.bank!=null&&!row.bankPolicy&&!row.mainAccount&&!audited?`<p>주문 직후 예상 · <span>${(row.projection??[]).map(projection).join(' · ')||'현금 변동 없음'}</span></p>`:''}
      ${orderInfo?'<p>'+safe(orderInfo)+'</p>':''}
      <p>${instant?'이번 주에 바로 처리합니다.':'확정하면 한 주가 진행됩니다. 처리 결과와 정산 후 잔액은 장부에 기록됩니다.'}</p>`
  }
  function bankResult(row){
    const audited=audit?.details(row)
    return `<h3>${orderTitle(row)}</h3><p>${text(row.target,row.kind)} · ${week(row.week)}</p>
      <dl>${row.value==null||audited?'':'<dt>'+fieldName(row.field)+'</dt><dd>'+rowValue(row)+'</dd>'}
      <dt>주문 전 현금</dt><dd>${cash(row.before)}</dd>
      <dt>정산 후 현금</dt><dd>${cash(row.balance)}</dd></dl>
      ${row.closedLot!=null?'<p>계약 종료 #'+number(row.closedLot)+'</p>':''}
      ${audited??''}${banking?.policyChanges(row.bankPolicy)??''}
      ${row.stockTrade?'<p>'+safe(stockTrade(row))+'</p>':''}
      ${[audited?'':row.detail,row.position].filter(Boolean).map(line=>'<p>'+text(line)+'</p>').join('')}
      <p>정산 후 잔액에는 이번 주의 다른 수입과 지출도 포함됩니다.</p>`
  }
  function bidTerms(lot,available){
    const units=byId('units'), total=byId('bidTotal')
    const silver=value=>typeof value==='string'&&/^[+-]?\d+$/.test(value)?BigInt(value):null
    const funds=silver(available), arrears=silver(lot.arrears)
    units.dataset.moneyMinimum=lot.minimum
    units.value=window.v44Money.format(lot.minimum)
    const cut=lot.next?' · 유찰 시 '+number(lot.next.weeks)+'주 후 '+money(lot.next.reserve):''
    byId('selection').innerHTML=`${text(lot.label,'Bid')}<br>현재 최저가 ${money(lot.reserve)}${cut}<br>현재 현금 부족분 ${money(arrears)}
      <br>이 대륙의 소지금과 인출 가능 예금 ${money(funds)}`
    units.oninput=()=>{
      const bid=window.v44Money.parse(units.value,lot.minimum)
      if(bid==null){total.textContent='';return}
      const due=BigInt(bid)+(arrears??0n)
      total.textContent='마감 시 필요액 '+money(due)+(arrears==null?' · 부족분 미포함':'')+(funds!=null&&due>funds?
        ' · 지금은 자금이 부족하지만 입찰할 수 있습니다. 마감 시 자금을 확인합니다.':'')
    }
    units.oninput()
  }
  function payload(){
    const order=byId('bankOrder')
    const p=order?{bank:Number(order.dataset.bank),index:Number(order.value)}:{op,index:Number(byId('choice').value)}
    if(order&&ticket?.op==='SetBankPolicy'&&Array.isArray(ticket.min)){
      p.policy=ticket.current.map((_,i)=>byId('bankPolicy'+i).value)
      return p
    }
    const units=byId('units')
    if(units){
      const min=units.dataset?.moneyMinimum
      p.value=min==null?units.value:window.v44Money.parse(units.value,min)
      if(p.value==null){
        units.ariaInvalid='true'
        throw Error('금액을 확인하세요.')
      }
    }
    return p
  }
  const conditions={
    ConsignGoods:'판매할 상품을 수레에 싣고 현지 시장을 확인하세요.',
    WithdrawConsignment:'위탁 판매 중인 상품과 수레의 빈 공간을 확인하세요.',
    JoinGuild:'가입을 받는 길드가 있는 도시에서 회비를 준비하세요.',
    MoveGuildHallCargo:'현지 길드에 가입하고 수레 또는 길드 창고의 재고를 확인하세요.',
    BankTransfer:'은행 지점에서 입출금할 수 있어요. 인출할 때는 증거금을 제외한 잔액을 확인하세요.',
    TakeLoan:'은행 지점에서 기존 대출을 상환하고 담보 여력을 확인하세요.',
    RepayLoan:'대출받은 은행의 지점에서 남은 대출금과 현지 현금을 확인하세요.',
    Exchange:'환전할 통화의 잔액과 현지 환전소를 확인하세요.',
    BuyPlot:'여유 토지가 있는 지역에서 매입비를 준비하세요.',
    SellPlot:'현재 지역에 소유한 토지가 있는지 확인하세요.',
    BuyShip:'선박이 없다면 항구에서 구입할 수 있어요.',
    SellShip:'보유 선박이 정박한 항구로 이동하세요.',
    BuyLicense:'면허 발급지로 이동해 현지 규제 품목을 확인하세요.',
    BuyTradeLicense:'교역 면허 발급지와 이미 보유한 면허를 확인하세요.',
    Lobby:'상회를 설립한 뒤 현지 국가의 정책을 선택하세요.',
    BuildRoad:'공사 중이 아닌 인접 도로의 상태를 확인하세요.',
    Bid:'압류 시설이 경매에 나온 지역으로 이동하세요.',
    SetDisclosure:'상회를 설립해야 합니다. 공시 조정이 허용된 게임에서만 이용할 수 있어요.',
    BuyBond:'현지 은행에서 발행 가능한 채권을 확인하세요.',
    SellBond:'보유 채권을 취급하는 은행 지점을 방문하세요.',
    BuyShare:'시설 주식 거래소에서 매물이 있는 시설을 확인하세요.',
    TakeUpRight:'시설·선단이 발행한 미행사 권리가 필요합니다.',
    SellShare:'보유한 시설 주식의 거래소로 이동하세요.',
    BuyVentureShare:'대륙 거래소에서 선단 주식 매물을 확인하세요.',
    SellVentureShare:'선단 주식을 보유한 대륙의 거래소를 방문하세요.',
    BuyShortLicence:'해당 거래소의 첫 거래 시점과 예금, 면허 비용을 확인하세요.',
    SellShort:'면허를 취득한 뒤 대여 수량과 증거금 한도를 확인하세요.',
    CoverShort:'미상환 수량이 있는 거래소에서 매물과 결제 가능한 예금을 확인하세요.'
  }
  function shortPositions(v){
    if(!v.shortBook)return ''
    const custodian=id=>{
      const bank=v.privateBanks?.find(b=>b.bank===id)
      return bank?bankName(bank):'민간은행 #'+number(id)
    }
    const positions=v.shortBook.positions.map(p=>
      '<p><b>'+(p.venture?'선단':'시설')+' #'+p.asset+'</b> · '+atlas.area(0,p.continent)+' · '+custodian(p.bank)+
      '<br>미상환 '+shares(p.count)+' · 발행 '+shares(p.outstanding)+'<br>주당 '+money(p.price)+
      ' · 현재 주가 기준 상환 평가액 '+money(p.notional)+
      '<br>공매도 대금 '+money(p.proceeds)+' · 진입 단가 '+money(p.entryPrice)+
      ' · 추가 대차 한도 '+shares(p.canBorrow)+'</p>').join('')
    const margins=(v.shortBook.margins??[]).map(m=>
      '<p><b>'+custodian(m.bank)+'</b> · 증거금 '+money(m.margin)+
      ' · 필요 증거금 '+money(m.marginRequired)+' · 추가 납입 기준 '+money(m.callLine)+
      (m.coverTurn==null?'':'<br>'+(m.underCallLine?'증거금 추가 납입 필요':'증거금 충족')+
        ' · '+number(m.coverTurn+1)+'주차 진행 시 강제 상환 기준 확인')+'</p>').join('')
    return '<h3>미상환 공매도</h3>'+(positions||'<p>미상환 공매도가 없습니다.</p>')+margins
  }

  function shortMarkets(v){
    if(!v.shortBook)return ''
    const t=v.shortBook.terms
    const percent=value=>number(value/10)+'%'
    return '<h3>공매도 면허와 조건</h3><p>첫 거래 후 '+number(t.licenceWeeks)+'주 · 최소 예금 '+money(t.licenceDeposit)+
      ' · 면허 비용 '+money(t.licenceFee)+'<br>개설 증거금 '+percent(t.openPermille)+' · 유지 증거금 '+percent(t.callPermille)+
      ' · 연 대여 수수료 '+percent(t.annualFeePermille)+' · 증거금 보충 기한 '+number(t.callWeeks)+'주</p>'+
      v.shortBook.markets.map(m=>'<p><b>'+atlas.area(0,m.continent)+'</b> · '+(m.licensed?'면허 보유':
        m.firstWeek==null?'첫 거래 없음':m.remainingWeeks>0?'면허 신청까지 '+number(m.remainingWeeks)+'주':'거래 기간 충족')+
        (m.firstWeek==null?'':'<br>첫 거래 '+number(m.firstWeek)+'주차 · '+number(m.ageWeeks)+'주 경과')+'</p>').join('')
  }

  function holdingsDisclosure(v,venture){
    const positions=(v.shareHoldings??[]).filter(h=>venture==null||h.venture===venture)
    if(!positions.length)return ''
    const rights=v.actions.find(a=>a.op==='TakeUpRight')?.options??[]
    const changes=[['',''],['유상증자','Paid issue'],['무상증자','Bonus issue'],
      ['주식 병합','Share consolidation'],['자사주 매입','Buyback'],['주식 소각','Write-off']]
    const caption=change=>language(...(changes[change]??changes[0]))
    return '<details class="shareHoldings" open><summary>'+language('보유 주식과 신주인수권','Equity holdings and rights')+'</summary>'+
      positions.map(h=>{
        const heading=(h.venture?language('선단 #','Fleet #'):language('시설 #','Facility #'))+number(h.asset)+' · '+atlas.area(0,h.continent)
        const history=h.history.map(row=>{
          const dilution=row.change===1&&BigInt(row.after)>BigInt(row.before)&&BigInt(row.before)>0n?
            ' · '+language('미참여 시 기존 지분 유지율 ','Ownership retained without subscribing ')+
            number(Number(BigInt(row.before)*10000n/BigInt(row.after))/100)+'%':''
          return week(row.week)+' · '+caption(row.change)+' · '+shares(row.before)+' → '+shares(row.after)+dilution
        }).join('<br>')
        const order=rights.findIndex(o=>o.args?.issuer_kind===(h.venture?2:1)&&o.args.issuer===h.asset)
        const next=h.rights.map((r,i)=>(i===0?language('첫 행사','Exercise first')+' · ':'')+shares(r.count)+' · '+
          language('주당 ','Per share ')+bankMoney(r.priceE4,10000)+' · '+week(r.week)+language(' 만료',' expiry')).join('<br>')
        return '<article><h3>'+heading+'</h3><p>'+language('보유 ','Held ')+shares(h.held)+' · '+
          language('주당 ','Per share ')+bankMoney(h.price)+'<br>'+
          language('발행 주식 ','Outstanding ')+shares(h.outstanding)+'</p>'+
          (history?'<p>'+history+'</p>':h.change?'<p>'+caption(h.change)+'</p>':'')+
          (next?'<p><b>'+language('신주인수권 행사 순서','Rights in exercise order')+'</b><br>'+next+'</p>':'')+
          (order<0?'':'<button class="btn" data-task="TakeUpRight" data-index="'+order+'">'+language('신주인수권 행사','Exercise rights')+'</button>')+'</article>'
      }).join('')+'</details>'
  }

  let marketId, listingId, companyId
  function showCompanies(v,companies,onRoad){
    const publication=byId('companyPublication')
    if(!publication)return
    if(!companies.length){publication.innerHTML='';return}
    const states={Open:language('영업 중','Open'),WindingUp:language('청산 중','Winding up'),Bankrupt:language('파산','Bankrupt')}
    const kinds={General:language('합명회사','General partnership'),LimitedPartnership:language('합자회사','Limited partnership'),
      LimitedCompany:language('유한회사','Limited company'),JointStock:language('주식회사','Joint-stock company')}
    const ownerNames={Merchant:language('상인','Merchant'),Noble:language('귀족 가문','Noble house'),
      Group:language('단체','Group'),Households:language('가계','Households'),BankFund:language('은행 펀드','Bank fund')}
    const holder=account=>{
      const [kind,id]=Object.entries(account??{})[0]??[]
      if(kind==='Player')return language('나','You')
      if(kind==='Households')return ownerNames.Households+' · '+atlas.area(null,id)
      return ownerNames[kind]?ownerNames[kind]+' #'+number(id):'—'
    }
    publication.innerHTML=`<label>${language('상회','Companies')}<select id="companyListing">${companies.map((row,i)=>
      `<option value="${i}">${companyName(row.company)} · ${atlas.area(null,row.node)} · ${states[row.state]??'—'}</option>`).join('')}
      </select></label><div id="companyOffer"></div>`
    const select=byId('companyListing')
    select.value=Math.max(0,companies.findIndex(row=>row.company===companyId))
    select.onchange=()=>{
      const row=companies[Number(select.value)]
      companyId=row.company
      const order=(task,label)=>{
        if(onRoad||!row.venue||row.price==null)return ''
        const index=v.actions.find(action=>action.op===task)?.options.findIndex(option=>option.args.company===row.company)??-1
        return index<0?'':`<button class="btn" type="button" data-task="${task}" data-index="${index}">${label}</button>`
      }
      const percentage=new Intl.NumberFormat(window.english?'en-US':'ko-KR',{style:'percent',maximumFractionDigits:1})
      const owners=row.owners.map(owner=>`<li>${holder(owner.holder)} · ${row.kind==='JointStock'?companyShares(owner.amount):companyMoney(owner.amount)} · ${percentage.format(owner.permille/1000)}</li>`)
      const quote=row.price!=null?atlas.area(0,row.continent)+' · '+language('주당 ','Per share ')+companyMoney(row.price):
        row.state==='Open'?language('비상장','Unlisted'):language('거래 중단','Trading stopped')
      byId('companyOffer').innerHTML=`<p>${kinds[row.kind]??'—'} · ${states[row.state]??'—'} · ${quote}</p>
        ${row.kind==='JointStock'?`<p>${language('보유 주식 ','Shares held ')}${companyShares(row.held)}</p>`:''}
        ${row.bondFace!=='0'?`<p>${language('보유 채권 액면 ','Bond face value held ')}${companyMoney(row.bondFace)}</p>`:''}
        ${owners.length?`<p>${language('소유자','Owners')}</p><ul>${owners.join('')}</ul>`:''}
        ${order('BuyCompanyShare',language('매수','Buy'))}${order('SellCompanyShare',language('매도','Sell'))}`
    }
    select.onchange()
  }
  function bindMarketBoard(v,fleet,onRoad){
    const board=byId('securitiesBoard')
    if(!board)return
    const body=board.querySelector('div')
    let loading=false, loaded=false
    const load=async()=>{
      if(!board.open || loading || loaded)return
      loading=true
      body.textContent='증권 시장 조회 중…'
      try{
        const {markets,exchanges,companies=[]}=await window.gamePort.rpc('securities')
        if(!board.isConnected)return
        if(!markets.length){body.textContent='공시된 증권 시장이 없습니다.';return}
        const here=onRoad?null:markets.find(m=>m.tradable===1)??markets.find(m=>m.tradable)
        if(!markets.some(m=>m.continent===marketId))marketId=(here??markets[0]).continent
        body.innerHTML='<label>대륙 시장<select id="securitiesMarket">'+markets.map(m=>
          '<option value="'+m.continent+'">'+atlas.area(0,m.continent)+'</option>').join('')+'</select></label>'+
          '<div id="marketPublication"></div><div id="marketOrderListing"></div>'+(!fleet?'<div id="companyPublication"></div>':'')
        const select=byId('securitiesMarket')
        const ratio=basisPoints=>new Intl.NumberFormat(window.english?'en':'ko',{
          style:'percent',maximumFractionDigits:2}).format(basisPoints/10000)
        const place=id=>atlas.area(null,id)
        select.value=marketId
        select.onchange=()=>{
          marketId=Number(select.value)
          const market=markets.find(m=>m.continent===marketId)
          const venue=['현재 위치에서 거래할 수 없습니다.','현지 은행 지점에서 거래할 수 있습니다.','이 통합 거래소에서 환전하여 거래할 수 있습니다.'][onRoad?0:market.tradable]
          const phase=['안정','과열','급락'][market.phase]??'공시 없음'
          const localExchanges=exchanges.filter(x=>x.continent===marketId)
          const nearby=onRoad?null:exchanges.find(x=>x.node===v.node)
          byId('marketPublication').innerHTML='<p>'+venue+'</p><dl><dt>시장 국면</dt><dd>'+phase+
            '</dd><dt>가격 프리미엄</dt><dd>'+ratio(market.premium)+'</dd><dt>레버리지</dt><dd>'+ratio(market.leverage)+
            '</dd><dt>신용 증가율</dt><dd>'+ratio(market.creditGrowth)+'</dd><dt>공매도 잔고 비율</dt><dd>'+ratio(market.shortInterest)+
            '</dd><dt>대륙 내 통합 거래소</dt><dd>'+(localExchanges.map(x=>place(x.nation)+' · '+place(x.node)).join('<br>')||'없음')+
            '</dd>'+(nearby?'<dt>현재 통합 거래소</dt><dd>'+place(nearby.node)+'</dd>':'')+'</dl>'
          if(!fleet)showCompanies(v,companies.filter(row=>row.continent===marketId),onRoad)
          const rows=fleet?market.fleet:market.facilities
          const listing=byId('marketOrderListing')
          if(!rows.length){listing.textContent=onRoad||market.tradable?'표시할 상장 종목이 없습니다.':'';return}
          const name=r=>fleet?'선단 #'+number(r.id)+' · '+place(r.node)+' → '+place(r.destination):
            safe(window.names43?.facilityName(r.key)??r.key)+' #'+number(r.id)+' · '+place(r.node)
          listing.innerHTML='<label>상장 종목<select id="securityListing">'+rows.map((r,i)=>
            '<option value="'+i+'">'+name(r)+'</option>').join('')+'</select></label><div id="securityOffer"></div>'
          const choice=byId('securityListing')
          choice.value=Math.max(0,rows.findIndex(r=>r.id===listingId))
          choice.onchange=()=>{
            const r=rows[Number(choice.value)]
            listingId=r.id
            const key=fleet?'venture':'facility'
            const unit=fleet?'VentureShare':'Share'
            const order=(side,title)=>{
              if(onRoad)return ''
              const task=side+unit
              const index=v.actions.find(a=>a.op===task)?.options.findIndex(o=>o.args[key]===r.id)??-1
              return index<0?'':'<button class="btn" type="button" data-task="'+task+'" data-index="'+index+'">'+title+'</button>'
            }
            byId('securityOffer').innerHTML='<p>'+atlas.area(0,marketId)+' 주당 '+money(r.price)+
              ' · 매물 '+shares(r.room)+' · 보유 '+shares(r.held)+'</p>'+order('Buy','매수')+order('Sell','매도')
          }
          choice.onchange()
        }
        select.onchange()
        loaded=true
      }catch{
        body.textContent='증권 시장을 조회하지 못했습니다. 닫았다 다시 여세요.'
      }finally{loading=false}
    }
    board.ontoggle=load

  }
  function render(v,focus){
    const onRoad=!inSettlement(v)
    const scenery=!onRoad&&v.atlas?atlas.scenery?.(v):null
    const securities=group===5||group===6
    const action=id=>v.actions.find(x=>x.op===id)
    const available=v.privateBanks?.length?[...groups,['민간은행']]:groups
    if(onRoad)visit=null
    if(stage.dataset)stage.dataset.department=visit?.list?'bank':['guild','bank','land','policy','auction','stocks','fleet','accounts','town','private'][group]
    const current=visit?.list?'은행 창구':visit?.post?'우체국':''
    const local=banking?button(visit?.list?'closeOffices':'localBanks',visit?.list?'업무 목록':'은행 창구',!!onRoad):''
    const menu=`<div class="counterMenu"><label>업무 분야<select id="group">${current?'<option selected disabled>'+current+'</option>':''}${available.map(([name],i)=>
      `<option value="${i}" ${!current&&group===i?'selected':''}>${name}</option>`).join('')}</select></label>
      ${local}${button('town','마을 안내')}${button('accounts','자산·부채')}</div>`
    const changeGroup=e=>{
      reset(Number(e.target.value))
      if(group===groups.length&&!onRoad){
        const local=v.privateBanks.findIndex(b=>b.local)
        const branch=v.privateBanks.findIndex(b=>b.branch)
        choice=branch>=0?branch:Math.max(0,local)
      }
      render(v,'group')
    }
    if(onRoad && !securities && group!==groups.length-2 && group!==groups.length){
      stage.innerHTML=`<section class="paper counterList">${menu}</section>
        <section class="paper counterForm">${roadStatus}</section>`
      byId('group').onchange=changeGroup
      ;(byId(focus)??byId('group')).focus()
      return
    }
    if(visit?.list){
      const list=banking.offices(v)
      const item=list.find(x=>x.key===visit.key)??list[0]
      visit.key=item?.key
      const [left,right]=banking.directory(v,list,item,{button,place:atlas.place,number})
      stage.innerHTML='<section class="paper counterList">'+menu+left+'</section>'+
        '<section class="paper counterForm officeInfo" tabindex="0">'+(item?stalls?.render(v,item.key)??'':'')+right+'</section>'
      byId('group').onchange=changeGroup
      const origin=byId(visit.origin)
      visit.origin=null
      const active=byId('office-'+visit.key)??byId('bankDirectory')??byId('accountList')
      ;(origin && !origin.disabled?origin:active).focus()
      return
    }
    if(group===groups.length && v.privateBanks?.length){
      bankDetails(v,menu,onRoad)
      byId('group').onchange=changeGroup
      ;(byId(focus)??byId('privateBank')??byId('bankOrder')??byId('group')).focus()
      return
    }
    if(group===groups.length-1){
      town(v,menu,focus)
      byId('group').onchange=changeGroup
      return
    }
    const shortDesk=groups[group].includes("SellShort")
    const branch=v.settlement?.bankBranch
    const requiresCompany=v.bankHere?.nationalBranch?!v.bankHere.nationalOpen:branch!=null&&v.holdings.company==null
    const restricted=id=>requiresCompany&&['BankTransfer','TakeLoan','RepayLoan'].includes(id)
    const a=onRoad?null:action(op)
    const hoardCounter=v.money?.hoardCounter
    const mixed=walkIn[op]==='exchange'&&scenery?.node?.unifiedExchange
    const office=hoardOp(op)?hoardCounter&&hoardCounter.bank===v.bankHere?.trade&&'trade':
      walkIn[op]==='exchange'&&!mixed?'national':walkIn[op]
    const guild=op==='JoinGuild'||op==='MoveGuildHallCargo'
    const clerk=!a||!stalls?'':guild?'<div id="guildDesk"></div>':mixed&&a.options.length?
      '<div id="stockDesk"></div>':office?stalls.render(v,office,null,scenery):''
    const hoards=(v.money?.hoards??[]).map(h=>['주화 비축',
      '대륙 '+h.continent+' · 국가 '+h.issuer+' · 순도 '+number(h.fineness)+'‰ · 비축 액면 '+money(h.amount)+(h.saleFee==null?'':' · 전량 매도 수수료 '+money(h.saleFee))+' · 수수료 차감 전',h.value])
    const income=(v.shareIncome??[]).flatMap(r=>[['올해 주식 소득','국가 '+r.nation,r.income],['현재 주식 소득세','국가 '+r.nation,r.tax]])
    const actionChoices=a?.options.map((option,index)=>({option,index})).filter(({option})=>op!=='Lobby'||option.args?.policy!==3)
    const entries=a?actionChoices:[...v.accounts,...hoards,...income]
    const last=Math.max(0,Math.ceil(entries.length/5)-1)
    page=Math.min(last,Math.max(0,page))
    const start=5*page
    const rows=entries.slice(start,start+5)
    const pages=last?`<div class="pagination">${button('choicePrev','이전',!page)}${page+1} / ${last+1}${button('choiceNext','다음',page===last)}</div>`:''
    const options=groups[group].slice(1).map(id=>{
      const x=action(id)
      if(!x)return ''
      const count=id==='Lobby'?x.options.filter(option=>option.args?.policy!==3).length:x.options.length
      if(restricted(id)) return `<button id="do${id}" data-task="${id}" disabled><span>${safe(x.title)}</span><small>상회 필요</small></button>`
      return `<button id="do${id}" data-task="${id}" aria-pressed="${id===op}" ${x.locked||!count?'class="noTarget"':''}><span>${companyOp(id)?companyTitle(id):safe(x.title)}</span>
        <small>${x.locked?'사용 불가':count?'대상 '+number(count)+'건':'대상 없음'}</small></button>`
    }).join('')
    const accounts=a?'':rows.map(([type,name,value,id])=>`<div class="assetRow"><b>${safe(type)}</b><span>${type==='대출'&&id!=null?lender(id,v.privateBanks)+' · ':''}${text(name)}</span>
      <strong>${type==='현금'?cash(value):/^-?\d+$/.test(value)?money(value):safe(value).replace(/^(\d+)주$/,(_,n)=>shares(n))}</strong></div>`).join('')
    const input=a?.input
    const minimum=input&&(op==='BuyBond'||op==='SellBond')?` · 최소 ${money(input.min)}`:''
    const attrs=input?.key==='amount'?`aria-describedby="amountHelp" data-money-minimum="${input.min}" value="${window.v44Money.format(input.min)}"`:
      input?`inputmode="numeric" maxlength="19" pattern="${input.min===0?'0|':''}[1-9][0-9]*" value="${input.min||1}"`:''
    const form=!a?'':restricted(op)?`<p role="status">${reason('needs_company')}</p>`:a.locked?'<p role="status">현재 게임에서는 공시 조정을 사용할 수 없습니다. 자료실에서 공개된 기업 공시를 열람할 수 있습니다.</p>':!rows.length?
      '<p role="status">현재 선택할 대상이 없습니다.</p><p>'+(companyOp(op)?companyNote(op):text(conditions[op]??a.note,op))+'</p>':`<form>
      <label>대상 선택<select id="choice">${rows.map(({option,index})=>`<option value="${index}" ${index===choice?'selected':''}>${audit?.offer(option)??(companyOp(op)?companyTarget(option.label):text(op==='Bid'?'시설 #'+option.args.facility:option.label,op))}</option>`).join('')}</select></label>
      <div id="selection"></div>
      ${input?`<label>${companyOp(op)?language('수량(주)','Number of shares'):fieldName(input.label)}${minimum}<input required id="units" ${attrs}></label>`:''}
      ${input?.key==='amount'?amountHelp:''}${op==='Bid'?'<div id="bidTotal" role="status"></div>':''}${button('previewCounter','미리보기')}</form>${pages}`
    stage.innerHTML=`<section class="paper counterList" tabindex="0">${menu}
      ${a?'<div class="goodsList">'+options+'</div>':'<h3>자산·부채 및 보유 내역</h3>'+accounts+pages}
      ${securities?`${onRoad?roadStatus:''}<details id="securitiesBoard"><summary>증권 시장 공시</summary><div></div></details>`:''}
      ${banking?.shareSearch(a)??''}${securities?holdingsDisclosure(v,op==='TakeUpRight'?null:shortDesk):''}
      ${shortDesk?shortMarkets(v):''}</section>
      <section class="paper counterForm${op==='Bid'?' bankDetails':''}" tabindex="0">${clerk}${a?`<h2>${companyOp(op)?companyTitle(op):safe(a.title)}${group===1&&op!=='Exchange'&&!hoardOp(op)&&branch!=null?' · '+lender(branch):''}</h2><p>${companyOp(op)?companyNote(op):text(a.note)}</p>
      ${hoardOp(op)&&hoardCounter?`<p>무역은행 #${number(hoardCounter.bank)} · ${nation(hoardCounter.nation)} · 이번 주 판매 한도 ${money(hoardCounter.saleLimit)} · 판매 완료 ${money(hoardCounter.sold)} · 매수 가능 ${money(hoardCounter.left)}</p>`:''}
      ${hoardOp(op)&&v.money?`<p>수수료율 ${number(v.money.feePermille)}‰ · 위험 가산율 ${number(v.money.standard?.risk?v.money.riskPermille:0)}‰</p>`:''}${op==='SellShip'?audit?.ship(v.ship,v.ledger)??'':''}${form}${shortDesk?shortPositions(v):''}`:
      `<h2>상단 자금</h2><dl><dt>현지 현금</dt><dd>${cash(v.money?.cash??v.balance)}</dd>
      <dt>상회 자금</dt><dd>${v.holdings.companyCash==null?'미설립':money(v.holdings.companyCash)}</dd></dl>
      <p>지갑과 예금은 통화와 국가별로 표시합니다. 공매도 증거금 등 인출이 제한된 금액도 예금에 포함됩니다.</p>
      <p>주식은 보유 수량과 현재 단가, 채권은 액면 금액입니다.</p>${audit?.ship(v.ship,v.ledger)??''}
      ${loanWarnings(v)}${!securities?holdingsDisclosure(v):''}${shortPositions(v)}`}</section>`
    if(byId('shareNumber'))banking.bindSearch(a,byId)
    bindMarketBoard(v,group===6,onRoad)
    byId('group').onchange=changeGroup
    if(byId('choice')){
      const update=()=>{
        choice=Number(byId('choice').value)
        const option=a.options[choice]
        if(!option)return
        if(guild&&stalls)byId('guildDesk').innerHTML=stalls.render(v,'guild',option.args?.guild)
        if(op==='Bid')return bidTerms(option,a.available)
        byId('selection').innerHTML=(audit?.offer(option)??(companyOp(op)?companyTarget(option.label):text(option.label,op)))+(option.max==null?'':' · 최대 '+shares(option.max))
        if(op==='SellShort'&&byId('units'))byId('units').max=option.max??''
        if(mixed&&stalls){
          // A capital serves local orders at the bank and other continents' orders at the exchange.
          const venue=option.tradable??v.shortBook?.markets.find(m=>m.continent===option.args?.continent)?.tradable
          const where=venue===1?'national':venue===2?'exchange':null
          byId('stockDesk').innerHTML=where?stalls.render(v,where,null,scenery):''
        }
      }
      byId('choice').onchange=update
      update()
    }
    ;(byId(focus)??byId('group')).focus()
  }
  function click(target,v){
    if(target.id==='localBanks' || target.dataset.office && !visit){
      if(!visit)visit={group,op,page,choice,ticket,key:target.dataset.office}
      visit.list=true
    }else if(target.id==='closeOffices')return back()
    else if(target.dataset.office && visit?.list)visit.key=target.dataset.office
    else if(visit?.list && (target.id==='openOffice'||target.id==='bankDirectory')){
      const item=banking.offices(v).find(x=>x.key===visit.key)
      const directory=target.id==='bankDirectory'
      if(!directory && (!item || item.requiresCompany))return false
      group=directory||item.bank?groups.length:1
      if(group===groups.length && !v.privateBanks?.length)return false
      const selected=item?.bank??v.privateBanks?.find(b=>b.local&&b.main)
      choice=Math.max(0,v.privateBanks?.indexOf(selected)??0)
      page=0;op=groups[group]?.[1];visit.list=false
      visit.origin=target.id
      visit.post=!directory&&item.key==='post'
    }else if(visit?.list && target.id==='accountList'){
      group=groups.length-2;op=undefined;page=0;visit.list=false
      visit.origin=target.id
    }else if(target.id==='accounts')reset(groups.length-2)
    else if(target.id==='town'||target.dataset.place){reset(groups.length-1);placeKey=target.dataset.place}
    else if(target.dataset.task){
      op=target.dataset.task
      group=groups.findIndex(g=>g.includes(op))
      choice=Number(target.dataset.index??0)
      page=Math.floor(choice/5)
    }
    else if(target.id==='choicePrev'||target.id==='choiceNext') page+=target.id==='choiceNext'?1:-1
    else return false
    return true
  }
  return {reset,render,summary,companyNotice,saleNotice:sale=>shareSaleSummary(sale,true),receipt,bankResult,payload,click,back}
}
