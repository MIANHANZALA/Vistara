import { FolderPlus, Pause, Play, Sparkles } from 'lucide-react'
import { useMemo } from 'react'
import { WALLPAPERS } from '../data/catalog'
import { filterWallpapers } from '../lib/filterWallpapers'
import { useVistara } from '../state/VistaraContext'
import Button from '../components/ui/Button'
import EmptyState from '../components/ui/EmptyState'
import FilterBar from '../components/wallpaper/FilterBar'
import WallpaperCard from '../components/wallpaper/WallpaperCard'

export default function LiveWallpapersView() {
  const { filters, resetFilters, catalogItems, importFromPC, globalPlaybackPaused, toggleGlobalPlayback } =
    useVistara()

  const liveItems = useMemo(
    () => filterWallpapers(catalogItems.length ? catalogItems : WALLPAPERS, filters, 'live'),
    [catalogItems, filters]
  )

  return (
    <div className="view-enter space-y-5 pb-8">
      <div className="card flex flex-wrap items-center justify-between gap-4 rounded-[20px] px-5 py-4">
        <div>
          <p className="kicker">Motion Catalog</p>
          <h1 className="mt-0.5 font-display text-[22px] font-bold tracking-[-0.025em] text-fg">
            Live Wallpapers
          </h1>
          <p className="mt-0.5 text-[12.5px] text-fg-3">
            Hardware-accelerated 30–120 FPS ambient loops. Automatically paused during fullscreen apps.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <Button variant="secondary" onClick={() => void importFromPC()}>
            <FolderPlus className="size-3.5" />
            Add from PC
          </Button>
          <Button variant="secondary" onClick={toggleGlobalPlayback}>
          {globalPlaybackPaused ? (
            <>
              <Play className="size-3.5" />
              Resume Live Previews
            </>
          ) : (
            <>
              <Pause className="size-3.5" />
              Pause Live Previews
            </>
          )}
          </Button>
        </div>
      </div>

      <FilterBar hideKindToggle resultCount={liveItems.length} />

      {liveItems.length === 0 ? (
        <EmptyState
          icon={Sparkles}
          title="No live wallpapers found"
          description="Adjust your category or resolution filter to see available live loops."
          action={
            <Button variant="secondary" onClick={resetFilters}>
              Reset Filters
            </Button>
          }
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
          {liveItems.map((wp) => (
            <WallpaperCard key={wp.id} wallpaper={wp} />
          ))}
        </div>
      )}
    </div>
  )
}
