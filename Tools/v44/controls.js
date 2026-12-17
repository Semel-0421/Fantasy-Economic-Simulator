// Keep modal input out of page hotkeys. Restore the caller if it still exists.
function ask43(message, cancellable = false) {
  const dialog = document.createElement('dialog')
  dialog.className = 'decision43'
  const label = document.createElement('p')
  label.id = 'decision-text'
  label.textContent = message
  dialog.setAttribute('aria-labelledby', label.id)
  dialog.append(label)
  const caller = document.activeElement
  return new Promise(resolve => {
    const add = (title, value) => {
      const button = document.createElement('button')
      button.className = 'btn'
      button.textContent = title
      button.onclick = () => dialog.close(value)
      dialog.append(button)
    }
    if (cancellable) add('취소','cancel')
    add('확인','ok')
    dialog.addEventListener('keydown',e=>{
      e.stopPropagation()
      if (e.isComposing || e.keyCode === 229 || e.repeat) {
        if (e.key === 'Enter' || e.key === 'Escape') e.preventDefault()
        return
      }
      if (e.key==='ArrowLeft' || e.key==='ArrowRight') {
        e.preventDefault()
        dialog.querySelector(e.key==='ArrowLeft'?'button':'button:last-child').focus()
      }
    })
    dialog.onclose = () => {
      dialog.remove()
      if (caller?.isConnected) caller.focus({preventScroll:true})
      resolve(dialog.returnValue==='ok')
    }
    document.body.append(dialog)
    dialog.showModal()
  })
}
function installKeys43() {
  document.addEventListener('keydown',e=>{
    if(e.defaultPrevented||busy||e.isComposing||e.keyCode===229||e.altKey||e.ctrlKey||e.metaKey)return
    if(e.target.matches('input,select,textarea')){if(e.key==='Escape'){e.preventDefault();e.target.blur()}return}
    if(e.key==='Escape')return back43()
    if(e.key.startsWith('Arrow')){
      const group=popup?foot.querySelector('.group43'):e.target.closest('header,footer')||stage
      const all=[...group.querySelectorAll('button:enabled')].filter(el=>el.offsetWidth)
      if (!all.length) return
      const d=['ArrowDown','ArrowRight'].includes(e.key)?1:-1
      const current=all.indexOf(e.target)
      e.preventDefault()
      all[current<0?(d===1?0:all.length-1):(current+all.length+d)%all.length].focus()
    }
    if(!S.purse||e.repeat)return
    const page={KeyF:'work',KeyM:'map',KeyT:'shop',KeyB:'bank',KeyG:'gate',KeyL:'ledger',F2:'ledger',KeyH:'town',KeyC:'cargo'}[e.code]
    if(page){e.preventDefault();go43(page)}
    if(e.code==='KeyN'){e.preventDefault();next43()}
  })
}
function connectionHelp43(event) {
  event.preventDefault()
  return ask43('이 버전은 시작 화면과 조작을 확인하는 용도입니다. 게임 시작과 저장은 엔진을 연결한 뒤 사용할 수 있습니다.')
}
