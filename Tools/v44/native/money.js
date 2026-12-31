;(function(){
  const inEnglish=()=>typeof window!=='undefined' && Boolean(window.english)
  const integer=/^(?:0|[1-9]\d*|[1-9]\d{0,2}(?:,\d{3})+)$/
  const units=/^([+-]?)([\d,]+)\s*(골드|실버|gold|silver)(?:\s*([\d,]+)\s*(?:실버|silver))?$/i
  const maxSilver=9223372036854775807n
  const minSilver=-maxSilver-1n
  const digits=value=>BigInt(value.replaceAll(',',''))

  // Fixed-point share quotes can contain fractions of a silver piece.
  function format(value,english=inEnglish(),scale=1,full=false){
    if(typeof value==='string'){
      if(!/^[+-]?\d+$/.test(value.trim()))return '—'
    }else if(typeof value!=='bigint' && !Number.isSafeInteger(value))return '—'
    const amount=BigInt(value)
    const absolute=amount<0n?-amount:amount
    const divisor=BigInt(scale)
    const gold=absolute/(100n*divisor)
    const silver=absolute%(100n*divisor)
    const locale=english?'en-US':'ko-KR'
    const space=english||!full?' ':''
    const fields=[]
    if(full || gold)fields.push(gold.toLocaleString(locale)+space+(english?'gold':'골드'))
    if(full || silver || !gold){
      const decimals=(silver%divisor).toString().padStart(String(scale).length-1,'0').replace(/0+$/,'')
      fields.push((silver/divisor).toLocaleString(locale)+(decimals?'.'+decimals:'')+space+(english?'silver':'실버'))
    }
    return (amount<0n?'-':'')+fields.join(' ')
  }

  const cash=(value,english=inEnglish())=>format(value,english,1,true)

  function parse(text,minimum=0){
    if(typeof text!=='string' || text.length>64)return null
    const parts=units.exec(text.trim())
    if(!parts)return null
    const [,sign,major,unit,minor]=parts
    if(!integer.test(major) || (minor!=null && !integer.test(minor)))return null
    const gold=unit==='골드' || unit.toLowerCase()==='gold'
    const remainder=minor==null?0n:digits(minor)
    if(minor!=null && (!gold || remainder>=100n))return null
    const value=(digits(major)*(gold?100n:1n)+remainder)*(sign==='-'?-1n:1n)
    return value>=minSilver && value>=BigInt(minimum) && value<=maxSilver ? value.toString() : null
  }

  // Client-authored labels and old ledger entries carry amounts as silver followed by the old unit name.
  function marked(text,english=inEnglish()){
    return String(text).replace(/(?<![\w#.,])([+-]?[\d,]+)(?:\.(\d+))?\s*(?:코인|coins?\b)/g,
      (_,whole,fraction='')=>{
        const amount=whole.replaceAll(',','')+fraction
        return (whole.startsWith('+')?'+':'')+format(amount,english,10n**BigInt(fraction.length))
      })
  }

  // Allow price columns to wrap between denominations, never inside one.
  const columns=value=>format(value).replace(/[+-]?[\d,.]+ (?:골드|실버|gold|silver)/g,'<bdi>$&</bdi>')
  const api={format,cash,parse,marked,columns}
  if(typeof window!=='undefined')window.v44Money=api
  if(typeof module!=='undefined')module.exports=api
})()
