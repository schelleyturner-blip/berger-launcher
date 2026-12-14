<script>
  import { call } from './lib.js'

  // The servers saved in the game's own list. Each shows whether it is up and how many are on. Join opens the pack and joins that server.
  let { servers, hint, onplay } = $props()
  let status = $state({}) // address to the answer, or null when pinging is turned off
  let checking = $state(false)

  async function check() {
    checking = true
    await Promise.all(servers.map(async (s) => { status[s.address] = (await call('server_status', { address: s.address }).catch(() => null)) ?? null }))
    checking = false
  }
  // Ask once when the list appears, and again if the list changes.
  $effect(() => { if (servers.length) check() })
</script>

<div class="head">
  <div class="label">SERVERS</div>
  {#if servers.length}<button class="btn small" disabled={checking} aria-label="Check the servers again" onclick={check}>{checking ? 'Checking...' : 'Check again'}</button>{/if}
</div>
{#if servers.length === 0}
  <div class="card empty">No saved servers. Add one in the game's Multiplayer screen and it shows up here.</div>
{:else}
  <div class="list">
    {#each servers as s (s.address + s.name)}
      {@const st = status[s.address]}
      <div class="card row">
        <div class="who">
          <b>{s.name}</b>
          <span class="muted mono sm">{s.address}</span>
          {#if st?.online && st.motd}<span class="muted sm motd" title={st.motd}>{st.motd}</span>{/if}
        </div>
        {#if st}
          <span class="chip" class:down={!st.online} title={st.online ? `${st.version}, answered in ${st.ms} ms` : `Not answering: ${st.why}`}>
            <i class="dot"></i>{st.online ? `${st.players} / ${st.max}` : 'Offline'}
          </span>
          {#if st.online}<span class="muted sm tnum ms">{st.ms} ms</span>{/if}
        {:else if checking}<span class="muted sm">Checking...</span>{/if}
        <button class="btn" disabled={!!hint} title={hint} aria-label="Join {s.name}" onclick={() => onplay(s.address)}>Join</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .head{display:flex;align-items:center;justify-content:space-between;margin-top:8px}
  .small{padding:2px 10px;font-size:12px}
  .list{display:flex;flex-direction:column;gap:6px}
  .row{display:flex;align-items:center;gap:12px;padding:9px 14px;background:var(--card)}
  .who{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .sm{font-size:12px}
  .motd{overflow:hidden;text-overflow:ellipsis}
  .ms{width:48px;text-align:right}
  .chip{display:inline-flex;align-items:center;gap:6px;font-size:12px;padding:2px 9px;border-radius:999px;background:var(--bg-base);border:1px solid var(--line-faint);white-space:nowrap}
  .dot{display:inline-block;width:7px;height:7px;border-radius:50%;background:#4ec36b}
  .chip.down .dot{background:#e0564a}
  .empty{padding:20px;text-align:center;color:var(--mute);font-size:13px}
</style>
