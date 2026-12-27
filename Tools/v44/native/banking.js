// Local counters come from the settlement view. Bank IDs and order indices are opaque.
window.v44Banking=(()=>{
  const language=(ko,en)=>window.english?en:ko
  const money=n=>window.v44Money.format(n,Boolean(window.english))
  const rate=n=>n==null?'—':(n/100).toLocaleString(window.english?'en-US':'ko-KR')+'%'
  const names={
    national:['국립은행','National bank'],postal:['우편은행','Postal bank'],
    trade:['무역은행','Trade bank'],post:['우체국','Post office']
  }
  const name=key=>language(...names[key])
  const symbol=key=>'<img alt="" src="assets/ui/icons/'+({national:'bank',postal:'coin',trade:'cargo',post:'mail'})[key]+'.png">'

  function offices(v){
    const h=v.bankHere
    if(!inSettlement(v)||v.story?.ended)return []
    // Chapters expose a national branch through the settlement, without private-bank figures.
    if(!h)return v.story && v.settlement?.bankBranch!=null?
      [{key:'national',requiresCompany:v.holdings?.company==null}]:[]
    if(h.nation<0)return []
    const at=id=>v.privateBanks?.find(b=>b.bank===id)
    const list=[]
    if(h.nationalBranch)list.push({key:'national',requiresCompany:!h.nationalOpen})
    if(h.postalBranch)list.push({key:'postal',bank:at(h.postal)})
    if(h.tradeBranch)list.push({key:'trade',bank:at(h.trade)})
    if(h.postOffice)list.push({key:'post',bank:at(h.postal)})
    return list
  }
  function tickets(bank,postOnly){
    return (bank.orders??[]).map((item,index)=>({item,index}))
      .filter(({item})=>!postOnly || item.op==='SendMoneyOrder')
  }

  function withdrawal(item,margin){
    if(item.op!=='PrivateBankTransfer'||item.arg!==-1)return null
    if(margin?.margin==null||margin.marginRequired==null)return {
      blocked:false,note:language('증거금과 은행 사정에 따라 출금이 제한됩니다.','Margin and bank liquidity may limit withdrawals.')}
    // The reported margin is already net of money held for open purchases.
    const left=BigInt(margin.margin)-BigInt(margin.marginRequired)
    return {blocked:left<=0n,note:left<=0n?
      language('주문 예약분과 공매도 증거금을 제외하면 출금할 잔액이 없습니다.',
        'Nothing remains after open orders and short-sale margin.'):
      language('주문 예약분과 공매도 증거금을 제외한 잔액 ','Balance after open orders and short-sale margin ')+money(left)}
  }

  function fill(row,preview){
    // Only the facility sale event identifies the fill of this specific order.
    if(row.kind!=='SellShare'||!row.shareSale)return ''
    const {requested:asked,filled:done}=row.shareSale
    if(!Number.isSafeInteger(asked)||asked<=0||!Number.isSafeInteger(done)||done<0||done>asked)return ''
    const title=preview?language('예상 체결','Expected fill'):language('실제 체결','Actual fill')
    const qty=n=>n.toLocaleString(window.english?'en-US':'ko-KR')+language('주',n===1?' share':' shares')
    return '<span class="shareFill">'+title+' '+qty(done)+' / '+qty(asked)+
      '<meter min="0" max="'+asked+'" value="'+done+'" aria-label="'+title+'"></meter></span>'
  }

  function directory(v,list,selected,{button,place,number}){
    const h=v.bankHere
    const count=language('현지 금융 창구','Local financial services')
    const main=b=>b && (b.main || h.mainBank===b.bank)?language('주거래','Main bank'):''
    const amount=(key,b)=>key==='post'?language('우편환','Money orders'):
      language('내 예금 ','My deposit ')+money(key==='national'?h?.custody:b?.deposit)
    const offices=list.map(({key,bank:b,requiresCompany})=>{
      const badge=requiresCompany?language('상회 필요','Company needed'):key==='post'?number(h.destinations.length)+language('곳',' destinations'):main(b)
      return '<button id="office-'+key+'" data-office="'+key+'" aria-pressed="'+(key===selected?.key)+'">'+symbol(key)+
        '<span>'+name(key)+'<small>'+amount(key,b)+'</small></span><strong>'+badge+'</strong></button>'
    }).join('')
    const empty=h?language('이곳에는 금융 창구가 없습니다.','There are no financial counters here.'):
      language('현지 금융 정보를 확인할 수 없습니다.','Local banking information is unavailable.')
    const left='<div class="officeList"><h2>'+count+'</h2><p>'+place(v.city)+'</p>'+(offices||'<p>'+empty+'</p>')+'</div>'
    const overview=language('다른 지역의 예금과 대출은 은행별 장부에서 확인할 수 있습니다.','The bank directory lists deposits and loans in other places.')
    const records=v.privateBanks?.length?button('bankDirectory',language('은행별 장부','Bank directory')):''
    if(!selected)return [left,'<h2>'+language('자산 확인','Your accounts')+'</h2>'+(records?'<p>'+overview+'</p>'+records:button('accountList',language('자산·부채','Assets and debts')))]
    const {key,bank,requiresCompany}=selected
    const post=key==='post',national=key==='national'
    const row=(title,value)=>'<dt>'+title+'</dt><dd>'+value+'</dd>'
    let details='',note=''
    if(post){
      details=row(language('우편환 수수료율','Money order fee'),number(h.orderFeePermille)+'‰')+
        row(language('송금 목적지','Destinations'),number(h.destinations.length)+language('곳',''))
      note=language('송금한 우편환은 다음 주부터 목적지 우체국에서 받을 수 있습니다.','Collect the money order at the destination post office from next week.')
    }else{
      details=row(language('내 예금','My deposit'),money(national?h?.custody:bank?.deposit))+
        row(national?language('정책 대출 금리','Policy loan rate'):language('대출 금리','Loan rate'),rate(national?h?.policyRateBps:bank?.credit?.loanRateBps))+
        row(language('대출 가능액','Borrowing limit'),money(national?h?.policyRoom:bank?.loanRoom))
      if(bank){
        details+=row(language('대출 잔액','Outstanding loan'),money(bank.debt))
        if(bank.advertised?.length)details+=row(language('정기예금 공시 연이율','Term deposits, annual rate'),
          bank.advertised.map(([weeks,bps])=>number(weeks)+language('주',' weeks')+' · '+rate(bps)).join('<br>'))
      }
      if(requiresCompany)note=language('국립은행의 예금과 대출을 이용하려면 상회가 필요합니다.','A company is required for national bank deposits and loans.')
    }
    const enabled=national?!requiresCompany:bank && tickets(bank,post).length>0
    if(!enabled&&!requiresCompany)note=language('지금 신청할 수 있는 업무가 없습니다.','No services are available right now.')
    const go=button('openOffice',post?language('우편환 보내기','Send money order'):language('창구 업무','Open counter'),!enabled)
    return [left,'<h2>'+symbol(key)+name(key)+(bank&&!post?' #'+bank.bank:'')+'</h2><dl>'+details+'</dl>'+
      (note?'<p>'+note+'</p>':'')+'<div class="officeActions">'+go+records+'</div>']
  }

  function shareSearch(a){
    if(!a || a.locked || a.options.length<=5 || !/^(Buy|Sell)(Venture)?Share$/.test(a.op))return ''
    const label=a.op.includes('Venture')?language('선단 번호','Fleet number'):language('시설 번호','Facility number')
    return '<div class="shareSearch"><label for="shareNumber">'+label+'</label>'+
      '<input id="shareNumber" inputmode="numeric" maxlength="12" aria-describedby="shareHint">'+
      '<button class="btn" type="button" id="chooseShare" disabled>'+language('종목 선택','Select listing')+'</button>'+
      '<small id="shareHint" role="status"></small></div>'
  }

  function bindSearch(a,byId){
    const field=byId('shareNumber'),jump=byId('chooseShare')
    const asset=a.op.includes('Venture')?'venture':'facility'
    field.oninput=()=>{
      const query=field.value.trim()
      const digits=/^#?(\d+)$/.exec(query)?.[1]
      const index=digits?a.options.findIndex(o=>o.args?.[asset]===Number(digits)):-1
      // While searching, never let Enter submit the previously selected listing.
      for(const id of ['previewCounter','choice','units'])byId(id).disabled=!!query
      jump.disabled=index<0
      if(index<0)delete jump.dataset.index
      else Object.assign(jump.dataset,{task:a.op,index:String(index)})
      byId('shareHint').textContent=!query?'':index<0?
        language('이 업무에서 선택할 수 없는 번호입니다.','No available listing with that number.'):
        language('종목 선택을 누르면 주문서에서 확인합니다.','Select the listing to review the order.')
    }
    field.onkeydown=event=>{
      if(event.key==='Enter'&&!event.isComposing){event.preventDefault();if(!event.repeat)jump.click()}
    }
  }

  return {offices,sign:key=>symbol(key)+name(key),tickets,fill,directory,withdrawal,shareSearch,bindSearch}
})()
