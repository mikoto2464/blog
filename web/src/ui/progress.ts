/**
 * Global activity indicator shared by route changes and API requests. Work
 * finishing within SHOW_DELAY never shows the bar.
 */
import { ref } from 'vue'

const SHOW_DELAY = 180
const MIN_VISIBLE = 320
export const progress = ref(0)
export const progressVisible = ref(false)

let active = 0
let showTimer: number | undefined
let trickleTimer: number | undefined
let hideTimer: number | undefined
let shownAt = 0

export function beginActivity() {
  if (++active > 1) return
  window.clearTimeout(hideTimer)
  if (progressVisible.value) return
  window.clearTimeout(showTimer)
  showTimer = window.setTimeout(() => {
    progressVisible.value = true
    shownAt = performance.now()
    progress.value = 0.08
    window.clearInterval(trickleTimer)
    trickleTimer = window.setInterval(() => {
      progress.value = Math.min(0.92, progress.value + (0.92 - progress.value) * 0.12)
    }, 200)
  }, SHOW_DELAY)
}

export function endActivity() {
  if (active === 0 || --active > 0) return
  window.clearTimeout(showTimer)
  if (!progressVisible.value) return
  const wait = Math.max(0, MIN_VISIBLE - (performance.now() - shownAt))
  hideTimer = window.setTimeout(() => {
    window.clearInterval(trickleTimer)
    progress.value = 1
    hideTimer = window.setTimeout(() => { progressVisible.value = false; progress.value = 0 }, 260)
  }, wait)
}

/** Wraps fetch-like work so it drives the bar. */
export async function tracked<T>(work: () => Promise<T>): Promise<T> {
  beginActivity()
  try { return await work() } finally { endActivity() }
}
