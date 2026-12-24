import { useEffect, useState } from 'react'
import {
  Check,
  Download,
  Heart,
  Loader2,
  Maximize2,
  Monitor,
  Play,
  RotateCcw,
  Save,
  Sliders,
  Sun,
  Upload,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react'
import { defaultCustomization, formatQualityLabel, useVistara } from '../../state/VistaraContext'
import { validatePresetJson } from '../../lib/presetSchema'
import type {
  CustomQualitySpec,
  FitMode,
  QualityTier,
  WallpaperCustomization,
} from '../../types/vistara'
import Badge from '../ui/Badge'
import Button from '../ui/Button'
import Dialog from '../ui/Dialog'
import QualitySelector, { estimateCustomSizeMb } from '../ui/QualitySelector'
import Segmented from '../ui/Segmented'
import Select from '../ui/Select'
import Switch from '../ui/Switch'
import WallpaperMedia, { isLocalWallpaper } from './WallpaperMedia'
import { cn } from '../../lib/cn'

export default function WallpaperDetailModal() {
  const {
    selectedWallpaper,
    closeWallpaperModal,
    favorites,
    toggleFavorite,
    monitors,
    targetMonitorId,
    settings,
    isCached,
    getActiveDownload,
    downloadAndApply,
    applyLocalWallpaper,
    removeWallpaper,
    applyingWallpaperId,
    applyCachedWallpaper,
    getCustomization,
    saveCustomization,
    resetCustomization,
    pushToast,
    globalPlaybackPaused,
  } = useVistara()

  const primaryMonitor = monitors.find((m) => m.isPrimary) ?? monitors[0]
  const recommendedTier = primaryMonitor?.recommendedQuality ?? settings.defaultQuality

  const [tab, setTab] = useState<'overview' | 'studio'>('overview')
  const [quality, setQuality] = useState<QualityTier>(recommendedTier)
  const [customSpec, setCustomSpec] = useState<CustomQualitySpec>(settings.customQualitySpec)
  const [monitorTarget, setMonitorTarget] = useState<string | 'all'>(targetMonitorId)
  const [fitMode, setFitMode] = useState<FitMode>('fill')
  const [studio, setStudio] = useState<WallpaperCustomization>(() =>
    defaultCustomization(selectedWallpaper?.id ?? 'default')
  )
  const [desktopPreview, setDesktopPreview] = useState(true)
  const [expandedPreview, setExpandedPreview] = useState(false)

  useEffect(() => {
    setQuality(recommendedTier)
    setCustomSpec(settings.customQualitySpec)
    setMonitorTarget(targetMonitorId)
    setTab('overview')
    if (selectedWallpaper) {
      void getCustomization(selectedWallpaper.id).then(setStudio)
    }
  }, [
    selectedWallpaper,
    recommendedTier,
    settings.customQualitySpec,
    targetMonitorId,
    getCustomization,
  ])

  if (!selectedWallpaper) return null

  const wp = selectedWallpaper
  const isLocal = isLocalWallpaper(wp)
  const isFav = favorites.includes(wp.id)
  const cached = isCached(wp.id, quality, customSpec)
  const activeDl = getActiveDownload(wp.id)
  const isApplying = applyingWallpaperId === wp.id
  const isAppliedOnAnyMonitor = monitors.some((m) => m.activeWallpaperId === wp.id)
  const estimatedMb =
    quality === 'custom'
      ? estimateCustomSizeMb(customSpec, wp.sizesMb['4k'], wp.kind === 'live')
      : wp.sizesMb[quality]

  const monitorOptions = [
    { value: 'all', label: `All Monitors (${monitors.length})` },
    ...monitors.map((m) => ({ value: m.id, label: m.name })),
  ]

  const handlePrimaryAction = () => {
    if (isLocal) {
      applyLocalWallpaper(wp, quality, customSpec, monitorTarget, {
        fitMode,
        volume: studio.volume,
        muted: studio.muted,
        speed: studio.speed,
        mouseInteractive: studio.mouseInteractive,
      })
      return
    }
    if (cached) {
      applyCachedWallpaper(wp.id, quality, customSpec, monitorTarget, fitMode)
    } else {
      downloadAndApply(wp, quality, customSpec, monitorTarget, {
        fitMode,
        volume: studio.volume,
        muted: studio.muted,
        speed: studio.speed,
        mouseInteractive: studio.mouseInteractive,
      })
    }
  }

  const handleExportPreset = () => {
    const json = JSON.stringify(studio, null, 2)
    void navigator.clipboard?.writeText(json)
    pushToast('Preset JSON copied to clipboard', wp.title, 'success')
  }

  const handleImportPreset = async () => {
    try {
      const text = await navigator.clipboard?.readText()
      if (!text) {
        pushToast('Clipboard is empty', wp.title, 'error')
        return
      }
      const res = validatePresetJson(text, wp.id, defaultCustomization(wp.id))
      if (!res.ok) {
        pushToast('Invalid preset JSON', res.error, 'error')
        return
      }
      setStudio(res.value)
      await saveCustomization(res.value)
    } catch {
      pushToast('Could not read preset from clipboard', wp.title, 'error')
    }
  }

  const previewFilter = `blur(${studio.blurPx}px) brightness(${studio.brightness}) contrast(${studio.contrast}) saturate(${studio.saturation}) hue-rotate(${studio.hueDeg}deg)`

  return (
    <Dialog
      onClose={closeWallpaperModal}
      labelledBy="wallpaper-detail-title"
      className={cn('overflow-hidden p-0', expandedPreview ? 'max-w-6xl' : 'max-w-5xl')}
    >
      <div className="grid grid-cols-1 lg:grid-cols-[1.35fr_1fr]">
        {/* Interactive Preview Stage */}
        <div
          className="relative flex min-h-[340px] flex-col justify-between overflow-hidden bg-black/50 lg:min-h-[560px]"
          style={{ background: wp.fallbackGradient }}
        >
          <WallpaperMedia
            wallpaper={wp}
            mode="detail"
            fitMode={fitMode}
            filter={previewFilter}
            muted={studio.muted}
            volume={studio.volume}
            speed={studio.speed}
            globalPlaybackPaused={globalPlaybackPaused}
            className="absolute inset-0 transition-[filter] duration-150"
          />

          {studio.overlayText.trim() && (
            <div
              style={{ opacity: studio.overlayOpacity }}
              className="pointer-events-none absolute top-14 right-6 z-10 max-w-[60%] text-right font-display text-[22px] font-bold tracking-tight text-white drop-shadow-lg"
            >
              {studio.overlayText}
            </div>
          )}

          <div className="relative z-10 flex items-center justify-between gap-2 p-4">
            <div className="flex items-center gap-2">
              {wp.kind === 'live' ? (
                <Badge tone="live" className="border-white/15 bg-black/60 text-white">
                  <span className="live-dot" />
                  LIVE · {wp.fps ?? 60} FPS
                </Badge>
              ) : (
                <Badge className="border-white/15 bg-black/60 text-white">
                  STATIC · {wp.nativeResolution}
                </Badge>
              )}
              {cached && !isLocal && (
                <Badge tone="ok" className="border-ok/40 bg-black/60">
                  <Check className="size-3" />
                  CACHED
                </Badge>
              )}
              {isLocal && (
                <Badge tone="info" className="border-info/40 bg-black/60">
                  LOCAL
                </Badge>
              )}
              {wp.fileMissing && (
                <Badge tone="warn" className="border-amber-400/50 bg-black/70 text-amber-200">
                  FILE MISSING
                </Badge>
              )}
            </div>

            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => setDesktopPreview((v) => !v)}
                className={cn(
                  'inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-full border px-3 text-[11.5px] font-medium backdrop-blur-md transition-colors',
                  desktopPreview
                    ? 'border-white/30 bg-white/15 text-white'
                    : 'border-white/15 bg-black/45 text-white/80 hover:text-white'
                )}
              >
                <Monitor className="size-3.5" />
                Desktop Preview
              </button>
              <button
                type="button"
                onClick={() => setExpandedPreview((v) => !v)}
                className="flex size-8 cursor-pointer items-center justify-center rounded-full border border-white/15 bg-black/45 text-white/85 backdrop-blur-md transition-colors hover:text-white"
                title="Toggle wide preview"
              >
                <Maximize2 className="size-3.5" />
              </button>
            </div>
          </div>

          {desktopPreview && (
            <div className="pointer-events-none relative z-10 flex flex-1 flex-col justify-between p-5">
              <div className="mt-2 ml-2 w-[230px] rounded-2xl border border-white/20 bg-black/35 p-3.5 text-white shadow-pop backdrop-blur-xl">
                <div className="flex items-center justify-between text-[11px] text-white/80">
                  <span>Desktop Preview</span>
                  <Sun className="size-3.5 text-white/85" />
                </div>
                <p className="mt-1 font-display text-[30px] leading-none font-bold tracking-tight tabular-nums">
                  18:55
                </p>
                <p className="mt-1.5 font-mono text-[10px] text-white/70">
                  {formatQualityLabel(quality, customSpec)} · {fitMode.toUpperCase()}
                </p>
              </div>

              <div className="mx-auto mb-1 flex h-9 w-[280px] items-center justify-center gap-3 rounded-2xl border border-white/18 bg-black/45 px-4 backdrop-blur-xl">
                <span className="size-3.5 rounded-[4px] bg-white/85" />
                <span className="size-3.5 rounded-full bg-white/35" />
                <span className="size-3.5 rounded-[4px] bg-white/35" />
                <span className="size-3.5 rounded-[4px] bg-white/35" />
                <span className="h-3.5 w-px bg-white/20" />
                <span className="font-mono text-[10px] text-white/75 tabular-nums">6:55 PM</span>
              </div>
            </div>
          )}
        </div>

        {/* Right Panel: Overview / Customize Studio */}
        <div className="flex flex-col justify-between border-t border-line bg-surface/90 p-5 lg:border-t-0 lg:border-l">
          <div className="space-y-4">
            <div className="flex items-start justify-between gap-3">
              <div>
                <p className="kicker">
                  {wp.category} · {wp.aspectRatio}
                </p>
                <h2
                  id="wallpaper-detail-title"
                  className="mt-0.5 font-display text-[21px] font-bold tracking-[-0.025em] text-fg"
                >
                  {wp.title}
                </h2>
                <p className="mt-0.5 text-[12px] text-fg-3">
                  by <span className="font-medium text-fg-2">{wp.author}</span> · {wp.license}
                </p>
              </div>

              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => toggleFavorite(wp.id)}
                  className={cn(
                    'flex size-8.5 cursor-pointer items-center justify-center rounded-full border transition-colors',
                    isFav
                      ? 'border-hot/40 bg-hot/15 text-hot'
                      : 'border-line-2 bg-bg/60 text-fg-3 hover:text-fg'
                  )}
                  aria-label="Toggle favorite"
                >
                  <Heart className={cn('size-4', isFav && 'fill-current')} />
                </button>
                <button
                  type="button"
                  onClick={closeWallpaperModal}
                  className="flex size-8.5 cursor-pointer items-center justify-center rounded-full border border-line-2 bg-bg/60 text-fg-3 transition-colors hover:text-fg"
                  aria-label="Close modal"
                >
                  <X className="size-4" />
                </button>
              </div>
            </div>

            <Segmented
              size="sm"
              label="Wallpaper modal mode"
              value={tab}
              onChange={setTab}
              options={[
                { value: 'overview', label: 'Overview' },
                { value: 'studio', label: 'Customize Studio', icon: Sliders },
              ]}
            />

            {tab === 'overview' ? (
              <div className="space-y-4">
                <div className="space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[12px] font-semibold text-fg-2">
                      Select Quality{' '}
                      <span className="font-mono text-[10.5px] font-normal text-fg-3">
                        (Rec: {formatQualityLabel(recommendedTier)})
                      </span>
                    </span>
                    <span className="font-mono text-[11px] text-fg-3 tabular-nums">
                      Est. {estimatedMb} MB
                    </span>
                  </div>
                  <QualitySelector
                    value={quality}
                    onChange={setQuality}
                    customSpec={customSpec}
                    onCustomChange={setCustomSpec}
                    sizesMb={wp.sizesMb}
                    isLive={wp.kind === 'live'}
                  />
                </div>

                <div className="grid grid-cols-2 gap-2">
                  <div className="rounded-2xl border border-line bg-bg/45 p-2.5">
                    <span className="mb-1 block text-[11px] font-medium text-fg-3">
                      Target Display
                    </span>
                    <Select
                      ariaLabel="Target monitor"
                      value={monitorTarget}
                      onChange={setMonitorTarget}
                      options={monitorOptions}
                      className="w-full"
                    />
                  </div>
                  <div className="rounded-2xl border border-line bg-bg/45 p-2.5">
                    <span className="mb-1 block text-[11px] font-medium text-fg-3">Fit Mode</span>
                    <Select
                      ariaLabel="Fit mode"
                      value={fitMode}
                      onChange={setFitMode}
                      options={[
                        { value: 'fill', label: 'Fill' },
                        { value: 'fit', label: 'Fit' },
                        { value: 'stretch', label: 'Stretch' },
                        { value: 'center', label: 'Center' },
                        { value: 'span', label: 'Span' },
                      ]}
                      className="w-full"
                    />
                  </div>
                </div>

                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5">
                    {wp.palette.map((hex) => (
                      <button
                        key={hex}
                        type="button"
                        onClick={() => {
                          void navigator.clipboard?.writeText(hex)
                          pushToast(`Copied ${hex}`)
                        }}
                        className="size-5 cursor-pointer rounded-full border border-white/20 transition-transform hover:scale-110"
                        style={{ backgroundColor: hex }}
                        title={`Copy ${hex}`}
                      />
                    ))}
                  </div>
                  <span className="font-mono text-[11px] text-fg-3">
                    {wp.nativeResolution} · {wp.downloads.toLocaleString()} dl
                  </span>
                </div>
              </div>
            ) : (
              <div className="no-scrollbar max-h-[310px] space-y-3 overflow-y-auto pr-1">
                <div className="grid grid-cols-2 gap-2.5 rounded-2xl border border-line bg-bg/45 p-3">
                  <label className="text-[11.5px] text-fg-2">
                    <span className="flex justify-between">
                      Blur <span className="font-mono">{studio.blurPx}px</span>
                    </span>
                    <input
                      type="range"
                      min={0}
                      max={20}
                      step={1}
                      value={studio.blurPx}
                      onChange={(e) => setStudio({ ...studio, blurPx: Number(e.target.value) })}
                      className="mt-1 w-full accent-fg"
                    />
                  </label>
                  <label className="text-[11.5px] text-fg-2">
                    <span className="flex justify-between">
                      Brightness <span className="font-mono">{studio.brightness.toFixed(2)}</span>
                    </span>
                    <input
                      type="range"
                      min={0.5}
                      max={1.5}
                      step={0.05}
                      value={studio.brightness}
                      onChange={(e) =>
                        setStudio({ ...studio, brightness: Number(e.target.value) })
                      }
                      className="mt-1 w-full accent-fg"
                    />
                  </label>
                  <label className="text-[11.5px] text-fg-2">
                    <span className="flex justify-between">
                      Contrast <span className="font-mono">{studio.contrast.toFixed(2)}</span>
                    </span>
                    <input
                      type="range"
                      min={0.6}
                      max={1.6}
                      step={0.05}
                      value={studio.contrast}
                      onChange={(e) => setStudio({ ...studio, contrast: Number(e.target.value) })}
                      className="mt-1 w-full accent-fg"
                    />
                  </label>
                  <label className="text-[11.5px] text-fg-2">
                    <span className="flex justify-between">
                      Saturation <span className="font-mono">{studio.saturation.toFixed(2)}</span>
                    </span>
                    <input
                      type="range"
                      min={0}
                      max={2}
                      step={0.05}
                      value={studio.saturation}
                      onChange={(e) =>
                        setStudio({ ...studio, saturation: Number(e.target.value) })
                      }
                      className="mt-1 w-full accent-fg"
                    />
                  </label>
                  <label className="text-[11.5px] text-fg-2">
                    <span className="flex justify-between">
                      Hue Shift <span className="font-mono">{studio.hueDeg}°</span>
                    </span>
                    <input
                      type="range"
                      min={-180}
                      max={180}
                      step={5}
                      value={studio.hueDeg}
                      onChange={(e) => setStudio({ ...studio, hueDeg: Number(e.target.value) })}
                      className="mt-1 w-full accent-fg"
                    />
                  </label>
                  <label className="text-[11.5px] text-fg-2">
                    <span className="flex justify-between">
                      Speed <span className="font-mono">{studio.speed.toFixed(2)}×</span>
                    </span>
                    <input
                      type="range"
                      min={0.25}
                      max={2.5}
                      step={0.25}
                      value={studio.speed}
                      onChange={(e) => setStudio({ ...studio, speed: Number(e.target.value) })}
                      className="mt-1 w-full accent-fg"
                    />
                  </label>
                  <label className="text-[11.5px] text-fg-2">
                    <span className="flex justify-between">
                      Parallax <span className="font-mono">{studio.parallaxStrength.toFixed(1)}</span>
                    </span>
                    <input
                      type="range"
                      min={0}
                      max={2}
                      step={0.2}
                      value={studio.parallaxStrength}
                      onChange={(e) =>
                        setStudio({ ...studio, parallaxStrength: Number(e.target.value) })
                      }
                      className="mt-1 w-full accent-fg"
                    />
                  </label>
                  <label className="text-[11.5px] text-fg-2">
                    <span className="flex justify-between">
                      Particles <span className="font-mono">{studio.particleCount}</span>
                    </span>
                    <input
                      type="range"
                      min={10}
                      max={240}
                      step={10}
                      value={studio.particleCount}
                      onChange={(e) =>
                        setStudio({ ...studio, particleCount: Number(e.target.value) })
                      }
                      className="mt-1 w-full accent-fg"
                    />
                  </label>
                </div>

                <div className="space-y-2 rounded-2xl border border-line bg-bg/45 p-3">
                  <input
                    type="text"
                    value={studio.overlayText}
                    onChange={(e) => setStudio({ ...studio, overlayText: e.target.value })}
                    placeholder="Optional desktop text overlay..."
                    className="h-8 w-full rounded-xl border border-line bg-surface px-2.5 text-[12px] text-fg"
                  />
                  <div className="flex items-center justify-between gap-3">
                    <button
                      type="button"
                      onClick={() => setStudio({ ...studio, muted: !studio.muted })}
                      className="inline-flex cursor-pointer items-center gap-1.5 text-[12px] font-medium text-fg-2"
                    >
                      {studio.muted ? (
                        <VolumeX className="size-3.5" />
                      ) : (
                        <Volume2 className="size-3.5" />
                      )}
                      {studio.muted ? 'Muted' : `Volume ${Math.round(studio.volume * 100)}%`}
                    </button>
                    <input
                      type="range"
                      min={0}
                      max={1}
                      step={0.05}
                      value={studio.muted ? 0 : studio.volume}
                      onChange={(e) => {
                        const v = Number(e.target.value)
                        setStudio({ ...studio, volume: v, muted: v === 0 })
                      }}
                      className="w-28 accent-fg"
                    />
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-[12px] text-fg-2">Mouse Interaction</span>
                    <Switch
                      label="Mouse Interaction"
                      checked={studio.mouseInteractive}
                      onChange={(mouseInteractive) => setStudio({ ...studio, mouseInteractive })}
                    />
                  </div>
                </div>

                <div className="flex flex-wrap gap-1.5">
                  <Button
                    variant="primary"
                    size="sm"
                    onClick={() => void saveCustomization(studio)}
                  >
                    <Save className="size-3.5" />
                    Save Preset
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => {
                      const def = defaultCustomization(wp.id)
                      setStudio(def)
                      void resetCustomization(wp.id)
                    }}
                  >
                    <RotateCcw className="size-3.5" />
                    Reset
                  </Button>
                  <Button variant="ghost" size="sm" onClick={handleExportPreset}>
                    <Download className="size-3.5" />
                    Export
                  </Button>
                  <Button variant="ghost" size="sm" onClick={() => void handleImportPreset()}>
                    <Upload className="size-3.5" />
                    Import
                  </Button>
                </div>
              </div>
            )}
          </div>

          <div className="mt-5 space-y-2.5 border-t border-line pt-4">
            {activeDl && activeDl.status !== 'completed' ? (
              <div className="rounded-2xl border border-line-2 bg-bg/70 p-3">
                <div className="flex items-center justify-between text-[12px] font-medium text-fg">
                  <span className="flex items-center gap-2">
                    <Loader2 className="size-3.5 animate-spin text-ok" />
                    Downloading {formatQualityLabel(activeDl.quality, activeDl.customSpec)}...
                  </span>
                  <span className="font-mono tabular-nums">{activeDl.progress}%</span>
                </div>
                <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-raised">
                  <div
                    className="h-full rounded-full bg-fg transition-all duration-200"
                    style={{ width: `${activeDl.progress}%` }}
                  />
                </div>
              </div>
            ) : (
              <div className="flex flex-col gap-2">
                <Button
                  variant="primary"
                  size="lg"
                  magnetic
                  disabled={Boolean(wp.fileMissing) || isApplying}
                  onClick={handlePrimaryAction}
                  className="w-full"
                >
                  {wp.fileMissing ? (
                    <>Local File Missing</>
                  ) : isApplying ? (
                    <>
                      <Loader2 className="size-4 animate-spin" />
                      Applying...
                    </>
                  ) : isLocal ? (
                    <>
                      <Play className="size-4" />
                      Apply to Desktop
                    </>
                  ) : cached ? (
                    <>
                      <Play className="size-4" />
                      Apply {formatQualityLabel(quality, customSpec)} Now
                    </>
                  ) : (
                    <>
                      <Download className="size-4" />
                      Download & Apply ({estimatedMb} MB)
                    </>
                  )}
                </Button>
                {isAppliedOnAnyMonitor && (
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => void removeWallpaper(monitorTarget)}
                    className="w-full"
                  >
                    Remove from Desktop
                  </Button>
                )}
              </div>
            )}
          </div>
        </div>
      </div>
    </Dialog>
  )
}
