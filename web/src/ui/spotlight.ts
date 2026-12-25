/**
 * Cursor spotlight: surfaces matching SPOTLIGHT get a soft accent glow that
 * follows the mouse (see `.spotlight-glow` rules in material.css). One
 * delegated listener, at most one style write per frame; mouse only.
 */
export const SPOTLIGHT = '.post-card, .blog-community-list li, .guestbook-entries li, .manage-card, .blog-community-form'

let installed = false

export function installSpotlight() {
  if (installed) return
  installed = true
  let frame = 0
  let pending: { el: HTMLElement; x: number; y: number } | null = null
  document.addEventListener('pointermove', event => {
    if (event.pointerType !== 'mouse') return
    const el = (event.target as Element | null)?.closest<HTMLElement>(SPOTLIGHT)
    if (!el) return
    pending = { el, x: event.clientX, y: event.clientY }
    if (frame) return
    frame = requestAnimationFrame(() => {
      frame = 0
      if (!pending) return
      const rect = pending.el.getBoundingClientRect()
      pending.el.style.setProperty('--mx', `${pending.x - rect.left}px`)
      pending.el.style.setProperty('--my', `${pending.y - rect.top}px`)
      pending = null
    })
  }, { passive: true })
}
