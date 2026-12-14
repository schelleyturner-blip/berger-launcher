<script>
  import { call } from './lib.js'
  import { say } from './store.svelte.js'
  import Icon from './Icon.svelte'

  // The mods this pack needs and does not have working, with a button to get each one.
  let { pack, onclose, ondone } = $props()
  let needs = $state(null)
  let fail = $state('')
  let busy = $state({})

  async function load() {
    try { needs = await call('pack_needs', { id: pack.id }) } catch (e) { fail = String(e) }
  }
  load()

  async function fix(n) {
    busy[n.project_id] = true
    try {
      if (n.state === 'off') await call('toggle_content', { id: pack.id, kind: 'mod', name: n.file })
      else await call('install_project', { id: pack.id, project: n.project_id, kind: 'mod' })
      say(n.state === 'off' ? `${n.title} is on again.` : `Added ${n.title}.`)
      needs = needs.filter((x) => x.project_id !== n.project_id)
      ondone?.()
    } catch (e) { say(String(e), true) }
    busy[n.project_id] = false
  }
  async function all() { for (const n of [...needs.filter((x) => x.available)]) await fix(n) }
  const fixable = $derived((needs ?? []).filter((n) => n.available).length)
  function key(e) { if (e.key === 'Escape') onclose() }
</script>

<svelte:window onkeydown={key} />
<div class="scrim back" role="presentation" onclick={onclose}>
  <div class="modal box" role="dialog" aria-modal="true" aria-labelledby="dp-t" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <h2 id="dp-t">Needed mods for {pack.name}</h2>
    {#if fail}
      <div class="muted">{fail}</div>
    {:else if !needs}
      <div class="muted">Checking what each mod needs...</div>
    {:else if needs.length === 0}
      <div class="card ok">Every mod has what it needs. Nothing to download.</div>
    {:else}
      <div class="muted">Some mods in this pack ask for other mods that are missing or turned off. Without them the game may not start.</div>
      {#each needs as n (n.project_id)}
        <div class="need">
          <Icon src={n.icon} name={n.title} size={36} />
          <div class="info">
            <b>{n.title}</b>
            <span class="muted">Needed by {n.needed_by.join(', ')}</span>
            {#if n.state === 'off'}<span class="muted">It is in the pack, but turned off.</span>
            {:else if !n.available}<span class="muted">No build of it for {pack.mc_version} on this loader yet. Check the mod's page.</span>{/if}
          </div>
          <button class="btn" disabled={!n.available || busy[n.project_id]} onclick={() => fix(n)}>{busy[n.project_id] ? 'Working...' : n.state === 'off' ? 'Turn on' : 'Download'}</button>
        </div>
      {/each}
    {/if}
    <div class="row">
      {#if needs?.length && fixable > 1}<button class="btn primary" onclick={all}>Fix all ({fixable})</button>{/if}
      <button class="btn" onclick={onclose}>Close</button>
    </div>
  </div>
</div>

<style>
  .back{display:grid;place-items:center}
  .box{width:min(560px,calc(100vw - 48px));max-height:calc(100vh - 64px);overflow:auto;padding:20px 24px;display:flex;flex-direction:column;gap:12px}
  h2{margin:0;font-size:16px;font-weight:500;line-height:24px}
  .card{padding:12px;border:1px solid var(--line);border-radius:8px;background:var(--bg-raised)}
  .need{display:flex;gap:12px;align-items:center;padding:10px 12px;border:1px solid var(--line);border-radius:8px;background:var(--bg-raised)}
  .info{display:flex;flex-direction:column;flex:1;min-width:0;gap:2px}
  .row{display:flex;gap:8px}
</style>
