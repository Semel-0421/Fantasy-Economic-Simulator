// Until a reviewed Rust port is supplied, do not infer support from a Tauri global.
function desktopAdapter(port) {
  const reason = '엔진 연결 대기 중'
  let pending = false
  async function request(op, payload) {
    if (!port) throw Error(reason)
    if (pending) throw Error('이전 요청을 처리하고 있습니다.')
    pending = true
    try {
      const reply = await port.request(op, payload)
      if (reply?.ok !== true || reply.value === undefined || (op === 'queue' && reply.value !== true)) throw Error('요청 결과를 확인할 수 없습니다.')
      return reply.value
    } finally {
      pending = false
    }
  }
  return Object.freeze({
    available: Boolean(port),
    reason,
    rpc: request,
    read: async () => port ? request('readSlot', {slot:'manual'}) : null,
    save: metadata => request('saveSlot', {slot:'manual', metadata}),
    start: (id,seed,record) => record
      ? request('load', {slot:'manual'})
      : request(id ? 'scenario' : 'start', {id,seed})
  })
}
window.gamePort = desktopAdapter(null)
