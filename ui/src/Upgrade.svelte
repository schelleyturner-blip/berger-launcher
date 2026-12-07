<script>
  import { call, loaderLabel } from './lib.js'
  let { pack } = $props()

  let versions = $state([])
  let target = $state('')
  let report = $state(null)
  let busy = $state(false)
  let error = $state('')
  let tab = $state('all')

  const label = { ready: 'Ready', beta: 'Beta only', waiting: 'Waiting' }
  const shown = $derived(report ? report.rows.filter((r) => tab === 'all' || r.status === tab) : [])

  async function check() {
    busy = true
    try { report = await call('upgrade_check', { id: pack.id, target }); error = '' } catch (e) { error = String(e) }
    busy = false
  }
  async function init() {
    try { versions = await call('mc_versions'); target = versions[0]; await check() } catch (e) { error = String(e) }
  }
  init()
</script>

<section class="page">
  <div style="display:flex;justify-content:space-between;align-items:flex-end">
    <div>
      <h1>Upgrade Center</h1>
      <div class="mono muted" style="margin-top:6px;font-size:12px">{pack.name} · {loaderLabel[pack.loader]} {pack.mc_version} to {target}</div>
    </div>
    <select bind:value={target} onchange={check} aria-label="Target version">
      {#each versions as v}<option>{v}</option>{/each}
    </select>
  </div>

  {#if error}<div class="err">{error}</div>{/if}
  {#if busy}<div class="muted">Checking mods...</div>{/if}

  {#if report && !busy}
    {@const s = report.summary}
    {@const total = s.ready + s.beta + s.waiting}
    <div class="card top">
      <div><span class="mono big">{s.ready}</span> <span class="muted">of {total} mods ready</span></div>
      <div class="bar">
        <i style="flex:{s.ready};background:var(--accent)"></i><i style="flex:{s.beta};background:#6b6b70"></i><i style="flex:{s.waiting};background:var(--line2)"></i>
      </div>
    </div>

    <div style="display:flex;gap:8px">
      {#each [['all', `All ${total}`], ['ready', `Ready ${s.ready}`], ['beta', `Beta ${s.beta}`], ['waiting', `Waiting ${s.waiting}`]] as [k, t]}
        <button class="btn" class:on={tab === k} onclick={() => (tab = k)}>{t}</button>
      {/each}
    </div>

    {#if total === 0}
      <div class="muted">This pack has no mods yet. Add some from Browse.</div>
    {:else}
      <div>
        <div class="head label"><span>MOD</span><span>UPDATES TO</span><span>STATUS</span></div>
        {#each shown as r (r.file)}
          <div class="line">
            <span style="font-weight:500">{r.file}</span>
            <span class="mono muted" style="font-size:12px">{r.to ?? 'none'}</span>
            <span class="tag {r.status}">{label[r.status]}</span>
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</section>

<style>
  select{background:var(--card);border:1px solid var(--line2);border-radius:6px;padding:8px 12px}
  .top{padding:18px 20px;display:flex;align-items:center;gap:32px}
  .big{font-size:52px;font-weight:500;color:var(--accent)}
  .bar{flex:1;display:flex;height:8px;gap:2px}
  .bar i{border-radius:2px}
  .btn.on{background:#18181a}
  .head,.line{display:grid;grid-template-columns:minmax(0,3fr) minmax(0,2fr) 100px;gap:16px;padding:9px 12px;align-items:center}
  .head{padding-bottom:8px;border-bottom:1px solid var(--line)}
  .line{border-bottom:1px solid #17171a;font-size:13px}
  .tag{justify-self:start;padding:2px 8px;border-radius:4px;font-size:11px;font-weight:500;border:1px solid var(--line2)}
  .tag.ready{color:var(--accent);border-color:var(--accent)}
  .tag.beta{background:var(--line2)}
  .tag.waiting{color:var(--mute);border-style:dashed}
</style>
