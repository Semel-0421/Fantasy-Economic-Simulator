window.createCounterAudit=function({atlas,number}){
  const t=(ko,en)=>window.english?en:ko
  const money=value=>window.v44Money.format(value,Boolean(window.english))
  const currency=(continent,value)=>atlas.area(0,continent)+' · '+money(value)
  const place=id=>atlas.area(null,id)
  const line=(label,value)=>[label,value]
  const shipKind=seized=>seized?t('압류선 경매가','Seized ship auction price'):t('신조선 가격','New ship price')
  const inProgress=a=>a.staged?t('자재와 임금을 주별로 지급합니다.','Materials and wages are paid weekly.'):
    t('착공할 때 공사비를 지급합니다.','The construction cost is paid when work begins.')
  function destination(a){
    if(a.destination==='national')return t('국립은행 보관 계좌','National custody account')+' #'+number(a.account)
    if(a.destination==='bank')return t('은행 계좌','Bank account')+' #'+number(a.account)
    if(a.destination==='fund')return t('펀드','Fund')+' #'+number(a.account)
    return t('지갑','Wallet')
  }
  function rows(row,preview){
    const a=row.audit
    if(!a)return []
    switch(row.kind){
      case 'MoveGuildHallCargo':{
        const hall=t('길드 창고','Guild warehouse'),cart=t('수레','Cart')
        const [from,to]=a.toHall?[cart,hall]:[hall,cart]
        return [line(t('신청량','Requested'),number(a.requested)),
          line(t('이동량','Moved'),number(a.moved)),
          line(from+' · '+t('이동 후 잔량','remaining'),number(a.sourceAfter)),
          line(to+' · '+t('이동 후 보유','after transfer'),number(a.destinationAfter))]
      }
      case 'RepayLoan':
        return [line(t('신청액','Requested'),currency(a.continent,a.requested)),
          line(t('상환 직전 채무','Debt before payment'),money(a.before)),
          line(preview?t('예상 상환액','Expected payment'):t('실제 상환액','Payment'),money(a.paid)),
          line(t('상환 직후 채무','Debt after payment'),money(a.after))]
      case 'BuyShip':
        return [line(shipKind(a.seized),currency(a.continent,a.price)),...(a.seized?[
          line(t('경매 대금 결제','Auction settlement'),currency(a.clearingContinent,a.cleared)),
          line(t('채무 상계','Debt offset'),currency(a.clearingContinent,a.offset)),
          line(t('지갑 환급','Wallet refund'),currency(a.clearingContinent,a.refund))]:[])]
      case 'Exchange':
        return [line(t('보내는 금액','Amount paid'),currency(a.fromContinent,a.paid)),
          line(t('받는 금액','Amount received'),currency(a.toContinent,a.received)),
          line(t('환전 수수료','Exchange fee'),currency(a.toContinent,a.fee))]
      case 'SellBankShare':
      case 'SellCompanyShare':{
        const fill=[...(row.kind==='SellBankShare'?[line(t('신청 수량','Requested'),number(a.requested))]:[]),
          line(t('체결량','Shares sold'),number(a.filled)),
          line(t('매도 대금','Sale proceeds'),currency(a.continent,a.coins))]
        if(a.destination==='none')return fill
        const wallet=BigInt(a.coins) - BigInt(a.fundAmount??(a.destination==='wallet'?0:a.credited))
        return [...fill,
          line(t('입금처','Destination'),destination(a)),
          ...(a.destination==='fund'?[
            line(t('자동 펀드 매수','Automatic fund purchase'),currency(a.continent,a.fundAmount)+' · '+number(a.fundUnits)+t('좌',' units'))]:
            a.destination==='wallet'?[]:[line(t('계좌 입금액','Account credit'),currency(a.continent,a.credited))]),
          ...(wallet>0n?[line(t('지갑 수령액','Wallet credit'),currency(a.continent,wallet))]:[])]
      }
      case 'BuildRoad':
        return [line(t('기준 공사비','Base construction cost'),currency(a.continent,a.estimate)),
          ...(a.paid==null?[]:[
            line(t('이번 주 지급액','Paid this week'),currency(a.continent,a.paid)),
            ...(a.reserved==='0'?[]:[line(t('자재 주문 예치 증감','Change in materials escrow'),currency(a.continent,a.reserved))]),
            ...(a.staged?[line(t('남은 공정','Work remaining'),number(a.weeks-a.steps)+t('주',a.weeks-a.steps===1?' week':' weeks'))]:[]),
            ...(a.staged?[line(t('남은 기준 비용','Remaining base cost'),currency(a.continent,a.remaining))]:[])]) ]
      default:return []
    }
  }
  function details(row,preview=false){
    const r=rows(row,preview)
    if(!r.length)return ''
    return '<dl>'+r.map(([caption,value])=>'<dt>'+caption+'</dt><dd>'+value+'</dd>').join('')+'</dl>'+
      (row.kind==='BuildRoad'&&row.audit.givenUp?'<p>'+t('공사가 중단되었습니다.','Construction was abandoned.')+'</p>':
        row.kind==='BuildRoad'&&row.audit.paid==null?'<p>'+inProgress(row.audit)+'</p>':'')
  }
  function summary(row){
    const a=row.audit
    if(!a)return ''
    switch(row.kind){
      case 'MoveGuildHallCargo':return rows(row).slice(0,3).map(([k,v])=>k+' '+v).join(' · ')
      case 'RepayLoan':return t('신청 ','Requested ')+money(a.requested)+' · '+t('상환 ','Paid ')+money(a.paid)+' · '+t('남은 채무 ','Debt left ')+money(a.after)
      case 'BuyShip':return rows(row).filter((_,i)=>i!==1).map(([k,v])=>k+' '+v).join(' · ')
      case 'Exchange':
      case 'SellBankShare':
      case 'SellCompanyShare':return rows(row).map(([title,value])=>title+' '+value).join(' · ')
      case 'BuildRoad':return a.paid==null?'':t('공사비 지급 ','Construction paid ')+currency(a.continent,a.paid)+
        (a.givenUp?' · '+t('공사 중단','Abandoned'):'')
      default:return ''
    }
  }
  function ship(s,ledger){
    if(!s || s.state==='none')return ''
    const departure=ledger?.findLast(x=>x.action==='travel'||x.action==='plannedJourney')
    const water=departure?.way==='water'||(departure?.way==null&&!s.parallelLand)
    const sailing=s.state==='sailing'||(s.voyage===true&&departure?.action==='travel'&&departure.destination===s.dock&&water&&String(departure.passage)==='0')
    const text=sailing?t('항해 중','At sea'):s.state==='docked'?t('정박 중','Docked'):
      s.state==='seized'?t('압류','Seized'):t('현지 항구에서 사용 가능','Available at the local port')
    const dock=s.dock==null?'':' · '+(sailing?t('도착항 ','Destination '):'')+place(s.dock)
    const show=s.dock!=null&&(s.state==='docked'||sailing)
    return '<p><strong>'+t('선박','Ship')+'</strong> · '+text+dock+
      (show?' <button type="button" class="btn" data-ship-dock data-node="'+s.dock+'">'+t('지도에서 보기','Show on map')+'</button>':'')+'</p>'
  }
  function offer(option){
    if(option.ship)return shipKind(option.ship.seized)+' · '+currency(option.ship.continent,option.ship.price)
    if(option.road)return place(option.road.destination)+' · '+t('기준 공사비 ','Base construction cost ')+money(option.road.estimate)
    return null
  }
  function target(row){
    if(!row.audit)return null
    if(row.kind==='BuyShip')return row.audit.seized?t('압류선','Seized ship'):t('신조선','New ship')
    if(row.kind==='BuildRoad')return place(row.audit.from)+' → '+place(row.audit.to)
    return null
  }
  return {details,summary,ship,offer,target}
}
