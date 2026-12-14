<script>
  import { call, fmtBytes } from './lib.js'

  // Where the disk space goes. A tree: each pack, and inside it the worlds, mods, backups and so on. It only looks, nothing is deleted here.
  let { packs = [], onopen } = $props()
  let report = $state(null)
  let open = $state({})
  call('storage_report').then((r) => (report = r)).catch(() => (report = { total: 0, groups: [], root: '', free: null, disk: null }))

  const total = $derived(report?.total || 1)
  const label = { pack: 'Pack', worlds: 'Worlds', mods: 'Mods', resourcepacks: 'Resource packs', shaderpacks: 'Shaders', screenshots: 'Screenshots', backups: 'Backups', logs: 'Logs', config: 'Settings', other: 'Other', shared: 'Shared', java: 'Java', world: 'World', backup: 'Backup' }
  // One colour per kind, so the same thing looks the same in every pack.
  const hue = { pack: 'var(--accent)', worlds: '#6fae3b', world: '#6fae3b', mods: '#d9923a', resourcepacks: '#8fd0ff', shaderpacks: '#b48cf0', screenshots: '#ef9a8a', backups: '#9aa4b2', backup: '#9aa4b2', logs: '#8a8f98', config: '#e8c15a', shared: '#6aa6c8', java: '#d9482e', other: '#6b6f78' }
  const packHues = ['#e8c15a', '#7fc4a0', '#e08a7a', '#8fb4e8', '#c79be0', '#d9a066']
  const packColour = $derived(Object.fromEntries((report?.groups ?? []).filter((g) => g.kind === 'pack').map((g, i) => [g.name, packHues[i % packHues.length]])))
  const colour = (k, n) => (n?.kind === 'pack' ? packColour[n.name] : hue[k] ?? 'var(--accent)')
  const pct = (n, of) => (of > 0 ? Math.round((n / of) * 100) : 0)
  const used = $derived(report?.disk ? Math.round(((report.disk - (report.free ?? 0)) / report.disk) * 100) : null)
  const toggle = (k) => (open[k] = !open[k])
  const openable = (n) => n.kind === 'pack' && n.id && packs.some((p) => p.id === n.id)
  const goPack = (n) => onopen?.(packs.find((p) => p.id === n.id))
</script>

{#snippet rows(list, parentBytes, depth, path)}
  {#each list as n (path + '/' + n.name)}
    {@const k = path + '/' + n.name}
    <div class="row" style="padding-left:{depth * 18}px">
      {#if n.children.length}
        <button class="tw" aria-expanded={!!open[k]} aria-label="{open[k] ? 'Hide' : 'Show'} what is inside {n.name}" onclick={() => toggle(k)}>
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={open[k] ? 'M5 9l7 7 7-7' : 'M9 5l7 7-7 7'} /></svg>
        </button>
      {:else}<span class="tw"></span>{/if}
      <span class="dot" style="background:{colour(n.kind, n)}"></span>
      <span class="nm" title={n.name}>{n.name}</span>
      {#if n.shared}<span class="tag">linked, counted once where it lives</span>{/if}
      <span class="bar"><i style="width:{Math.max(n.bytes ? 1 : 0, pct(n.bytes, parentBytes))}%;background:{colour(n.kind, n)}"></i></span>
      <span class="val tnum">{n.bytes ? fmtBytes(n.bytes) : '0 B'}</span>
      <span class="pc tnum">{pct(n.bytes, parentBytes)}%</span>
      {#if openable(n)}<button class="btn go" aria-label="Open {n.name}" onclick={() => goPack(n)}>Open</button>{:else}<span class="go"></span>{/if}
    </div>
    {#if open[k] && n.children.length}{@render rows(n.children, n.bytes || 1, depth + 1, k)}{/if}
  {/each}
{/snippet}

<section class="page">
  <h1>Storage</h1>
  <div class="muted lede">What Berger keeps on your drive and where it goes. Open a pack to see its worlds, mods and backups. This only looks, nothing is deleted from here.</div>

  {#if !report}
    <div class="muted">Measuring...</div>
  {:else if report.groups.length === 0}
    <div class="card empty muted">Nothing is stored yet. Make a pack and it shows up here.</div>
  {:else}
    <div class="spec">
      <div><span class="k">BERGER USES</span><span class="v tnum">{fmtBytes(report.total)}</span></div>
      <div><span class="k">DRIVE FREE</span><span class="v tnum">{report.free != null ? fmtBytes(report.free) : 'Unknown'}</span></div>
      <div><span class="k">DRIVE USED</span><span class="v tnum">{used != null ? used + '%' : 'Unknown'}</span></div>
      <div><span class="k">PACKS</span><span class="v tnum">{report.groups.filter((g) => g.kind === 'pack').length}</span></div>
    </div>

    <div class="label muted">SHARE OF EVERYTHING</div>
    <div class="stack" role="img" aria-label="Share of Berger's disk use by pack and shared files">
      {#each report.groups as g (g.name)}
        <i style="width:{(g.bytes / total) * 100}%;background:{colour(g.kind, g)}" title="{g.name}: {fmtBytes(g.bytes)}"></i>
      {/each}
    </div>

    <div class="label muted">BREAKDOWN</div>
    <div class="card tree">{@render rows(report.groups, total, 0, '')}</div>
    <div class="muted small foot">Folder: <span class="mono">{report.root}</span></div>
  {/if}
</section>

<style>
  .lede{margin:4px 0 16px}
  .small{font-size:12px}
  .label{margin:20px 0 8px}
  .card{padding:10px 12px}
  .empty{padding:20px}
  .foot{margin-top:10px;word-break:break-all}
  .spec{display:grid;grid-template-columns:repeat(4,1fr);border:1px solid var(--line);border-radius:8px;background:var(--bg-raised);overflow:hidden}
  .spec>div{display:flex;flex-direction:column;gap:4px;padding:12px 14px;border-right:1px solid var(--line-faint)}
  .spec .k{font-size:10px;letter-spacing:.08em;color:var(--text-3, var(--text-2))}
  .spec .v{font-size:15px}
  .stack{display:flex;height:14px;border-radius:7px;overflow:hidden;background:var(--bg-base);gap:2px}
  .stack i{display:block;height:100%;min-width:2px}
  .tree{display:flex;flex-direction:column;gap:2px}
  .row{display:flex;align-items:center;gap:8px;min-height:30px}
  .tw{width:18px;height:18px;display:inline-flex;align-items:center;justify-content:center;flex-shrink:0;color:var(--text-2);background:none;border:0;padding:0;border-radius:4px}
  button.tw:hover{background:var(--bg-base);color:var(--text-1)}
  .dot{width:8px;height:8px;border-radius:2px;flex-shrink:0}
  .nm{flex:0 1 220px;min-width:90px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:13px}
  .tag{font-size:11px;color:var(--text-2);white-space:nowrap}
  .bar{flex:1;min-width:40px;height:7px;background:var(--bg-base);border-radius:4px;overflow:hidden}
  .bar i{display:block;height:100%;border-radius:4px}
  .val{width:72px;text-align:right;font-size:12px}
  .pc{width:36px;text-align:right;font-size:12px;color:var(--text-2)}
  .go{width:54px;flex-shrink:0;padding:2px 8px;font-size:12px}
  @media (max-width:760px){.spec{grid-template-columns:repeat(2,1fr)}.nm{flex-basis:120px}.pc{display:none}}
</style>
