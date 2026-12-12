<script>
  // A Minecraft skin as a turnable 3D model, drawn with plain CSS 3D. No libraries.
  // Drag to turn it. The arms and legs swing a little unless the system asks for less motion.
  let { src = '', cape = '', slim = false, s = 6, height = 300, turn = true, swing = true } = $props()

  let th = $state(64)
  let yaw = $state(-30)
  let pitch = $state(-12)
  let t = $state(0)
  let held = false
  let from = [0, 0, 0, 0]
  const reduce = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches

  $effect(() => {
    if (!src) return
    const i = new Image()
    i.onload = () => (th = i.naturalHeight === 32 ? 32 : 64)
    i.src = src
  })
  $effect(() => {
    if (reduce) return
    let raf
    let last = performance.now()
    const tick = (n) => {
      const dt = Math.min(n - last, 60)
      last = n
      t += dt / 1000
      if (!held && turn) yaw += dt * 0.018
      raf = requestAnimationFrame(tick)
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  })

  const old = $derived(th === 32)
  const aw = $derived(slim ? 3 : 4)
  // u,v: where the part starts in the skin file. w,h,d: its size in skin pixels. x,y: where it sits. g: how much it grows (outer layers).
  const parts = $derived([
    { u: 0, v: 0, w: 8, h: 8, d: 8, x: 0, y: -10 },
    { u: 16, v: 16, w: 8, h: 12, d: 4, x: 0, y: 0 },
    { u: 40, v: 16, w: aw, h: 12, d: 4, x: -(4 + aw / 2), y: 0, swing: 1 },
    { u: old ? 40 : 32, v: old ? 16 : 48, w: aw, h: 12, d: 4, x: 4 + aw / 2, y: 0, swing: -1, mirror: old },
    { u: 0, v: 16, w: 4, h: 12, d: 4, x: -2, y: 12, swing: -1 },
    { u: old ? 0 : 16, v: old ? 16 : 48, w: 4, h: 12, d: 4, x: 2, y: 12, swing: 1, mirror: old },
    { u: 32, v: 0, w: 8, h: 8, d: 8, x: 0, y: -10, g: 0.5 },
    ...(old ? [] : [
      { u: 16, v: 32, w: 8, h: 12, d: 4, x: 0, y: 0, g: 0.25 },
      { u: 40, v: 32, w: aw, h: 12, d: 4, x: -(4 + aw / 2), y: 0, g: 0.25, swing: 1 },
      { u: 48, v: 48, w: aw, h: 12, d: 4, x: 4 + aw / 2, y: 0, g: 0.25, swing: -1 },
      { u: 0, v: 32, w: 4, h: 12, d: 4, x: -2, y: 12, g: 0.25, swing: -1 },
      { u: 0, v: 48, w: 4, h: 12, d: 4, x: 2, y: 12, g: 0.25, swing: 1 }
    ]),
    // The cape hangs off the back, drawn from its own 64 by 32 picture.
    ...(cape ? [{ u: 0, v: 0, w: 10, h: 16, d: 1, x: 0, y: 2, cape: true }] : [])
  ])
  const names = ['front', 'back', 'right', 'left', 'top', 'bottom']

  // Where each side of a part is in the skin file: [x, y, width, height].
  function regions(p) {
    const { u, v, w, h, d } = p
    const r = { right: [u, v + d, d, h], front: [u + d, v + d, w, h], left: [u + d + w, v + d, d, h], back: [u + 2 * d + w, v + d, w, h], top: [u + d, v, w, d], bottom: [u + d + w, v, w, d] }
    if (p.mirror) [r.right, r.left] = [r.left, r.right]
    return r
  }
  function face(p, side) {
    const [fu, fv, fw, fh] = regions(p)[side]
    const g = p.g ?? 0
    const W = fw + 2 * g
    const H = fh + 2 * g
    const kx = W / fw
    const ky = H / fh
    const hw = ((p.w + 2 * g) / 2) * s
    const hh = ((p.h + 2 * g) / 2) * s
    const hd = ((p.d + 2 * g) / 2) * s
    const at = {
      front: `translateZ(${hd}px)`,
      back: `rotateY(180deg) translateZ(${hd}px)`,
      right: `rotateY(-90deg) translateZ(${hw}px)`,
      left: `rotateY(90deg) translateZ(${hw}px)`,
      top: `rotateX(90deg) translateZ(${hh}px)`,
      bottom: `rotateX(-90deg) translateZ(${hh}px) scaleY(-1)`
    }[side]
    const [pic, ph] = p.cape ? [cape, 32] : [src, th]
    return `width:${W * s}px;height:${H * s}px;left:${(-W * s) / 2}px;top:${(-H * s) / 2}px;transform:${at}${p.mirror ? ' scaleX(-1)' : ''};background-image:url("${pic}");background-size:${64 * s * kx}px ${ph * s * ky}px;background-position:${-fu * s * kx}px ${-fv * s * ky}px`
  }
  function place(p) {
    if (p.cape) return `transform:translate3d(0,${p.y * s}px,${-2.5 * s}px) rotateX(${-6 - (swing ? Math.sin(t * 1.6) * 2 : 0)}deg) rotateY(180deg);transform-origin:0 ${-8 * s}px 0`
    const a = p.swing && swing ? Math.sin(t * 2.4) * p.swing * 16 : 0
    const pivot = p.swing ? -((p.h / 2 + (p.g ?? 0)) * s) : 0
    return `transform:translate3d(${p.x * s}px,${p.y * s}px,0) rotateX(${a}deg);transform-origin:0 ${pivot}px 0`
  }

  const down = (e) => { held = true; from = [e.clientX, e.clientY, yaw, pitch]; e.currentTarget.setPointerCapture(e.pointerId) }
  const move = (e) => {
    if (!held) return
    yaw = from[2] + (e.clientX - from[0]) * 0.8
    pitch = Math.max(-80, Math.min(80, from[3] - (e.clientY - from[1]) * 0.6))
  }
  const up = () => (held = false)
</script>

<div class="view" style="height:{height}px" role="img" aria-label="3D preview of the skin. Drag to turn it." onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
  <div class="stage" style="transform:translateY({2 * s}px) rotateX({pitch}deg) rotateY({yaw}deg)">
    {#each parts as p}
      <div class="part" style={place(p)}>
        {#each names as n}<i style={face(p, n)}></i>{/each}
      </div>
    {/each}
  </div>
</div>

<style>
  .view{perspective:900px;width:100%;min-width:180px;position:relative;cursor:grab;touch-action:none;user-select:none}
  .view:active{cursor:grabbing}
  .stage{position:absolute;left:50%;top:50%;width:0;height:0;transform-style:preserve-3d}
  .part{position:absolute;left:0;top:0;width:0;height:0;transform-style:preserve-3d}
  i{position:absolute;display:block;backface-visibility:hidden;image-rendering:pixelated;background-repeat:no-repeat}
</style>
