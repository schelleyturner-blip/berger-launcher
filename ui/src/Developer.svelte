<script>
  import { setBar } from './store.svelte.js'
  import { prefs } from './store.svelte.js'
  import ServerBuilder from './ServerBuilder.svelte'

  // The developer tab. Each tool shows only when its own switch is on in Settings.
  let { packs } = $props()
  $effect(() => { setBar('developer', {}) })
  const any = $derived(prefs.dev_server)
</script>

<section class="page">
  <h1>Developer</h1>
  <div class="muted">Tools for people who run servers or want to see how things work. Turn each one on or off in Settings, under Developer.</div>
  {#if prefs.dev_server}<ServerBuilder {packs} />{/if}
  {#if !any}<div class="card empty"><div style="font-weight:500">No tools are turned on</div><div class="muted">Open Settings, then Developer, and switch on the ones you want.</div></div>{/if}
</section>

<style>
  .empty{padding:16px 20px;display:flex;flex-direction:column;gap:4px}
</style>
