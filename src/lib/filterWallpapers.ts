import type { SearchFilters, Wallpaper, WallpaperKind } from '../types/vistara'

export function filterWallpapers(
  items: Wallpaper[],
  filters: SearchFilters,
  fixedKind?: WallpaperKind
): Wallpaper[] {
  const q = filters.query.trim().toLowerCase()
  const targetKind = fixedKind ?? filters.kind

  const filtered = items.filter((w) => {
    if (targetKind !== 'all' && w.kind !== targetKind) return false
    if (filters.category !== 'All' && w.category !== filters.category) return false
    if (filters.aspectRatio !== 'all' && w.aspectRatio !== filters.aspectRatio) return false

    if (filters.minResolution === '2k') {
      const width = Number(w.nativeResolution.split('×')[0]) || 0
      if (width < 2560) return false
    } else if (filters.minResolution === '4k') {
      const width = Number(w.nativeResolution.split('×')[0]) || 0
      if (width < 3440) return false
    }

    if (q) {
      const hay = `${w.title} ${w.author} ${w.category} ${w.tags.join(' ')}`.toLowerCase()
      if (!hay.includes(q)) return false
    }

    return true
  })

  if (filters.sort === 'downloads') {
    return [...filtered].sort((a, b) => b.downloads - a.downloads)
  }
  if (filters.sort === 'newest') {
    return [...filtered].reverse()
  }
  return filtered
}
