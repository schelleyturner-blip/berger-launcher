<script module>
  import { makeSky, seeded, EGG_CHANCE } from './sky.js'
  // Rolled once each time Berger starts, so the sky is new every launch but stays put while you use it.
  // Pegasus is decided here, once, so moving the density sliders can never re-roll him.
  const seed = Math.floor(Math.random() * 2147483646) + 1
  const egg = Math.random() < EGG_CHANCE
</script>

<script>
  import { prefs } from './store.svelte.js'
  const sky = $derived(makeSky(seeded(seed), { stars: prefs.starDensity, consts: prefs.constDensity, egg }))
</script>

<svg class="sky" width="100%" height="100%" aria-hidden="true">
  {#each sky.dust as [x, y, s]}<rect class="dust" x="{x}%" y="{y}%" width={s} height={s} />{/each}
  {#each sky.groups as g}
    <svg x="{g.x}%" y="{g.y}%" width="130" height="110" overflow="visible">
      <g transform="translate({g.cx} {g.cy}) rotate({g.rot}) scale({g.scale * g.flip} {g.scale}) translate({-g.cx} {-g.cy})">
        {#each g.lines as [a, b]}
          <line x1={g.stars[a][0] + 1} y1={g.stars[a][1] + 1} x2={g.stars[b][0] + 1} y2={g.stars[b][1] + 1} />
        {/each}
        {#each g.stars as [x, y, s], i}
          <rect class="star" class:tw={i % 3 === 1} {x} {y} width={s} height={s} style="animation-delay:{(i * 0.7) % 3}s" />
        {/each}
      </g>
    </svg>
  {/each}
</svg>

<style>
  .sky{position:absolute;inset:0;z-index:0;pointer-events:none;color:var(--accent);opacity:.42}
  line{stroke:currentColor;stroke-opacity:.4;stroke-width:1}
  .star{fill:currentColor}
  .dust{fill:currentColor;opacity:.45}
  .tw{animation:twinkle 4s ease-in-out infinite}
  @keyframes twinkle{0%,100%{opacity:1}50%{opacity:.35}}
  :global(:root[data-motion='off']) .tw{animation:none}
  @media (prefers-reduced-motion:reduce){.tw{animation:none}}
</style>
