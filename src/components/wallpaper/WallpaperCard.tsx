import { Check, Download, Heart, Loader2, Play, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { useVistara } from '../../state/VistaraContext'
import type { Wallpaper } from '../../types/vistara'
import Badge from '../ui/Badge'
import WallpaperMedia, { isLocalWallpaper } from './WallpaperMedia'
import { cn } from '../../lib/cn'

interface WallpaperCardProps {
  wallpaper: Wallpaper
}

export default function WallpaperCard({ wallpaper }: WallpaperCardProps) {
  const {
    favorites,
    toggleFavorite,
    openWallpaperModal,
    downloadAndApply,
    removeImportedWallpaper,
    applyingWallpaperId,
    isCached,
    getActiveDownload,
    monitors,
    settings,
    globalPlaybackPaused,
  } = useVistara()

  const [hovered, setHovered] = useState(false)
  const isLocalImport = isLocalWallpaper(wallpaper)
  const isFav = favorites.includes(wallpaper.id)
  const isApplying = applyingWallpaperId === wallpaper.id
  const activeDl = getActiveDownload(wallpaper.id)
  const cachedDefault = isCached(
    wallpaper.id,
    settings.defaultQuality,
    settings.customQualitySpec
  )
  const isApplied = monitors.some((m) => m.activeWallpaperId === wallpaper.id)

  const handleQuickApply = (e: React.MouseEvent) => {
    e.stopPropagation()
    downloadAndApply(wallpaper, settings.defaultQuality, settings.customQualitySpec)
  }

  const handleFav = (e: React.MouseEvent) => {
    e.stopPropagation()
    toggleFavorite(wallpaper.id)
  }

  return (
    <article
      onClick={() => openWallpaperModal(wallpaper)}
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      className="card group relative flex cursor-pointer flex-col overflow-hidden rounded-[18px] transition-transform duration-300 ease-brand hover:-translate-y-0.5"
    >
      {/* Preview Media */}
      <div
        className="relative aspect-[16/10] w-full overflow-hidden"
        style={{ background: wallpaper.fallbackGradient }}
      >
        <WallpaperMedia
          wallpaper={wallpaper}
          mode="card"
          hovered={hovered}
          globalPlaybackPaused={globalPlaybackPaused}
          className="transition-transform duration-700 ease-brand group-hover:scale-105"
        />

        {/* Top Badges */}
        <div className="absolute inset-x-2.5 top-2.5 flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5">
            {wallpaper.kind === 'live' ? (
              <Badge tone="live" className="bg-black/55 text-white border-white/15">
                <span className="live-dot" />
                LIVE {wallpaper.fps}FPS
              </Badge>
            ) : (
              <Badge className="bg-black/55 text-white/90 border-white/15">
                {wallpaper.nativeResolution.startsWith('5120') ? '5K' : '4K'}
              </Badge>
            )}
            {isApplied && (
              <Badge tone="ok" className="bg-black/65 border-ok/40">
                <Check className="size-2.5" />
                APPLIED
              </Badge>
            )}
            {isLocalImport && (
              <Badge tone="info" className="bg-black/65 border-info/40">
                LOCAL
              </Badge>
            )}
          </div>

          <div className="flex items-center gap-1">
            {isLocalImport && (
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation()
                  void removeImportedWallpaper(wallpaper.id)
                }}
                aria-label="Remove imported wallpaper from library"
                title="Remove from Vistara library (preserves original PC file)"
                className="flex size-7.5 cursor-pointer items-center justify-center rounded-full border border-white/15 bg-black/45 text-white/80 opacity-0 backdrop-blur-md transition-all duration-200 group-hover:opacity-100 hover:bg-black/75 hover:text-hot"
              >
                <Trash2 className="size-3.5" />
              </button>
            )}
            <button
              type="button"
              onClick={handleFav}
            aria-label={isFav ? 'Remove from favorites' : 'Save to favorites'}
            className={cn(
              'flex size-7.5 cursor-pointer items-center justify-center rounded-full border backdrop-blur-md transition-all duration-200',
              isFav
                ? 'border-hot/40 bg-hot/20 text-hot'
                : 'border-white/15 bg-black/45 text-white/80 opacity-0 group-hover:opacity-100 hover:bg-black/65 hover:text-white'
            )}
          >
            <Heart className={cn('size-3.5', isFav && 'fill-current')} />
          </button>
          </div>
        </div>

        {/* Download Progress Overlay */}
        {activeDl && (
          <div className="absolute inset-x-0 bottom-0 bg-black/75 px-3 py-2 backdrop-blur-md">
            <div className="flex items-center justify-between font-mono text-[10.5px] text-white">
              <span className="flex items-center gap-1.5">
                <Loader2 className="size-3 animate-spin" />
                {activeDl.status === 'paused' ? 'Paused' : 'Downloading'}
              </span>
              <span className="tabular-nums">{activeDl.progress}%</span>
            </div>
            <div className="mt-1 h-1 w-full overflow-hidden rounded-full bg-white/15">
              <div
                className="h-full rounded-full bg-white transition-all duration-200"
                style={{ width: `${activeDl.progress}%` }}
              />
            </div>
          </div>
        )}
      </div>

      {/* Card Footer */}
      <div className="flex items-center justify-between gap-2.5 px-3.5 py-3">
        <div className="min-w-0">
          <h3 className="truncate text-[13.5px] font-semibold text-fg">{wallpaper.title}</h3>
          <p className="mt-0.5 truncate text-[11.5px] text-fg-3">
            {wallpaper.author} · {wallpaper.category}
          </p>
        </div>

        <button
          type="button"
          disabled={Boolean(wallpaper.fileMissing) || isApplying}
          onClick={handleQuickApply}
          className={cn(
            'inline-flex h-7.5 shrink-0 cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-[11.5px] font-semibold transition-all duration-200 disabled:cursor-not-allowed disabled:opacity-50',
            isLocalImport || cachedDefault
              ? 'border-line-2 bg-raised text-fg hover:border-[var(--g-chip-border)]'
              : 'border-line-2 bg-bg/80 text-fg-2 hover:border-[var(--g-ghost-border)] hover:text-fg'
          )}
          title={
            wallpaper.fileMissing
              ? 'Local wallpaper file is missing'
              : isLocalImport
                ? 'Apply local wallpaper to desktop'
                : cachedDefault
                  ? 'Apply cached wallpaper'
                  : 'Download and apply'
          }
        >
          {wallpaper.fileMissing ? (
            <>Missing</>
          ) : isApplying ? (
            <>
              <Loader2 className="size-3 animate-spin" />
              Applying
            </>
          ) : isLocalImport || cachedDefault ? (
            <>
              <Play className="size-3" />
              Apply
            </>
          ) : (
            <>
              <Download className="size-3" />
              Get
            </>
          )}
        </button>
      </div>
    </article>
  )
}
