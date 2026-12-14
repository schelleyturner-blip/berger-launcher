<script module>
  export const faces = ['happy', 'excited', 'love', 'sleepy', 'surprised', 'thinking', 'wink', 'worried', 'sad', 'angry', 'cool', 'dizzy', 'laugh', 'party', 'passed']
</script>

<script>
  import { prefs } from './store.svelte.js'
  import { seasonNow, hatPieces } from './hats.js'
  // The Berger mascot: the burger itself, with a face on the top bun. Fifteen faces, each with its own small motion.
  // `face` picks one. `size` is the width in pixels. Motion stops when Animations are off or the system asks for less.
  let { face = 'happy', size = 96, label = '', hat = true } = $props()
  // A hat that matches the season, unless hats are turned off. The party face already has its own.
  const hatBits = $derived(hat && prefs.hats && face !== 'party' ? hatPieces(seasonNow()) : [])

  const W = 22
  const C = { o: '#8a5a33', b: '#d9923a', k: '#f6d79a', l: '#6fae3b', y: '#f5c542', r: '#d9482e', q: '#6b3a1e', e: '#2b1d14', m: '#7a2118', t: '#e8736a', p: '#ef9a8a', u: '#8fd0ff', w: '#f4ead8', a: '#e8a33d', g: '#6fae3b', x: '#ef6f8a' }
  const pad = (n, s, p = n) => '.'.repeat(n) + s + '.'.repeat(p)
  const base = [
    pad(6, 'o'.repeat(10)),
    pad(4, 'oo' + 'b'.repeat(10) + 'oo'),
    pad(3, 'o' + 'b'.repeat(14) + 'o'),
    pad(2, 'o' + 'b'.repeat(16) + 'o'),
    pad(2, 'o' + 'b'.repeat(16) + 'o'),
    pad(2, 'o' + 'b'.repeat(16) + 'o'),
    pad(2, 'o' + 'b'.repeat(16) + 'o'),
    pad(1, 'l'.repeat(20)),
    pad(2, 'y'.repeat(18)),
    pad(2, 'o' + 'q'.repeat(16) + 'o'),
    pad(2, 'o' + 'q'.repeat(16) + 'o'),
    pad(2, 'o' + 'r'.repeat(16) + 'o'),
    pad(2, 'o' + 'b'.repeat(16) + 'o'),
    pad(2, 'o' + 'b'.repeat(16) + 'o'),
    pad(3, 'o' + 'b'.repeat(14) + 'o'),
    pad(4, 'o'.repeat(14))
  ].map((r) => [...r])
  for (const [x, y] of [[5, 9], [6, 9], [15, 9], [7, 7]]) base[y][x] = x === 7 ? 'g' : 'y'
  for (const [x, y] of [[5, 2], [10, 2], [16, 2], [8, 1], [12, 1], [4, 5], [17, 5], [5, 6], [16, 6]]) base[y][x] = 'k'

  // Face pieces: [x, y, color]. Eyes sit in their own group so they can blink.
  const sq = (x, y, c = 'e', w = 2, h = 2) => Array.from({ length: w * h }, (_, i) => [x + (i % w), y + Math.floor(i / w), c])
  const eyes2 = (y = 3) => [...sq(7, y), ...sq(13, y)]
  const smile = [[9, 5, 'e'], [12, 5, 'e'], [10, 6, 'e'], [11, 6, 'e']]
  const blush = [[5, 5, 'p'], [16, 5, 'p']]
  const F = {
    happy: { eyes: eyes2(), mouth: smile, extra: blush },
    excited: { eyes: [...sq(7, 3, 'e', 2, 3), ...sq(13, 3, 'e', 2, 3), [7, 3, 'w'], [13, 3, 'w']], mouth: [[9, 5, 'm'], [10, 5, 'm'], [11, 5, 'm'], [12, 5, 'm'], [10, 6, 'm'], [11, 6, 'm'], [9, 5, 'w'], [12, 5, 'w']], extra: [...blush, [4, 2, 'a'], [17, 2, 'a'], [3, 3, 'y'], [18, 3, 'y']] },
    love: { eyes: [], heart: [[6, 3, 'x'], [8, 3, 'x'], [6, 4, 'x'], [7, 4, 'x'], [8, 4, 'x'], [7, 5, 'x'], [13, 3, 'x'], [15, 3, 'x'], [13, 4, 'x'], [14, 4, 'x'], [15, 4, 'x'], [14, 5, 'x']], mouth: [[10, 6, 'e'], [11, 6, 'e']], extra: blush },
    sleepy: { eyes: [], shut: [[7, 4, 'e'], [8, 4, 'e'], [13, 4, 'e'], [14, 4, 'e']], mouth: [[10, 6, 'e'], [11, 6, 'e']], zzz: [[18, 0, 'u'], [19, 0, 'u'], [20, 0, 'u'], [19, 1, 'u'], [18, 2, 'u'], [19, 2, 'u'], [20, 2, 'u']] },
    surprised: { eyes: eyes2(4), mouth: sq(10, 5, 'm', 2, 2), brows: [[7, 2, 'e'], [8, 2, 'e'], [13, 2, 'e'], [14, 2, 'e']], extra: [] },
    thinking: { eyes: [...sq(7, 3), ...sq(13, 3), [8, 3, 'w'], [14, 3, 'w']], mouth: [[10, 6, 'e'], [11, 6, 'e'], [12, 6, 'e']], extra: [[17, 2, 'w'], [18, 1, 'w'], [19, 0, 'w'], [20, 0, 'w']] },
    wink: { eyes: sq(7, 3), shut: [[13, 4, 'e'], [14, 4, 'e'], [15, 3, 'e']], mouth: smile, extra: blush },
    worried: { eyes: [...sq(7, 4), ...sq(13, 4)], brows: [[6, 3, 'e'], [7, 2, 'e'], [8, 2, 'e'], [13, 2, 'e'], [14, 2, 'e'], [15, 3, 'e']], mouth: [[10, 6, 'e'], [11, 6, 'e']], extra: [[17, 3, 'u'], [17, 4, 'u']] },
    sad: { eyes: eyes2(), mouth: [[9, 6, 'e'], [12, 6, 'e'], [10, 5, 'e'], [11, 5, 'e']], extra: [[6, 5, 'u'], [6, 6, 'u'], [15, 5, 'u'], [15, 6, 'u']] },
    angry: { eyes: [...sq(7, 4), ...sq(13, 4)], brows: [[6, 2, 'e'], [7, 3, 'e'], [8, 3, 'e'], [15, 2, 'e'], [14, 3, 'e'], [13, 3, 'e']], mouth: [[9, 6, 'e'], [10, 6, 'e'], [11, 6, 'e'], [12, 6, 'e']], extra: [[18, 0, 'r'], [20, 0, 'r'], [19, 1, 'r'], [18, 2, 'r'], [20, 2, 'r']] },
    cool: { eyes: [], glasses: [...sq(6, 3, 'e', 4, 2), ...sq(12, 3, 'e', 4, 2), [10, 3, 'e'], [11, 3, 'e'], [7, 3, 'w'], [13, 3, 'w']], mouth: [[10, 6, 'e'], [11, 6, 'e'], [12, 5, 'e']], extra: [] },
    dizzy: { eyes: [], cross: [[6, 3, 'e'], [8, 3, 'e'], [7, 4, 'e'], [6, 5, 'e'], [8, 5, 'e'], [13, 3, 'e'], [15, 3, 'e'], [14, 4, 'e'], [13, 5, 'e'], [15, 5, 'e']], mouth: [[9, 6, 'e'], [10, 5, 'e'], [11, 6, 'e'], [12, 5, 'e']], extra: [[3, 1, 'a'], [18, 1, 'a'], [20, 3, 'y']] },
    laugh: { eyes: [], shut: [[6, 4, 'e'], [7, 3, 'e'], [8, 3, 'e'], [9, 4, 'e'], [12, 4, 'e'], [13, 3, 'e'], [14, 3, 'e'], [15, 4, 'e']], mouth: [...sq(8, 5, 'm', 6, 1), ...sq(9, 6, 'm', 4, 1), ...sq(8, 5, 'w', 6, 1).filter((_, i) => i % 6 === 0 || i % 6 === 5)], extra: [[5, 4, 'u'], [16, 4, 'u']] },
    party: { eyes: eyes2(), mouth: [...smile], extra: [[15, 0, 'a'], [14, 1, 'x'], [15, 1, 'a'], [16, 1, 'x'], [13, 2, 'a'], [14, 2, 'x'], [15, 2, 'a'], [16, 2, 'x'], [17, 2, 'a'], [0, 2, 'x'], [1, 5, 'a'], [20, 4, 'g'], [21, 1, 'u'], [0, 9, 'y'], [21, 9, 'x'], [0, 12, 'g'], [21, 13, 'a'], ...blush] },
    passed: { eyes: [], shut: [[6, 4, 'e'], [7, 3, 'e'], [8, 3, 'e'], [9, 4, 'e'], [12, 4, 'e'], [13, 3, 'e'], [14, 3, 'e'], [15, 4, 'e']], mouth: smile, extra: [...blush, [17, 1, 'g'], [18, 2, 'g'], [19, 1, 'g'], [20, 0, 'g']] }
  }
  const f = $derived(F[face] ?? F.happy)
  const body = base.flatMap((r, y) => r.map((ch, x) => (ch === '.' ? null : [x, y, C[ch]])).filter(Boolean))
  const pieces = (a) => (a ?? []).map(([x, y, c]) => [x, y, C[c]])
  const blinks = $derived(['happy', 'excited', 'surprised', 'thinking', 'worried', 'sad', 'angry', 'wink'].includes(face))
</script>

<span class="mascot m-{face}" style="width:{size}px" role={label ? 'img' : undefined} aria-label={label || undefined} aria-hidden={label ? undefined : 'true'}>
  <svg viewBox="0 0 {W} 16" shape-rendering="crispEdges" width={size} height={(size * 16) / W}>
    <g class="all">
      {#each body as [x, y, fill]}<rect {x} {y} width="1" height="1" {fill} />{/each}
      <g class="hat">{#each hatBits as [x, y, fill]}<rect {x} {y} width="1" height="1" {fill} />{/each}</g>
      <g class="eyes" class:blink={blinks}>{#each pieces(f.eyes) as [x, y, fill]}<rect {x} {y} width="1" height="1" {fill} />{/each}</g>
      {#each ['shut', 'heart', 'glasses', 'cross', 'brows', 'mouth'] as part}
        <g class={part}>{#each pieces(f[part]) as [x, y, fill]}<rect {x} {y} width="1" height="1" {fill} />{/each}</g>
      {/each}
      <g class="zzz">{#each pieces(f.zzz) as [x, y, fill]}<rect {x} {y} width="1" height="1" {fill} />{/each}</g>
      <g class="extra">{#each pieces(f.extra) as [x, y, fill]}<rect {x} {y} width="1" height="1" {fill} />{/each}</g>
    </g>
  </svg>
</span>

<style>
  .mascot{display:inline-block;line-height:0;flex-shrink:0}
  svg{display:block;overflow:visible}
  .all,.eyes,.zzz,.extra,.heart{transform-box:fill-box;transform-origin:50% 100%}
  .all{animation:idle 2.6s steps(2,end) infinite}
  .eyes.blink{transform-origin:50% 50%;animation:blink 4.6s infinite}
  @keyframes idle{50%{transform:translateY(-.35px)}}
  @keyframes blink{0%,94%,100%{transform:scaleY(1)}96%,98%{transform:scaleY(.1)}}
  .m-excited .all{animation:hop .7s steps(4,end) infinite}
  @keyframes hop{50%{transform:translateY(-1.5px)}}
  .m-love .heart{transform-origin:50% 50%;animation:beat 1s steps(2,end) infinite}
  @keyframes beat{50%{transform:scale(1.15)}}
  .m-sleepy .all{animation:nod 3.2s steps(4,end) infinite}
  @keyframes nod{50%{transform:rotate(-3deg)}}
  .m-sleepy .zzz{animation:drift 3.2s steps(4,end) infinite}
  @keyframes drift{0%{transform:translate(0,1px);opacity:0}30%,70%{opacity:1}100%{transform:translate(1px,-2px);opacity:0}}
  .m-surprised .all{animation:jump 1.6s steps(4,end) infinite}
  @keyframes jump{0%,60%,100%{transform:translateY(0)}20%{transform:translateY(-2px)}}
  .m-thinking .all{animation:sway 2.4s steps(4,end) infinite}
  @keyframes sway{50%{transform:rotate(3deg)}}
  .m-thinking .extra{animation:pop 2.4s steps(3,end) infinite}
  @keyframes pop{0%{opacity:.2}60%,100%{opacity:1}}
  .m-worried .all{animation:shake .3s steps(2,end) infinite}
  @keyframes shake{50%{transform:translateX(.3px)}}
  .m-sad .all{animation:droop 3s steps(3,end) infinite}
  @keyframes droop{50%{transform:scaleY(.97)}}
  .m-angry .all{animation:rage .25s steps(2,end) infinite}
  @keyframes rage{50%{transform:translateX(-.4px)}}
  .m-cool .all{animation:bob 2.4s steps(3,end) infinite}
  @keyframes bob{50%{transform:translateY(-.6px) rotate(-1deg)}}
  .m-dizzy .all{animation:wobble 1.6s steps(4,end) infinite}
  @keyframes wobble{25%{transform:rotate(4deg)}75%{transform:rotate(-4deg)}}
  .m-laugh .all{animation:jig .4s steps(2,end) infinite}
  @keyframes jig{50%{transform:translateY(-.8px)}}
  .m-party .all{animation:hop .6s steps(3,end) infinite}
  .m-party .extra{animation:pop .6s steps(2,end) infinite}
  .m-passed .all{animation:hop 1.4s steps(3,end) infinite}
  @media (prefers-reduced-motion:reduce){.all,.eyes,.zzz,.extra,.heart{animation:none!important}}
</style>
