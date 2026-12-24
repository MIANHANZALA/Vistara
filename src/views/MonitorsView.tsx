import { useState } from 'react'
import { Activity, Monitor, Pause, Play, RefreshCw, Sparkles } from 'lucide-react'
import { WALLPAPERS } from '../data/catalog'
import { formatQualityLabel, useVistara } from '../state/VistaraContext'
import type { FitMode, QualityTier } from '../types/vistara'
import Badge from '../components/ui/Badge'
import Button from '../components/ui/Button'
import ConfirmDialog from '../components/ui/ConfirmDialog'
import QualitySelector from '../components/ui/QualitySelector'
import Select from '../components/ui/Select'
import Switch from '../components/ui/Switch'
import { Panel, PanelHeader } from '../components/ui/Surface'
import WallpaperMedia, { isLocalWallpaper } from '../components/wallpaper/WallpaperMedia'
import { cn } from '../lib/cn'

export default function MonitorsView() {
  const {
    monitors,
    refreshMonitors,
    updateMonitor,
    downloadAndApply,
    applyLocalWallpaper,
    removeWallpaper,
    applyingWallpaperId,
    catalogItems,
    settings,
    updateSettings,
    openWallpaperModal,
    pushToast,
    setView,
    globalPlaybackPaused,
    systemMetrics,
  } = useVistara()

  const [selectedMonitorId, setSelectedMonitorId] = useState(monitors[0]?.id ?? 'display-1')
  const [identifying, setIdentifying] = useState(false)
  const [confirmRemoveAll, setConfirmRemoveAll] = useState(false)

  const selectedMonitor = monitors.find((m) => m.id === selectedMonitorId) ?? monitors[0]
  const findWp = (id: string) =>
    catalogItems.find((w) => w.id === id) ?? WALLPAPERS.find((w) => w.id === id)
  const activeWp = selectedMonitor ? findWp(selectedMonitor.activeWallpaperId) : undefined

  const handleIdentify = () => {
    setIdentifying(true)
    pushToast('Identifying Windows displays', 'Display badges shown on layout canvas')
    window.setTimeout(() => setIdentifying(false), 2400)
  }

  return (
    <div className="view-enter space-y-5 pb-8">
      {/* Header */}
      <Panel className="p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <div className="flex size-11 items-center justify-center rounded-2xl border border-line-2 bg-raised text-fg">
              <Monitor className="size-5" />
            </div>
            <div>
              <p className="kicker">Multi-Display Topology</p>
              <h1 className="font-display text-[21px] font-bold tracking-[-0.02em] text-fg">
                Monitor Management
              </h1>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            {systemMetrics && (
              <Badge tone="neutral" className="px-2.5 py-1">
                <Activity className="size-3 text-ok" />
                CPU {systemMetrics.cpuUsagePct.toFixed(1)}% · RAM {systemMetrics.memoryUsedMb} MB
                {typeof systemMetrics.netRxKbps === 'number'
                  ? ` · Net ${systemMetrics.netRxKbps.toFixed(0)}KB/s`
                  : ''}
              </Badge>
            )}

            <div className="flex items-center gap-2.5 rounded-full border border-line-2 bg-bg/50 px-3.5 py-1.5">
              <span className="text-[12px] font-medium text-fg-2">Span Across Displays</span>
              <Switch
                label="Span wallpaper across all displays"
                checked={settings.spanAcrossMonitors}
                onChange={(spanAcrossMonitors) => {
                  updateSettings({ spanAcrossMonitors })
                  pushToast(
                    spanAcrossMonitors
                      ? 'Span mode enabled'
                      : 'Independent per-monitor mode enabled'
                  )
                }}
              />
            </div>

            <Button variant="secondary" size="sm" onClick={() => void refreshMonitors()}>
              <RefreshCw className="size-3.5" />
              Refresh
            </Button>

            <Button variant="secondary" size="sm" onClick={handleIdentify}>
              <Sparkles className="size-3.5" />
              Identify
            </Button>

            <Button variant="secondary" size="sm" onClick={() => setConfirmRemoveAll(true)}>
              Remove All
            </Button>
          </div>
        </div>
        <ConfirmDialog
          open={confirmRemoveAll}
          title="Remove all wallpapers?"
          description="This stops all active live wallpapers and restores your previous desktop background on every monitor. Imported files and library entries will not be deleted."
          confirmLabel="Remove All"
          danger
          onCancel={() => setConfirmRemoveAll(false)}
          onConfirm={() => {
            setConfirmRemoveAll(false)
            void removeWallpaper('all')
          }}
        />

        {/* Visual Monitor Canvas */}
        <div className="mt-5 rounded-2xl border border-line bg-bg/55 p-5">
          <div className="flex flex-wrap items-end justify-center gap-4">
            {monitors.map((m, idx) => {
              const wp = findWp(m.activeWallpaperId)
              const selected = m.id === selectedMonitor?.id
              const aspectWidth = m.width / m.height > 2 ? 320 : 260
              const aspectHeight = Math.round(aspectWidth / (m.width / m.height))

              return (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => setSelectedMonitorId(m.id)}
                  className="group flex cursor-pointer flex-col items-center gap-2 text-left"
                >
                  <div
                    style={{
                      width: aspectWidth,
                      height: aspectHeight,
                      background: wp?.fallbackGradient,
                    }}
                    className={cn(
                      'relative overflow-hidden rounded-xl border-2 transition-all duration-300',
                      selected
                        ? 'border-fg shadow-pop'
                        : 'border-line-2 opacity-85 hover:opacity-100'
                    )}
                  >
                    {wp && (
                      <WallpaperMedia
                        wallpaper={wp}
                        mode="thumb"
                        fitMode={m.fitMode}
                        globalPlaybackPaused={m.paused || globalPlaybackPaused}
                      />
                    )}
                    <div className="absolute inset-0 bg-gradient-to-t from-black/75 via-transparent to-black/30" />

                    <div className="absolute top-2 left-2 flex items-center gap-1.5">
                      <Badge className="bg-black/65 text-white border-white/20">
                        {idx + 1} {m.isPrimary ? '· Primary' : ''}
                      </Badge>
                    </div>

                    {identifying && (
                      <div className="absolute inset-0 flex items-center justify-center bg-black/50 backdrop-blur-[2px]">
                        <span className="font-display text-[36px] font-bold text-white">
                          {idx + 1}
                        </span>
                      </div>
                    )}

                    <div className="absolute inset-x-2.5 bottom-2 flex items-center justify-between text-[11px] text-white">
                      <span className="truncate font-semibold">{wp?.title ?? 'None'}</span>
                      <span className="font-mono text-[10px] text-white/80">
                        {formatQualityLabel(m.activeQuality, m.customSpec)}
                      </span>
                    </div>
                  </div>

                  <div className="h-2 w-12 rounded-b-md bg-line-2" />
                  <p className="font-mono text-[11px] text-fg-3">
                    {m.width}×{m.height} · {m.refreshHz}Hz
                  </p>
                </button>
              )
            })}
          </div>
        </div>
      </Panel>

      {/* Selected Display Inspector */}
      {selectedMonitor && activeWp && (
        <Panel>
          <PanelHeader
            eyebrow={selectedMonitor.isPrimary ? 'Primary Display' : 'Secondary Display'}
            title={selectedMonitor.name}
            action={
              <div className="flex items-center gap-2">
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => void removeWallpaper(selectedMonitor.id)}
                >
                  Remove Wallpaper
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() =>
                    updateMonitor(selectedMonitor.id, { paused: !selectedMonitor.paused })
                  }
                >
                  {selectedMonitor.paused ? (
                    <>
                      <Play className="size-3.5" />
                      Resume Display
                    </>
                  ) : (
                    <>
                      <Pause className="size-3.5" />
                      Pause Display
                    </>
                  )}
                </Button>
                <Button variant="primary" size="sm" onClick={() => setView('discover')}>
                  Browse Wallpapers
                </Button>
              </div>
            }
          />

          <div className="grid grid-cols-1 gap-5 p-5 pt-3 lg:grid-cols-[1.1fr_1.3fr]">
            <div className="space-y-3">
              <div
                onClick={() => openWallpaperModal(activeWp)}
                className="group relative aspect-[16/9] cursor-pointer overflow-hidden rounded-2xl border border-line"
                style={{ background: activeWp.fallbackGradient }}
              >
                <WallpaperMedia
                  wallpaper={activeWp}
                  mode="thumb"
                  fitMode={selectedMonitor.fitMode}
                  globalPlaybackPaused={globalPlaybackPaused}
                  className="transition-transform duration-500 group-hover:scale-105"
                />
                <div className="absolute inset-0 bg-gradient-to-t from-black/80 via-transparent to-transparent" />
                <div className="absolute inset-x-3.5 bottom-3 flex items-end justify-between">
                  <div>
                    <p className="text-[11px] text-white/75">Active Wallpaper</p>
                    <p className="font-display text-[17px] font-bold text-white">
                      {activeWp.title}
                    </p>
                  </div>
                  <Badge className="bg-black/60 text-white border-white/20">
                    {formatQualityLabel(selectedMonitor.activeQuality, selectedMonitor.customSpec)}
                  </Badge>
                </div>
              </div>
            </div>

            <div className="space-y-4">
              <div className="flex items-center justify-between gap-3 rounded-2xl border border-line bg-bg/45 px-4 py-3">
                <div>
                  <p className="text-[12.5px] font-semibold text-fg">Scaling / Fit Mode</p>
                  <p className="text-[11.5px] text-fg-3">
                    Controls how the wallpaper fills {selectedMonitor.width}×{selectedMonitor.height}
                  </p>
                </div>
                <Select
                  ariaLabel="Display fit mode"
                  value={selectedMonitor.fitMode}
                  onChange={(fitMode: FitMode) =>
                    updateMonitor(selectedMonitor.id, { fitMode })
                  }
                  className="w-[146px]"
                  options={[
                    { value: 'fill', label: 'Fill (Crop)' },
                    { value: 'fit', label: 'Fit (Contain)' },
                    { value: 'stretch', label: 'Stretch' },
                    { value: 'center', label: 'Center' },
                    { value: 'span', label: 'Span' },
                  ]}
                />
              </div>

              <div className="space-y-2 rounded-2xl border border-line bg-bg/45 p-4">
                <div className="flex items-center justify-between">
                  <p className="text-[12.5px] font-semibold text-fg">Display Quality Override</p>
                  <span className="font-mono text-[11px] text-fg-3">
                    {formatQualityLabel(selectedMonitor.activeQuality, selectedMonitor.customSpec)}
                  </span>
                </div>
                <QualitySelector
                  value={selectedMonitor.activeQuality}
                  onChange={(tier: QualityTier) => {
                    const spec = selectedMonitor.customSpec ?? settings.customQualitySpec
                    updateMonitor(selectedMonitor.id, { activeQuality: tier, customSpec: spec })
                    if (isLocalWallpaper(activeWp)) {
                      applyLocalWallpaper(activeWp, tier, spec, selectedMonitor.id, {
                        fitMode: selectedMonitor.fitMode,
                      })
                    } else {
                      downloadAndApply(activeWp, tier, spec, selectedMonitor.id)
                    }
                  }}
                  customSpec={selectedMonitor.customSpec ?? settings.customQualitySpec}
                  onCustomChange={(spec) =>
                    updateMonitor(selectedMonitor.id, { customSpec: spec })
                  }
                  sizesMb={activeWp.sizesMb}
                  isLive={activeWp.kind === 'live'}
                />
                {selectedMonitor.activeQuality === 'custom' && selectedMonitor.customSpec && (
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={applyingWallpaperId === activeWp.id}
                    onClick={() => {
                      const spec = selectedMonitor.customSpec ?? settings.customQualitySpec
                      if (isLocalWallpaper(activeWp)) {
                        applyLocalWallpaper(activeWp, 'custom', spec, selectedMonitor.id, {
                          fitMode: selectedMonitor.fitMode,
                        })
                      } else {
                        downloadAndApply(activeWp, 'custom', spec, selectedMonitor.id)
                      }
                    }}
                  >
                    Apply {selectedMonitor.customSpec.width}×{selectedMonitor.customSpec.height} @{' '}
                    {selectedMonitor.customSpec.fps} FPS
                  </Button>
                )}
              </div>

              <div className="flex items-center justify-between gap-3 rounded-2xl border border-line bg-bg/45 px-4 py-3">
                <div>
                  <p className="text-[12.5px] font-semibold text-fg">Display Audio Volume</p>
                  <p className="text-[11.5px] text-fg-3">
                    {Math.round((selectedMonitor.volume ?? 0) * 100)}%
                  </p>
                </div>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={selectedMonitor.volume ?? 0}
                  onChange={(e) =>
                    updateMonitor(selectedMonitor.id, { volume: Number(e.target.value) })
                  }
                  className="w-32 cursor-pointer accent-fg"
                />
              </div>
            </div>
          </div>
        </Panel>
      )}
    </div>
  )
}
