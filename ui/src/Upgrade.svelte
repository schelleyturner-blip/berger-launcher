<script>
  import { call, loaderLabel } from './lib.js'
  import { setBar } from './store.svelte.js'
  let { pack, onback } = $props()

  let versions = $state([])
  let target = $state('')
  let report = $state(null)
  let busy = $state(false)
  let error = $state('')
  let tab = $state('all')
  let open = $state({ mods: true })

  const label = { ready: 'Ready', beta: 'Beta only', waiting: 'No target' }
  const shown = $derived(report ? report.rows.filter((r) => tab === 'all' || r.status === tab) : [])
  const sections = [
    ['mods', 'Mods'], ['packs', 'Resource packs'], ['shaders', 'Shaders'], ['worlds', 'Worlds'], ['servers', 'Server list'], ['settings', 'Settings']
  ]

  async function check() {
    busy = true
    try { report = await call('upgrade_check', { id: pack.id, target }); error = '' } catch (e) { error = String(e) }
    busy = false
  }
  async function init() {
    try { versions = await call('mc_versions'); target = versions[0]; await check() } catch (e) { error = String(e) }
  }
  init()
  $effect(() => { setBar('upgrade', {}) })
</script>

<section class="page flush">
  <div class="ttl">
    <div>
      <h1>Upgrade Center</h1>
      <div class="meta tnum" style="margin-top:4px">{pack.name} · {loaderLabel[pack.loader]} {pack.mc_version}</div>
    </div>
    <label class="meta tg">Target version
      <select class="in tnum" bind:value={target} onchange={check} aria-label="Target version">{#each versions as v}<option>{v}</option>{/each}</select>
    </label>
  </div>

  {#if error}<div class="err">{error}</div>{/if}
  {#if busy}<div class="meta">Checking mods...</div>{/if}

  {#if report && !busy}
    {@const s = report.summary}
    {@const total = s.ready + s.beta + s.waiting}
    {@const score = total ? Math.round((s.ready / total) * 100) : 0}
    <div class="panel head">
      <div class="score"><span class="hero tnum">{score}</span><span class="kicker">Readiness</span></div>
      <div class="mid">
        <div class="meta tnum"><b>{s.ready}</b> of {total} mods ready for {target}</div>
        <div class="segbar" role="img" aria-label="{s.ready} ready, {s.beta} beta only, {s.waiting} with no target">
          <i style="flex:{s.ready};background:var(--accent)"></i><i style="flex:{s.beta};background:var(--text-3)"></i><i style="flex:{s.waiting};background:var(--line-strong)"></i>
        </div>
      </div>
      <dl class="counts">
        <div><dt class="kicker">Ready</dt><dd class="tnum">{s.ready}</dd></div>
        <div><dt class="kicker">Beta only</dt><dd class="tnum">{s.beta}</dd></div>
        <div><dt class="kicker">No target</dt><dd class="tnum">{s.waiting}</dd></div>
      </dl>
    </div>

    <div class="panel matrix">
      {#each sections as [k, name]}
        <div class="sec2">
          <button class="shead" aria-expanded={!!open[k]} disabled={k !== 'mods'} onclick={() => (open[k] = !open[k])}>
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="transform:rotate({open[k] ? 90 : 0}deg);transition:transform var(--t-drawer) var(--ease)"><path d="M9 5l7 7-7 7" /></svg>
            <span class="sn">{name}</span>
            {#if k === 'mods'}<span class="meta tnum">{s.ready} ready · {s.beta} beta only · {s.waiting} no target</span>
            {:else}<span class="meta">Checked once whole-pack upgrades arrive</span>{/if}
          </button>
          {#if k === 'mods' && open.mods}
            <div class="drawer">
              <div class="tabsx">
                {#each [['all', `All ${total}`], ['ready', `Ready ${s.ready}`], ['beta', `Beta ${s.beta}`], ['waiting', `No target ${s.waiting}`]] as [t, text]}
                  <button class="chip tnum" class:on={tab === t} aria-pressed={tab === t} onclick={() => (tab = t)}>{text}</button>
                {/each}
              </div>
              {#if total === 0}
                <div class="meta" style="padding:12px 0">This pack has no mods yet. Add some from Browse.</div>
              {:else}
                <div class="th kicker"><span>Mod</span><span>Updates to</span><span>Status</span></div>
                {#each shown as r (r.file)}
                  <div class="tl">
                    <span>{r.file}</span>
                    <span class="mono meta">{r.to ?? 'none'}</span>
                    <span class="tag {r.status}"><i class="sdot {r.status === 'ready' ? 'ok' : r.status === 'beta' ? 'warn' : ''}"></i>{label[r.status]}</span>
                  </div>
                {/each}
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  <div class="actions">
    <button class="btn" onclick={onback}>Cancel</button>
    <span class="grow"></span>
    <button class="btn" disabled title="Writing a plan file arrives with whole-pack upgrades">Export Plan</button>
    <button class="btn primary lg" disabled title="Whole-pack upgrades arrive in the next stage. This screen only checks what is ready.">Upgrade</button>
  </div>
</section>

<style>
  .page.flush{padding-bottom:0;gap:16px}
  .ttl{display:flex;justify-content:space-between;align-items:flex-end}
  .tg{display:flex;align-items:center;gap:8px}
  .head{display:grid;grid-template-columns:auto minmax(0,1fr) auto;gap:32px;align-items:center;padding:20px 24px}
  .score{display:flex;flex-direction:column;gap:2px;min-width:96px}
  .hero{font-size:32px;line-height:36px;font-weight:500;letter-spacing:-.02em}
  .mid{display:flex;flex-direction:column;gap:8px}
  .segbar{display:flex;height:6px;gap:2px}
  .segbar i{display:block;border-radius:1px;min-width:0}
  .counts{display:flex;gap:32px;margin:0}
  .counts dd{margin:0;font-size:20px;line-height:28px}
  .counts dt{margin:0}
  .matrix{overflow:hidden}
  .sec2{border-bottom:1px solid var(--line-faint)}
  .sec2:last-child{border-bottom:0}
  .shead{display:flex;align-items:center;gap:12px;width:100%;height:44px;padding:0 16px;background:none;border:0;text-align:left}
  .shead:not(:disabled):hover{background:var(--bg-hover)}
  .shead:disabled{cursor:default;color:var(--text-3)}
  .shead:disabled svg{opacity:.4}
  .sn{font-size:15px;font-weight:500;min-width:120px}
  .tabsx{display:flex;gap:8px;margin-bottom:8px}
  .th,.tl{display:grid;grid-template-columns:minmax(0,3fr) minmax(0,2fr) 120px;gap:16px;padding:0 4px;align-items:center}
  .th{height:28px;border-bottom:1px solid var(--line)}
  .tl{height:32px;border-bottom:1px solid var(--line-faint);font-size:13px}
  .tl:last-child{border-bottom:0}
  .tag{display:inline-flex;align-items:center;gap:8px;font-size:12px}
  .tag.waiting{color:var(--text-2)}
  .actions{position:sticky;bottom:0;margin:auto -32px 0;padding:12px 32px;display:flex;align-items:center;gap:8px;background:var(--bg-base);border-top:1px solid var(--line)}
  .grow{flex:1}
</style>
