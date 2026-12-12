<script>
  import { call, fmtDate } from './lib.js'
  import { say } from './store.svelte.js'

  let shots = $state([])
  let urls = $state({})
  let big = $state(null)
  let armed = $state('')

  // How the list is grouped: week, month or year. The choice is remembered.
  let by = $state('month')
  try { const v = localStorage.getItem('berger-shots-by'); if (v === 'week' || v === 'month' || v === 'year') by = v } catch {}
  function pickBy(v) {
    by = v
    try { localStorage.setItem('berger-shots-by', v) } catch {}
  }
  let shut = $state({}) // groups the person has folded away

  // Weeks start on Monday, in the person's own time zone.
  function monday(d) {
    const m = new Date(d.getFullYear(), d.getMonth(), d.getDate())
    m.setDate(m.getDate() - ((m.getDay() + 6) % 7))
    return m
  }
  function groupOf(s) {
    const d = new Date(s.modified * 1000)
    if (by === 'year') return { key: 'y' + d.getFullYear(), label: String(d.getFullYear()) }
    if (by === 'month') return { key: 'm' + d.getFullYear() + '-' + d.getMonth(), label: d.toLocaleDateString(undefined, { month: 'long', year: 'numeric' }) }
    const m = monday(d)
    return { key: 'w' + m.getTime(), label: 'Week of ' + m.toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' }) }
  }
  // The list arrives newest first, so each group is already in order.
  const groups = $derived.by(() => {
    const out = []
    for (const s of shots) {
      const g = groupOf(s)
      const last = out[out.length - 1]
      if (last && last.key === g.key) last.items.push(s)
      else out.push({ ...g, items: [s] })
    }
    return out
  })

  async function load() {
    shots = (await call('list_screenshots', { id: null }).catch(() => [])) ?? []
  }
  load()
  // Thumbnails load as they scroll into view, one at a time.
  function lazy(node, s) {
    const key = s.pack + '/' + s.name
    const io = new IntersectionObserver(async ([e]) => {
      if (!e.isIntersecting) return
      io.disconnect()
      try { urls[key] = await call('screenshot_data', { id: s.pack, name: s.name }) } catch {}
    })
    io.observe(node)
    return { destroy: () => io.disconnect() }
  }
  async function del(s) {
    const k = s.pack + s.name
    if (armed !== k) { armed = k; setTimeout(() => (armed = ''), 3000); return }
    armed = ''
    try { await call('delete_screenshot', { id: s.pack, name: s.name }); big = null; await load() } catch (e) { say(String(e), true) }
  }
</script>

<section class="page">
  <div class="head">
    <h1>Screenshots</h1>
    {#if shots.length}
      <div class="seg" role="group" aria-label="Group screenshots by">
        {#each [['week', 'Week'], ['month', 'Month'], ['year', 'Year']] as [k, t]}
          <button class="btn" class:on={by === k} aria-pressed={by === k} onclick={() => pickBy(k)}>{t}</button>
        {/each}
      </div>
    {/if}
  </div>
  {#if shots.length === 0}
    <div class="card empty">No screenshots yet. Press F2 in the game and they show up here.</div>
  {:else}
    {#each groups as g (g.key)}
      <div class="grp">
        <button class="gh" aria-expanded={!shut[g.key]} onclick={() => (shut[g.key] = !shut[g.key])}>
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="transform:rotate({shut[g.key] ? -90 : 0}deg)"><path d="M6 9l6 6 6-6" /></svg>
          <span class="gt">{g.label}</span>
          <span class="muted tnum">{g.items.length}</span>
        </button>
        {#if !shut[g.key]}
          <div class="grid">
            {#each g.items as s (s.pack + s.name)}
              <button class="shot" use:lazy={s} onclick={() => (big = s)} aria-label="Open {s.name}">
                {#if urls[s.pack + '/' + s.name]}<img src={urls[s.pack + '/' + s.name]} alt={s.name} />{:else}<div class="ph"></div>{/if}
                <span class="muted cap">{s.pack} · {fmtDate(s.modified)}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
  {/if}
</section>

{#if big}
  <div class="lb" role="dialog" aria-label="Screenshot">
    <img src={urls[big.pack + '/' + big.name]} alt={big.name} />
    <div style="display:flex;gap:8px">
      <button class="btn" onclick={() => (big = null)}>Close</button>
      <button class="btn" class:bad={armed === big.pack + big.name} onclick={() => del(big)}>{armed === big.pack + big.name ? 'Sure?' : 'Delete'}</button>
    </div>
  </div>
{/if}

<style>
  .head{display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap}
  .seg{display:flex}
  .seg .btn{border-radius:0;margin-left:-1px}
  .seg .btn:first-child{border-radius:var(--r-ctl) 0 0 var(--r-ctl);margin-left:0}
  .seg .btn:last-child{border-radius:0 var(--r-ctl) var(--r-ctl) 0}
  .grp{display:flex;flex-direction:column;gap:10px}
  .gh{display:flex;align-items:center;gap:8px;background:none;border:0;padding:4px 0;border-bottom:1px solid var(--line);text-align:left;width:100%}
  .gh svg{transition:transform var(--t-hover) var(--ease);color:var(--text-2)}
  .gt{font-weight:500}
  .empty{padding:28px;text-align:center;color:var(--mute)}
  .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:12px}
  .shot{background:none;border:0;padding:0;text-align:left;display:flex;flex-direction:column;gap:6px}
  .shot img,.ph{width:100%;aspect-ratio:16/9;object-fit:cover;border-radius:6px;border:1px solid var(--line);background:var(--card)}
  .cap{font-size:12px}
  .lb{position:fixed;inset:0;background:var(--scrim);z-index:60;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:14px;padding:30px}
  .lb img{max-width:100%;max-height:calc(100% - 60px);border-radius:6px}
  .btn.bad{border-color:var(--bad);color:var(--bad)}
</style>
