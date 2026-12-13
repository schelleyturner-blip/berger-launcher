import assert from 'node:assert/strict'
import { modelTexels, partsFor, regions, onSide } from './skin3d.js'

// A made up 64 by 64 skin where every texel is opaque and its color says where it came from.
const mk = (h) => {
  const data = new Uint8ClampedArray(64 * h * 4)
  for (let y = 0; y < h; y++) for (let x = 0; x < 64; x++) { const o = (y * 64 + x) * 4; data[o] = x * 4; data[o + 1] = y * 4; data[o + 2] = 9; data[o + 3] = 255 }
  return { data, w: 64, h }
}
const base = { slim: false, s: 6, yaw: 0, pitch: 0, t: 0, swing: false }

// Looking straight at the front: the face of the head shows, the back of it does not.
const q = modelTexels({ skin: mk(64), cape: null, ...base })
assert.ok(q.length > 600 && q.length < 6000, 'a sensible number of texels: ' + q.length)
for (const a of q) assert.ok(a.p.length === 8 && a.p.every(Number.isFinite))
// Far first: z never goes down.
for (let i = 1; i < q.length; i++) assert.ok(q[i - 1].z <= q[i].z)
// The head front (skin x 8..15, y 8..15) is there, the head back (x 24..31) is not, from the front.
const colors = new Set(q.map((a) => `${a.r / 4},${a.g / 4}`))
assert.ok(colors.has('8,8') && colors.has('15,15'), 'head front shows')
assert.ok(!colors.has('24,8'), 'head back hidden')
// Turned around, the back shows instead.
const back = new Set(modelTexels({ skin: mk(64), cape: null, ...base, yaw: 180 }).map((a) => `${a.r / 4},${a.g / 4}`))
assert.ok(back.has('24,8') && !back.has('8,8'))
// Clear texels are skipped.
const clear = mk(64)
for (let i = 3; i < clear.data.length; i += 4) clear.data[i] = 0
assert.equal(modelTexels({ skin: clear, cape: null, ...base }).length, 0)
// The old 32 pixel format still works, and mirrors the left limbs.
assert.ok(modelTexels({ skin: mk(32), cape: null, ...base }).length > 400)
assert.equal(partsFor({ slim: true, old: false, cape: false })[2].w, 3)
// A cape adds texels, and a swing moves things.
assert.ok(modelTexels({ skin: mk(64), cape: mk(32), ...base, yaw: 180 }).length > q.length * 0.4)
const sw = modelTexels({ skin: mk(64), cape: null, ...base, swing: true, t: 0.4 })
assert.notDeepEqual(sw.map((a) => a.p[0]).slice(0, 50), q.map((a) => a.p[0]).slice(0, 50))
// Faces line up: the right edge of the front meets the left edge of the left side.
const W = 4 * 6, H = 6 * 6, D = 2 * 6
assert.deepEqual(onSide('front', 1, 0, W, H, D), onSide('left', 0, 0, W, H, D))
assert.deepEqual(onSide('front', 0, 1, W, H, D), onSide('right', 1, 1, W, H, D))
assert.deepEqual(onSide('front', 0, 0, W, H, D), onSide('top', 0, 1, W, H, D))
assert.deepEqual(regions({ u: 0, v: 0, w: 8, h: 8, d: 8 }).front, [8, 8, 8, 8])
console.log('skin3d ok')

// Outer layers always cover the inner layers, from any angle. Inner texels are red, outer ones blue.
import { rasterize } from './skin3d.js'
{
  const skin = mk(64)
  for (let i = 0; i < skin.data.length; i += 4) { skin.data[i] = 0; skin.data[i + 1] = 0; skin.data[i + 2] = 0; skin.data[i + 3] = 0 }
  const paint = (p, r, b) => {
    for (const [fu, fv, fw, fh] of Object.values(regions(p))) for (let y = fv; y < fv + fh; y++) for (let x = fu; x < fu + fw; x++) { const o = (y * 64 + x) * 4; skin.data[o] = r; skin.data[o + 2] = b; skin.data[o + 3] = 255 }
  }
  const parts = partsFor({ slim: false, old: false, cape: false })
  for (const p of parts) if (p.g === undefined) paint(p, 255, 0)
  for (const p of parts) if (p.g !== undefined) paint(p, 0, 255) // outer layers last so shared file areas stay blue
  let worst = 0
  for (const yaw of [0, 35, 90, 140, 180, 250, 315]) for (const pitch of [-60, -12, 0, 40]) {
    const quads = modelTexels({ skin, cape: null, ...base, yaw, pitch })
    const px = rasterize(quads, 300, 300, 1)
    let red = 0, blue = 0
    for (let i = 0; i < px.length; i += 4) if (px[i + 3]) { if (px[i] > 200) red++; else if (px[i + 2] > 200) blue++ }
    assert.ok(blue > 500, 'something drawn')
    worst = Math.max(worst, red / (red + blue))
  }
  assert.ok(worst < 0.2, 'inner layers hidden by outer ones, red share ' + worst.toFixed(3))
}
// Nearer things win: a nearer opaque quad covers a farther one in either draw order.
{
  const mkq = (z, r) => ({ p: [-10, -10, 10, -10, 10, 10, -10, 10], iw: [1 / (900 - z), 1 / (900 - z), 1 / (900 - z), 1 / (900 - z)], r, g: 0, b: 0, a: 255, z })
  for (const order of [[mkq(0, 255), mkq(50, 100)], [mkq(50, 100), mkq(0, 255)]]) {
    const px = rasterize(order, 40, 40, 1)
    assert.equal(px[(20 * 40 + 20) * 4], 100)
  }
  // A half see-through quad in front blends with what is behind.
  const half = { ...mkq(80, 0), b: 200, a: 128 }
  const px = rasterize([mkq(0, 200), half], 40, 40, 1)
  const o = (20 * 40 + 20) * 4
  assert.ok(px[o] > 80 && px[o] < 120 && px[o + 2] > 80 && px[o + 2] < 120)
}
console.log('rasterize ok')
