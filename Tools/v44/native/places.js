// Geography chooses the scenery. Only the current holdings feed opens a facility.
window.v44Places=(()=>{
  function setting(here,geo,port){
    if(port)return 'port'
    const tiles=geo?.map_tiles
    const ground=['plains','pasture','forest','hills','mountain','coast'][tiles?.terrain[tiles.node.indexOf(here.id)]]??here.terrain
    if(ground==='coast')return 'coast'
    if(here.kind==='city')return 'town'
    if(ground==='forest')return 'forest'
    return ground==='mountain'||ground==='hills'?'highland':'meadow'
  }

  function frontage(view,safe,columns=6){
    if(view.onTheRoad || view.journey?.active || view.journey?.place?.onTheRoad || view.story?.ended)return ''
    const doors=[]
    for(const f of view.holdings?.facilities??[]){
      if(f.node!==view.node || !(f.owned || f.claim || f.ask!=null))continue
      const name=safe(window.names43?.facilityName(f.key)??f.key)
      const file='assets/facilities/'+f.key+'.png'
      const image=window.files?.[file]?file:'assets/ui/icons/home.png'
      const status=f.owned?'보유':f.claim?'회수 대상':'매물'
      doors.push('<button id="door'+f.id+'" data-facility="'+f.id+'"><img src="'+image+'" alt="">'+
        '<span>'+name+'</span><small>'+status+' · #'+f.id+'</small></button>')
    }
    if(!doors.length)return ''
    const step=(dir,name)=>doors.length>columns?'<button data-step="'+dir+'" aria-label="'+name+'"></button>':''
    return '<nav class="frontage" aria-label="현지 시설">'+step(-1,'이전')+
      '<div>'+doors.join('')+'</div>'+step(1,'다음')+'</nav>'
  }

  function recent(view,row,label,number){
    if(!row)return ''
    const slip=Number.isSafeInteger(row.receipt) && !view.story
    const reversed=slip && view.ledger.some(r=>r.action==='cancelPurchase' && r.cancelledReceipt===row.receipt)
    const value=row.side==='sell'?BigInt(row.total):-BigInt(row.total)
    const paid=(value>0n?'+':'')+window.v44Money.format(value)
    const filled=Number(row.qty)>0
    const status=reversed?'취소됨':!filled?'미체결':(row.side==='sell'?'매도':'매입')+' · '+number(row.qty)+'개'
    const line=reversed || !filled?'':('<bdi>'+paid+'</bdi> · 직후 보유 '+number(row.holding)+'개')
    return '<div class="lastTrade"><div><strong>'+label(row)+' · '+status+'</strong>'+line+'</div>'+
      (slip?'<button id="receiptRow'+row.receipt+'">영수증 #'+row.receipt+'</button>':'')+'</div>'
  }

  const markets={port:'항구 시장',coast:'해안 장터',town:'성문 시장',meadow:'들녘 장터',forest:'숲속 장터',highland:'산길 장터'}
  return {setting,frontage,recent,
    marketName:place=>markets[place]??'시장 시세',
    specialties:(rows,names)=>rows.filter(row=>names.includes(row.name.split('@')[0]))
  }
})()
