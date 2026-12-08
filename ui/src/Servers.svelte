<script>
  // The servers saved in the game's own list. Play opens the pack and joins that server.
  let { servers, hint, onplay } = $props()
</script>

<div class="label" style="margin-top:8px">SERVERS</div>
{#if servers.length === 0}
  <div class="card empty">No saved servers. Add one in the game's Multiplayer screen and it shows up here.</div>
{:else}
  <div class="list">
    {#each servers as s (s.address + s.name)}
      <div class="card row">
        <div class="who"><b>{s.name}</b><span class="muted mono small">{s.address}</span></div>
        <button class="btn" disabled={!!hint} title={hint} aria-label="Join {s.name}" onclick={() => onplay(s.address)}>Join</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .list{display:flex;flex-direction:column;gap:6px}
  .row{display:flex;align-items:center;gap:12px;padding:9px 14px;background:var(--card)}
  .who{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .small{font-size:12px}
  .empty{padding:20px;text-align:center;color:var(--mute);font-size:13px}
</style>
