<script>
  import { call, fmtDate, fmtSize } from './lib.js'
  import { games, say } from './store.svelte.js'
  let { pack, ontab } = $props()
  let files = $state([])
  let open = $state('')
  let text = $state('')
  let findings = $state([])
  let hidden = $state(0)
  let lineCount = $state(0)
  let full = $state(false)
  const live = $derived(games.lines[pack.id] ?? [])

  async function load() { files = (await call('list_logs', { id: pack.id }).catch(() => [])) ?? [] }
  load()
  async function view(f, all = false) {
    open = f.name
    full = all
    try {
      const r = await call('read_log', { id: pack.id, name: f.name, full: all })
      text = r.text; findings = r.findings; hidden = r.hidden ?? 0; lineCount = r.lines ?? 0
    } catch (e) { say(String(e), true) }
  }
  const current = $derived(files.find((f) => f.name === open))
</script>

{#if games.running[pack.id] || live.length}
  <div class="label">LIVE OUTPUT</div>
  <pre class="log">{live.slice(-80).join('\n') || 'Waiting for the game...'}</pre>
{/if}

<div style="display:flex;justify-content:space-between;align-items:center">
  <div class="label">LOGS AND CRASH REPORTS</div>
  <button class="btn" onclick={load}>Refresh</button>
</div>
{#if files.length === 0}
  <div class="card empty">Nothing here yet. Logs show up after you play.</div>
{:else}
  <div style="display:flex;flex-direction:column;gap:6px">
    {#each files as f (f.name)}
      <button class="card row" class:on={open === f.name} onclick={() => view(f)}>
        <span class="chip" class:bad={f.kind === 'crash'}>{f.kind === 'crash' ? 'Crash' : 'Log'}</span>
        <span style="flex:1;text-align:left" class="mono">{f.name.split('/')[1]}</span>
        <span class="muted" style="font-size:12px">{fmtDate(f.modified)} · {fmtSize(f.size)}</span>
      </button>
    {/each}
  </div>
{/if}
{#if open}
  {#if findings.length}
    <div class="card find">
      <div class="label">WHAT PROBABLY HAPPENED</div>
      {#each findings as f}<div><b>{f.title}.</b> <span class="muted" style="white-space:pre-line">{f.detail}</span></div>{/each}
      <div style="display:flex;gap:8px;flex-wrap:wrap">
        <button class="btn" onclick={() => ontab?.('health')}>Find the crashing mod</button>
        <button class="btn" onclick={() => ontab?.('settings')}>Change memory</button>
      </div>
    </div>
  {/if}
  {#if hidden > 0 || full}
    <div class="fold" role="status">
      <span class="muted small tnum">{#if full}Showing every line ({lineCount.toLocaleString('en-US')}).{:else}{hidden.toLocaleString('en-US')} repeated lines are folded away, so the rest is easy to read.{/if}</span>
      {#if current && (hidden > 0 || full)}<button class="btn" onclick={() => view(current, !full)}>{full ? 'Fold repeats' : 'Show every line'}</button>{/if}
    </div>
  {/if}
  <pre class="log">{text}</pre>
{/if}

<style>
  .row{display:flex;align-items:center;gap:12px;padding:9px 14px;background:var(--card);color:var(--text)}
  .row.on{border-color:var(--accent)}
  .empty{padding:28px;text-align:center;color:var(--mute)}
  .log{margin:0;padding:12px;background:var(--bg-sidebar);border:1px solid var(--line);border-radius:6px;max-height:340px;overflow:auto;font:12px/1.5 'JetBrains Mono',ui-monospace,monospace;white-space:pre-wrap;word-break:break-all}
  .fold{display:flex;gap:12px;align-items:center;justify-content:space-between;flex-wrap:wrap}
  .small{font-size:12px}
  .find{padding:14px 16px;display:flex;flex-direction:column;gap:8px;border-color:var(--line-strong)}
</style>
