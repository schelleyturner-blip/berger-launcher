<script>
  import { call } from './lib.js'
  import { notes, dismiss } from './store.svelte.js'
  let { onpack, onsettings } = $props()

  function act(i) {
    notes.open = false
    if (i.kind === 'app') call('open_url', { url: i.url })
    else onpack(i.pack)
  }
</script>

<div class="pop card" role="dialog" aria-label="Notifications">
  <div class="label" style="padding:2px 4px 6px">UPDATES</div>
  {#each notes.items as i (i.key)}
    <div class="it">
      <button class="body" onclick={() => act(i)}>
        <b>{i.title}</b>
        <span class="muted">{i.detail}</span>
        <span class="go">{i.kind === 'app' ? 'See what is new' : 'Open pack'}</span>
      </button>
      <button class="x" aria-label="Dismiss" onclick={() => dismiss(i)}>×</button>
    </div>
  {:else}
    <div class="muted" style="padding:8px 4px">Nothing new. Berger checks when it starts and every few hours.</div>
  {/each}
  <button class="foot" onclick={() => { notes.open = false; onsettings() }}>Notification settings</button>
</div>

<style>
  .pop{position:absolute;left:12px;top:64px;width:320px;z-index:45;padding:10px;background:#131315;box-shadow:0 12px 30px rgba(0,0,0,.5);display:flex;flex-direction:column;gap:4px}
  .it{display:flex;gap:4px;align-items:flex-start;border-top:1px solid var(--line);padding:6px 0}
  .body{flex:1;text-align:left;background:none;border:0;padding:2px 4px;display:flex;flex-direction:column;gap:3px;font-size:13px;color:var(--text)}
  .body .muted{font-size:12px}
  .go{color:var(--accent);font-size:12px}
  .x{background:none;border:0;color:var(--mute);font-size:16px;padding:0 6px}
  .foot{margin-top:4px;background:none;border:0;border-top:1px solid var(--line);padding:8px 4px 2px;text-align:left;color:var(--mute);font-size:12px}
</style>
