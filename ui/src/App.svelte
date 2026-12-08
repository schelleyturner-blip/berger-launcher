<script>
  import Burger from './Burger.svelte'
  import Home from './Home.svelte'
  import Pack from './Pack.svelte'
  import Browse from './Browse.svelte'
  import Upgrade from './Upgrade.svelte'
  import Settings from './Settings.svelte'
  import { call, applyAccent } from './lib.js'
  import { toast, watchInstalls } from './store.svelte.js'

  let screen = $state('home')
  let pack = $state(null)

  const nav = [
    ['home', 'Home', 'M3 11l9-8 9 8v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z'],
    ['browse', 'Browse', 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z'],
    ['upgrade', 'Upgrade Center', 'M12 19V5M5 12l7-7 7 7'],
    ['settings', 'Settings', 'M4 7h9M17 7h3M4 12h3M11 12h9M4 17h11M19 17h1M13 7a2 2 0 1 0 4 0a2 2 0 1 0-4 0M7 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M15 17a2 2 0 1 0 4 0a2 2 0 1 0-4 0']
  ]

  const openPack = (p) => { pack = p; screen = 'pack' }
  const openUpgrade = (p) => { pack = p; screen = 'upgrade' }
  const openBrowse = (p) => { pack = p; screen = 'browse' }

  watchInstalls()
  call('get_settings').then((s) => applyAccent(s.accent)).catch(() => {})
</script>

<div class="shell">
  <nav>
    <div class="brand"><Burger size={22} /><span>BERGER</span></div>
    <div class="links">
      {#each nav as [k, t, d]}
        <button class:on={screen === k || (k === 'home' && screen === 'pack')} disabled={k === 'upgrade' && !pack} onclick={() => (screen = k)}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path {d} /></svg>{t}
        </button>
      {/each}
    </div>
    <div class="user"><div class="avatar"></div><div><div>Not signed in</div><div class="muted" style="font-size:12px">Login arrives with Mojang approval</div></div></div>
  </nav>
  <main>
    {#if screen === 'home'}<Home onopen={openPack} onupgrade={openUpgrade} />
    {:else if screen === 'browse'}{#key pack?.id}<Browse {pack} onhome={() => (screen = 'home')} />{/key}
    {:else if screen === 'settings'}<Settings />
    {:else if pack}
      {#if screen === 'pack'}{#key pack.id}<Pack {pack} onbrowse={openBrowse} />{/key}
      {:else}{#key pack.id}<Upgrade {pack} />{/key}{/if}
    {/if}
  </main>
  {#if toast.text}<div class="toast" class:bad={toast.bad} role="status">{toast.text}</div>{/if}
</div>

<style>
  .shell{display:flex;height:100%}
  nav{width:232px;flex-shrink:0;border-right:1px solid var(--line);background:var(--side);padding:18px 12px;display:flex;flex-direction:column;gap:18px}
  .brand{display:flex;align-items:center;gap:10px;padding:0 6px;font-weight:700;font-size:15px;letter-spacing:.06em}
  .links{display:flex;flex-direction:column;gap:2px}
  .links button{display:flex;align-items:center;gap:10px;width:100%;text-align:left;padding:8px 10px;border:0;border-radius:6px;background:transparent;color:var(--mute)}
  .links button.on{background:#18181a;color:var(--text)}
  .links button:disabled{opacity:.4;cursor:default}
  .user{margin-top:auto;display:flex;align-items:center;gap:10px;padding:12px 6px 0;border-top:1px solid var(--line);font-size:13px}
  .avatar{width:28px;height:28px;border-radius:50%;background:var(--line)}
  main{flex:1;min-width:0;height:100%}
</style>
