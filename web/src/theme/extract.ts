/**
 * Wallpaper -> Material You palettes, following the quickshell
 * `generate_colors_material.py` + `scheme_for_image.py` pipeline:
 *  1. downscale so width*height <= 128², QuantizerCelebi(128), Score -> seeds;
 *  2. Hasler–Süsstrunk colourfulness on a <=128 px image picks the default
 *     scheme (< 40 neutral, otherwise tonal-spot);
 *  3. dark and light schemes, contrast 0, mapped to the site's CSS tokens.
 * The administrator may also choose another seed candidate,
 * a custom colour or another scheme variant before saving.
 */
import {
  Blend,
  Hct,
  MaterialDynamicColors as C,
  QuantizerCelebi,
  SchemeContent,
  SchemeExpressive,
  SchemeFidelity,
  SchemeMonochrome,
  SchemeNeutral,
  SchemeTonalSpot,
  SchemeVibrant,
  Score,
  argbFromHex,
  argbFromRgb,
  hexFromArgb,
  type DynamicColor,
  type DynamicScheme,
} from '@material/material-color-utilities'
import type { Palette, Palettes } from './index'

export const SCHEMES = {
  'tonal-spot': { label: '柔和 Tonal Spot', make: SchemeTonalSpot },
  vibrant: { label: '鲜明 Vibrant', make: SchemeVibrant },
  expressive: { label: '表现 Expressive', make: SchemeExpressive },
  fidelity: { label: '还原 Fidelity', make: SchemeFidelity },
  content: { label: '内容 Content', make: SchemeContent },
  neutral: { label: '中性 Neutral', make: SchemeNeutral },
  monochrome: { label: '单色 Monochrome', make: SchemeMonochrome },
} as const
export type SchemeName = keyof typeof SCHEMES

export interface Extraction {
  /** Ranked seed candidates; the first is what the desktop pipeline uses. */
  seeds: string[]
  /** Suggested scheme from the colourfulness score. */
  scheme: SchemeName
  colorfulness: number
}

function optimalSize(width: number, height: number, size: number): [number, number] {
  const area = width * height
  const scale = area > size * size ? Math.sqrt((size * size) / area) : 1
  return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))]
}

function pixels(source: CanvasImageSource, width: number, height: number): ImageData {
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!
  ctx.imageSmoothingQuality = 'high'
  ctx.drawImage(source, 0, 0, width, height)
  return ctx.getImageData(0, 0, width, height)
}

/** Hasler & Süsstrunk colourfulness metric. */
function colorfulness(data: ImageData): number {
  const n = data.width * data.height
  const d = data.data
  let sumRg = 0, sumYb = 0, sqRg = 0, sqYb = 0
  for (let i = 0; i < d.length; i += 4) {
    const r = d[i]!, g = d[i + 1]!, b = d[i + 2]!
    const rg = Math.abs(r - g)
    const yb = Math.abs(0.5 * (r + g) - b)
    sumRg += rg; sumYb += yb; sqRg += rg * rg; sqYb += yb * yb
  }
  const meanRg = sumRg / n, meanYb = sumYb / n
  const stdRg = Math.sqrt(Math.max(0, sqRg / n - meanRg * meanRg))
  const stdYb = Math.sqrt(Math.max(0, sqYb / n - meanYb * meanYb))
  return Math.sqrt(stdRg ** 2 + stdYb ** 2) + 0.3 * Math.sqrt(meanRg ** 2 + meanYb ** 2)
}

function seedColors(data: ImageData): number[] {
  const argb: number[] = []
  const d = data.data
  for (let i = 0; i < d.length; i += 4) {
    if (d[i + 3]! < 255) continue
    argb.push(argbFromRgb(d[i]!, d[i + 1]!, d[i + 2]!))
  }
  const quantized = QuantizerCelebi.quantize(argb, 128)
  return Score.score(quantized, { desired: 6 })
}

/** CSS token -> dynamic colour role. */
const ROLES: Record<string, DynamicColor> = {
  bg: C.background,
  'surface-lowest': C.surfaceContainerLowest,
  surface: C.surfaceContainerLow,
  'surface-soft': C.surfaceContainer,
  'surface-high': C.surfaceContainerHigh,
  'surface-highest': C.surfaceContainerHighest,
  text: C.onSurface,
  'text-muted': C.onSurfaceVariant,
  'text-subtle': C.outline,
  border: C.outlineVariant,
  accent: C.primary,
  'accent-dark': C.onPrimaryContainer,
  'on-accent': C.onPrimary,
  'accent-container': C.primaryContainer,
  secondary: C.secondary,
  'secondary-container': C.secondaryContainer,
  'on-secondary-container': C.onSecondaryContainer,
  info: C.tertiary,
  'info-container': C.tertiaryContainer,
  danger: C.error,
  'danger-container': C.errorContainer,
  'on-danger': C.onError,
  shadow: C.shadow,
}

/** Fixed semantic colours rotated toward the seed, like Blend.harmonize(). */
const SEMANTIC = {
  dark: { success: 0xff9cd6b7, 'success-container': 0xff193a2c, warning: 0xffefc188, 'warning-container': 0xff47351f },
  light: { success: 0xff2c6a4b, 'success-container': 0xffb0f0cc, warning: 0xff7a5900, 'warning-container': 0xffffdea6 },
}

function palette(seed: number, scheme: SchemeName, dark: boolean): Palette {
  const s: DynamicScheme = new SCHEMES[scheme].make(Hct.fromInt(seed), dark, 0)
  const result: Palette = {}
  for (const [key, role] of Object.entries(ROLES)) result[key] = hexFromArgb(role.getArgb(s))
  for (const [key, argb] of Object.entries(SEMANTIC[dark ? 'dark' : 'light'])) result[key] = hexFromArgb(Blend.harmonize(argb, seed))
  return result
}

export function palettesFromSeed(seed: string, scheme: SchemeName): Palettes {
  const argb = argbFromHex(seed)
  return { dark: palette(argb, scheme, true), light: palette(argb, scheme, false) }
}

export function extract(image: ImageBitmap): Extraction {
  const [w, h] = optimalSize(image.width, image.height, 128)
  const seeds = seedColors(pixels(image, w, h))
  const longest = Math.max(image.width, image.height)
  const k = longest > 128 ? 128 / longest : 1
  const score = colorfulness(pixels(image, Math.max(1, Math.round(image.width * k)), Math.max(1, Math.round(image.height * k))))
  return { seeds: seeds.map(hexFromArgb), scheme: score < 40 ? 'neutral' : 'tonal-spot', colorfulness: score }
}

/** Shrink to at most `maxEdge` and re-encode (WebP, JPEG fallback). */
export async function compress(bitmap: ImageBitmap, maxEdge = 2560): Promise<{ blob: Blob; width: number; height: number }> {
  const scale = Math.min(1, maxEdge / Math.max(bitmap.width, bitmap.height))
  const width = Math.max(1, Math.round(bitmap.width * scale))
  const height = Math.max(1, Math.round(bitmap.height * scale))
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const ctx = canvas.getContext('2d')!
  ctx.imageSmoothingQuality = 'high'
  ctx.drawImage(bitmap, 0, 0, width, height)
  const encode = (type: string, quality: number) => new Promise<Blob | null>(resolve => canvas.toBlob(resolve, type, quality))
  let blob = await encode('image/webp', 0.85)
  // Browsers without a WebP encoder silently return PNG; use JPEG instead.
  if (!blob || blob.type !== 'image/webp') blob = await encode('image/jpeg', 0.86)
  if (!blob) throw new Error('图片压缩失败')
  return { blob, width, height }
}
