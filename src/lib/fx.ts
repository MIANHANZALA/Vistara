const SURFACES = '.card, .glass, [data-light]'
const NEAR = 240

export function installFx(): () => void {
  const fine = window.matchMedia('(hover: hover) and (pointer: fine)').matches
  if (!fine) return () => {}

  const onScreen = new Set<Element>()
  const surfaceIo = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (e.isIntersecting) onScreen.add(e.target)
      else onScreen.delete(e.target)
    }
  })

  const scan = (root: Node) => {
    if (!(root instanceof Element)) return
    if (root.matches(SURFACES)) surfaceIo.observe(root)
    root.querySelectorAll(SURFACES).forEach((n) => surfaceIo.observe(n))
  }
  scan(document.body)

  const mo = new MutationObserver((records) => {
    for (const r of records) {
      r.addedNodes.forEach(scan)
      r.removedNodes.forEach((node) => {
        if (!(node instanceof Element)) return
        onScreen.delete(node)
        node.querySelectorAll?.(SURFACES).forEach((n) => onScreen.delete(n))
      })
    }
  })
  mo.observe(document.body, { childList: true, subtree: true })

  let frame = 0
  let magnet: HTMLElement | null = null
  let last: PointerEvent | null = null

  const motionEnabled = () => document.documentElement.dataset.motion !== 'off'

  const resetMagnet = () => {
    if (magnet) magnet.style.translate = ''
    magnet = null
  }

  const update = () => {
    frame = 0
    const e = last
    if (!e) return
    for (const el of onScreen) {
      if (!(el instanceof HTMLElement)) continue
      const r = el.getBoundingClientRect()
      const px = e.clientX - r.left
      const py = e.clientY - r.top
      const dx = Math.max(r.left - e.clientX, 0, e.clientX - r.right)
      const dy = Math.max(r.top - e.clientY, 0, e.clientY - r.bottom)
      const near = Math.max(0, 1 - Math.hypot(dx, dy) / NEAR)
      el.style.setProperty('--px', `${px.toFixed(0)}px`)
      el.style.setProperty('--py', `${py.toFixed(0)}px`)
      el.style.setProperty('--hl-on', (0.18 + near * 0.72).toFixed(2))
    }

    if (!motionEnabled()) {
      resetMagnet()
      return
    }

    const target = e.target instanceof Element ? e.target : null
    const nextMagnet = target?.closest<HTMLElement>('[data-magnetic]') ?? null
    if (magnet && magnet !== nextMagnet) resetMagnet()
    magnet = nextMagnet
    if (magnet) {
      const r = magnet.getBoundingClientRect()
      const x = e.clientX - (r.left + r.width / 2)
      const y = e.clientY - (r.top + r.height / 2)
      magnet.style.translate = `${(x * 0.14).toFixed(1)}px ${(y * 0.2).toFixed(1)}px`
    }
  }

  const syncVisibility = () => {
    document.documentElement.dataset.windowHidden = document.hidden ? 'true' : 'false'
    if (document.hidden) resetMagnet()
  }
  syncVisibility()
  document.addEventListener('visibilitychange', syncVisibility)

  const onMove = (e: PointerEvent) => {
    if (document.hidden) return
    last = e
    if (!frame) frame = requestAnimationFrame(update)
  }

  window.addEventListener('pointermove', onMove, { passive: true })
  window.addEventListener('pointerleave', resetMagnet, { passive: true })

  return () => {
    if (frame) cancelAnimationFrame(frame)
    document.removeEventListener('visibilitychange', syncVisibility)
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerleave', resetMagnet)
    surfaceIo.disconnect()
    mo.disconnect()
  }
}
