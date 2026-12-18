import { useMemo, useState } from 'react'
import {
  Compass,
  Download,
  FolderKanban,
  Heart,
  Image,
  Monitor,
  Pause,
  Play,
  Search,
  Settings,
  Sparkles,
} from 'lucide-react'
import { WALLPAPERS } from '../../data/catalog'
import { useVistara } from '../../state/VistaraContext'
import Dialog from '../ui/Dialog'

export default function CommandPalette() {
  const {
    commandOpen,
    setCommandOpen,
    setView,
    openWallpaperModal,
    globalPlaybackPaused,
    toggleGlobalPlayback,
  } = useVistara()
  const [query, setQuery] = useState('')

  const matches = useMemo(() => {
    const q = query.trim().toLowerCase()
    if (!q) return WALLPAPERS.slice(0, 6)
    return WALLPAPERS.filter(
      (w) =>
        w.title.toLowerCase().includes(q) ||
        w.category.toLowerCase().includes(q) ||
        w.author.toLowerCase().includes(q) ||
        w.tags.some((t) => t.toLowerCase().includes(q))
    ).slice(0, 8)
  }, [query])

  if (!commandOpen) return null

  const close = () => {
    setCommandOpen(false)
    setQuery('')
  }

  const navActions = [
    { label: 'Go to Discover', icon: Compass, action: () => setView('discover') },
    { label: 'Go to Live Wallpapers', icon: Sparkles, action: () => setView('live') },
    { label: 'Go to Static Wallpapers', icon: Image, action: () => setView('static') },
    { label: 'Go to Collections', icon: FolderKanban, action: () => setView('collections') },
    { label: 'Go to Playlists', icon: Compass, action: () => setView('playlists') },
    { label: 'Go to Favorites', icon: Heart, action: () => setView('favorites') },
    { label: 'Go to Downloads & Cache', icon: Download, action: () => setView('downloads') },
    { label: 'Go to Monitor Management', icon: Monitor, action: () => setView('monitors') },
    { label: 'Go to Settings', icon: Settings, action: () => setView('settings') },
    {
      label: globalPlaybackPaused ? 'Resume Live Wallpapers' : 'Pause Live Wallpapers',
      icon: globalPlaybackPaused ? Play : Pause,
      action: toggleGlobalPlayback,
    },
  ]

  const filteredNav = query.trim()
    ? navActions.filter((a) => a.label.toLowerCase().includes(query.trim().toLowerCase()))
    : navActions.slice(0, 4)

  return (
    <Dialog onClose={close} align="top" className="max-w-xl p-2">
      <div className="flex items-center gap-2.5 border-b border-line px-3 py-2.5">
        <Search className="size-4 text-fg-3" />
        <input
          autoFocus
          type="text"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Jump to wallpaper, view, or action..."
          className="w-full bg-transparent text-[13.5px] text-fg placeholder:text-fg-3 focus:outline-none"
        />
        <span className="rounded-md border border-line bg-raised px-1.5 py-0.5 font-mono text-[10px] text-fg-3">
          ESC
        </span>
      </div>

      <div className="max-h-[380px] space-y-3 overflow-y-auto p-2">
        {filteredNav.length > 0 && (
          <div>
            <p className="px-2 pb-1 text-[11px] font-semibold text-fg-3 uppercase">Quick Actions</p>
            <div className="space-y-0.5">
              {filteredNav.map((item) => {
                const Icon = item.icon
                return (
                  <button
                    key={item.label}
                    type="button"
                    onClick={() => {
                      item.action()
                      close()
                    }}
                    className="flex w-full cursor-pointer items-center gap-2.5 rounded-xl px-2.5 py-2 text-left text-[12.5px] text-fg-2 transition-colors hover:bg-[var(--g-ghost-hover)] hover:text-fg"
                  >
                    <Icon className="size-3.5 text-fg-3" />
                    <span>{item.label}</span>
                  </button>
                )
              })}
            </div>
          </div>
        )}

        <div>
          <p className="px-2 pb-1 text-[11px] font-semibold text-fg-3 uppercase">Wallpapers</p>
          {matches.length === 0 ? (
            <p className="px-2.5 py-4 text-center text-[12px] text-fg-3">
              No wallpapers match "{query}"
            </p>
          ) : (
            <div className="space-y-1">
              {matches.map((wp) => (
                <button
                  key={wp.id}
                  type="button"
                  onClick={() => {
                    openWallpaperModal(wp)
                    close()
                  }}
                  className="flex w-full cursor-pointer items-center gap-3 rounded-xl px-2 py-1.5 text-left transition-colors hover:bg-[var(--g-ghost-hover)]"
                >
                  <div
                    className="h-9 w-14 shrink-0 overflow-hidden rounded-lg border border-line"
                    style={{ background: wp.fallbackGradient }}
                  >
                    <img src={wp.imageUrl} alt={wp.title} className="size-full object-cover" />
                  </div>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[13px] font-medium text-fg">{wp.title}</p>
                    <p className="truncate text-[11px] text-fg-3">
                      {wp.author} · {wp.category}
                    </p>
                  </div>
                  <span className="rounded-full border border-line bg-bg/60 px-2 py-0.5 font-mono text-[10px] text-fg-3">
                    {wp.kind === 'live' ? `LIVE ${wp.fps}fps` : wp.nativeResolution}
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
    </Dialog>
  )
}
