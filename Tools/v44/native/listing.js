// Search, sorting and paging shared by the goods, request and facility lists.
function createListing({button,columns,text,row,key='id',rowId,pageIds:[prev,next],hint,empty,most=9,inStock}){
  let query='',sort=-1,down=false,first=0,only=true,jump=false
  let all=[],found=[],rows=[],chosen=null,stocked=false,host,changed
  const normalize=value=>(window.translateEnglish??String)(String(value)).normalize('NFC').toLowerCase().trim()
  // The scene is scaled to the window, so a larger window keeps thinner rows readable.
  const size=()=>Math.max(5,Math.min(most,Math.round(10*Math.min(innerWidth/1600,innerHeight/900))-3))
  const order=(a,b)=>typeof a==='string'?a.localeCompare(b,undefined,{numeric:true}):a<b?-1:a>b?1:0

  function update(){
    const want=normalize(query),count=size()
    found=all.filter(r=>(!stocked||!only||inStock(r))&&(!want||normalize(text(r)).includes(want)))
    if(sort>=0){
      const keys=new Map(found.map(r=>{
        const value=columns[sort][1](r)
        return [r,typeof value==='string'&&!/^-?\d+$/.test(value)?normalize(value):BigInt(value??-1)]
      }))
      found.sort((a,b)=>order(keys.get(a),keys.get(b))*(down?-1:1))
    }
    if(jump)first=Math.max(0,found.findIndex(r=>r[key]===chosen))
    jump=false
    const page=Math.floor(Math.max(0,Math.min(first,found.length-1))/count)
    first=page*count
    rows=found.slice(first,first+count)
    if(!found.some(r=>r[key]===chosen))chosen=rows[0]?.[key]??null
    return {count,page,pages:Math.max(1,Math.ceil(found.length/count))}
  }
  const body=()=>rows.map(r=>row(r,r[key]===chosen)).join('')||
    `<p>${all.length?'조건에 맞는 항목이 없습니다.':empty()}</p>`

  function html(items,stock=false){
    all=items
    stocked=stock
    const {count,page,pages}=update()
    return `<div class="listTools"><input id="listSearch" aria-label="${hint}" placeholder="${hint}" autocomplete="off" spellcheck="false">
      ${stock?`<label><input id="inStock" type="checkbox" ${only?'checked':''}> 재고 있는 상품만</label>`:''}</div>
      <div role="table" aria-label="정렬 기준"><div role="row" class="columns">${columns.map(([title],i)=>
        `<span role="columnheader" aria-sort="${i!==sort?'none':down?'descending':'ascending'}"><button id="sort${i}">${typeof title==='function'?title():title}</button></span>`).join('')}</div></div>
      <div class="goodsList" style="--rows:${count}">${body()}</div>
      <div class="pagination">${button(prev,'이전',!page)}<span role="status">${found.length}건 · ${page+1} / ${pages}</span>${button(next,'다음',page+1===pages)}</div>`
  }
  // Changes the list in place: a redrawn search box would drop the caret and Korean input.
  function refresh(){
    const before=chosen
    const {count,page,pages}=update()
    const list=host.querySelector('.goodsList')
    list.style.setProperty('--rows',count)
    list.innerHTML=body()
    host.querySelector('.pagination [role=status]').textContent=found.length+'건 · '+(page+1)+' / '+pages
    host.querySelector('#'+prev).disabled=!page
    host.querySelector('#'+next).disabled=page+1===pages
    host.querySelectorAll('[role=columnheader]').forEach((head,i)=>
      head.setAttribute('aria-sort',i!==sort?'none':down?'descending':'ascending'))
    if(chosen!==before)changed()
  }
  function bind(section,onChange){
    host=section
    changed=onChange
    const input=host.querySelector('#listSearch'),box=host.querySelector('#inStock')
    let composing=false
    const typed=()=>{query=input.value;first=0;refresh()}
    input.value=query
    input.addEventListener('compositionstart',()=>{composing=true})
    input.addEventListener('compositionend',()=>{composing=false;typed()})
    input.oninput=e=>{if(!composing && !e.isComposing)typed()}
    input.onkeydown=e=>{
      if(composing || e.isComposing || e.keyCode===229)return
      if(e.key==='Escape' && input.value){e.preventDefault();input.value='';typed()}
      else if(e.key==='Enter' || e.key==='ArrowDown'){
        e.preventDefault()
        const top=host.querySelector('.goodsList button')
        if(e.key==='ArrowDown')top?.focus()
        else if(!e.repeat)top?.click()
      }
    }
    if(box)box.onchange=()=>{only=box.checked;first=0;refresh()}
    host.querySelectorAll('[role=columnheader] button').forEach((head,i)=>{
      head.onclick=()=>{
        if(sort===i && down)sort=-1
        else {down=sort===i;sort=i}
        first=0
        refresh()
      }
    })
    for(const [id,step] of [[prev,-1],[next,1]])host.querySelector('#'+id).onclick=()=>{
      first+=step*size()
      chosen=null
      refresh()
      host.querySelector('#'+rowId+chosen)?.focus()
    }
  }
  addEventListener('resize',()=>{if(host?.isConnected && host.querySelector('.goodsList').style.getPropertyValue('--rows')!==String(size()))refresh()})
  return {html,bind,
    chosen:()=>all.find(r=>r[key]===chosen),
    choose(id,show=false){chosen=id;jump=show},
    // Opening a list starts it afresh; another tab keeps the order and the stock filter.
    reset(whole=true){
      query='';first=0;chosen=null;jump=false
      if(whole){sort=-1;down=false;only=true}
    }}
}
