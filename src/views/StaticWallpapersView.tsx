import { FolderPlus, Image } from 'lucide-react'
import { useMemo } from 'react'
import { WALLPAPERS } from '../data/catalog'
import { filterWallpapers } from '../lib/filterWallpapers'
import { useVistara } from '../state/VistaraContext'
import Button from '../components/ui/Button'
import EmptyState from '../components/ui/EmptyState'
import FilterBar from '../components/wallpaper/FilterBar'
import WallpaperCard from '../components/wallpaper/WallpaperCard'

export default function StaticWallpapersView() {
  const { filters, resetFilters, catalogItems, importFromPC } = useVistara()

  const staticItems = useMemo(
    () => filterWallpapers(catalogItems.length ? catalogItems : WALLPAPERS, filters, 'static'),
    [catalogItems, filters]
  )

  return (
    <div className="view-enter space-y-5 pb-8">
      <div className="card flex flex-wrap items-center justify-between gap-4 rounded-[20px] px-5 py-4">
        <div>
          <p className="kicker">High-Resolution Stills</p>
          <h1 className="mt-0.5 font-display text-[22px] font-bold tracking-[-0.025em] text-fg">
            Static Wallpapers
          </h1>
          <p className="mt-0.5 text-[12.5px] text-fg-3">
            Zero-overhead 4K & 5K photography and architectural studies for single and ultrawide setups.
          </p>
        </div>
        <Button variant="secondary" onClick={() => void importFromPC()}>
          <FolderPlus className="size-3.5" />
          Add from PC
        </Button>
      </div>

      <FilterBar hideKindToggle resultCount={staticItems.length} />

      {staticItems.length === 0 ? (
        <EmptyState
          icon={Image}
          title="No static wallpapers found"
          description="Try clearing your search or selecting a different aspect ratio."
          action={
            <Button variant="secondary" onClick={resetFilters}>
              Reset Filters
            </Button>
          }
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
          {staticItems.map((wp) => (
            <WallpaperCard key={wp.id} wallpaper={wp} />
          ))}
        </div>
      )}
    </div>
  )
}
