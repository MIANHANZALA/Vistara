import { Compass, Heart } from 'lucide-react'
import { useMemo } from 'react'
import { WALLPAPERS } from '../data/catalog'
import { useVistara } from '../state/VistaraContext'
import Button from '../components/ui/Button'
import EmptyState from '../components/ui/EmptyState'
import WallpaperCard from '../components/wallpaper/WallpaperCard'

export default function FavoritesView() {
  const { favorites, filters, setView } = useVistara()

  const items = useMemo(() => {
    const q = filters.query.trim().toLowerCase()
    return WALLPAPERS.filter((w) => {
      if (!favorites.includes(w.id)) return false
      if (!q) return true
      return `${w.title} ${w.author} ${w.category}`.toLowerCase().includes(q)
    })
  }, [favorites, filters.query])

  return (
    <div className="view-enter space-y-5 pb-8">
      <div className="card flex items-center justify-between gap-4 rounded-[20px] px-5 py-4">
        <div>
          <p className="kicker">Saved Library</p>
          <h1 className="mt-0.5 font-display text-[22px] font-bold tracking-[-0.025em] text-fg">
            Favorites
          </h1>
          <p className="mt-0.5 text-[12.5px] text-fg-3">
            Quick access to wallpapers you have bookmarked across devices.
          </p>
        </div>
        <span className="rounded-full border border-line-2 bg-raised px-3 py-1 font-mono text-[12px] text-fg-2 tabular-nums">
          {items.length} saved
        </span>
      </div>

      {items.length === 0 ? (
        <EmptyState
          icon={Heart}
          title="No favorite wallpapers yet"
          description="Click the heart icon on any wallpaper card or preview modal to save it here."
          action={
            <Button variant="primary" onClick={() => setView('discover')}>
              <Compass className="size-4" />
              Explore Discover
            </Button>
          }
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
          {items.map((wp) => (
            <WallpaperCard key={wp.id} wallpaper={wp} />
          ))}
        </div>
      )}
    </div>
  )
}
