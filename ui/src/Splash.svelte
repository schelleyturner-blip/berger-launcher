<script>
  // A short welcome when Berger opens. The window is see-through while it plays, so only the burger and the name show,
  // floating over whatever is behind Berger. Then the app fades in.
  import { onMount } from 'svelte'
  import Burger from './Burger.svelte'
  let { ondone } = $props()
  let leaving = $state(false)
  const root = typeof document !== 'undefined' ? document.documentElement : null
  root?.classList.add('splashing')
  onMount(() => {
    const a = setTimeout(() => { leaving = true; root?.classList.replace('splashing', 'splash-leaving') }, 1500)
    const b = setTimeout(() => ondone(), 1850)
    return () => { clearTimeout(a); clearTimeout(b); root?.classList.remove('splashing', 'splash-leaving') }
  })
</script>

<div class="splash" class:leaving data-tauri-drag-region role="presentation">
  <div class="burger"><Burger size={112} /></div>
  <div class="name">Berger Launcher</div>
</div>

<style>
  .splash{position:fixed;inset:0;z-index:300;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:20px;background:transparent;transition:opacity 320ms var(--ease)}
  .splash.leaving{opacity:0;pointer-events:none}
  .burger{animation:drop 560ms steps(7,end) both;image-rendering:pixelated;filter:drop-shadow(0 4px 10px rgb(0 0 0 / .35))}
  .burger :global(svg){display:block}
  /* White with a soft shadow, so it reads over a light or a dark desktop. */
  .name{font:500 24px/30px var(--font-ui);letter-spacing:-.01em;color:#fff;text-shadow:0 1px 2px rgb(0 0 0 / .7),0 0 14px rgb(0 0 0 / .45);animation:fade 520ms var(--ease) 520ms both}
  @keyframes drop{0%{opacity:0;transform:translateY(-36px)}30%{opacity:1}70%{transform:translateY(0)}85%{transform:translateY(-6px)}100%{transform:translateY(0)}}
</style>
