<script>
  import { call, fmtDate, fmtSize } from './lib.js'
  import { say } from './store.svelte.js'
  let { pack, onrestore } = $props()
  let list = $state([])
  let armed = $state('')

  async function load() { list = (await call('list_backups', { id: pack.id }).catch(() => [])) ?? [] }
  load()

  async function now() {
    const b = await call('create_backup', { id: pack.id }).catch((e) => say(String(e), true))
    say(b ? 'Backup saved.' : 'Nothing to back up yet. Add some mods first.')
    load()
  }
  async function restore(b) {
    if (armed !== b.name) { armed = b.name; setTimeout(() => (armed = ''), 3000); return }
    armed = ''
    try { await call('restore_backup', { id: pack.id, name: b.name }); say('Restored. The state before the restore was saved too.'); onrestore?.() } catch (e) { say(String(e), true) }
    load()
  }
  async function del(b) { await call('delete_backup', { id: pack.id, name: b.name }); load() }
</script>

<div style="display:flex;justify-content:space-between;align-items:center">
  <div class="muted" style="font-size:13px;max-width:520px">Berger saves your mods and config before it changes anything. Restore brings them back. Worlds are not included.</div>
  <button class="btn" onclick={now}>Back up now</button>
</div>
{#if list.length === 0}
  <div class="card empty">No backups yet. One is made automatically before your first change.</div>
{:else}
  <div style="display:flex;flex-direction:column;gap:6px">
    {#each list as b (b.name)}
      <div class="card row">
        <div style="flex:1"><div style="text-transform:capitalize">{b.reason}</div><div class="muted" style="font-size:12px">{fmtDate(b.created)}</div></div>
        <span class="muted" style="font-size:12px">{fmtSize(b.size)}</span>
        <button class="btn" class:bad={armed === b.name} onclick={() => restore(b)}>{armed === b.name ? 'Sure?' : 'Restore'}</button>
        <button class="btn" onclick={() => del(b)}>Delete</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .row{display:flex;align-items:center;gap:14px;padding:10px 14px}
  .empty{padding:28px;text-align:center;color:var(--mute)}
  .btn.bad{border-color:var(--bad);color:var(--bad)}
</style>
