function createStory({stage,button,byId,safe}){
  const money=value=>window.v44Money.format(value,Boolean(window.english))
  const chapters=[
    ['첫 장사',20,50000,'마을에서 산 상품을 팔고 도구 납품 계약을 완수하세요.'],
    ['주식과 채권',22,1000000,'공방의 주가와 국채 이자를 살펴 투자 수익을 올리세요.'],
    ['면허와 해외 무역',30,3000000,'무역 면허를 갖추고 이웃 나라에 장신구를 판매하세요.']
  ]
  // The scenarios are written in English.
  const prose=text=>{
    const display=window.normalizeScenarioMoneyText?.(text,amount=>window.v44Money.format(amount,true))??text
    return safe((window.english?display:window.translate43(display))
    .replace(/\{(\w+)\}/g,(_,id)=>window.english?window.names43.goodName(id).toLowerCase():window.names43.goodName(id))
    .replace(/k\d+(?:n\d+)?(?:r\d+)?(?:c\d+)?(?:v\d+)?/g,id=>window.names43.placeName(id)))
  }
  function menu(){
    stage.innerHTML=`<div class="storyDesk"><section class="paper">
      <h2>시나리오 선택</h2><div class="storyCards">
      ${chapters.map(([name,weeks,funds,pitch],i)=>`<article>
        <small>제${i+1}장 · ${weeks}주</small><h3>${name}</h3>
        <p>${pitch}</p><p>시작 자금 ${money(funds)}</p>
        <button class="btn" data-story="${i+1}">${name} 시작</button></article>`).join('')}
      </div><div class="storyActions">${button('storyBack','처음으로')}<span id="notice" role="status"></span>${button('storyResume','최근 시나리오 이어하기')}</div>
      </section></div>`
    stage.querySelector('[data-story]').focus()
  }
  function contract(c,ended){
    const state=c.delivered?'납품 완료':c.expired?'기한 경과':ended?'미납품':c.accepted?'수락함 · 납품 대기':''
    if(ended)return `<details><summary>납품 계약 · ${c.deadline_week}주 마감 · ${state}</summary><p>${prose(c.text)}</p></details>`
    return `<article><h3>납품 계약 · ${c.deadline_week}주 마감</h3>
      <p>${prose(c.text)}</p>${state || `<button class="btn" data-contract="${safe(c.id)}">계약 수락</button>`}</article>`
  }
  function statement(s){
    const c=s.costs
    return `<dl>${[['시작 자금',s.start_coins],['총수입',s.revenue],['매입비',c.purchases],
      ['여비',c.travel],['호위·보험료',c.protection],['손실',c.losses],['기타 조정 비용',c.other],
      ['현금과 예금',s.end_coins],['주식과 채권',s.holdings],['순이익',s.net_profit]]
      .map(([key,value])=>`<dt>${key}</dt><dd>${money(value)}</dd>`).join('')}</dl>`
  }
  function render(v,focus){
    const {id,ended,intro,events,objectives,contracts,statement:s}=v.story
    const [name,weeks]=chapters[id-1]
    const done=objectives.filter(o=>o.done).length
    stage.innerHTML=`<div class="storyDesk"><section class="paper">
      <h2>${name} ·  ${ended?'최종 결산':Math.min(weeks,s.weeks+1)+'주차'} · 총 ${weeks}주${ended?(done===objectives.length?' · 전 목표 달성':' · 미달성 목표 있음'):''}</h2>
      <div class="storyPages"><div tabindex="0">
        <h3>목표 달성 ${done} / ${objectives.length}</h3>
        ${objectives.length?`<progress aria-hidden="true" max="${objectives.length}" value="${done}"></progress>`:''}
        ${objectives.map(o=>`<p><strong>${o.done?o.done_week+'주 달성':ended?'미달성':'진행 중'}</strong> · ${prose(o.text)}</p>`).join('')}
        ${contracts.map(c=>contract(c,ended)).join('')}
        ${ended?`<details><summary>순이익 계산법</summary>
          <p>순이익 = 현금과 예금 + 주식과 채권 − 시작 자금</p>
          <p>위쪽 현금은 현지 지갑 잔액입니다. 결산은 모든 지갑과 예금을 시작 대륙 통화로 합산합니다. 주식은 거래소 시세로, 채권은 액면가로 평가합니다.</p>
          <p>기타 조정 비용은 면허비와 주식 평가액 변동 등을 반영합니다. 음수이면 순이익이 늘어납니다.</p>
        </details>`:`<h3>순이익 ${money(s.net_profit)}</h3>`}
      </div><div tabindex="0">
        ${ended?statement(s)+'<details><summary>상단 소식 · 여정의 시작</summary>':events.length?'<h3>상단 소식</h3>':`<div data-opening="${id}"></div>`}
        ${events.slice().reverse().map(e=>{
          const amount=BigInt(e.coins??0)
          return `<p>${prose(e.text)}${amount?' '+(amount>0n?'+':'')+money(amount):''}</p>`
        }).join('')}
        <h3>여정의 시작</h3><p>${prose(intro)}</p>${ended?'</details>':''}
      </div></div><div class="storyActions">${button('title','처음으로')}${ended?'':button('map','지도로 돌아가기')}</div>
      </section></div>`
    ;(byId(focus)??byId(ended?'title':'map')).focus()
  }
  return {menu,render}
}
