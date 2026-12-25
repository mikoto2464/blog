/**
 * Site theme at runtime: palette tokens on :root, light/dark mode, wallpaper
 * and backdrop effects. The administrator's palettes come from
 * GET /api/blog/theme; without them the built-in palettes in
 * styles/material.css apply. The last theme and the visitor's preferences are
 * cached so index.html can paint them before any CSS or JS loads.
 */
import { computed, nextTick, ref } from 'vue'

export type Palette = Record<string, string>
export interface Palettes { dark: Palette; light: Palette }
export interface Effects { blur: number; dim: number; glass: number }
export interface SiteTheme {
  version: number
  wallpaper: string | null
  palettes: Palettes | null
  source_color: string | null
  scheme: string | null
  effects: Effects
}
export type Mode = 'dark' | 'light' | 'system'
export interface Preferences { mode: Mode; wallpaper: boolean }

/** Keep in sync with the pre-paint script in index.html. */
const THEME_KEY = 'blog-theme-v1'
const PREFS_KEY = 'blog-appearance-v1'
export const DEFAULT_EFFECTS: Effects = { blur: 0, dim: 55, glass: 78 }

export const theme = ref<SiteTheme | null>(null)
export const preferences = ref<Preferences>({ mode: 'dark', wallpaper: true })
/** Palettes previewed in the theme editor; take precedence until cleared. */
export const preview = ref<{ palettes: Palettes | null; wallpaper: string | null; effects: Effects } | null>(null)

const systemDark = typeof window !== 'undefined' ? window.matchMedia('(prefers-color-scheme: dark)') : null
const systemIsDark = ref(systemDark?.matches ?? true)
systemDark?.addEventListener('change', event => { systemIsDark.value = event.matches; apply() })

export const resolvedMode = computed<'dark' | 'light'>(() =>
  preferences.value.mode === 'system' ? (systemIsDark.value ? 'dark' : 'light') : preferences.value.mode)

/** Wallpaper the backdrop should show right now (null = ambient background). */
export const activeWallpaper = computed(() => {
  if (preview.value) return preview.value.wallpaper
  return preferences.value.wallpaper ? theme.value?.wallpaper ?? null : null
})

let applied: string[] = []
const VALID_KEY = /^[a-z0-9-]{1,40}$/
const VALID_HEX = /^#[0-9a-f]{6}$/i

function apply() {
  const root = document.documentElement
  const style = root.style
  const mode = resolvedMode.value
  const palettes = preview.value ? preview.value.palettes : theme.value?.palettes ?? null
  const effects = preview.value?.effects ?? theme.value?.effects ?? DEFAULT_EFFECTS
  for (const key of applied) style.removeProperty('--' + key)
  applied = []
  style.removeProperty('background') // set by the pre-paint script
  for (const [key, value] of Object.entries(palettes?.[mode] ?? {})) {
    if (!VALID_KEY.test(key) || !VALID_HEX.test(value)) continue
    style.setProperty('--' + key, value)
    applied.push(key)
  }
  root.dataset.mode = mode
  root.classList.toggle('has-wallpaper', !!activeWallpaper.value)
  style.setProperty('--wall-blur', `${effects.blur}px`)
  style.setProperty('--wall-dim', `${effects.dim}%`)
  style.setProperty('--glass-alpha', activeWallpaper.value ? `${effects.glass}%` : '100%')
  const bg = getComputedStyle(root).getPropertyValue('--bg').trim()
  document.querySelector('meta[name="theme-color"]')?.setAttribute('content', bg || '#1a1110')
}

function store(key: string, value: unknown) {
  try {
    if (value == null) localStorage.removeItem(key)
    else localStorage.setItem(key, JSON.stringify(value))
  } catch { /* storage may be unavailable */ }
}

/**
 * Animate a palette change: with View Transitions the new theme is revealed
 * as a circle growing from the pointer, otherwise it simply cross-fades.
 */
export function transition(change: () => void, origin?: { x: number; y: number }) {
  const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  const start = (document as Document & { startViewTransition?: (cb: () => Promise<void>) => { ready: Promise<void> } }).startViewTransition
  if (reduce || !start) { change(); return }
  const root = document.documentElement
  root.classList.add('theme-transition')
  // Wait for watchers (live preview) and the re-render before the snapshot.
  const view = start.call(document, async () => { change(); await nextTick() })
  const x = origin?.x ?? innerWidth / 2
  const y = origin?.y ?? 0
  const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y))
  view.ready.then(() => {
    root.animate(
      { clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
      { duration: 560, easing: 'cubic-bezier(0.2, 0, 0, 1)', pseudoElement: '::view-transition-new(root)' },
    ).finished.finally(() => root.classList.remove('theme-transition'))
  }).catch(() => root.classList.remove('theme-transition'))
}

export function setPreferences(next: Partial<Preferences>, origin?: { x: number; y: number }) {
  transition(() => {
    preferences.value = { ...preferences.value, ...next }
    store(PREFS_KEY, preferences.value)
    apply()
  }, origin)
}

export function applyTheme(next: SiteTheme | null) {
  theme.value = next
  store(THEME_KEY, next && (next.palettes || next.wallpaper) ? next : null)
  apply()
}

export function setPreview(next: typeof preview.value) {
  preview.value = next
  apply()
}

/** Synchronous: restore cached preferences and theme before mounting. */
export function restoreTheme() {
  try {
    const prefs = JSON.parse(localStorage.getItem(PREFS_KEY) ?? 'null') as Partial<Preferences> | null
    if (prefs) preferences.value = {
      mode: prefs.mode === 'light' || prefs.mode === 'system' ? prefs.mode : 'dark',
      wallpaper: prefs.wallpaper !== false,
    }
    theme.value = JSON.parse(localStorage.getItem(THEME_KEY) ?? 'null') as SiteTheme | null
  } catch { /* ignore a corrupt cache */ }
  apply()
}

export async function refreshTheme() {
  try {
    const response = await fetch('/api/blog/theme', { credentials: 'omit' })
    if (!response.ok) return
    const next = await response.json() as SiteTheme
    if (next.version !== theme.value?.version) transition(() => applyTheme(next))
  } catch { /* offline: keep the cached theme */ }
}
