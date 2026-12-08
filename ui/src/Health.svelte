<script>
  import { call } from './lib.js'
  import { say } from './store.svelte.js'
  import Bisect from './Bisect.svelte'
  let { pack, onchange } = $props()
  let h = $state(null)
  let busy = $state(false)
  async function run() {
    busy = true
    try { h = await call('pack_health', { id: pack.id }) } catch (e) { say(String(e), true) }
    busy = false
  }
  const tone = (s) => (s >= 85 ? 'var(--ok)' : s >= 60 ? 'var(--warn)' : 'var(--bad)')
</script>

<div style="display:flex;justify-content:space-between;align-items:center">
  <div class="muted" style="font-size:13px;max-width:520px">Checks that every mod has what it needs, fits this loader and version, and does not clash with another.</div>
  <button class="btn" onclick={run} disabled={busy}>{busy ? 'Checking...' : h ? 'Check again' : 'Check pack'}</button>
</div>
{#if h}
  <div class="card score">
    <div class="num mono" style="color:{tone(h.score)}">{h.score}</div>
    <div><div style="font-weight:500">{h.score >= 85 ? 'Looks healthy' : h.score >= 60 ? 'A few things to look at' : 'This pack has problems'}</div><div class="muted" style="font-size:13px">{h.checked} files checked</div></div>
  </div>
  {#each h.issues as i}
    <div class="card issue"><span class="chip" class:bad={i.level === 'error'} class:accent={i.level === 'info'}>{i.level === 'error' ? 'Problem' : i.level === 'warn' ? 'Warning' : 'Note'}</span><span>{i.text}</span></div>
  {/each}
{/if}
<Bisect {pack} {onchange} />

<style>
  .score{display:flex;align-items:center;gap:18px;padding:16px 20px}
  .num{font-size:38px;font-weight:500}
  .issue{display:flex;gap:12px;align-items:center;padding:10px 14px}
</style>
