// Cosmetic metadata on this device. The engine's simulation seed and saves stay untouched.
function createPortraits(){
  const kinds=['human','elf','furry']
  const prefix='v44-plan4-portraits-'
  let mode='title',selection='random',mix=''
  const shuffle=()=>Array.from({length:250},()=>Math.floor(Math.random()*3)).join('')
  function migrate(old){
    if(!kinds.includes(old))return
    for(const slot of ['free','large']){
      if(localStorage.getItem(prefix+slot)==null)localStorage.setItem(prefix+slot,old)
    }
  }
  function open(op,selected){
    mode=op==='title'?'title':op.startsWith('story')?'story':op.endsWith('Large')?'large':'free'
    selection='random'
    mix=''
    if(mode==='title'||mode==='story')return
    if(op.startsWith('load')){
      try{
        const saved=localStorage.getItem(prefix+mode)
        if(kinds.includes(saved))selection=saved
        else if(/^[012]{250}$/.test(saved))mix=saved
      }catch{}
    }else if(kinds.includes(selected))selection=selected
    if(!mix)mix=shuffle()
  }
  function save(){
    if(mode==='story'||mode==='title')return true
    try{
      localStorage.setItem(prefix+mode,selection==='random'?mix:selection)
      return true
    }catch{return false}
  }
  function kind(index){
    return selection==='random'?kinds[mix[index]??index%3]:selection
  }
  function portrait(size,id){
    const race=kind(Number(id)-1)
    return 'locals/'+(race==='human'?'':race+'/')+size+'/'+id+'.png'
  }
  function field(id){
    const title=id==='newSpecies'
    if(mode==='title'&&!title)return ''
    const sample=['052','056','090'].map(i=>'<img alt="" src="'+portrait('button',i)+'">').join('')
    if(mode==='story')return '<p class="castRow">시나리오 인물 · 고정 구성<span>'+sample+'</span></p>'
    const options=['random',...kinds].map((key,i)=>'<option value="'+key+'"'+(selection===key?' selected':'')+'>'+
      ['무작위','인간','엘프','퍼리'][i]+'</option>').join('')
    return '<label class="castRow">'+(title?'새 자유 모드 인물':'이번 게임 인물')+
      '<span>'+sample+'</span><select id="'+id+'">'+options+'</select></label>'
  }
  function bind(stage,id){
    const select=stage.querySelector('#'+id)
    if(!select)return
    select.onchange=()=>{
      selection=kinds.includes(select.value)?select.value:'random'
      for(const img of stage.querySelectorAll('img[src^="locals/"]')){
        const match=img.getAttribute('src').match(/\/(button|popup)\/(\d{3})\.png$/)
        if(match)img.setAttribute('src',portrait(match[1],match[2]))
      }
    }
  }
  return {open,save,migrate,kind,portrait,field,bind}
}
