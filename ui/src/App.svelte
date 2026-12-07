<script>
  import Burger from './Burger.svelte'
  import Home from './Home.svelte'
  import Browse from './Browse.svelte'
  import Upgrade from './Upgrade.svelte'

  let screen = $state('home')
  let pack = $state(null)
  const nav = [['home', 'Home', 'M3 11l9-8 9 8v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z'], ['browse', 'Browse', 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z']]

  function openUpgrade(p) { pack = p; screen = 'upgrade' }
  const accent = $state('#5eead4')
  $effect(() => document.documentElement.style.setProperty('--accent', accent))
</script>

<div class="shell">
  <nav>
    <div class="brand"><Burger size={22} /><span>BERGER</span></div>
    <div class="links">
      {#each nav as [k, t, d]}
        <button class:on={screen === k} onclick={() => (screen = k)}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" aria-hidden="true"><path {d} /></svg>{t}
        </button>
      {/each}
      <button class:on={screen === 'upgrade'} disabled={!pack} onclick={() => (screen = 'upgrade')}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 19V5M5 12l7-7 7 7" /></svg>Upgrade Center
      </button>
    </div>
    <div class="user"><div class="avatar"></div><div><div>Not signed in</div><div class="muted" style="font-size:12px">Login arrives with Mojang approval</div></div></div>
  </nav>
  <main>
    {#if screen === 'home'}<Home onupgrade={openUpgrade} />
    {:else if screen === 'browse'}<Browse />
    {:else if pack}{#key pack.id}<Upgrade {pack} />{/key}{/if}
  </main>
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
