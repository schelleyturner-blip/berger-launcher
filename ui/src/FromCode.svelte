<script>
  import { call, loaderLabel } from './lib.js'
  import { say } from './store.svelte.js'
  import Toggle from './Toggle.svelte'

  // Paste a friend's pack code. Berger shows what is inside before anything is installed.
  let { onclose, ondone } = $props()
  let code = $state('')
  let look = $state(null)
  let busy = $state(false)
  let accept = $state(false)

  const label = { add: 'Add', update: 'Update', remove: 'Remove', skip: 'Leave' }

  async function peek() {
    busy = true
    look = null
    try {
      look = await call('share_preview', { code })
      accept = !!look.update?.accept
    } catch (e) { say(String(e), true) }
    busy = false
  }
  async function install() {
    busy = true
    try {
      const p = await call('share_install', { code })
      say(`Making ${p.name}. The mods download in the background.`)
      ondone()
    } catch (e) { say(String(e), true) }
    busy = false
  }
  async function allow(v) {
    try { await call('set_accept_updates', { id: look.update.pack, on: v }); accept = v } catch (e) { say(String(e), true) }
  }
  async function apply() {
    busy = true
    try {
      const r = await call('share_apply', { id: look.update.pack, code })
      const bits = [r.added && `${r.added} added`, r.updated && `${r.updated} updated`, r.removed && `${r.removed} removed`, r.skipped && `${r.skipped} left alone`].filter(Boolean)
      say(`${look.update.pack_name} updated${bits.length ? ': ' + bits.join(', ') : ''}. A backup was made first.`)
      if (r.failed.length) say(`Could not install: ${r.failed.join(', ')}.`, true)
      ondone()
    } catch (e) { say(String(e), true) }
    busy = false
  }
  function key(e) { if (e.key === 'Escape') onclose() }
</script>

<svelte:window onkeydown={key} />
<div class="scrim back" role="presentation" onclick={onclose}>
  <div class="modal box" role="dialog" aria-modal="true" aria-labelledby="fc-t" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <h2 id="fc-t">Add a pack from a code</h2>
    <div class="muted">Paste the code your friend sent you. Berger shows what is inside first. Nothing is installed until you say so.</div>
    <textarea class="in code" rows="3" placeholder="BERGER1:..." bind:value={code} oninput={() => (look = null)} aria-label="Pack code"></textarea>
    {#if !look}
      <div class="row"><button class="btn primary" disabled={busy || !code.trim()} onclick={peek}>{busy ? 'Looking' : 'Look inside'}</button><button class="btn" onclick={onclose}>Cancel</button></div>
    {:else}
      <div class="card info">
        <div style="font-weight:500">{look.name}</div>
        <div class="muted">{loaderLabel[look.loader] ?? look.loader} {look.mc_version} · {look.mods.length} mods and packs</div>
        {#if look.mods.length}<div class="list">{look.mods.map((m) => m.title).join(', ')}</div>{/if}
        {#if look.missing}<div class="warn">{look.missing} could not be found on Modrinth and will be skipped.</div>{/if}
        {#if look.others.length}<div class="warn">Ask your friend for these files, they are not on Modrinth: {look.others.join(', ')}.</div>{/if}
      </div>

      {#if look.update}
        <div class="card info">
          <div style="font-weight:500">This is a newer version of your pack {look.update.pack_name}</div>
          {#if look.update.changes.length}
            <div class="chg">
              {#each look.update.changes as c}
                <div><span class="k {c.kind}">{label[c.kind]}</span> {c.title}{c.from && c.to && c.from !== c.to ? ` ${c.from} to ${c.to}` : ''}{c.why ? `. ${c.why}` : ''}</div>
              {/each}
            </div>
          {:else}<div class="muted">Nothing in your pack would change.</div>{/if}
          <div class="field2">
            <div><div style="font-weight:500">Accept updates for this pack</div><div class="muted">Updates only apply when you allow them. Berger makes a backup first.</div></div>
            <Toggle on={accept} label="Accept updates for this pack" onchange={allow} />
          </div>
        </div>
        <div class="row"><button class="btn primary" disabled={busy || !accept} onclick={apply}>Apply update</button><button class="btn" onclick={onclose}>Cancel</button></div>
      {:else}
        <div class="row"><button class="btn primary" disabled={busy || !look.mods.length} onclick={install}>Make this pack</button><button class="btn" onclick={onclose}>Cancel</button></div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .back{display:grid;place-items:center}
  .box{width:min(560px,calc(100vw - 48px));max-height:calc(100vh - 64px);overflow-y:auto;padding:20px 24px;display:flex;flex-direction:column;gap:12px}
  h2{margin:0;font-size:16px;font-weight:500;line-height:24px}
  .code{font-family:var(--font-mono);font-size:12px;resize:vertical;width:100%}
  .row{display:flex;gap:8px}
  .info{padding:12px 14px;display:flex;flex-direction:column;gap:6px}
  .list{font-size:12px;color:var(--text-2);max-height:84px;overflow-y:auto}
  .warn{font-size:12px;color:var(--text-2)}
  .chg{display:flex;flex-direction:column;gap:2px;font-size:12px;max-height:160px;overflow-y:auto}
  .k{display:inline-block;min-width:52px;color:var(--mute)}
  .field2{display:flex;justify-content:space-between;align-items:center;gap:12px;border-top:1px solid var(--line);padding-top:8px;margin-top:4px}
</style>
