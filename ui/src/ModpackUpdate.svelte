<script>
  import { call } from './lib.js'
  import { say } from './store.svelte.js'

  // Shown on a pack that came from a Modrinth modpack when a newer version is out.
  // Updating makes a NEW pack from the newer version. The pack you have now is not touched, so worlds and settings stay safe.
  let { pack, onopen } = $props()
  let up = $state(null)
  let busy = $state(false)
  let more = $state(false)
  call('modpack_update', { id: pack.id }).then((u) => (up = u ?? null)).catch(() => {})

  async function get() {
    busy = true
    try {
      const p = await call('update_modpack', { id: pack.id })
      say(`Making ${p.name}. Its mods are downloading in the background.`)
      up = null
      onopen?.(p)
    } catch (e) { say(String(e), true) }
    busy = false
  }
  // Changelogs are written for Modrinth's own page, so keep it plain text and short.
  const log = $derived((up?.changelog ?? '').replace(/[#*`>]/g, '').trim())
</script>

{#if up}
  <div class="card mp">
    <div class="top">
      <div><b>{up.title} {up.latest} is out</b><div class="muted">This pack is on {up.current}. Updating makes a new pack and leaves this one exactly as it is.</div></div>
      <div class="acts">
        {#if log}<button class="btn" onclick={() => (more = !more)}>{more ? 'Hide' : "What's new"}</button>{/if}
        <button class="btn primary" disabled={busy} onclick={get}>{busy ? 'Working...' : 'Get it as a new pack'}</button>
      </div>
    </div>
    {#if more}<pre class="log">{log.slice(0, 1500)}{log.length > 1500 ? '\n...' : ''}</pre>{/if}
  </div>
{/if}

<style>
  .mp{display:flex;flex-direction:column;gap:10px;padding:12px 16px}
  .top{display:flex;justify-content:space-between;align-items:center;gap:16px}
  .acts{display:flex;gap:8px;flex-shrink:0}
  .log{max-height:180px;overflow:auto;margin:0;padding:8px;font-family:var(--font-mono);font-size:12px;white-space:pre-wrap;overflow-wrap:anywhere;background:var(--bg-base);border-radius:6px}
</style>
