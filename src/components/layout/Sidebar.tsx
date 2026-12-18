import { useLayoutEffect, useRef, useState } from 'react'
import {
  Compass,
  Download,
  FolderKanban,
  Heart,
  Image,
  ListMusic,
  Monitor,
  Pause,
  Play,
  Settings,
  Sparkles,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { WALLPAPERS } from '../../data/catalog'
import { formatQualityLabel, useVistara } from '../../state/VistaraContext'
import type { NavView } from '../../types/vistara'
import { cn } from '../../lib/cn'

interface NavItem {
  id: NavView
  label: string
  icon: LucideIcon
  badge?: string | number
}

export default function Sidebar() {
  const {
    view,
    setView,
    setSelectedCollectionId,
    favorites,
    downloads,
    cached,
    playlists,
    cacheUsedMb,
    monitors,
    globalPlaybackPaused,
    toggleGlobalPlayback,
    settings,
    openWallpaperModal,
  } = useVistara()

  const rootRef = useRef<HTMLDivElement>(null)
  const [thumb, setThumb] = useState<{ y: number; h: number } | null>(null)

  const activeDownloads = downloads.filter(
    (d) => d.status === 'downloading' || d.status === 'queued' || d.status === 'paused'
  ).length

  useLayoutEffect(() => {
    const root = rootRef.current
    if (!root) return
    const place = () => {
      const el = root.querySelector<HTMLElement>('[data-nav-on="true"]')
      if (el) setThumb({ y: el.offsetTop, h: el.offsetHeight })
      else setThumb(null)
    }
    place()
    const ro = new ResizeObserver(place)
    ro.observe(root)
    return () => ro.disconnect()
  }, [view])

  const browseItems: NavItem[] = [
    { id: 'discover', label: 'Discover', icon: Compass },
    { id: 'live', label: 'Live Wallpapers', icon: Sparkles },
    { id: 'static', label: 'Static Wallpapers', icon: Image },
    { id: 'collections', label: 'Collections', icon: FolderKanban },
  ]

  const libraryItems: NavItem[] = [
    { id: 'playlists', label: 'Playlists', icon: ListMusic, badge: playlists.length },
    { id: 'favorites', label: 'Favorites', icon: Heart, badge: favorites.length },
    {
      id: 'downloads',
      label: 'Downloads',
      icon: Download,
      badge: activeDownloads > 0 ? `${activeDownloads} active` : cached.length,
    },
  ]

  const systemItems: NavItem[] = [
    { id: 'monitors', label: 'Monitors', icon: Monitor, badge: monitors.length },
    { id: 'settings', label: 'Settings', icon: Settings },
  ]

  const primaryMonitor = monitors.find((m) => m.isPrimary) ?? monitors[0]
  const activeWallpaper = WALLPAPERS.find((w) => w.id === primaryMonitor?.activeWallpaperId)

  const maxCacheMb = settings.maxCacheGb * 1024
  const cachePct = Math.min(100, Math.round((cacheUsedMb / maxCacheMb) * 100))

  const handleNav = (id: NavView) => {
    if (id === 'collections') setSelectedCollectionId(null)
    setView(id)
  }

  const renderGroup = (label: string, items: NavItem[]) => (
    <div className="space-y-0.5">
      <p className="mb-1.5 px-3 text-[11px] font-semibold tracking-wider text-fg-3 uppercase">
        {label}
      </p>
      <nav aria-label={label} className="space-y-0.5">
        {items.map((item) => {
          const Icon = item.icon
          const active = view === item.id
          return (
            <button
              key={item.id}
              type="button"
              data-nav-on={active ? 'true' : undefined}
              onClick={() => handleNav(item.id)}
              className={cn(
                'group relative z-10 flex h-9 w-full cursor-pointer items-center gap-3 rounded-xl px-3 text-[13px] font-medium transition-colors duration-250 ease-brand',
                active
                  ? 'font-semibold text-fg'
                  : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'
              )}
            >
              <Icon
                className={cn(
                  'size-4 shrink-0 transition-transform duration-250 ease-brand group-hover:scale-105',
                  active ? 'text-fg' : 'text-fg-3 group-hover:text-fg-2'
                )}
              />
              <span className="truncate">{item.label}</span>
              {item.badge !== undefined && (
                <span className="ml-auto rounded-full border border-line bg-bg/60 px-1.5 py-0.5 font-mono text-[10px] text-fg-3 tabular-nums">
                  {item.badge}
                </span>
              )}
            </button>
          )
        })}
      </nav>
    </div>
  )

  return (
    <aside className="glass flex w-[236px] shrink-0 flex-col overflow-hidden rounded-[24px] select-none">
      <div
        ref={rootRef}
        className="no-scrollbar relative flex h-full flex-col gap-5 overflow-y-auto px-3 py-4"
      >
        {/* Gliding active nav thumb */}
        {thumb && (
          <span
            aria-hidden="true"
            className="pointer-events-none absolute right-3 left-3 z-0 rounded-xl border border-[var(--g-chip-border)] bg-bg shadow-[inset_0_1px_0_var(--g-rim),0_6px_18px_-6px_rgb(0_0_0/0.22)] transition-[transform,height] duration-450 ease-brand"
            style={{ top: 0, height: thumb.h, transform: `translateY(${thumb.y}px)` }}
          >
            <span className="absolute top-2 bottom-2 -left-px w-[3px] rounded-r-full bg-fg" />
          </span>
        )}

        {renderGroup('Browse', browseItems)}
        {renderGroup('Library', libraryItems)}
        {renderGroup('System', systemItems)}

        <div className="mt-auto space-y-2.5 pt-2">
          {/* Now Applied Mini Card */}
          {activeWallpaper && primaryMonitor && (
            <div className="rounded-2xl border border-line bg-bg/65 p-2.5">
              <div className="flex items-center justify-between gap-2 pb-2">
                <span className="flex items-center gap-1.5 text-[11px] font-semibold text-fg-2">
                  <span
                    className={cn(
                      'inline-block size-1.5 rounded-full',
                      globalPlaybackPaused ? 'bg-warn' : 'bg-ok'
                    )}
                  />
                  {globalPlaybackPaused ? 'Paused' : 'Now Applied'}
                </span>
                <button
                  type="button"
                  onClick={toggleGlobalPlayback}
                  className="flex size-6 cursor-pointer items-center justify-center rounded-lg border border-line bg-raised text-fg-2 transition-colors hover:text-fg"
                  title={globalPlaybackPaused ? 'Resume live playback' : 'Pause live playback'}
                >
                  {globalPlaybackPaused ? (
                    <Play className="size-3" />
                  ) : (
                    <Pause className="size-3" />
                  )}
                </button>
              </div>

              <button
                type="button"
                onClick={() => openWallpaperModal(activeWallpaper)}
                className="group relative block aspect-[16/9] w-full cursor-pointer overflow-hidden rounded-xl border border-line"
                style={{ background: activeWallpaper.fallbackGradient }}
              >
                <img
                  src={activeWallpaper.imageUrl}
                  alt={activeWallpaper.title}
                  className={cn(
                    'size-full object-cover transition-transform duration-500 group-hover:scale-105',
                    activeWallpaper.kind === 'live' && !globalPlaybackPaused && 'live-ambient-motion'
                  )}
                />
                <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/80 via-black/35 to-transparent p-2 text-left">
                  <p className="truncate text-[11.5px] font-semibold text-white">
                    {activeWallpaper.title}
                  </p>
                  <p className="font-mono text-[10px] text-white/75">
                    {formatQualityLabel(primaryMonitor.activeQuality, primaryMonitor.customSpec)} ·{' '}
                    {primaryMonitor.name.split('·')[0].trim()}
                  </p>
                </div>
              </button>
            </div>
          )}

          {/* Cache Footprint */}
          <button
            type="button"
            onClick={() => setView('downloads')}
            className="w-full cursor-pointer rounded-2xl border border-line bg-bg/50 p-2.5 text-left transition-colors hover:border-line-2"
          >
            <div className="flex items-center justify-between text-[11px]">
              <span className="font-medium text-fg-3">Local Cache</span>
              <span className="font-mono text-fg-2 tabular-nums">
                {cacheUsedMb} MB / {settings.maxCacheGb} GB
              </span>
            </div>
            <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-raised">
              <div
                className="h-full rounded-full bg-fg/75 transition-all duration-500"
                style={{ width: `${Math.max(3, cachePct)}%` }}
              />
            </div>
          </button>
        </div>
      </div>
    </aside>
  )
}
