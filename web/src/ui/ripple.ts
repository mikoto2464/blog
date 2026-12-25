/**
 * Material ripple via event delegation: matching controls get an ink ripple
 * from the pointer. Opt out with `data-no-ripple`; off for reduced motion.
 */
const TARGETS = [
  'button:not([data-no-ripple])',
  '.btn',
  '.post-card',
  '.blog-community-nav nav a',
  '.ripple',
].join(',')

let installed = false

export function installRipple() {
  if (installed) return
  installed = true
  const reduce = window.matchMedia('(prefers-reduced-motion: reduce)')
  document.addEventListener('pointerdown', event => {
    if (reduce.matches || event.button !== 0) return
    const target = (event.target as Element | null)?.closest<HTMLElement>(TARGETS)
    if (!target || target.hasAttribute('disabled') || target.closest('[data-no-ripple]')) return
    const rect = target.getBoundingClientRect()
    if (!rect.width || !rect.height) return
    if (getComputedStyle(target).position === 'static') target.style.position = 'relative'
    // A clipped host keeps the target's own overflow (menus, tooltips) intact.
    const host = document.createElement('span')
    host.className = 'ripple-host'
    const ink = document.createElement('span')
    ink.className = 'ripple-ink'
    const size = Math.hypot(rect.width, rect.height) * 2
    ink.style.width = ink.style.height = `${size}px`
    ink.style.left = `${event.clientX - rect.left - size / 2}px`
    ink.style.top = `${event.clientY - rect.top - size / 2}px`
    host.appendChild(ink)
    target.appendChild(host)
    const release = () => {
      ink.classList.add('ripple-out')
      window.setTimeout(() => host.remove(), 560)
      window.removeEventListener('pointerup', release)
      window.removeEventListener('pointercancel', release)
    }
    window.addEventListener('pointerup', release)
    window.addEventListener('pointercancel', release)
  }, { passive: true })
}
