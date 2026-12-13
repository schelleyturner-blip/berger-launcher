<script>
  // A Minecraft skin as a turnable 3D model, drawn on a canvas by Berger's own little renderer.
  // It used to be CSS 3D, but some Linux web engines sort overlapping CSS 3D layers wrongly and scramble the textures.
  // Every texel (one pixel of the skin) is drawn as its own tiny square, far ones first, so the result looks the same everywhere.
  // Drag to turn it. The arms and legs swing a little unless the system asks for less motion.
  import { modelTexels, rasterize } from './skin3d.js'

  let { src = '', cape = '', slim = false, s = 6, height = 300, turn = true, swing = true } = $props()

  let yaw = $state(-30)
  let pitch = $state(-12)
  let t = $state(0)
  let width = $state(240)
  let canvas
  let buf = null
  let held = false
  let from = [0, 0, 0, 0]
  let skin = null // { data, w, h } once the picture is read
  let capePic = null
  let tick_ = 0
  const reduce = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches

  // Reads a picture into plain pixel numbers.
  function read(url, done) {
    if (!url) return done(null)
    const i = new Image()
    i.onload = () => {
      try {
        const c = document.createElement('canvas')
        c.width = i.naturalWidth
        c.height = i.naturalHeight
        const g = c.getContext('2d', { willReadFrequently: true })
        g.drawImage(i, 0, 0)
        done({ data: g.getImageData(0, 0, c.width, c.height).data, w: c.width, h: c.height })
      } catch { done(null) }
    }
    i.onerror = () => done(null)
    i.src = url
  }
  $effect(() => { const u = src; read(u, (p) => { skin = p; draw() }) })
  $effect(() => { const u = cape; read(u, (p) => { capePic = p; draw() }) })

  $effect(() => {
    if (reduce) return
    let raf
    let last = performance.now()
    const tick = (n) => {
      const dt = Math.min(n - last, 60)
      last = n
      t += dt / 1000
      if (!held && turn) yaw += dt * 0.018
      draw()
      raf = requestAnimationFrame(tick)
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  })
  // With reduced motion there is no loop, so draw when anything it shows changes.
  $effect(() => { yaw; pitch; slim; width; height; s; swing; draw() })

  function draw() {
    if (!canvas || !skin) return
    const dpr = Math.min(2, (typeof devicePixelRatio === 'number' && devicePixelRatio) || 1)
    const W = Math.max(1, Math.round(width * dpr))
    const H = Math.max(1, Math.round(height * dpr))
    if (canvas.width !== W || canvas.height !== H) { canvas.width = W; canvas.height = H }
    const g = canvas.getContext('2d')
    g.setTransform(1, 0, 0, 1, 0, 0)
    g.clearRect(0, 0, W, H)
    // Draw big, then shrink, so the edges come out smooth. Sharp screens already have enough pixels.
    const ss = dpr >= 2 ? 1 : 2
    const BW = W * ss
    const BH = H * ss
    const quads = modelTexels({ skin, cape: capePic, slim, s, yaw, pitch, t: swing ? t : 0, swing })
    const px = rasterize(quads, BW, BH, dpr * ss)
    if (!buf || buf.width !== BW || buf.height !== BH) { buf = document.createElement('canvas'); buf.width = BW; buf.height = BH }
    buf.getContext('2d').putImageData(new ImageData(px, BW, BH), 0, 0)
    g.imageSmoothingEnabled = true
    g.drawImage(buf, 0, 0, BW, BH, 0, 0, W, H)
  }

  const down = (e) => { held = true; from = [e.clientX, e.clientY, yaw, pitch]; e.currentTarget.setPointerCapture(e.pointerId) }
  const move = (e) => {
    if (!held) return
    yaw = from[2] + (e.clientX - from[0]) * 0.8
    pitch = Math.max(-80, Math.min(80, from[3] - (e.clientY - from[1]) * 0.6))
  }
  const up = () => (held = false)
</script>

<div class="view" style="height:{height}px" bind:clientWidth={width} role="img" aria-label="3D preview of the skin. Drag to turn it." onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
  <canvas bind:this={canvas} style="width:{width}px;height:{height}px"></canvas>
</div>

<style>
  .view{width:100%;min-width:180px;position:relative;cursor:grab;touch-action:none;user-select:none}
  .view:active{cursor:grabbing}
  canvas{display:block}
</style>
