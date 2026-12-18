import { Download, HardDrive, Pause, Play, ShieldCheck, Trash2, X } from 'lucide-react'
import { useState } from 'react'
import { WALLPAPERS } from '../data/catalog'
import { formatQualityLabel, useVistara } from '../state/VistaraContext'
import type { QualityTier } from '../types/vistara'
import Badge from '../components/ui/Badge'
import Button from '../components/ui/Button'
import EmptyState from '../components/ui/EmptyState'
import Segmented from '../components/ui/Segmented'
import { Panel, PanelHeader } from '../components/ui/Surface'
import WallpaperMedia from '../components/wallpaper/WallpaperMedia'

export default function DownloadsView() {
  const {
    downloads,
    cached,
    cacheUsedMb,
    settings,
    catalogItems,
    pauseDownload,
    resumeDownload,
    cancelDownload,
    applyCachedWallpaper,
    removeCachedItem,
    clearUnusedCache,
    verifyCacheIntegrity,
    setView,
  } = useVistara()

  const [cacheFilter, setCacheFilter] = useState<'all' | QualityTier>('all')

  const activeDownloads = downloads.filter((d) => d.status !== 'completed')
  const maxCacheMb = settings.maxCacheGb * 1024
  const pct = Math.min(100, Math.round((cacheUsedMb / maxCacheMb) * 100))

  const remoteCached = cached.filter((c) => !c.key.startsWith('imported:'))
  const visibleCache =
    cacheFilter === 'all' ? remoteCached : remoteCached.filter((c) => c.quality === cacheFilter)

  const findWp = (id: string) =>
    catalogItems.find((w) => w.id === id) ?? WALLPAPERS.find((w) => w.id === id)

  return (
    <div className="view-enter space-y-5 pb-8">
      {/* Storage Header */}
      <Panel className="p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <div className="flex size-11 items-center justify-center rounded-2xl border border-line-2 bg-raised text-fg">
              <HardDrive className="size-5" />
            </div>
            <div>
              <p className="kicker">Local Cache & Transfer Queue</p>
              <h1 className="font-display text-[21px] font-bold tracking-[-0.02em] text-fg">
                Download Manager
              </h1>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <Button variant="secondary" size="sm" onClick={() => void verifyCacheIntegrity()}>
              <ShieldCheck className="size-3.5" />
              Verify Integrity
            </Button>
            <Button variant="secondary" size="sm" onClick={clearUnusedCache}>
              <Trash2 className="size-3.5" />
              Clear Unused Cache
            </Button>
          </div>
        </div>

        <div className="mt-4 space-y-1.5">
          <div className="flex items-center justify-between text-[12px]">
            <span className="text-fg-3">
              Cache path: <span className="font-mono text-fg-2">{settings.cacheDirectory}</span>
            </span>
            <span className="font-mono font-semibold text-fg tabular-nums">
              {cacheUsedMb} MB / {settings.maxCacheGb} GB ({pct}%)
            </span>
          </div>
          <div className="h-2 w-full overflow-hidden rounded-full bg-raised">
            <div
              className="h-full rounded-full bg-fg/80 transition-all duration-500"
              style={{ width: `${Math.max(2, pct)}%` }}
            />
          </div>
        </div>
      </Panel>

      {/* Active Queue */}
      <Panel>
        <PanelHeader eyebrow="Active Transfers" title={`Queue (${activeDownloads.length})`} />
        <div className="p-5 pt-2">
          {activeDownloads.length === 0 ? (
            <div className="rounded-2xl border border-dashed border-line-2 bg-bg/35 px-4 py-7 text-center">
              <p className="text-[13px] font-medium text-fg-2">No active downloads</p>
              <p className="mt-1 text-[12px] text-fg-3">
                Select any wallpaper online and click Download & Apply to stream it here.
              </p>
            </div>
          ) : (
            <div className="space-y-2.5">
              {activeDownloads.map((dl) => {
                const wp = findWp(dl.wallpaperId)
                if (!wp) return null
                return (
                  <div
                    key={dl.id}
                    className="flex flex-wrap items-center gap-4 rounded-2xl border border-line bg-bg/55 p-3"
                  >
                    <div
                      className="h-12 w-20 shrink-0 overflow-hidden rounded-xl border border-line"
                      style={{ background: wp.fallbackGradient }}
                    >
                      <img src={wp.imageUrl} alt={wp.title} className="size-full object-cover" />
                    </div>

                    <div className="min-w-[180px] flex-1 space-y-1.5">
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                          <span className="text-[13.5px] font-semibold text-fg">{wp.title}</span>
                          <Badge>{formatQualityLabel(dl.quality, dl.customSpec)}</Badge>
                          {dl.autoApply && <Badge tone="info">Auto-apply</Badge>}
                        </div>
                        <span className="font-mono text-[11.5px] text-fg-2 tabular-nums">
                          {dl.downloadedMb} / {dl.totalMb} MB · {dl.progress}%
                        </span>
                      </div>

                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-raised">
                        <div
                          className="h-full rounded-full bg-fg transition-all duration-200"
                          style={{ width: `${dl.progress}%` }}
                        />
                      </div>

                      <div className="flex items-center justify-between font-mono text-[10.5px] text-fg-3 tabular-nums">
                        <span>
                          {dl.status === 'failed'
                            ? `Failed: ${dl.error ?? 'Network or validation error'}`
                            : dl.status === 'paused'
                              ? 'Paused'
                              : `${dl.speedMbps} MB/s`}
                        </span>
                        <span>
                          {dl.status === 'paused' || dl.status === 'failed'
                            ? '—'
                            : `${dl.etaSeconds}s remaining`}
                        </span>
                      </div>
                    </div>

                    <div className="flex items-center gap-1.5">
                      {dl.status === 'paused' ? (
                        <Button
                          variant="secondary"
                          size="sm"
                          onClick={() => resumeDownload(dl.id)}
                          title="Resume download"
                        >
                          <Play className="size-3.5" />
                        </Button>
                      ) : (
                        <Button
                          variant="secondary"
                          size="sm"
                          onClick={() => pauseDownload(dl.id)}
                          title="Pause download"
                        >
                          <Pause className="size-3.5" />
                        </Button>
                      )}
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => cancelDownload(dl.id)}
                        title="Cancel download"
                      >
                        <X className="size-3.5" />
                      </Button>
                    </div>
                  </div>
                )
              })}
            </div>
          )}
        </div>
      </Panel>

      {/* Cached Wallpapers */}
      <Panel>
        <PanelHeader
          eyebrow="Available Offline"
          title={`Cached Files (${remoteCached.length})`}
          action={
            <Segmented
              size="sm"
              label="Filter cached quality"
              value={cacheFilter}
              onChange={setCacheFilter}
              options={[
                { value: 'all', label: 'All' },
                { value: 'live-1080', label: 'Live 1080' },
                { value: '2k', label: '2K' },
                { value: '4k', label: '4K' },
                { value: 'custom', label: 'Custom' },
              ]}
            />
          }
        />

        <div className="p-5 pt-3">
          {visibleCache.length === 0 ? (
            <EmptyState
              icon={Download}
              title="No cached wallpapers in this filter"
              description="Browse online wallpapers to download and cache them automatically."
              action={
                <Button variant="secondary" onClick={() => setView('discover')}>
                  Browse Discover
                </Button>
              }
            />
          ) : (
            <div className="space-y-2">
              {visibleCache.map((item) => {
                const wp = findWp(item.wallpaperId)
                return (
                  <div
                    key={item.key}
                    className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-line bg-bg/45 p-3 transition-colors hover:border-line-2"
                  >
                    <div className="flex items-center gap-3">
                      <div
                        className="h-11 w-18 shrink-0 overflow-hidden rounded-xl border border-line"
                        style={{ background: wp?.fallbackGradient ?? '#151820' }}
                      >
                        {wp && (
                          <WallpaperMedia wallpaper={wp} mode="thumb" />
                        )}
                      </div>
                      <div>
                        <div className="flex items-center gap-2">
                          <p className="text-[13.5px] font-semibold text-fg">
                            {wp?.title ?? item.wallpaperId}
                          </p>
                          {item.sha256 && (
                            <Badge tone="ok" className="text-[9.5px]">
                              SHA-256
                            </Badge>
                          )}
                        </div>
                        <p className="mt-0.5 font-mono text-[11px] text-fg-3 tabular-nums">
                          {formatQualityLabel(item.quality, item.customSpec)} · {item.sizeMb} MB ·{' '}
                          {item.mimeType ?? (wp?.kind === 'live' ? 'Live Loop' : 'Static')}
                        </p>
                      </div>
                    </div>

                    <div className="flex items-center gap-2">
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() =>
                          applyCachedWallpaper(item.wallpaperId, item.quality, item.customSpec)
                        }
                      >
                        <Play className="size-3" />
                        Apply
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => removeCachedItem(item.key)}
                        title="Delete from cache"
                      >
                        <Trash2 className="size-3.5 text-fg-3 hover:text-hot" />
                      </Button>
                    </div>
                  </div>
                )
              })}
            </div>
          )}
        </div>
      </Panel>
    </div>
  )
}
