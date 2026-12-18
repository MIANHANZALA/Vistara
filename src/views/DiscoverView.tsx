import { ArrowRight, Download, Eye, Info, Sparkles } from 'lucide-react'
import { useMemo, useState } from 'react'
import { COLLECTIONS, WALLPAPERS } from '../data/catalog'
import { filterWallpapers } from '../lib/filterWallpapers'
import { formatQualityLabel, useVistara } from '../state/VistaraContext'
import type { CustomQualitySpec, QualityTier } from '../types/vistara'
import Badge from '../components/ui/Badge'
import Button from '../components/ui/Button'
import EmptyState from '../components/ui/EmptyState'
import QualitySelector from '../components/ui/QualitySelector'
import FilterBar from '../components/wallpaper/FilterBar'
import WallpaperCard from '../components/wallpaper/WallpaperCard'

export default function DiscoverView() {
  const {
    filters,
    resetFilters,
    catalogItems,
    catalogLoading,
    catalogNote,
    openWallpaperModal,
    downloadAndApply,
    settings,
    setView,
    setSelectedCollectionId,
    globalPlaybackPaused,
  } = useVistara()

  const featured = useMemo(
    () => catalogItems.find((w) => w.featured) ?? WALLPAPERS[0],
    [catalogItems]
  )

  const [heroQuality, setHeroQuality] = useState<QualityTier>(settings.defaultQuality)
  const [heroCustom, setHeroCustom] = useState<CustomQualitySpec>(settings.customQualitySpec)

  const filtered = useMemo(() => filterWallpapers(catalogItems, filters), [catalogItems, filters])

  return (
    <div className="view-enter space-y-6 pb-8">
      {/* Featured Hero */}
      <section
        className="card relative overflow-hidden rounded-[24px]"
        style={{ background: featured.fallbackGradient }}
      >
        <div className="relative min-h-[290px] w-full overflow-hidden lg:min-h-[320px]">
          <img
            src={featured.imageUrl}
            alt={featured.title}
            className={`absolute inset-0 size-full object-cover ${
              featured.kind === 'live' && !globalPlaybackPaused ? 'live-ambient-motion' : ''
            }`}
          />
          <div className="absolute inset-0 bg-gradient-to-r from-[#0b0d12]/92 via-[#0b0d12]/65 to-transparent" />

          <div className="relative z-10 flex h-full flex-col justify-between gap-6 p-6 lg:flex-row lg:items-end lg:p-7">
            <div className="max-w-xl space-y-3">
              <div className="flex flex-wrap items-center gap-2">
                <Badge tone="live" className="bg-black/55 text-white border-white/20">
                  <span className="live-dot" />
                  FEATURED LIVE · {featured.fps ?? 60} FPS
                </Badge>
                <Badge className="bg-black/55 text-white/90 border-white/15">
                  {featured.nativeResolution}
                </Badge>
                {featured.motionStyle && (
                  <Badge className="bg-black/55 text-white/80 border-white/15">
                    {featured.motionStyle}
                  </Badge>
                )}
              </div>

              <h1 className="font-display text-[30px] leading-[1.08] font-bold tracking-[-0.03em] text-white sm:text-[36px]">
                {featured.title}
              </h1>
              <p className="text-[13.5px] leading-relaxed text-white/75">
                By {featured.author} · {featured.license}. Streamed directly in your selected
                quality and applied automatically across your Windows displays.
              </p>

              <div className="flex flex-wrap items-center gap-2.5 pt-1">
                <Button
                  variant="primary"
                  magnetic
                  onClick={() => downloadAndApply(featured, heroQuality, heroCustom)}
                >
                  <Download className="size-4" />
                  Download & Apply ({formatQualityLabel(heroQuality, heroCustom)})
                </Button>
                <Button
                  variant="glass"
                  onClick={() => openWallpaperModal(featured)}
                  className="text-white border-white/20"
                >
                  <Eye className="size-4" />
                  Preview Desktop
                </Button>
              </div>
            </div>

            {/* Compact Hero Quality Picker */}
            <div className="glass w-full max-w-[340px] rounded-2xl border border-white/15 p-3.5 [--g-glass:rgba(14,17,24,0.78)]">
              <div className="mb-2 flex items-center justify-between text-[11.5px] font-medium text-white/80">
                <span>Quick Quality</span>
                <span className="font-mono text-[10.5px] text-white/60">Auto-apply</span>
              </div>
              <QualitySelector
                compact
                value={heroQuality}
                onChange={setHeroQuality}
                customSpec={heroCustom}
                onCustomChange={setHeroCustom}
                sizesMb={featured.sizesMb}
                isLive={featured.kind === 'live'}
              />
            </div>
          </div>
        </div>
      </section>

      {/* Curated Collections Strip */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <div>
            <p className="kicker">Curated Sets</p>
            <h2 className="font-display text-[18px] font-bold tracking-[-0.02em] text-fg">
              Collections
            </h2>
          </div>
          <button
            type="button"
            onClick={() => setView('collections')}
            className="inline-flex cursor-pointer items-center gap-1 text-[12.5px] font-semibold text-fg-2 transition-colors hover:text-fg"
          >
            View all
            <ArrowRight className="size-3.5" />
          </button>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {COLLECTIONS.slice(0, 3).map((col) => (
            <button
              key={col.id}
              type="button"
              onClick={() => {
                setSelectedCollectionId(col.id)
                setView('collections')
              }}
              className="card group relative flex h-[112px] cursor-pointer items-end overflow-hidden rounded-[18px] p-4 text-left transition-transform duration-300 ease-brand hover:-translate-y-0.5"
              style={{ background: col.fallbackGradient }}
            >
              <img
                src={col.coverUrl}
                alt={col.title}
                loading="lazy"
                className="absolute inset-0 size-full object-cover opacity-75 transition-transform duration-500 group-hover:scale-105"
              />
              <div className="absolute inset-0 bg-gradient-to-t from-black/85 via-black/35 to-transparent" />
              <div className="relative z-10 min-w-0">
                <p className="font-display text-[15.5px] font-bold text-white">{col.title}</p>
                <p className="mt-0.5 truncate text-[11.5px] text-white/75">{col.subtitle}</p>
              </div>
            </button>
          ))}
        </div>
      </section>

      {/* Browse Online Wallpapers */}
      <section className="space-y-4">
        <FilterBar resultCount={filtered.length} />

        {catalogNote && (
          <div className="flex items-center gap-2 rounded-2xl border border-line bg-bg/50 px-3.5 py-2 text-[12px] text-fg-3">
            <Info className="size-3.5 shrink-0 text-fg-2" />
            <span>{catalogNote}</span>
          </div>
        )}

        {catalogLoading ? (
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
            {Array.from({ length: 8 }).map((_, i) => (
              <div
                key={i}
                className="card aspect-[16/11] animate-pulse rounded-[18px] bg-raised/60"
              />
            ))}
          </div>
        ) : filtered.length === 0 ? (
          <EmptyState
            icon={Sparkles}
            title="No wallpapers match those filters"
            description="Try clearing your search query or switching aspect ratio and resolution filters."
            action={
              <Button variant="secondary" onClick={resetFilters}>
                Reset Filters
              </Button>
            }
          />
        ) : (
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
            {filtered.map((wp) => (
              <WallpaperCard key={wp.id} wallpaper={wp} />
            ))}
          </div>
        )}
      </section>
    </div>
  )
}
