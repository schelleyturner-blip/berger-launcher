<script>
  import { presets, renderPreset } from './burgers.js'

  // A row of Berger's own burger pictures to use as a pack's cover.
  let { onpick, busy = false } = $props()
  // Small pictures for the buttons. The cover itself is drawn bigger when one is picked.
  const thumbs = presets.map((p) => ({ p, src: renderPreset(p, 3, 160, 90) }))
</script>

<div class="bg" role="group" aria-label="Burger covers">
  {#each thumbs as t (t.p.id)}
    <button class="th" disabled={busy} title={t.p.name} aria-label="Use the {t.p.name} burger as the cover" onclick={() => onpick(renderPreset(t.p))}>
      <img src={t.src} alt="" width="106" height="60" />
      <span>{t.p.name}</span>
    </button>
  {/each}
</div>

<style>
  .bg{display:flex;flex-wrap:wrap;gap:10px}
  .th{display:flex;flex-direction:column;gap:4px;align-items:center;background:none;border:0;padding:0;color:var(--text-2);font-size:11px}
  .th img{display:block;border-radius:4px;border:1px solid var(--line);image-rendering:pixelated}
  .th:hover:not(:disabled) img{border-color:var(--accent)}
  .th:hover:not(:disabled){color:var(--text-1)}
  .th:disabled{opacity:.5}
</style>
