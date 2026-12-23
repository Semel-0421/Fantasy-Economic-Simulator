<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { language } from '../i18n';
  import type { SimBridge } from '../sim/bridge';
  import type { PurchaseOrder, PurchaseQuote, TurnReport, Views } from '../sim/types';
  import type { SaveStore } from '../save/store';
  import type { MapData } from '../map/layout';
  import type { MapScreen } from '../map/map';
  import { chooseRoute } from '../map/m1-route';
  import { FailedNoCommit, saveSnapshot, type TurnSession } from './turn';
  import { candidates, confirmOrder, dateText, moneyText, orderCommand, purchaseReceipt } from './m1-order';

  interface Props {
    game: SimBridge; session: TurnSession; saves: SaveStore | null; map: MapData;
    screen: MapScreen | null; goods: Views['goods']; nameOf: (id: number) => string;
    refresh: (report: TurnReport, notice: string) => Promise<void>; invalidate: () => Promise<void>; menu: () => Promise<void>;
  }
  const { game, session, saves, map, screen, goods, nameOf, refresh, invalidate, menu }: Props = $props();
  const lang = language.code === 'ko' ? 'ko' : 'en';
  const t = (ko: string, en: string) => lang === 'ko' ? ko : en;
  const date = (turn: number) => dateText(turn, lang);
  const place = (id: number) => map.nodes.find(n => n.id === id)?.name ?? String(id);
  let dialog: HTMLDialogElement;
  let trigger: HTMLButtonElement;
  type Phase = 'loading'|'edit'|'quoting'|'sending'|'accepted'|'advancing'|'sync'|'uncertain'|'readError'|'done'|'blocked';
  let phase = $state<Phase>('loading');
  let lost = $state(false);
  let expanded = $state(false);
  let site = $state(-1), destination = $state<number|null>(null), good = $state(-1), turn = $state(0);
  let quantity = $state('1'), deposit = $state(false), currency = $state('');
  let quote = $state.raw<PurchaseQuote>();
  let order: PurchaseOrder;
  let report: Awaited<ReturnType<SimBridge['next']>>;
  let notice = $state('');
  let receipt = $state<ReturnType<typeof purchaseReceipt>>();
  let cargo = $state(0);
  let error = $state(''), save = $state(''), checking = $state(false);
  let draft = false;
  const canClose = $derived(['edit','done','blocked'].includes(phase));
  const pending = $derived(phase === 'advancing' || phase === 'sending');
  const failure = t('상태를 확인할 수 없습니다.', 'Status unavailable.');
  onMount(() => {
    lost = !screen;
    const fail = () => { lost = true; };
    window.addEventListener('m1-graphics-lost', fail);
    const restore = () => { lost = false; };
    window.addEventListener('m1-graphics-restored', restore);
    return () => {
      window.removeEventListener('m1-graphics-lost', fail);
      window.removeEventListener('m1-graphics-restored', restore);
    };
  });

  async function focus(id: string) {
    await tick();
    const node = dialog.querySelector<HTMLElement>('#m1-' + id);
    node?.focus();
    node?.scrollIntoView({ block: 'nearest' });
  }

  async function open() {
    if (dialog.open) return;
    phase = 'loading';
    good = site = -1;
    destination = null;
    quantity = '1';
    expanded = deposit = false;
    error = save = latest = notice = '';
    quote = receipt = undefined;
    dialog.showModal();
    try {
      if (!session.acceptingOrders) throw new Error('BUSY');
      await invalidate();
      const purse = await game.view('purse');
      turn = await game.turn();
      site = purse.node;
      destination = chooseRoute(map, site);
      if (destination !== null && !lost) screen?.showRoute(site, destination);
      const market = await game.view('market', site);
      for (const id of candidates(market, goods)) {
        for (const allow of [false, true]) {
          const preview = await game.previewOrder(orderCommand(id, '1', allow)!);
          if (preview.error !== null || preview.purse.node !== site || preview.trades.at(-1)?.filled !== 1) continue;
          good = id;
          deposit = allow;
          break;
        }
        if (good >= 0) break;
      }
      if (good < 0) {
        phase = 'blocked';
        error = t('구매 가능한 상품이 없습니다.', 'No affordable local goods.');
        return;
      }
      currency = map.nodes.find(n => n.level === 0 && n.continent === purse.local_continent)?.name ?? String(purse.local_continent);
      phase = 'edit';
      await focus('quantity');
    } catch {
      phase = 'blocked';
      error = failure;
    }
  }

  async function cancel() {
    if (draft) await game.cancelDraft();
    draft = false;
    quote = undefined;
  }

  async function close() {
    if (!canClose) return;
    phase = 'loading';
    try { await cancel(); }
    catch { phase = 'blocked'; error = failure; return; }
    screen?.hideRoute();
    dialog.close();
    trigger.focus();
  }

  function edit() { quote = undefined; error = ''; }

  async function preview() {
    if (phase !== 'edit') return;
    phase = 'quoting';
    edit();
    try {
      await cancel();
      const command = orderCommand(good, quantity, deposit);
      if (!command) throw new Error('INVALID');
      const result = await game.quote(command);
      draft = true;
      if (result.position.error !== null || result.site !== site || result.turn !== turn) throw new Error('INVALID');
      quote = result;
    } catch {
      error = t('견적 거절 · 수량과 결제 수단을 확인하세요.', 'Quote declined. Check quantity and funding.');
    }
    phase = 'edit';
    await focus(quote ? 'confirm' : 'quantity');
  }

  async function submit() {
    if (!quote || phase !== 'edit') return;
    const command = orderCommand(good, quantity, deposit);
    if (!command) return;
    try {
      order = confirmOrder(quote, command, quote.funding.max_debit, String(crypto.getRandomValues(new BigUint64Array(1))[0] || 1n));
    } catch {
      edit();
      error = failure;
      return;
    }
    await send();
  }

  async function retry() {
    if (checking) return;
    if (phase === 'uncertain') return send();
    if (phase !== 'sending') return;
    checking = true;
    try { await game.retrySubmit(order); }
    catch { error = failure; }
    finally { checking = false; }
  }

  async function send() {
    try {
      phase = 'sending';
      const sent = session.run('submit', () => game.submit(order));
      void focus('recover');
      await sent;
      draft = false;
      phase = 'accepted';
      error = '';
      await focus('advance');
    } catch (e) {
      if (e instanceof FailedNoCommit) {
        edit();
        phase = 'edit';
        error = t('주문 거절 · 견적을 다시 받으세요.', 'Order refused. Request a new quote.');
      } else { phase = 'uncertain'; error = failure; await focus('retry'); }
    }
  }

  let reading = $state(false);
  let attempt = 0;
  async function synchronize() {
    const current = ++attempt;
    reading = true;
    phase = 'sync';
    error = '';
    void focus('recover');
    try {
      await game.batch();
      if (attempt !== current) return;
      reading = false;
      const result = purchaseReceipt(await game.receipt(order.reference), order, turn);
      const cart = await game.view('cargo');
      await refresh(report, notice);
      cargo = new Map(cart.cart).get(good) ?? 0;
      receipt = result;
      phase = 'done';
      await focus('save-status');
    } catch {
      if (attempt !== current) return;
      reading = false;
      phase = 'readError'; error = failure;
    }
  }

  async function advance() {
    if (phase !== 'accepted') return;
    phase = 'advancing';
    error = '';
    try {
      const next = session.run('next', () => game.next());
      void focus('recover');
      report = await next;
      turn = report.turn + 1;
      if (report.eventsUnavailable) {
        notice = date(report.turn) + t(' · 주간 소식 누락. 아래 거래 영수증을 확인하세요.', ' · Weekly events unavailable. Check the trade receipt.');
      }
    } catch (e) {
      phase = e instanceof FailedNoCommit ? 'accepted' : 'blocked';
      error = failure;
      return;
    }
    phase = 'sync';
    latest = '';
    save = t('저장 중…', 'Saving…');
    try {
      await session.run('save', () => saveSnapshot({ session, bridge: game, saves, mode: 'free' }, 'auto'));
      latest = '';
      save = t('자동 저장 완료 · ', 'Autosaved · ') + date(turn);
    } catch {
      save = t('자동 저장 실패 · 주간 진행은 완료되었습니다.', 'Autosave failed. Week advanced.');
    }
    await synchronize();
  }

  async function recover() {
    if (checking) return;
    checking = true;
    try {
      if (reading) game.abandonBatch();
      if (phase === 'readError' || reading) await synchronize();
      else if (pending) await game.checkPending();
      else await focus(phase === 'sync' ? 'save-status' : 'close');
    } catch { error = failure; }
    finally { checking = false; }
  }

  let latest = $state('');
  async function status() {
    try {
      if (!saves) throw new Error();
      const slot = await saves.latest();
      latest = slot?.turn !== undefined ? t('최근 저장 · ', 'Latest save · ') + date(slot.turn) : t('저장 기록 없음', 'No save found');
    } catch { latest = t('저장 상태 확인 불가', 'Save status unavailable'); }
  }
</script>

<button bind:this={trigger} id="m1-open" onclick={open}>{t('현지 구매', 'Local purchase')}</button>
<dialog id="m1-dialog" bind:this={dialog} aria-labelledby="m1-title" oncancel={e => { e.preventDefault(); void close(); }}>
  <header><strong id="m1-title">{t('상단 주문서', 'Merchant order')}</strong>
    {#if site >= 0}<span id="m1-current">{date(turn)}</span>{/if}
  </header>
  {#if lost}<p role="alert">{t('지도 표시 중단 · 주문과 저장 상태는 아래에서 확인하세요.', 'Map offline. Order and save status remain available.')}</p>{/if}
  {#if site >= 0}
    <section>
      <small>{t('현재 위치', 'You are here')}</small> <b>{place(site)}</b>
      {#if destination !== null}
        <button id="m1-destination" data-from={site} data-to={destination} aria-expanded={expanded} onclick={() => expanded = !expanded}>→ {place(destination)}</button>
        {#if expanded}<p>{date(turn)} · {t('목적지 시세 미확인 · 이동하지 않음', 'Destination prices unknown · No travel')}</p>{/if}
      {/if}
    </section>
  {/if}
  {#if good >= 0}
    <h2>{nameOf(good)} <small>· {currency}</small></h2>
    {#if phase === 'edit' || phase === 'quoting'}
      <label>{t('구매 수량', 'Quantity')} <input id="m1-quantity" inputmode="numeric" bind:value={quantity} oninput={edit} disabled={phase !== 'edit'} /></label>
      <label><input type="checkbox" id="m1-deposit" bind:checked={deposit} onchange={edit} disabled={phase !== 'edit'} /> {t('예금 사용 허용', 'Allow deposit')}</label>
      <button id="m1-quote" onclick={preview} disabled={phase !== 'edit'}>{t('견적 받기', 'Get quote')}</button>
      {#if quote}
        <section id="m1-terms">
          <p>{t('예상 체결 수량', 'Estimated fill')} · {quote.position.trades.at(-1)?.filled ?? 0} / {quantity}</p>
          {quote.funding.allow_deposit ? t('현금 및 예금', 'Cash and deposit') : t('현금만', 'Cash only')}
          <p>{t('최대 총 출금액', 'Maximum total debit')} <b>{moneyText(quote.funding.max_debit, lang)} {currency} (#{quote.funding.currency})</b></p>
          <button class="primary" id="m1-confirm" onclick={submit}>{t('조건 확인 및 주문', 'Confirm purchase')}</button>
        </section>
      {/if}
    {:else if phase === 'accepted'}
      <p role="status">{t('주문 접수 · 아직 체결 전입니다.', 'Order accepted · Awaiting settlement')}</p>
      <button class="primary" id="m1-advance" onclick={advance}>{t('다음 주로', 'Advance one week')}</button>
    {:else if receipt}
      <section id="m1-receipt">
        <b>{t('거래일', 'Trade date')} · {date(receipt.executionTurn)}</b>
        <p>{receipt.rejection ? t('주문 거절', 'Order declined') : t('체결 수량', 'Filled')} · {receipt.filled} / {quantity}</p>
        <p>{t('출금액', 'Debit')} · {moneyText(receipt.debit, lang)} {currency}</p>
        <b id="m1-cargo">{t('현재 적재량', 'Current cargo')} · {cargo}</b>
      </section>
    {/if}
  {/if}
  <div aria-live="polite">
    {#if phase === 'sync'}<p id="m1-sync">{t('동기화 중…', 'Synchronizing…')}</p>
    {:else if pending || phase === 'loading' || phase === 'quoting'}<p>{t('처리 중…', 'Processing…')}</p>{/if}
    {#if error}<p role="alert">{error}</p>{/if}
    {#if save}<p id="m1-save">{save}</p>{/if}
    {#if notice}<p>{notice}</p>{/if}
    {#if latest}<p>{latest}</p>{/if}
  </div>
  <footer>
    {#if pending || phase === 'readError' || phase === 'sync' || lost}
      <button id="m1-recover" onclick={recover}>{t('상태 복구', 'Recover status')}</button>
    {/if}
    <button id="m1-save-status" onclick={status}>{t('저장 상태', 'Save status')}</button>
    {#if phase === 'sending' || phase === 'uncertain'}
      <button id="m1-retry" onclick={retry}>{t('동일 주문 재시도', 'Retry same order')}</button>
    {/if}
    {#if canClose}<button id="m1-close" onclick={close}>{t('닫기', 'Close')}</button>{/if}
    {#if phase === 'blocked' || phase === 'readError' || phase === 'uncertain'}<button onclick={menu}>{t('메뉴로', 'Main menu')}</button>{/if}
  </footer>
</dialog>

<style>
  :global(.mapcol:has(#m1-open)) { position: relative }
  :global(body:has(#m1-dialog[open])) { --ledger: min(430px,46vw); overflow: hidden }
  :global(body:has(#m1-dialog[open]) .mapcol) { position:fixed; inset:0 var(--ledger) 0 0; z-index:100; background:#163e48 }
  :global(body:has(#m1-dialog[open]) #map) { height:100%; width:100%; max-height:none; min-height:0 }
  :global(body:has(#m1-dialog[open]) .map-controls), :global(body:has(#m1-dialog[open]) .maptools), :global(body:has(#m1-dialog[open]) #m1-open) { display:none }
  #m1-open { position:absolute; z-index:5; top:14px; left:14px }
  dialog { box-sizing:border-box; position:fixed; inset:0 0 0 auto; margin:0; width:var(--ledger); max-width:none; height:100dvh; max-height:none; overflow:auto; padding:18px; border:0; border-left:4px double #936939; color:#29251e; background:#fff3d4; font:inherit; line-height:1.4; overflow-wrap:anywhere; scroll-padding:12px }
  dialog::backdrop { background:#142c370f }
  header, footer { display:flex; flex-wrap:wrap; gap:10px; align-items:center; justify-content:space-between }
  header { border-bottom:2px solid #ad8544; padding-bottom:10px; color:#174652 }
  footer { justify-content:flex-start; margin-top:15px }
  section { padding:12px 0; border-bottom:1px solid #b79763 }
  p, h2 { margin:9px 0 }
  h2 { font-size:1.3em }
  small { color:#62441e; font-size:.88em }
  button, input { font:inherit; color:#233739; background:#fff9e9; border:1px solid #92734d; padding:6px 10px; border-radius:4px; min-height:44px; max-width:100%; white-space:normal }
  button:hover { color:#17252a; background:#ffdc89 }
  #m1-open, .primary { background:#164958; border:2px solid #edc675; color:white; font-weight:700 }
  :focus-visible { outline:3px solid #0055bb; outline-offset:2px; box-shadow:0 0 0 2px white }
  #m1-destination { display:block; margin-top:7px }
  label { display:inline-flex; align-items:center; gap:7px; margin:0 8px 8px 0 }
  #m1-quantity { width:6em }
  #m1-deposit { min-height:0; width:18px; height:18px }
  [role=alert] { color:#922e16; font-weight:bold }
</style>
