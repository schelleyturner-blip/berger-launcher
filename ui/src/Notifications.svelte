<script>
  import { notes, dismiss, ui } from './store.svelte.js'
  let { onpack, onsettings, onaccount } = $props()

  function act(i) {
    notes.open = false
    if (i.kind === 'app') ui.appUpdate = true
    else if (i.kind === 'signin') onaccount()
    else onpack(i.pack)
  }
</script>

<div class="pop card" role="dialog" aria-label="Notifications">
  <div class="kicker" style="padding:2px 4px 6px">Updates</div>
  {#each notes.items as i (i.key)}
    <div class="it">
      <button class="body" onclick={() => act(i)}>
        <b>{i.title}</b>
        <span class="muted">{i.detail}</span>
        <span class="go">{i.kind === 'app' ? 'Update now' : i.kind === 'signin' ? 'Sign in again' : 'Open pack'}</span>
      </button>
      <button class="x" aria-label="Dismiss" onclick={() => dismiss(i)}>×</button>
    </div>
  {:else}
    <div class="muted" style="padding:8px 4px">Nothing new. Berger checks when it starts and every few hours.</div>
  {/each}
  <button class="foot" onclick={() => { notes.open = false; onsettings() }}>Notification settings</button>
</div>

<style>
  .pop{position:absolute;left:56px;bottom:12px;width:320px;z-index:45;padding:10px;background:var(--bg-overlay);border-color:var(--line-strong);display:flex;flex-direction:column;gap:4px}
  .it{display:flex;gap:4px;align-items:flex-start;border-top:1px solid var(--line);padding:6px 0}
  .body{flex:1;text-align:left;background:none;border:0;padding:2px 4px;display:flex;flex-direction:column;gap:3px;font-size:13px;color:var(--text-1)}
  .body .muted{font-size:12px}
  .go{color:var(--text-1);text-decoration:underline;font-size:12px}
  .x{background:none;border:0;color:var(--mute);font-size:16px;padding:0 6px}
  .foot{margin-top:4px;background:none;border:0;border-top:1px solid var(--line);padding:8px 4px 2px;text-align:left;color:var(--mute);font-size:12px}
</style>
