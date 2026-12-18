import { RotateCcw, Sparkles, Image, Layers, RefreshCw } from 'lucide-react'
import { CATEGORIES } from '../../data/catalog'
import { useVistara } from '../../state/VistaraContext'
import Segmented from '../ui/Segmented'
import Select from '../ui/Select'
import { cn } from '../../lib/cn'

interface FilterBarProps {
  hideKindToggle?: boolean
  resultCount: number
}

export default function FilterBar({ hideKindToggle = false, resultCount }: FilterBarProps) {
  const { filters, setFilters, resetFilters, catalogLoading, refreshCatalog } = useVistara()

  const hasCustomFilter =
    filters.query.trim() !== '' ||
    (!hideKindToggle && filters.kind !== 'all') ||
    filters.category !== 'All' ||
    filters.aspectRatio !== 'all' ||
    filters.minResolution !== 'all' ||
    filters.provider !== 'all'

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex flex-wrap items-center gap-2">
          {!hideKindToggle && (
            <Segmented
              size="sm"
              label="Wallpaper type"
              value={filters.kind}
              onChange={(kind) => setFilters({ kind })}
              options={[
                { value: 'all', label: 'All', icon: Layers },
                { value: 'live', label: 'Live', icon: Sparkles },
                { value: 'static', label: 'Static', icon: Image },
              ]}
            />
          )}

          <Select
            ariaLabel="Catalog provider"
            value={filters.provider}
            onChange={(provider) => setFilters({ provider })}
            className="w-[150px]"
            options={[
              { value: 'all', label: 'All Providers' },
              { value: 'vistara-open', label: 'Vistara Open' },
              { value: 'wallhaven', label: 'Wallhaven API' },
            ]}
          />

          <Select
            ariaLabel="Aspect ratio filter"
            value={filters.aspectRatio}
            onChange={(aspectRatio) => setFilters({ aspectRatio })}
            className="w-[138px]"
            options={[
              { value: 'all', label: 'All Ratios' },
              { value: '16:9', label: '16:9 Standard' },
              { value: '21:9', label: '21:9 Ultrawide' },
              { value: '32:9', label: '32:9 Superwide' },
            ]}
          />

          <Select
            ariaLabel="Resolution filter"
            value={filters.minResolution}
            onChange={(minResolution) => setFilters({ minResolution })}
            className="w-[144px]"
            options={[
              { value: 'all', label: 'Any Resolution' },
              { value: '1080p', label: '1080p+' },
              { value: '2k', label: '2K QHD+' },
              { value: '4k', label: '4K UHD+' },
            ]}
          />

          {hasCustomFilter && (
            <button
              type="button"
              onClick={resetFilters}
              className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-full border border-line bg-bg/50 px-3 text-[12px] font-medium text-fg-3 transition-colors hover:border-line-2 hover:text-fg"
            >
              <RotateCcw className="size-3" />
              Reset
            </button>
          )}
        </div>

        <div className="flex items-center gap-2.5">
          <button
            type="button"
            onClick={() => void refreshCatalog()}
            className="flex size-8 cursor-pointer items-center justify-center rounded-full border border-line bg-bg/50 text-fg-3 transition-colors hover:border-line-2 hover:text-fg"
            title="Refresh online catalog"
            aria-label="Refresh online catalog"
          >
            <RefreshCw className={cn('size-3.5', catalogLoading && 'animate-spin')} />
          </button>
          <span className="font-mono text-[11.5px] text-fg-3 tabular-nums">
            {resultCount} {resultCount === 1 ? 'item' : 'items'}
          </span>
          <Select
            ariaLabel="Sort wallpapers"
            value={filters.sort}
            onChange={(sort) => setFilters({ sort })}
            className="w-[136px]"
            options={[
              { value: 'trending', label: 'Sort: Trending' },
              { value: 'downloads', label: 'Sort: Popular' },
              { value: 'newest', label: 'Sort: Curated' },
            ]}
          />
        </div>
      </div>

      {/* Category Chips */}
      <div className="no-scrollbar flex items-center gap-1.5 overflow-x-auto pb-0.5">
        {CATEGORIES.map((cat) => {
          const on = filters.category === cat
          return (
            <button
              key={cat}
              type="button"
              onClick={() => setFilters({ category: cat })}
              className={cn(
                'h-7.5 shrink-0 cursor-pointer rounded-full border px-3 text-[12px] font-medium transition-all duration-200',
                on
                  ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
                  : 'border-line bg-bg/35 text-fg-3 hover:border-line-2 hover:text-fg-2'
              )}
            >
              {cat}
            </button>
          )
        })}
      </div>
    </div>
  )
}
