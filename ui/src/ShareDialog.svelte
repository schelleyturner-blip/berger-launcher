<script>
  import { call } from './lib.js'
  import { say } from './store.svelte.js'
  import Toggle from './Toggle.svelte'

  // Make a code for a pack. A code is plain text, so it goes through any chat. Berger has no server in the middle.
  let { pack, onclose } = $props()
  let updates = $state(!!pack.share_out)
  let code = $state('')
  let busy = $state(false)

  async function make() {
    busy = true
    try { code = await call('share_export', { id: pack.id, updates }) } catch (e) { say(String(e), true) }
    busy = false
  }
  async function copy() {
    try { await navigator.clipboard.writeText(code); say('Code copied.') } catch { say('Could not copy. Select the code and copy it by hand.', true) }
  }
  function key(e) { if (e.key === 'Escape') onclose() }
</script>

<svelte:window onkeydown={key} />
<div class="scrim back" role="presentation" onclick={onclose}>
  <div class="modal box" role="dialog" aria-modal="true" aria-labelledby="sd-t" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <h2 id="sd-t">Share {pack.name}</h2>
    <div class="muted">Berger makes a line of text with every mod, pack and shader that came from Modrinth. Send it to a friend in any chat. Your worlds, files and accounts never go in it.</div>
    <div class="field2">
      <div><div style="font-weight:500">Let friends take later updates</div><div class="muted">Off: the code is a one time copy. On: new codes from this pack carry the same share number, and a friend who also turns on updates can apply the changes.</div></div>
      <Toggle on={updates} label="Let friends take later updates" onchange={(v) => { updates = v; code = '' }} />
    </div>
    {#if code}
      <textarea class="in code" rows="4" readonly value={code} onfocus={(e) => e.currentTarget.select()} aria-label="Pack code"></textarea>
      <div class="row"><button class="btn primary" onclick={copy}>Copy code</button><button class="btn" onclick={onclose}>Done</button></div>
    {:else}
      <div class="row"><button class="btn primary" disabled={busy} onclick={make}>Make code</button><button class="btn" onclick={onclose}>Cancel</button></div>
    {/if}
  </div>
</div>

<style>
  .back{display:grid;place-items:center}
  .box{width:min(540px,calc(100vw - 48px));padding:20px 24px;display:flex;flex-direction:column;gap:12px}
  h2{margin:0;font-size:16px;font-weight:500;line-height:24px}
  .code{font-family:var(--font-mono);font-size:12px;width:100%;resize:none}
  .row{display:flex;gap:8px}
  .field2{display:flex;justify-content:space-between;align-items:center;gap:16px}
</style>
