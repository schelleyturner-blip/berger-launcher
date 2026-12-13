// The background behind the main part of the window: a plain color, a pixel gradient, or the person's own picture.
// The gradient is drawn on a tiny canvas (24 to 96 pixels wide) and stretched with hard edges, so it stays blocky.

export const wallSizes = { chunky: 24, medium: 48, fine: 96 }
const LEVELS = 6
// A 4 by 4 Bayer grid. Dithering uses it to decide which neighbor shade a pixel takes.
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5]

// Which shade (0 is the plain color, LEVELS-1 is the strongest) each pixel gets, row by row.
export function wallLevels(cols, rows, style) {
  const out = new Array(cols * rows)
  for (let y = 0; y < rows; y++) {
    for (let x = 0; x < cols; x++) {
      const fx = cols > 1 ? x / (cols - 1) : 0
      const fy = rows > 1 ? y / (rows - 1) : 0
      // Strong at the bottom right, faint at the top left, so the corner behind the title stays calm.
      const t = style === 'straight' ? fy : (fx + fy) / 2
      const v = t * (LEVELS - 1)
      let lvl
      if (style === 'dithered') {
        const lo = Math.floor(v)
        const frac = v - lo
        lvl = lo + (frac > (BAYER[(y % 4) * 4 + (x % 4)] + 0.5) / 16 ? 1 : 0)
      } else lvl = Math.round(v)
      out[y * cols + x] = Math.max(0, Math.min(LEVELS - 1, lvl))
    }
  }
  return out
}

// How far the strongest shade is pushed from the plain color. Contrast runs 30 to 200.
export const wallStrength = (contrast) => Math.max(0.03, Math.min(0.5, (contrast / 200) * 0.4))

let cfg = null
let picture = null
let frame = 0

function rgbOf(css) {
  const c = document.createElement('canvas')
  c.width = c.height = 1
  const g = c.getContext('2d', { willReadFrequently: true })
  g.fillStyle = '#000'
  g.fillStyle = css
  g.fillRect(0, 0, 1, 1)
  const d = g.getImageData(0, 0, 1, 1).data
  return [d[0], d[1], d[2]]
}
// A theme color, resolved to numbers. Works for hex, oklch and light-dark() alike.
function themeRgb(name) {
  const probe = document.createElement('div')
  probe.style.cssText = `position:absolute;visibility:hidden;color:var(${name})`
  document.body.appendChild(probe)
  const css = getComputedStyle(probe).color
  probe.remove()
  return rgbOf(css)
}
const mix = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t))

function gradientUrl(c) {
  const cols = wallSizes[c.bg_pixel] ?? 24
  const rows = Math.max(4, Math.round(cols * 0.625))
  const base = themeRgb('--bg-base')
  const tint = themeRgb('--accent')
  const strength = wallStrength(c.bg_contrast)
  const cv = document.createElement('canvas')
  cv.width = cols
  cv.height = rows
  const g = cv.getContext('2d')
  const shades = Array.from({ length: LEVELS }, (_, k) => mix(base, tint, (k / (LEVELS - 1)) * strength))
  const lv = wallLevels(cols, rows, c.bg_style)
  for (let i = 0; i < lv.length; i++) {
    const [r, gg, b] = shades[lv[i]]
    g.fillStyle = `rgb(${r} ${gg} ${b})`
    g.fillRect(i % cols, Math.floor(i / cols), 1, 1)
  }
  return cv.toDataURL('image/png')
}

// Shrinks the picture to a few big pixels, cropped the way `cover` would crop it.
function pixelated(img, cols) {
  const rows = Math.max(4, Math.round(cols * 0.625))
  const cv = document.createElement('canvas')
  cv.width = cols
  cv.height = rows
  const g = cv.getContext('2d')
  const scale = Math.max(cols / img.width, rows / img.height)
  const w = img.width * scale
  const h = img.height * scale
  g.imageSmoothingEnabled = true
  g.drawImage(img, (cols - w) / 2, (rows - h) / 2, w, h)
  return cv.toDataURL('image/png')
}

function put(css, pix) {
  const root = document.documentElement
  if (!css) {
    root.style.removeProperty('--wall-img')
    root.removeAttribute('data-wall')
    return
  }
  root.style.setProperty('--wall-img', css)
  root.setAttribute('data-wall', pix ? 'pixel' : 'smooth')
}

export function redrawWall() {
  if (typeof document === 'undefined') return
  const c = cfg
  if (!c || (c.bg_kind !== 'gradient' && c.bg_kind !== 'picture') || (c.bg_kind === 'picture' && !picture)) return put(null)
  try {
    if (c.bg_kind === 'gradient') return put(`url("${gradientUrl(c)}")`, true)
    const veil = Math.max(0, Math.min(90, c.bg_veil)) / 100
    const [r, g, b] = themeRgb('--bg-base')
    const layer = `linear-gradient(rgb(${r} ${g} ${b} / ${veil}),rgb(${r} ${g} ${b} / ${veil}))`
    if (!c.bg_pixelate) return put(`${layer},url("${picture}")`, false)
    const img = new Image()
    const mine = picture
    img.onload = () => { if (mine === picture && cfg === c) put(`${layer},url("${pixelated(img, wallSizes[c.bg_pixel] ?? 24)}")`, true) }
    img.src = picture
  } catch { put(null) }
}

// Call whenever the background settings or the picture change.
export function setWall(settings, pic = picture) {
  cfg = settings ? { bg_kind: settings.bg_kind, bg_style: settings.bg_style, bg_pixel: settings.bg_pixel, bg_contrast: settings.bg_contrast, bg_veil: settings.bg_veil, bg_pixelate: settings.bg_pixelate } : null
  picture = pic
  redrawWall()
}

// The theme or accent changed, so shades made from them are out of date.
if (typeof window !== 'undefined') {
  window.addEventListener('berger-look', () => {
    cancelAnimationFrame(frame)
    frame = requestAnimationFrame(redrawWall)
  })
}
