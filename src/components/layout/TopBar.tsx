import { Download, FolderPlus, Monitor, Moon, Search, Settings, Sun } from 'lucide-react'
import { formatQualityLabel, useVistara } from '../../state/VistaraContext'
import BrandLogo from '../ui/BrandLogo'
import Select from '../ui/Select'
import { cn } from '../../lib/cn'

export default function TopBar() {
  const {
    view,
    setView,
    filters,
    setFilters,
    setCommandOpen,
    monitors,
    targetMonitorId,
    setTargetMonitorId,
    downloads,
    importFromPC,
    settings,
    updateSettings,
  } = useVistara()

  const activeDownloads = downloads.filter(
    (d) => d.status === 'downloading' || d.status === 'queued' || d.status === 'paused'
  )
  const avgProgress =
    activeDownloads.length > 0
      ? Math.round(activeDownloads.reduce((s, d) => s + d.progress, 0) / activeDownloads.length)
      : 0

  const monitorOptions = [
    { value: 'all', label: `All Monitors (${monitors.length})` },
    ...monitors.map((m) => ({
      value: m.id,
      label: `${m.name.split('·')[0].trim()} (${formatQualityLabel(m.activeQuality, m.customSpec)})`,
    })),
  ]

  return (
    <header className="sticky top-0 z-30 shrink-0 px-3 pt-3 select-none">
      <div className="glass flex h-14 items-center gap-3 rounded-full pr-2.5 pl-4 transition-[background-color,box-shadow] duration-400 ease-brand">
        {/* Brand */}
        <button
          type="button"
          onClick={() => setView('discover')}
          className="flex shrink-0 cursor-pointer items-center gap-2.5 text-left"
          title="Vistara — Open-Source Wallpaper Engine"
        >
          <BrandLogo size={28} subtitle="" />
          <span className="hidden h-4 w-px bg-line-2 sm:block" />
        </button>

        {/* Target Display Selector */}
        <div className="hidden items-center gap-1.5 md:flex">
          <Monitor className="size-3.5 text-fg-3" />
          <Select
            ariaLabel="Target monitor for quick apply"
            options={monitorOptions}
            value={targetMonitorId}
            onChange={setTargetMonitorId}
            className="w-[215px]"
          />
        </div>

        <div className="flex-1" />

        {/* Search Trigger / Inline Query */}
        <div className="relative flex w-full max-w-[320px] items-center">
          <Search className="pointer-events-none absolute left-3 size-3.5 text-fg-3" />
          <input
            type="text"
            value={filters.query}
            onChange={(e) => {
              setFilters({ query: e.target.value })
              if (view === 'monitors' || view === 'settings' || view === 'downloads') {
                setView('discover')
              }
            }}
            placeholder="Search wallpapers, tags, authors..."
            className="h-8.5 w-full rounded-full border border-line-2 bg-bg/60 pr-14 pl-8.5 text-[12.5px] text-fg placeholder:text-fg-3 transition-colors hover:border-[var(--g-ghost-border)]"
          />
          <button
            type="button"
            onClick={() => setCommandOpen(true)}
            className="absolute right-1.5 cursor-pointer rounded-full border border-line bg-raised/90 px-2 py-0.5 font-mono text-[10px] font-medium text-fg-3 transition-colors hover:text-fg"
            title="Open Quick Jump (Ctrl+K)"
          >
            Ctrl K
          </button>
        </div>

        {/* Add from PC */}
        <button
          type="button"
          onClick={() => void importFromPC()}
          className="flex h-8.5 shrink-0 cursor-pointer items-center gap-1.5 rounded-full border border-line-2 bg-bg/50 px-3 text-[12px] font-medium text-fg-2 transition-colors hover:border-[var(--g-ghost-border)] hover:text-fg"
          title="Import wallpaper from your PC"
        >
          <FolderPlus className="size-3.5" />
          <span className="hidden lg:inline">Add from PC</span>
        </button>

        {/* Downloads Status Pill */}
        <button
          type="button"
          onClick={() => setView('downloads')}
          className={cn(
            'relative flex h-8.5 shrink-0 cursor-pointer items-center gap-2 rounded-full border px-3 text-[12px] font-medium transition-all duration-250',
            view === 'downloads'
              ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
              : 'border-line-2 bg-bg/50 text-fg-2 hover:border-[var(--g-ghost-border)] hover:text-fg'
          )}
          title="Download Manager & Cache"
        >
          <Download className={cn('size-3.5', activeDownloads.length > 0 && 'text-ok')} />
          <span className="hidden sm:inline">
            {activeDownloads.length > 0 ? `Downloading ${avgProgress}%` : 'Downloads'}
          </span>
          {activeDownloads.length > 0 && (
            <span className="rounded-full bg-ok/15 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-ok tabular-nums">
              {activeDownloads.length}
            </span>
          )}
        </button>

        {/* Theme Switch */}
        <button
          type="button"
          onClick={() =>
            updateSettings({ theme: settings.theme === 'dark' ? 'light' : 'dark' })
          }
          className="flex size-8.5 shrink-0 cursor-pointer items-center justify-center rounded-full border border-line-2 bg-bg/50 text-fg-2 transition-colors hover:border-[var(--g-ghost-border)] hover:text-fg"
          title={`Switch to ${settings.theme === 'dark' ? 'light' : 'dark'} mode`}
          aria-label="Toggle color theme"
        >
          {settings.theme === 'dark' ? <Sun className="size-3.5" /> : <Moon className="size-3.5" />}
        </button>

        {/* Settings */}
        <button
          type="button"
          onClick={() => setView('settings')}
          className={cn(
            'flex size-8.5 shrink-0 cursor-pointer items-center justify-center rounded-full border transition-colors',
            view === 'settings'
              ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
              : 'border-line-2 bg-bg/50 text-fg-2 hover:border-[var(--g-ghost-border)] hover:text-fg'
          )}
          title="Settings"
          aria-label="Open Settings"
        >
          <Settings className="size-3.5" />
        </button>
      </div>
    </header>
  )
}
