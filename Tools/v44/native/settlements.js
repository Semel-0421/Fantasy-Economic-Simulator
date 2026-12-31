function createSettlements({money,number,label,site,wallet}){
  const t=(ko,en)=>window.english?en:ko
  const week=n=>window.english?'Week '+number(n):number(n)+'주차'
  const warning=s=>['short','loan','seizure','cover','bankruptcy','expiry'].includes(s.kind) ||
    s.status==='Expired'||s.givenUp===true
  function line(v,s){
    const price=n=>wallet(v,s.currency??s.continent)+' '+money(n)
    const place=s.node==null?'':site(v,s.node)
    const facility=t('시설','Facility')+' #'+s.facility
    const claim=s.claimThrough==null?'':' · '+t('창고 회수 마감 ','Collect stock by ')+week(s.claimThrough)
    const units=(item,n)=>label(item)+' × '+number(n)
    switch(s.kind){
      case 'request': {
        const who=t('의뢰','Request')+' #'+s.request+' · '+units(s,s.units)+' · '+place
        const done=s.status==='Delivered',due=s.status==='Expired'
        const status=done?t('납품 완료','Delivered'):due?t('계약 만료','Expired'):t('의뢰 철회','Withdrawn')
        const pay=done?t('보수 ','Reward ')+price(s.gross)+t(' · 세금 ',' · Tax ')+money(s.tax)+
          t(' · 실수령 ',' · Net reward ')+money(BigInt(s.gross)-BigInt(s.tax))+' · ':''
        return [status,who,pay+(due?t('보증금 몰수 ','Bond forfeited ')+price(s.forfeited):t('보증금 반환 ','Bond returned ')+price(s.returned))]
      }
      case 'consignment':
        return [t('위탁 판매','Consignment'),units(s,s.filled)+' · '+place,
          t('매각 대금 ','Proceeds ')+price(s.proceeds)+t(' · 운영 수수료 ',' · Operator fee ')+money(s.fee)]
      case 'loan': case 'short': {
        const loan=s.kind==='loan'
        return [loan?t('대출 담보 부족','Loan collateral call'):t('공매도 증거금 부족','Short margin call'),place,
          t('부족액 ','Shortfall ')+price(s.shortfall)+(loan?t(' · 담보 처분 예정 ',' · Sale due '):t(' · 강제 상환 예정 ',' · Cover due '))+week(s.deadline)]
      }
      case 'cover':
        return [t('공매도 강제 상환','Forced cover'),place,t('매입 비용 ','Cost ')+price(s.cost)+t(' · 대출 전환 ',' · Converted to a loan ')+money(s.lent)]
      case 'seizure': {
        const assets=window.english?['Deposit','Warehouse cargo','Cart cargo','Facility','Ship','Shares','Land']:
          ['예금','창고 화물','수레 화물','시설','선박','주식','토지']
        return [t('담보 압류','Seizure'),place+' · '+assets[s.asset]+(s.facility>=0?' #'+s.facility:''),t('처분 가치 ','Seized value ')+price(s.value)]
      }
      case 'auction': {
        const bid=BigInt(s.bid??0)>0n
        const status=s.won?t('낙찰','Bid won'):bid?t('미낙찰','Bid unsuccessful'):t('경매 종료','Auction closed')
        return [status,facility+' · '+place,(bid?t('내 입찰 ','My bid ')+price(s.bid)+' · ':'')+t('낙찰가 ','Closing price ')+price(s.price)+claim]
      }
      case 'bankruptcy':
        return [t('시설 파산','Bankruptcy'),facility+' · '+place,t('운영권 상실','Ownership lost')+claim]
      case 'expiry':
        return [t('창고 회수 종료','Collection ended'),facility+' · '+place,
          s.lost.length?t('소멸 ','Lost ')+s.lost.map(x=>units(x,x.units)).join(', '):t('미회수 물품 없음','No stock lost')]
      case 'road': {
        const status=s.givenUp?t('공사 중단','Abandoned'):s.staged?t('도로 공사','Road work'):t('도로 건설','Road building')
        const progress=s.staged?' · '+number(s.steps)+' / '+number(s.weeks):''
        const held=s.staged?t(' · 예치 증감 ',' · Escrow change ')+money(s.reserved)+
          t(' · 예치금 제외 잔여 기준액 ',' · Remaining estimate after escrow ')+money(s.remaining):''
        return [status,site(v,s.from)+' → '+site(v,s.to)+progress,t('이번 주 지급 ','Paid this week ')+price(s.paid)+held]
      }
    }
  }
  function book(v){
    const weeks=v.ledger.filter(r=>r.settlements?.length).reverse()
    if(!weeks.length)return ''
    const group=(row,i)=>{
      const events=row.settlements
      const entries=events.map(s=>{
        const parts=line(v,s)
        if(!parts)return ''
        const [title,target,value]=parts
        return '<li><b'+(warning(s)?' class="urgent"':'')+'>'+title+'</b><div>'+target+'<br>'+value+'</div></li>'
      }).join('')
      return '<details'+(i===0?' open':'')+'><summary>'+week(row.orderWeek)+' · '+number(events.length)+t('건',' entries')+
        '</summary><ul>'+entries+'</ul></details>'
    }
    return '<section class="weekJournal"><h3>'+t('주간 정산','Weekly settlements')+'</h3>'+weeks.map(group).join('')+'</section>'
  }
  function notice(v,row){
    const events=row?.settlements
    if(!events?.length)return ''
    const first=events.find(warning)??events[0]
    return (line(v,first)?.[0]??t('주간 정산','Weekly settlements'))+' · '+t('장부에서 정산 ','Ledger · ')+number(events.length)+t('건 확인',' settlements')
  }
  return {book,notice}
}
