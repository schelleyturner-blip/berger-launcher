// The math behind the 3D skin preview. No drawing happens here, so it can be tested in plain Node.
// Model units are skin pixels times `s`. x goes right, y goes down, z comes toward the viewer.

export const PERSPECTIVE = 900
const SIDES = ['front', 'back', 'right', 'left', 'top', 'bottom']

// The body parts. u,v: where the part starts in the skin file. w,h,d: its size in skin pixels.
// x,y: where it sits. g: how much it grows (outer layers).
export function partsFor({ slim, old, cape }) {
  const aw = slim ? 3 : 4
  return [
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
    ...(cape ? [{ u: 0, v: 0, w: 10, h: 16, d: 1, x: 0, y: 2, cape: true }] : [])
  ]
}

// Where each side of a part is in the skin file: [x, y, width, height].
export function regions(p) {
  const { u, v, w, h, d } = p
  const r = { right: [u, v + d, d, h], front: [u + d, v + d, w, h], left: [u + d + w, v + d, d, h], back: [u + 2 * d + w, v + d, w, h], top: [u + d, v, w, d], bottom: [u + d + w, v, w, d] }
  if (p.mirror) [r.right, r.left] = [r.left, r.right]
  return r
}

// A point on one side of a box, given how far across (a) and down (b) it is, each from 0 to 1.
// HW, HH, HD are half the width, height and depth.
export function onSide(side, a, b, HW, HH, HD) {
  switch (side) {
    case 'front': return [-HW + a * 2 * HW, -HH + b * 2 * HH, HD]
    case 'back': return [HW - a * 2 * HW, -HH + b * 2 * HH, -HD]
    case 'right': return [-HW, -HH + b * 2 * HH, -HD + a * 2 * HD]
    case 'left': return [HW, -HH + b * 2 * HH, HD - a * 2 * HD]
    case 'top': return [-HW + a * 2 * HW, -HH, -HD + b * 2 * HD]
    default: return [-HW + a * 2 * HW, HH, -HD + b * 2 * HD] // bottom
  }
}
const NORMAL = { front: [0, 0, 1], back: [0, 0, -1], right: [-1, 0, 0], left: [1, 0, 0], top: [0, -1, 0], bottom: [0, 1, 0] }

const rotX = (p, a) => { const c = Math.cos(a), n = Math.sin(a); return [p[0], p[1] * c - p[2] * n, p[1] * n + p[2] * c] }
const rotY = (p, a) => { const c = Math.cos(a), n = Math.sin(a); return [p[0] * c + p[2] * n, p[1], -p[0] * n + p[2] * c] }
const rad = (d) => (d * Math.PI) / 180

// Every visible texel as a screen space quad, far ones first, ready to draw in order.
// Returns [{ p: [x0,y0,...x3,y3], r, g, b, a, z }]
export function modelTexels({ skin, cape, slim, s, yaw, pitch, t, swing }) {
  const old = skin.h === 32
  const parts = partsFor({ slim, old, cape: !!cape })
  const out = []
  const yawR = rad(yaw)
  const pitchR = rad(pitch)
  for (const p of parts) {
    const g = p.g ?? 0
    const HW = ((p.w + 2 * g) / 2) * s
    const HH = ((p.h + 2 * g) / 2) * s
    const HD = ((p.d + 2 * g) / 2) * s
    const pic = p.cape ? cape : skin
    if (!pic) continue
    const pH = p.cape ? 32 : old ? 32 : 64
    const scaleY = pic.h / pH // a bigger skin, like 128 pixels, still reads the same
    const scaleX = pic.w / 64
    // The part's own movement: swing for limbs, sway for the cape.
    let place
    if (p.cape) {
      const ang = rad(-6 - (swing ? Math.sin(t * 1.6) * 2 : 0))
      const origin = [0, -8 * s, 0]
      place = (q) => {
        q = rotY(q, Math.PI)
        const r = rotX([q[0] - origin[0], q[1] - origin[1], q[2] - origin[2]], ang)
        return [r[0] + origin[0], r[1] + origin[1] + p.y * s, r[2] + origin[2] - 2.5 * s]
      }
    } else {
      const a = p.swing && swing ? rad(Math.sin(t * 2.4) * p.swing * 16) : 0
      const pivot = p.swing ? -((p.h / 2 + g) * s) : 0
      place = (q) => {
        const r = rotX([q[0], q[1] - pivot, q[2]], a)
        return [r[0] + p.x * s, r[1] + pivot + p.y * s, r[2]]
      }
    }
    const view = (q) => {
      const w = place(q)
      const r = rotX(rotY(w, yawR), pitchR)
      return [r[0], r[1] + 2 * s, r[2]]
    }
    const reg = regions(p)
    for (const side of SIDES) {
      // Skip sides that face away, the way a solid box hides its back.
      const mid = onSide(side, 0.5, 0.5, HW, HH, HD)
      const n = NORMAL[side]
      const fc = view(mid)
      const fn = view([mid[0] + n[0] * 100, mid[1] + n[1] * 100, mid[2] + n[2] * 100])
      // The camera sits PERSPECTIVE away on the z axis. A side faces us when its normal points toward the camera.
      const toCam = [-fc[0], -fc[1], PERSPECTIVE - fc[2]]
      if ((fn[0] - fc[0]) * toCam[0] + (fn[1] - fc[1]) * toCam[1] + (fn[2] - fc[2]) * toCam[2] <= 0) continue
      const [fu, fv, fw, fh] = reg[side]
      for (let j = 0; j < fh; j++) {
        for (let i = 0; i < fw; i++) {
          // The texel's color, read from the skin file.
          const px = Math.min(pic.w - 1, Math.floor((fu + i) * scaleX))
          const py = Math.min(pic.h - 1, Math.floor((fv + j) * scaleY))
          const o = (py * pic.w + px) * 4
          const al = pic.data[o + 3]
          if (al === 0) continue
          const flip = p.mirror ? (k) => fw - k : (k) => k
          const a0 = flip(i) / fw, a1 = flip(i + 1) / fw
          const b0 = j / fh, b1 = (j + 1) / fh
          const pts = [[a0, b0], [a1, b0], [a1, b1], [a0, b1]].map(([a, b]) => view(onSide(side, a, b, HW, HH, HD)))
          const flat = []
          const iw = []
          let z = 0
          for (const q of pts) {
            const k = PERSPECTIVE / (PERSPECTIVE - q[2])
            flat.push(q[0] * k, q[1] * k)
            iw.push(1 / (PERSPECTIVE - q[2]))
            z += q[2]
          }
          out.push({ p: flat, iw, r: pic.data[o], g: pic.data[o + 1], b: pic.data[o + 2], a: al, z: z / 4 })
        }
      }
    }
  }
  out.sort((x, y) => x.z - y.z)
  return out
}

// Draws the texels into a pixel buffer with a depth test, so whatever is nearer always covers what is behind it.
// That is what makes arms, outer layers and the cape stack correctly from any angle.
// `scale` turns model units into buffer pixels. The model's middle sits at the middle of the buffer.
// Solid texels go first. See-through ones are blended on top, far to near, and do not block anything.
export function rasterize(quads, W, H, scale) {
  const px = new Uint8ClampedArray(W * H * 4)
  const depth = new Float32Array(W * H) // 1 / distance from the camera, so bigger is nearer
  const cx = W / 2
  const cy = H / 2
  const tri = (q, a, b, c, blend, strict) => {
    const p = q.p
    const x0 = p[a * 2] * scale + cx, y0 = p[a * 2 + 1] * scale + cy
    const x1 = p[b * 2] * scale + cx, y1 = p[b * 2 + 1] * scale + cy
    const x2 = p[c * 2] * scale + cx, y2 = p[c * 2 + 1] * scale + cy
    const area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0)
    if (Math.abs(area) < 1e-9) return
    const minX = Math.max(0, Math.floor(Math.min(x0, x1, x2)))
    const maxX = Math.min(W - 1, Math.ceil(Math.max(x0, x1, x2)))
    const minY = Math.max(0, Math.floor(Math.min(y0, y1, y2)))
    const maxY = Math.min(H - 1, Math.ceil(Math.max(y0, y1, y2)))
    const i0 = q.iw[a], i1 = q.iw[b], i2 = q.iw[c]
    const sg = area > 0 ? 1 : -1
    const al = q.a / 255
    for (let y = minY; y <= maxY; y++) {
      for (let x = minX; x <= maxX; x++) {
        const X = x + 0.5, Y = y + 0.5
        const w0 = sg * ((x1 - X) * (y2 - Y) - (x2 - X) * (y1 - Y))
        const w1 = sg * ((x2 - X) * (y0 - Y) - (x0 - X) * (y2 - Y))
        const w2 = sg * ((x0 - X) * (y1 - Y) - (x1 - X) * (y0 - Y))
        if (strict ? w0 <= 0 || w1 <= 0 || w2 <= 0 : w0 < 0 || w1 < 0 || w2 < 0) continue
        const k = (w0 * i0 + w1 * i1 + w2 * i2) / (w0 + w1 + w2)
        const at = y * W + x
        if (k <= depth[at]) continue
        const o = at * 4
        if (!blend) {
          depth[at] = k
          px[o] = q.r; px[o + 1] = q.g; px[o + 2] = q.b; px[o + 3] = 255
        } else {
          const da = px[o + 3] / 255
          const oa = al + da * (1 - al)
          px[o] = (q.r * al + px[o] * da * (1 - al)) / oa
          px[o + 1] = (q.g * al + px[o + 1] * da * (1 - al)) / oa
          px[o + 2] = (q.b * al + px[o + 2] * da * (1 - al)) / oa
          px[o + 3] = oa * 255
        }
      }
    }
  }
  for (const q of quads) if (q.a === 255) { tri(q, 0, 1, 2, false, false); tri(q, 0, 2, 3, false, false) }
  for (const q of quads) if (q.a !== 255) { tri(q, 0, 1, 2, true, false); tri(q, 0, 2, 3, true, true) }
  return px
}
