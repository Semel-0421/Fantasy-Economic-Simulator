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

  // On the large map, key a scene to the district, arrival tile and actual work.
  function regionalScene(here,node,ground,river,sea){
    const match=/^(k[0-4]n[0-4]r[01])c[0-4](v[0-4])?$/.exec(node?.key)
    if(!match || node.id!==here.id || node.port!==sea || !Number.isInteger(ground) || ground<0 || ground>5)return ''
    const village=here.kind==='village'
    if(here.kind!==(match[2]?'village':'city') || (village && sea))return ''
    const kind=sea?'p':village?'v':'c'
    const stem='assets/scenes/regions/'+match[1]+'-'+kind+ground+(river?'-river':'')
    const picture=tail=>{
      const file=stem+tail+'.webp'
      return window.files?.[file]?file:''
    }
    if(!village)return picture('')
    // Try the local specialty before the staple, regardless of the engine's list order.
    const staple=['grain','livestock','timber','stone','ore','fish'][ground]
    const goods=node.specialties??[]
    for(const good of goods){
      if(good===staple || !/^[a-z]+$/.test(good))continue
      const file=picture('-'+good)
      if(file)return file
    }
    return goods.includes(staple)?picture('-'+staple):''
  }

  function facilitySign(key){
    const file=key==='transmutation_works'?'assets/counters/transmutation.webp':'assets/facilities/'+key+'.png'
    return window.files?.[file]?file:'assets/ui/icons/home.png'
  }

  function frontage(view,safe,columns=6){
    if(!inSettlement(view)||view.story?.ended)return ''
    const doors=[]
    for(const f of view.holdings?.facilities??[]){
      if(f.node!==view.node || !(f.owned || f.claim || f.ask!=null))continue
      const name=safe(window.names43?.facilityName(f.key)??f.key)
      const image=facilitySign(f.key)
      const status=f.owned?'보유':f.claim?'회수 대상':'매물'
      doors.push('<button id="door'+f.id+'" data-facility="'+f.id+'"><img src="'+image+'" alt="">'+
        '<span>'+name+'</span><small>'+status+' · #'+f.id+'</small></button>')
    }
    if(!doors.length)return ''
    const step=(dir,name)=>doors.length>columns?'<button data-step="'+dir+'" aria-label="'+name+'"></button>':''
    return '<nav class="frontage" aria-label="현지 시설">'+step(-1,'이전')+
      '<div>'+doors.join('')+'</div>'+step(1,'다음')+'</nav>'
  }

  function stops(view){
    if(!view.settlement || !inSettlement(view) || view.story?.ended)return ''
    const banking=window.v44Banking
    const doors=(banking?.offices(view)??[]).map(({key})=>
      '<button id="stop-'+key+'" data-office="'+key+'">'+banking.sign(key)+'</button>')
    if(!view.story)doors.unshift('<button id="community"><img alt="" src="assets/ui/icons/flag.png">지역 현황</button>')
    const guilds=[]
    for(const {kind,key} of view.settlement.places??[]){
      if(kind==='land' && key==='land'){
        doors.push('<button id="stop-land" data-place="land"><img alt="" src="assets/ui/icons/flag.png">'+words('토지','Land')+'</button>')
      }else if(kind==='guild' && /^guild:\d+$/.test(key)){
        const id=key.slice(6)
        guilds.push('<button id="stop-guild-'+id+'" data-place="'+key+'"><img alt="" src="assets/ui/icons/scroll.png">'+words('길드','Guild')+' #'+id+'</button>')
      }
    }
    if(guilds.length===1)doors.push(guilds[0])
    if(guilds.length>1)doors.push('<details class="guildDoors"><summary>'+
      words('길드 '+guilds.length+'곳','Guilds · '+guilds.length)+'</summary><div>'+guilds.join('')+'</div></details>')
    return doors.length?'<nav class="localStops" aria-label="'+words('현지 창구','Local services')+'">'+doors.join('')+'</nav>':''
  }

  function partial(row,number){
    if(!(Number(row.qty)>0 && Number(row.qty)<Number(row.requested)))return ''
    const filled=number(row.qty),ordered=number(row.requested)
    return words('부분 체결 · '+filled+' / '+ordered+'개','Partial fill · '+filled+' of '+ordered)
  }

  function recent(view,row,label,number,atlas){
    if(!row)return ''
    const slip=Number.isSafeInteger(row.receipt) && !view.story
    const reversed=slip && view.ledger.some(r=>r.action==='cancelPurchase' && r.cancelledReceipt===row.receipt)
    const value=row.side==='sell'?BigInt(row.total):-BigInt(row.total)
    const paid=(value>0n?'+':'')+window.v44Money.format(value)
    const filled=Number(row.qty)>0
    const status=reversed?'취소됨':!filled?'미체결':(row.side==='sell'?'매도':'매입')+' · '+(partial(row,number)||number(row.qty)+'개')
    const line=reversed || !filled?'':('<bdi>'+paid+'</bdi> · 직후 보유 '+number(row.holding)+'개')
    const week=row.orderWeek??row.week
    const node=view.atlas?.nodes.find(n=>n.id===row.from)
    const origin=['최근 주문']
    if(Number.isSafeInteger(week))origin.push(week+'주차')
    if(node)origin.push(atlas.place(node.name))
    origin.push(typeof node?.continent==='number'?atlas.wallet(view,node.continent):
      node?.continent?atlas.place(node.continent):'통화 미상')
    return '<div class="lastTrade"><div>'+origin.join(' · ')+'<strong>'+label(row)+' · '+status+'</strong>'+line+'</div>'+
      (slip?'<button id="receiptRow'+row.receipt+'">영수증 #'+row.receipt+'</button>':'')+'</div>'
  }

  const markets={port:'항구 시장',coast:'해안 장터',town:'성문 시장',meadow:'들녘 장터',forest:'숲속 장터',highland:'산길 장터'}
  const words=(ko,en)=>window.english?en:ko
  const hasCrops=(v,rows)=>rows?.length && inSettlement(v)
  const harvestTitle=()=>words('수확 달력','Harvest calendar')
  function harvestLink(v,button,rows){
    return hasCrops(v,rows)?button('harvest','<img alt="" src="assets/ui/icons/calendar.png">'+harvestTitle()):''
  }

  function harvest(v,label,goodsIcon,rows){
    if(!hasCrops(v,rows))return ''
    const today=(v.week-1)%52,year=Math.floor((v.week-1)/52)+1
    const week=n=>words(n+'주차','Week '+n)
    const stamp=words(year+'년 차 '+week(today+1),'Year '+year+', week '+(today+1))
    const quarters=[1,2,3,4].map(q=>'<span>'+words(q+'분기','Q'+q)+'</span>').join('')
    const bands={Poor:words('흉작','Poor'),Fair:words('평년작','Fair'),Good:words('풍작','Good')}
    function strip(name,start,length,note){
      const cells=Array.from({length:52},(_,i)=>{
        const active=(i-(start-1)+52)%52<length
        return '<i class="'+(active?'crop':'')+(i===today?' today':'')+'"></i>'
      }).join('')
      return '<div class="harvestLine"><b>'+name+'</b><div class="harvestWeeks" aria-hidden="true">'+cells+
        '</div><span>'+week(start)+' · '+note+'</span></div>'
    }
    function field({key,startWeek,length,active,forecast:f}){
      const item={name:key}
      const status=active?words('수확 중','In season'):words('수확기 밖','Out of season')
      const duration=words(length+'주간',length+(length===1?' week':' weeks'))
      let detail='<p>'+words('공개된 예보 없음','No published forecast')+'</p>'
      if(f){
        const n=Math.abs(f.shift)
        const offset=n===0?words('평년과 같음','As usual'):words(n+(f.shift<0?'주 빠름':'주 늦음'),
          n+(n===1?' week':' weeks')+(f.shift<0?' early':' late'))
        const start=(startWeek-1+f.shift+52)%52+1
        const outlook=[bands[f.band],f.drought&&words('가뭄','Drought'),f.bumper&&words('대풍','Bumper crop')]
        detail=strip(words('예보','Forecast'),start,length,offset)+
          '<p>'+words('예상 작황','Yield forecast')+' · '+outlook.filter(Boolean).join(' · ')+'</p>'
      }
      return '<article><h3>'+goodsIcon(item)+label(item)+' <small>'+status+'</small></h3>'+
        strip(words('평년','Usual'),startWeek,length,duration)+detail+'</article>'
    }
    return '<div class="harvestBook"><p><b>'+stamp+'</b> · '+words('세로선은 이번 주입니다.','The vertical line marks this week.')+
      '</p><div class="harvestLine"><div class="quarters">'+quarters+'</div></div>'+rows.map(field).join('')+
      '<small>'+words('거점의 수확 시기입니다. 실제 재고와 가격은 시장에서 확인하세요.',
        'This calendar covers local harvests. Check the market for current stocks and prices.')+'</small></div>'
  }

  return {setting,regionalScene,frontage,facilitySign,stops,recent,partial,harvestTitle,harvestLink,harvest,
    marketName:place=>markets[place]??'시장 시세',
    specialties:(rows,names)=>rows.filter(row=>names.includes(row.name.split('@')[0]))
  }
})()
