import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react'
import { INITIAL_CACHE, INITIAL_MONITORS, WALLPAPERS } from '../data/catalog'
import { safeFiniteNumber } from '../lib/presetSchema'
import { estimateCustomSizeMb } from '../components/ui/QualitySelector'
import {
  advanceActivePlaylistIPC,
  applyWallpaperToEngineDetailed,
  clearAllCacheIPC,
  clearUnusedCacheIPC,
  deleteCacheItemIPC,
  deletePlaylistIPC,
  deleteScheduleIPC,
  fetchMonitors,
  getEffectiveEngineConfig,
  getFavoritesIPC,
  getRendererCapabilities,
  getRuntimeDiagnosticsIPC,
  getSettingsIPC,
  getWallpaperCustomizationIPC,
  importLocalWallpaperIPC,
  installPluginIPC,
  isTauriRuntime,
  listCacheIPC,
  listImportedWallpapersIPC,
  listPlaylistsIPC,
  listPluginsIPC,
  listSchedulesIPC,
  listenSafe,
  pauseDownloadIPC,
  pickLocalWallpaperFileIPC,
  refreshMonitors as refreshMonitorsIPC,
  removeImportedWallpaperIPC,
  removePluginIPC,
  removeWallpaperFromEngine,
  resetWallpaperCustomizationIPC,
  resumeDownloadIPC,
  cancelDownloadIPC,
  savePlaylistIPC,
  saveScheduleIPC,
  saveSettingsIPC,
  saveWallpaperCustomizationIPC,
  searchCatalogIPC,
  setEnginePlaybackPaused,
  setPluginEnabledIPC,
  startDownloadIPC,
  toAssetUrl,
  toggleFavoriteIPC,
  updateMonitorConfigIPC,
  verifyCacheIntegrityIPC,
} from '../lib/tauriBridge'
import { isLocalWallpaper } from '../components/wallpaper/WallpaperMedia'
import type {
  AppSettings,
  AutomationSchedule,
  CachedWallpaper,
  CustomQualitySpec,
  DownloadItem,
  EffectiveEngineConfig,
  FitMode,
  ImportedWallpaperRecord,
  InstalledPlugin,
  MonitorConfig,
  NavView,
  PlaylistRecord,
  QualityTier,
  RendererCapabilities,
  RuntimeDiagnostics,
  SearchFilters,
  SystemMetrics,
  ToastMessage,
  Wallpaper,
  WallpaperCustomization,
} from '../types/vistara'

const STORAGE_KEY = 'vistara.desktop.state.v2'

const DEFAULT_SETTINGS: AppSettings = {
  theme: 'dark',
  reducedMotion: false,
  launchOnStartup: false,
  minimizeToTray: true,
  defaultQuality: '4k',
  customQualitySpec: { width: 3840, height: 2160, fps: 60 },
  performanceProfile: 'balanced',
  pauseOnFullscreen: true,
  pauseOnBattery: true,
  hardwareAcceleration: true,
  fpsCap: 60,
  cacheDirectory: 'C:\\Users\\Public\\AppData\\Local\\Vistara\\Cache',
  maxCacheGb: 8,
  autoPruneCache: true,
  concurrentDownloads: 2,
  spanAcrossMonitors: false,
  volume: 0.35,
  muted: true,
  wallhavenApiKey: '',
  gpuPreference: 'auto',
  scheduleSuspended: false,
  transitionType: 'fade',
  transitionDurationMs: 450,
}

export function defaultCustomization(wallpaperId: string): WallpaperCustomization {
  return {
    wallpaperId,
    blurPx: 0,
    brightness: 1,
    contrast: 1,
    saturation: 1,
    hueDeg: 0,
    speed: 1,
    parallaxStrength: 1,
    particleCount: 70,
    mouseInteractive: true,
    volume: 0.35,
    muted: true,
    overlayText: '',
    overlayOpacity: 0.85,
  }
}

const DEFAULT_FILTERS: SearchFilters = {
  query: '',
  kind: 'all',
  category: 'All',
  aspectRatio: 'all',
  minResolution: 'all',
  sort: 'trending',
  provider: 'all',
}

interface PersistedState {
  favorites: string[]
  monitors: MonitorConfig[]
  cached: CachedWallpaper[]
  settings: AppSettings
  playlists: PlaylistRecord[]
}

function loadPersisted(): PersistedState {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) throw new Error('empty')
    const parsed = JSON.parse(raw) as Partial<PersistedState>
    return {
      favorites: Array.isArray(parsed.favorites)
        ? parsed.favorites
        : ['obsidian-ridges', 'carina-deep-field', 'abyssal-swell'],
      monitors:
        Array.isArray(parsed.monitors) && parsed.monitors.length > 0
          ? parsed.monitors
          : INITIAL_MONITORS,
      cached: Array.isArray(parsed.cached) ? parsed.cached : INITIAL_CACHE,
      settings: { ...DEFAULT_SETTINGS, ...(parsed.settings || {}) },
      playlists: Array.isArray(parsed.playlists) ? parsed.playlists : [],
    }
  } catch {
    return {
      favorites: ['obsidian-ridges', 'carina-deep-field', 'abyssal-swell'],
      monitors: INITIAL_MONITORS,
      cached: INITIAL_CACHE,
      settings: DEFAULT_SETTINGS,
      playlists: [
        {
          id: 'pl-day-night',
          name: 'Daylight & Nocturne Cycle',
          rotationMinutes: 30,
          shuffle: false,
          transition: 'fade',
          dayStartHour: 7,
          nightStartHour: 19,
          active: false,
          items: ['concrete-atrium-light', 'obsidian-ridges'],
        },
      ],
    }
  }
}

export function makeCacheKey(
  wallpaperId: string,
  quality: QualityTier,
  customSpec?: CustomQualitySpec
): string {
  if (quality === 'custom' && customSpec) {
    return `${wallpaperId}::custom::${customSpec.width}x${customSpec.height}@${customSpec.fps}`
  }
  return `${wallpaperId}::${quality}`
}

export function formatQualityLabel(
  quality: QualityTier,
  customSpec?: CustomQualitySpec
): string {
  if ((quality as string) === 'original') {
    return 'Original'
  }
  switch (quality) {
    case 'live-1080':
      return 'Live 1080'
    case '2k':
      return '2K'
    case '4k':
      return '4K'
    case 'custom':
      return customSpec ? `Custom ${customSpec.width}×${customSpec.height}` : 'Custom'
    default:
      return String(quality)
  }
}

interface VistaraContextValue {
  view: NavView
  setView: (v: NavView) => void
  selectedCollectionId: string | null
  setSelectedCollectionId: (id: string | null) => void
  filters: SearchFilters
  setFilters: (patch: Partial<SearchFilters>) => void
  resetFilters: () => void
  catalogItems: Wallpaper[]
  catalogLoading: boolean
  catalogNote: string | null
  refreshCatalog: () => Promise<void>
  selectedWallpaper: Wallpaper | null
  openWallpaperModal: (w: Wallpaper) => void
  closeWallpaperModal: () => void
  commandOpen: boolean
  setCommandOpen: (open: boolean) => void
  favorites: string[]
  toggleFavorite: (wallpaperId: string) => void
  monitors: MonitorConfig[]
  refreshMonitors: () => Promise<void>
  targetMonitorId: string | 'all'
  setTargetMonitorId: (id: string | 'all') => void
  updateMonitor: (monitorId: string, patch: Partial<MonitorConfig>) => void
  downloads: DownloadItem[]
  cached: CachedWallpaper[]
  cacheUsedMb: number
  isCached: (wallpaperId: string, quality: QualityTier, customSpec?: CustomQualitySpec) => boolean
  getActiveDownload: (wallpaperId: string) => DownloadItem | undefined
  downloadAndApply: (
    wallpaper: Wallpaper,
    quality: QualityTier,
    customSpec: CustomQualitySpec,
    monitorTarget?: string | 'all',
    options?: { fitMode?: FitMode; volume?: number; muted?: boolean; speed?: number; mouseInteractive?: boolean }
  ) => void
  applyLocalWallpaper: (
    wallpaper: Wallpaper,
    quality: QualityTier,
    customSpec: CustomQualitySpec,
    monitorTarget?: string | 'all',
    options?: { fitMode?: FitMode; volume?: number; muted?: boolean; speed?: number; mouseInteractive?: boolean }
  ) => void
  removeWallpaper: (monitorTarget?: string | 'all') => Promise<void>
  applyingWallpaperId: string | null
  runtimeDiagnostics: RuntimeDiagnostics | null
  refreshRuntimeDiagnostics: () => Promise<void>
  applyCachedWallpaper: (
    wallpaperId: string,
    quality: QualityTier,
    customSpec?: CustomQualitySpec,
    monitorTarget?: string | 'all',
    fitMode?: FitMode
  ) => void
  pauseDownload: (id: string) => void
  resumeDownload: (id: string) => void
  cancelDownload: (id: string) => void
  removeCachedItem: (key: string) => void
  clearUnusedCache: () => void
  clearAllCache: () => void
  verifyCacheIntegrity: () => Promise<void>
  playlists: PlaylistRecord[]
  savePlaylist: (playlist: PlaylistRecord) => void
  deletePlaylist: (id: string) => void
  advancePlaylist: () => Promise<void>
  schedules: AutomationSchedule[]
  saveSchedule: (schedule: AutomationSchedule) => void
  deleteSchedule: (id: string) => void
  getCustomization: (wallpaperId: string) => Promise<WallpaperCustomization>
  saveCustomization: (custom: WallpaperCustomization) => Promise<void>
  resetCustomization: (wallpaperId: string) => Promise<void>
  plugins: InstalledPlugin[]
  togglePluginEnabled: (pluginId: string, enabled: boolean) => void
  installPluginFromPath: (sourceDir: string) => Promise<boolean>
  removePluginById: (pluginId: string) => void
  importedWallpapers: Wallpaper[]
  importFromPC: () => Promise<void>
  removeImportedWallpaper: (id: string) => Promise<void>
  effectiveEngineConfig: EffectiveEngineConfig | null
  rendererCaps: RendererCapabilities | null
  systemMetrics: SystemMetrics | null
  globalPlaybackPaused: boolean
  toggleGlobalPlayback: () => void
  settings: AppSettings
  updateSettings: (patch: Partial<AppSettings>) => void
  toasts: ToastMessage[]
  pushToast: (title: string, detail?: string, tone?: ToastMessage['tone']) => void
  dismissToast: (id: string) => void
}

const VistaraContext = createContext<VistaraContextValue | null>(null)

export function VistaraProvider({ children }: { children: ReactNode }) {
  const initial = useMemo(() => loadPersisted(), [])

  const [view, setView] = useState<NavView>('discover')
  const [selectedCollectionId, setSelectedCollectionId] = useState<string | null>(null)
  const [filters, setFiltersState] = useState<SearchFilters>(DEFAULT_FILTERS)
  const [catalogItems, setCatalogItems] = useState<Wallpaper[]>(WALLPAPERS)
  const [wallpaperMeta, setWallpaperMeta] = useState<Wallpaper[]>(() => {
    try {
      const parsed = JSON.parse(localStorage.getItem('vistara.wallpaperMeta') ?? '{}') as Record<string, Wallpaper>
      return Object.values(parsed).filter((item) => item && typeof item.id === 'string')
    } catch { return [] }
  })
  const [catalogLoading, setCatalogLoading] = useState(false)
  const [catalogNote, setCatalogNote] = useState<string | null>(null)

  const [selectedWallpaper, setSelectedWallpaper] = useState<Wallpaper | null>(null)
  const [commandOpen, setCommandOpen] = useState(false)

  const [favorites, setFavorites] = useState<string[]>(initial.favorites)
  const [monitors, setMonitors] = useState<MonitorConfig[]>(initial.monitors)
  const [targetMonitorId, setTargetMonitorId] = useState<string | 'all'>('all')
  const [cached, setCached] = useState<CachedWallpaper[]>(initial.cached)
  const [downloads, setDownloads] = useState<DownloadItem[]>([])
  const [playlists, setPlaylists] = useState<PlaylistRecord[]>(initial.playlists)
  const [schedules, setSchedules] = useState<AutomationSchedule[]>([])
  const [plugins, setPlugins] = useState<InstalledPlugin[]>([])
  const [importedWallpapers, setImportedWallpapers] = useState<Wallpaper[]>([])
  const [effectiveEngineConfig, setEffectiveEngineConfig] =
    useState<EffectiveEngineConfig | null>(null)
  const [rendererCaps, setRendererCaps] = useState<RendererCapabilities | null>(null)
  const [systemMetrics, setSystemMetrics] = useState<SystemMetrics | null>(null)
  const [settings, setSettings] = useState<AppSettings>(initial.settings)
  const [globalPlaybackPaused, setGlobalPlaybackPaused] = useState(false)
  const [applyingWallpaperId, setApplyingWallpaperId] = useState<string | null>(null)
  const [runtimeDiagnostics, setRuntimeDiagnostics] = useState<RuntimeDiagnostics | null>(null)
  const [toasts, setToasts] = useState<ToastMessage[]>([])

  const pushToast = useCallback(
    (title: string, detail?: string, tone: ToastMessage['tone'] = 'neutral') => {
      const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`
      setToasts((prev) => [...prev.slice(-3), { id, title, detail, tone }])
      window.setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id))
      }, 3600)
    },
    []
  )

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id))
  }, [])

  const mapImportedRecord = useCallback(async (rec: ImportedWallpaperRecord): Promise<Wallpaper> => {
    const mediaUrl = await toAssetUrl(rec.filePath)
    const thumbnailUrl = rec.thumbnailPath ? await toAssetUrl(rec.thumbnailPath) : undefined
    const mb = Math.max(1, Math.round(rec.sizeBytes / (1024 * 1024)))
    const res = `${rec.width}×${rec.height}`
    const ratio =
      rec.width / Math.max(1, rec.height) >= 3.1
        ? '32:9'
        : rec.width / Math.max(1, rec.height) >= 2.0
          ? '21:9'
          : '16:9'
    return {
      id: rec.id,
      title: rec.title,
      author: 'Local PC',
      kind: rec.kind,
      liveRenderer: rec.kind === 'live' ? 'video' : undefined,
      category: 'Minimal',
      collectionIds: [],
      imageUrl: mediaUrl,
      thumbnailUrl,
      localFilePath: rec.filePath,
      mimeType: rec.mimeType,
      fileMissing: rec.fileExists === false,
      sourceType: 'local',
      featured: false,
      fallbackGradient: 'linear-gradient(135deg, #141821 0%, #242b38 100%)',
      aspectRatio: ratio,
      nativeResolution: res,
      fps: rec.kind === 'live' ? 60 : undefined,
      license: 'Local User File',
      downloads: 0,
      palette: ['#141821', '#242b38', '#8F96A4', '#E8EBF0'],
      tags: ['local-import', rec.kind],
      sizesMb: { 'live-1080': mb, '2k': mb, '4k': mb },
      provider: 'local-import',
    }
  }, [])

  // Hydrate from Tauri SQLite & Win32 Monitor API on startup
  useEffect(() => {
    void getRendererCapabilities().then(setRendererCaps)
    void getEffectiveEngineConfig().then((c) => {
      if (c) setEffectiveEngineConfig(c)
    })
    if (!isTauriRuntime()) return
    void (async () => {
      const [s, favs, mons, cacheRows, pls, scheds, plugList, impList] = await Promise.all([
        getSettingsIPC(),
        getFavoritesIPC(),
        fetchMonitors(),
        listCacheIPC(),
        listPlaylistsIPC(),
        listSchedulesIPC(),
        listPluginsIPC(),
        listImportedWallpapersIPC(),
      ])
      if (s) setSettings((prev) => ({ ...prev, ...s }))
      if (favs) setFavorites(favs)
      if (mons && mons.length > 0) setMonitors(mons)
      if (cacheRows) {
        setCached(
          cacheRows.map((c) => ({
            key: c.cacheKey,
            wallpaperId: c.wallpaperId,
            quality: c.quality,
            customSpec: c.customSpec,
            filePath: c.filePath,
            mimeType: c.mimeType,
            sha256: c.sha256,
            sizeMb: Math.max(1, Math.round(c.sizeBytes / (1024 * 1024))),
            cachedAt: c.cachedAt * 1000,
          }))
        )
      }
      if (pls && pls.length > 0) setPlaylists(pls)
      if (scheds) setSchedules(scheds)
      if (plugList) setPlugins(plugList)
      if (impList) {
        const mapped = await Promise.all(impList.map(mapImportedRecord))
        setImportedWallpapers(mapped)
      }
    })()
  }, [mapImportedRecord])

  // Listen to real Rust backend events
  useEffect(() => {
    if (!isTauriRuntime()) return
    const unlisteners: Array<() => void> = []

    void listenSafe<{
      id: string
      wallpaperId: string
      quality: QualityTier
      customSpec?: CustomQualitySpec
      targetMonitorId: string
      progress: number
      totalBytes: number
      downloadedBytes: number
      speedMbps: number
      etaSeconds: number
      status: DownloadItem['status']
      filePath?: string
      error?: string
    }>('download://progress', (evt) => {
      setDownloads((prev) => {
        const exists = prev.some((d) => d.id === evt.id)
        const totalBytes = safeFiniteNumber(evt.totalBytes, 0)
        const downloadedBytes = safeFiniteNumber(evt.downloadedBytes, 0)
        const speedMbps = safeFiniteNumber(evt.speedMbps, 0)
        const progress = Math.max(0, Math.min(100, safeFiniteNumber(evt.progress, 0)))
        const etaSeconds = Math.max(0, Math.round(safeFiniteNumber(evt.etaSeconds, 0)))
        const mapped: DownloadItem = {
          id: evt.id,
          wallpaperId: evt.wallpaperId,
          quality: evt.quality,
          customSpec: evt.customSpec,
          targetMonitorId: evt.targetMonitorId as string | 'all',
          progress,
          totalMb: Math.max(1, Math.round(totalBytes / (1024 * 1024))),
          downloadedMb: Number((downloadedBytes / (1024 * 1024)).toFixed(1)),
          speedMbps: Number(speedMbps.toFixed(1)),
          etaSeconds,
          status: evt.status,
          autoApply: true,
          addedAt: Date.now(),
          error: evt.error,
        }
        return exists ? prev.map((d) => (d.id === evt.id ? mapped : d)) : [mapped, ...prev]
      })

      if (evt.status === 'failed') {
        pushToast('Download or apply failed', evt.error ?? 'Unknown error')
      }

      if (evt.status === 'completed') {
        void fetchMonitors().then((mons) => {
          if (mons && mons.length > 0) setMonitors(mons)
        })
        void listCacheIPC().then((rows) => {
          if (rows) {
            setCached(
              rows.map((c) => ({
                key: c.cacheKey,
                wallpaperId: c.wallpaperId,
                quality: c.quality,
                customSpec: c.customSpec,
                filePath: c.filePath,
                mimeType: c.mimeType,
                sha256: c.sha256,
                sizeMb: Math.max(1, Math.round(c.sizeBytes / (1024 * 1024))),
                cachedAt: c.cachedAt * 1000,
              }))
            )
          }
        })
      }
    }).then((u) => unlisteners.push(u))

    void listenSafe<SystemMetrics>('system://metrics', (m) => {
      setSystemMetrics(m)
    }).then((u) => unlisteners.push(u))

    void listenSafe<boolean>('engine://pause-changed', (paused) => {
      setGlobalPlaybackPaused(paused)
    }).then((u) => unlisteners.push(u))

    void listenSafe<MonitorConfig[]>('monitors://changed', (updated) => {
      if (Array.isArray(updated) && updated.length > 0) {
        setMonitors(updated)
      }
    }).then((u) => unlisteners.push(u))

    return () => {
      unlisteners.forEach((u) => u())
    }
  }, [pushToast])

  const catalogReqSeqRef = useRef(0)
  const refreshCatalog = useCallback(async () => {
    if (!isTauriRuntime()) {
      setCatalogItems(WALLPAPERS)
      setCatalogNote('Browser preview mode — curated Vistara Open catalog loaded.')
      return
    }
    const seq = ++catalogReqSeqRef.current
    setCatalogLoading(true)
    const res = await searchCatalogIPC({
      query: filters.query,
      kind: filters.kind,
      category: filters.category,
      aspectRatio: filters.aspectRatio,
      minResolution: filters.minResolution,
      sort: filters.sort,
      provider: filters.provider,
      page: 1,
    })
    // BUG-32: Ignore stale responses from earlier searches.
    if (seq !== catalogReqSeqRef.current) return
    setCatalogLoading(false)
    if (res) {
      setCatalogItems(res.items.length > 0 ? res.items : WALLPAPERS)
      setCatalogNote(res.providerNote ?? null)
    }
  }, [filters])

  useEffect(() => {
    const t = window.setTimeout(() => {
      void refreshCatalog()
    }, 220)
    return () => window.clearTimeout(t)
  }, [refreshCatalog])

  // Sync theme & reduced motion to <html>
  useEffect(() => {
    document.documentElement.dataset.mode = settings.theme
    document.documentElement.dataset.motion = settings.reducedMotion ? 'off' : 'on'
  }, [settings.theme, settings.reducedMotion])

  // Persist user preferences in localStorage for browser preview
  useEffect(() => {
    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({ favorites, monitors, cached, settings, playlists })
      )
    } catch {
      // ignore storage quota errors
    }
  }, [favorites, monitors, cached, settings, playlists])

  // Global Ctrl+K shortcut
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        setCommandOpen((prev) => !prev)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  const setFilters = useCallback((patch: Partial<SearchFilters>) => {
    setFiltersState((prev) => ({ ...prev, ...patch }))
  }, [])

  const resetFilters = useCallback(() => {
    setFiltersState(DEFAULT_FILTERS)
  }, [])

  const openWallpaperModal = useCallback((w: Wallpaper) => {
    setSelectedWallpaper(w)
  }, [])

  const closeWallpaperModal = useCallback(() => {
    setSelectedWallpaper(null)
  }, [])

  const toggleFavorite = useCallback(
    (wallpaperId: string) => {
      const wp =
        importedWallpapers.find((w) => w.id === wallpaperId) ??
        catalogItems.find((w) => w.id === wallpaperId) ??
        WALLPAPERS.find((w) => w.id === wallpaperId)
      let prevSnapshot: string[] = []
      let existed = false
      setFavorites((prev) => {
        prevSnapshot = prev
        existed = prev.includes(wallpaperId)
        return existed ? prev.filter((id) => id !== wallpaperId) : [...prev, wallpaperId]
      })
      if (wp) {
        try {
          const map = Object.fromEntries(wallpaperMeta.map((item) => [item.id, item]))
          try { Object.assign(map, JSON.parse(localStorage.getItem('vistara.wallpaperMeta') ?? '{}')) } catch { /* ignore malformed metadata */ }
          map[wp.id] = wp
          localStorage.setItem('vistara.wallpaperMeta', JSON.stringify(map))
          setWallpaperMeta(Object.values(map))
        } catch {
          // ignore storage quota errors
        }
      }
      if (isTauriRuntime()) {
        void toggleFavoriteIPC(wallpaperId).then((res) => {
          if (res === null) {
            setFavorites(prevSnapshot)
            pushToast('Failed to update Favorites', wp?.title ?? wallpaperId, 'error')
            return
          }
          pushToast(
            existed ? 'Removed from Favorites' : 'Saved to Favorites',
            wp?.title,
            existed ? 'neutral' : 'info'
          )
        })
      } else {
        pushToast(
          existed ? 'Removed from Favorites' : 'Saved to Favorites',
          wp?.title,
          existed ? 'neutral' : 'info'
        )
      }
    },
    [catalogItems, importedWallpapers, wallpaperMeta, pushToast]
  )

  const applyingLocalRef = useRef<Set<string>>(new Set())

  const refreshRuntimeDiagnostics = useCallback(async () => {
    const diag = await getRuntimeDiagnosticsIPC()
    if (diag) setRuntimeDiagnostics(diag)
  }, [])

  const applyLocalWallpaper = useCallback(
    (
      wallpaper: Wallpaper,
      quality: QualityTier,
      customSpec: CustomQualitySpec,
      monitorTarget: string | 'all' = targetMonitorId,
      options?: { fitMode?: FitMode; volume?: number; muted?: boolean; speed?: number; mouseInteractive?: boolean }
    ) => {
      if (wallpaper.fileMissing) {
        pushToast(
          'Failed to apply wallpaper',
          `Local file missing: ${wallpaper.localFilePath ?? wallpaper.title}`,
          'error'
        )
        return
      }

      const opKey = `${wallpaper.id}:${monitorTarget}`
      if (applyingLocalRef.current.has(opKey)) {
        return
      }

      const fitMode = options?.fitMode ?? 'fill'
      const targetLabel =
        monitorTarget === 'all'
          ? 'All Monitors'
          : monitors.find((m) => m.id === monitorTarget)?.name ?? 'Display'

      if (isTauriRuntime()) {
        applyingLocalRef.current.add(opKey)
        setApplyingWallpaperId(wallpaper.id)
        void applyWallpaperToEngineDetailed({
          wallpaper,
          monitorId: monitorTarget === 'all' ? null : monitorTarget,
          quality,
          customSpec,
          fitMode,
          filePath: wallpaper.localFilePath,
          volume: options?.volume ?? settings.volume,
          muted: options?.muted ?? settings.muted,
          speed: options?.speed ?? 1,
          mouseInteractive: options?.mouseInteractive ?? true,
        })
          .then((res) => {
            if (!res || !res.ok) {
              pushToast(
                'Failed to apply wallpaper',
                res && !res.ok ? res.error : wallpaper.title,
                'error'
              )
              return
            }
            void fetchMonitors().then((mons) => {
              if (mons && mons.length > 0) setMonitors(mons)
            })
            void refreshRuntimeDiagnostics()
            const appliedDim =
              res.status.appliedWidth && res.status.appliedHeight
                ? `${res.status.appliedWidth}×${res.status.appliedHeight}${res.status.appliedFps ? ` @ ${res.status.appliedFps} FPS` : ''}`
                : formatQualityLabel(quality, customSpec)
            pushToast(
              'Wallpaper applied successfully.',
              `${wallpaper.title} · ${appliedDim} · ${targetLabel}`,
              'success'
            )
          })
          .finally(() => {
            applyingLocalRef.current.delete(opKey)
            setApplyingWallpaperId((prev) => (prev === wallpaper.id ? null : prev))
          })
        return
      }

      setMonitors((prev) =>
        prev.map((m) => {
          const matches = monitorTarget === 'all' || m.id === monitorTarget
          if (!matches) return m
          return {
            ...m,
            activeWallpaperId: wallpaper.id,
            activeQuality: quality,
            customSpec: quality === 'custom' ? customSpec : undefined,
            fitMode,
          }
        })
      )
      pushToast(
        'Wallpaper applied successfully.',
        `${wallpaper.title} · ${formatQualityLabel(quality, customSpec)} · ${targetLabel}`,
        'success'
      )
    },
    [monitors, pushToast, refreshRuntimeDiagnostics, settings.muted, settings.volume, targetMonitorId]
  )

  const removeWallpaper = useCallback(
    async (monitorTarget: string | 'all' = 'all') => {
      const targetLabel =
        monitorTarget === 'all'
          ? 'All Monitors'
          : monitors.find((m) => m.id === monitorTarget)?.name ?? 'Display'

      if (isTauriRuntime()) {
        const res = await removeWallpaperFromEngine(monitorTarget === 'all' ? null : monitorTarget)
        if (!res || !res.ok) {
          pushToast(
            'Failed to remove wallpaper',
            res && !res.ok ? res.error : targetLabel,
            'error'
          )
          return
        }
        const mons = await fetchMonitors()
        if (mons && mons.length > 0) setMonitors(mons)
        void refreshRuntimeDiagnostics()
        pushToast('Wallpaper removed from desktop.', targetLabel, 'success')
        return
      }

      setMonitors((prev) =>
        prev.map((m) =>
          monitorTarget === 'all' || m.id === monitorTarget ? { ...m, activeWallpaperId: '' } : m
        )
      )
      pushToast('Wallpaper removed from desktop.', targetLabel, 'success')
    },
    [monitors, pushToast, refreshRuntimeDiagnostics]
  )

  const applyCachedWallpaper = useCallback(
    (
      wallpaperId: string,
      quality: QualityTier,
      customSpec?: CustomQualitySpec,
      monitorTarget: string | 'all' = targetMonitorId,
      fitMode?: FitMode
    ) => {
      const wp =
        importedWallpapers.find((w) => w.id === wallpaperId) ??
        catalogItems.find((w) => w.id === wallpaperId) ??
        WALLPAPERS.find((w) => w.id === wallpaperId)
      if (!wp) return

      if (isLocalWallpaper(wp)) {
        applyLocalWallpaper(
          wp,
          quality,
          customSpec ?? settings.customQualitySpec,
          monitorTarget,
          { fitMode }
        )
        return
      }

      const key = makeCacheKey(wallpaperId, quality, customSpec)
      const cacheEntry = cached.find((c) => c.key === key)

      const targetLabel =
        monitorTarget === 'all'
          ? 'All Monitors'
          : monitors.find((m) => m.id === monitorTarget)?.name ?? 'Display'

      if (isTauriRuntime()) {
        setApplyingWallpaperId(wallpaperId)
        void applyWallpaperToEngineDetailed({
          wallpaper: wp,
          monitorId: monitorTarget === 'all' ? null : monitorTarget,
          quality,
          customSpec: customSpec ?? settings.customQualitySpec,
          fitMode: fitMode ?? 'fill',
          filePath: cacheEntry?.filePath,
          volume: settings.volume,
          muted: settings.muted,
        })
          .then((res) => {
            if (!res || !res.ok) {
              pushToast(
                'Failed to apply wallpaper',
                res && !res.ok ? res.error : wp.title,
                'error'
              )
              return
            }
            void fetchMonitors().then((mons) => {
              if (mons && mons.length > 0) setMonitors(mons)
            })
            void refreshRuntimeDiagnostics()
            const appliedDim =
              res.status.appliedWidth && res.status.appliedHeight
                ? `${res.status.appliedWidth}×${res.status.appliedHeight}${res.status.appliedFps ? ` @ ${res.status.appliedFps} FPS` : ''}`
                : formatQualityLabel(quality, customSpec)
            pushToast(
              'Wallpaper applied successfully.',
              `${wp.title} · ${appliedDim} · ${targetLabel}`,
              'success'
            )
          })
          .finally(() => {
            setApplyingWallpaperId((prev) => (prev === wallpaperId ? null : prev))
          })
        return
      }

      setMonitors((prev) =>
        prev.map((m) => {
          const matches = monitorTarget === 'all' || m.id === monitorTarget
          if (!matches) return m
          return {
            ...m,
            activeWallpaperId: wallpaperId,
            activeQuality: quality,
            customSpec: quality === 'custom' ? customSpec : undefined,
            fitMode: fitMode ?? m.fitMode,
          }
        })
      )
      pushToast(
        'Wallpaper applied successfully.',
        `${wp.title} · ${formatQualityLabel(quality, customSpec)} · ${targetLabel}`,
        'success'
      )
    },
    [
      applyLocalWallpaper,
      cached,
      catalogItems,
      importedWallpapers,
      monitors,
      pushToast,
      refreshRuntimeDiagnostics,
      settings.customQualitySpec,
      settings.muted,
      settings.volume,
      targetMonitorId,
    ]
  )

  const isCached = useCallback(
    (wallpaperId: string, quality: QualityTier, customSpec?: CustomQualitySpec) => {
      const key = makeCacheKey(wallpaperId, quality, customSpec)
      return cached.some((c) => c.key === key)
    },
    [cached]
  )

  const getActiveDownload = useCallback(
    (wallpaperId: string) =>
      downloads.find(
        (d) =>
          d.wallpaperId === wallpaperId &&
          (d.status === 'downloading' || d.status === 'queued' || d.status === 'paused')
      ),
    [downloads]
  )

  const downloadAndApply = useCallback(
    (
      wallpaper: Wallpaper,
      quality: QualityTier,
      customSpec: CustomQualitySpec,
      monitorTarget: string | 'all' = targetMonitorId,
      options?: { fitMode?: FitMode; volume?: number; muted?: boolean; speed?: number; mouseInteractive?: boolean }
    ) => {
      if (isLocalWallpaper(wallpaper)) {
        applyLocalWallpaper(wallpaper, quality, customSpec, monitorTarget, options)
        return
      }

      if (isTauriRuntime()) {
        setApplyingWallpaperId(wallpaper.id)
        void startDownloadIPC({
          wallpaper,
          quality,
          customSpec,
          targetMonitorId: monitorTarget,
          autoApply: true,
          fitMode: options?.fitMode,
          volume: options?.volume ?? settings.volume,
          muted: options?.muted ?? settings.muted,
          speed: options?.speed,
          mouseInteractive: options?.mouseInteractive,
        })
          .then((res) => {
            if (res === 'builtin-applied' || res === 'cached-applied' || res === 'local-applied') {
              void fetchMonitors().then((mons) => {
                if (mons && mons.length > 0) setMonitors(mons)
              })
              void refreshRuntimeDiagnostics()
              pushToast(
                'Wallpaper applied successfully.',
                `${wallpaper.title} · ${formatQualityLabel(quality, customSpec)}`,
                'success'
              )
            } else if (res) {
              pushToast(
                `Downloading ${wallpaper.title}`,
                `${formatQualityLabel(quality, customSpec)} · Auto-apply enabled`,
                'info'
              )
            } else {
              pushToast('Failed to apply wallpaper', wallpaper.title, 'error')
            }
          })
          .finally(() => {
            setApplyingWallpaperId((prev) => (prev === wallpaper.id ? null : prev))
          })
        return
      }

      const key = makeCacheKey(wallpaper.id, quality, customSpec)
      if (cached.some((c) => c.key === key)) {
        applyCachedWallpaper(wallpaper.id, quality, customSpec, monitorTarget, options?.fitMode)
        return
      }

      const totalMb =
        quality === 'custom'
          ? estimateCustomSizeMb(customSpec, wallpaper.sizesMb['4k'], wallpaper.kind === 'live')
          : wallpaper.sizesMb[quality]

      const newItem: DownloadItem = {
        id: `dl-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        wallpaperId: wallpaper.id,
        quality,
        customSpec: quality === 'custom' ? customSpec : undefined,
        targetMonitorId: monitorTarget,
        progress: 0,
        totalMb,
        downloadedMb: 0,
        speedMbps: 18.4,
        etaSeconds: Math.max(1, Math.round(totalMb / 18.4)),
        status: 'downloading',
        autoApply: true,
        addedAt: Date.now(),
      }

      setDownloads((prev) => [newItem, ...prev])
      pushToast(
        `Downloading ${wallpaper.title}`,
        `${formatQualityLabel(quality, customSpec)} (${totalMb} MB) · Auto-apply enabled`,
        'info'
      )
    },
    [
      applyCachedWallpaper,
      applyLocalWallpaper,
      cached,
      pushToast,
      refreshRuntimeDiagnostics,
      settings.muted,
      settings.volume,
      targetMonitorId,
    ]
  )

  const applyRef = useRef(applyCachedWallpaper)
  applyRef.current = applyCachedWallpaper

  // Browser preview download ticker (only runs when not in Tauri native runtime)
  useEffect(() => {
    if (isTauriRuntime()) return
    const hasActive = downloads.some((d) => d.status === 'downloading')
    if (!hasActive) return

    const timer = window.setInterval(() => {
      const completedItems: DownloadItem[] = []

      setDownloads((prev) =>
        prev.map((item) => {
          if (item.status !== 'downloading') return item
          const speed = Number((14 + Math.random() * 14).toFixed(1))
          const stepMb = speed * 0.25
          const nextDownloaded = Math.min(item.totalMb, item.downloadedMb + stepMb)
          const nextProgress = Math.min(100, Math.round((nextDownloaded / item.totalMb) * 100))
          const remainingMb = Math.max(0, item.totalMb - nextDownloaded)
          const eta = Math.max(0, Math.ceil(remainingMb / speed))

          if (nextDownloaded >= item.totalMb) {
            const done: DownloadItem = {
              ...item,
              downloadedMb: item.totalMb,
              progress: 100,
              speedMbps: 0,
              etaSeconds: 0,
              status: 'completed',
            }
            completedItems.push(done)
            return done
          }

          return {
            ...item,
            downloadedMb: Number(nextDownloaded.toFixed(1)),
            progress: nextProgress,
            speedMbps: speed,
            etaSeconds: eta,
          }
        })
      )

      if (completedItems.length > 0) {
        setCached((prev) => {
          const next = [...prev]
          for (const done of completedItems) {
            const key = makeCacheKey(done.wallpaperId, done.quality, done.customSpec)
            if (!next.some((c) => c.key === key)) {
              next.unshift({
                key,
                wallpaperId: done.wallpaperId,
                quality: done.quality,
                customSpec: done.customSpec,
                sizeMb: done.totalMb,
                cachedAt: Date.now(),
              })
            }
          }
          return next
        })

        for (const done of completedItems) {
          if (done.autoApply) {
            applyRef.current(done.wallpaperId, done.quality, done.customSpec, done.targetMonitorId)
          }
        }
      }
    }, 250)

    return () => window.clearInterval(timer)
  }, [downloads])

  const pauseDownload = useCallback((id: string) => {
    void pauseDownloadIPC(id)
    setDownloads((prev) =>
      prev.map((d) =>
        d.id === id && d.status === 'downloading' ? { ...d, status: 'paused', speedMbps: 0 } : d
      )
    )
  }, [])

  const resumeDownload = useCallback((id: string) => {
    void resumeDownloadIPC(id)
    setDownloads((prev) =>
      prev.map((d) => (d.id === id && d.status === 'paused' ? { ...d, status: 'downloading' } : d))
    )
  }, [])

  const cancelDownload = useCallback((id: string) => {
    void cancelDownloadIPC(id)
    setDownloads((prev) => prev.filter((d) => d.id !== id))
  }, [])

  const removeCachedItem = useCallback(
    (key: string) => {
      const prevSnapshot = cached
      setCached((prev) => prev.filter((c) => c.key !== key))
      if (isTauriRuntime()) {
        void deleteCacheItemIPC(key).then((ok) => {
          if (!ok) {
            setCached(prevSnapshot)
            pushToast('Failed to delete cache item', 'Protected or still in use', 'error')
            return
          }
          pushToast('Removed from cache')
        })
      } else {
        pushToast('Removed from cache')
      }
    },
    [cached, pushToast]
  )

  const clearUnusedCache = useCallback(() => {
    const prevSnapshot = cached
    const activeKeys = new Set(
      monitors.map((m) => makeCacheKey(m.activeWallpaperId, m.activeQuality, m.customSpec))
    )
    const kept = cached.filter((c) => c.key.startsWith('imported:') || activeKeys.has(c.key))
    setCached(kept)
    if (isTauriRuntime()) {
      void clearUnusedCacheIPC().then((removed) => {
        if (removed === null) {
          setCached(prevSnapshot)
          pushToast('Failed to clear unused cache', undefined, 'error')
          return
        }
        pushToast(
          removed > 0 ? `Cleared ${removed} unused cached item(s)` : 'No unused cache items',
          'Active monitor and local imported wallpapers were preserved'
        )
      })
    } else {
      const removedCount = cached.length - kept.length
      pushToast(
        removedCount > 0 ? `Cleared ${removedCount} unused cached item(s)` : 'No unused cache items',
        'Active monitor and local imported wallpapers were preserved'
      )
    }
  }, [cached, monitors, pushToast])

  const clearAllCache = useCallback(() => {
    const prevSnapshot = cached
    setCached((prev) => prev.filter((c) => c.key.startsWith('imported:')))
    if (isTauriRuntime()) {
      void clearAllCacheIPC().then((ok) => {
        if (!ok) {
          setCached(prevSnapshot)
          pushToast('Failed to clear cache', 'Active or protected items preserved', 'error')
          return
        }
        pushToast('Cache cleared', 'Remote downloaded cache removed; imported files preserved')
      })
    } else {
      pushToast('Cache cleared', 'Remote downloaded cache removed; imported files preserved')
    }
  }, [cached, pushToast])

  const verifyCacheIntegrity = useCallback(async () => {
    const res = await verifyCacheIntegrityIPC()
    if (res) {
      pushToast(
        'Cache integrity verified',
        `${res.valid} valid file(s), ${res.removed} corrupted/missing removed`,
        'success'
      )
      const rows = await listCacheIPC()
      if (rows) {
        setCached(
          rows.map((c) => ({
            key: c.cacheKey,
            wallpaperId: c.wallpaperId,
            quality: c.quality,
            customSpec: c.customSpec,
            filePath: c.filePath,
            mimeType: c.mimeType,
            sha256: c.sha256,
            sizeMb: Math.max(1, Math.round(c.sizeBytes / (1024 * 1024))),
            cachedAt: c.cachedAt * 1000,
          }))
        )
      }
    } else {
      pushToast('Cache integrity verified', `${cached.length} file(s) OK`, 'success')
    }
  }, [cached.length, pushToast])

  const refreshMonitors = useCallback(async () => {
    const list = await refreshMonitorsIPC()
    if (list && list.length > 0) {
      setMonitors(list)
      pushToast('Displays refreshed', `${list.length} monitor(s) detected`, 'info')
    } else {
      pushToast('Displays checked', `${monitors.length} monitor(s) active`)
    }
  }, [monitors.length, pushToast])

  const updateMonitor = useCallback((monitorId: string, patch: Partial<MonitorConfig>) => {
    void updateMonitorConfigIPC({
      monitorId,
      fitMode: patch.fitMode,
      paused: patch.paused,
      volume: patch.volume,
      fpsOverride: patch.fpsOverride,
    })
    setMonitors((prev) => prev.map((m) => (m.id === monitorId ? { ...m, ...patch } : m)))
  }, [])

  const savePlaylist = useCallback(
    (playlist: PlaylistRecord) => {
      void savePlaylistIPC(playlist)
      setPlaylists((prev) => {
        const cleaned = playlist.active ? prev.map((p) => ({ ...p, active: false })) : prev
        const exists = cleaned.some((p) => p.id === playlist.id)
        return exists
          ? cleaned.map((p) => (p.id === playlist.id ? playlist : p))
          : [playlist, ...cleaned]
      })
      pushToast(`Saved playlist "${playlist.name}"`, undefined, 'success')
    },
    [pushToast]
  )

  const deletePlaylist = useCallback(
    (id: string) => {
      void deletePlaylistIPC(id)
      setPlaylists((prev) => prev.filter((p) => p.id !== id))
      pushToast('Playlist deleted')
    },
    [pushToast]
  )

  const advancePlaylist = useCallback(async () => {
    const nextId = await advanceActivePlaylistIPC()
    if (nextId) {
      pushToast('Rotated to next playlist wallpaper', nextId, 'info')
    } else {
      pushToast('No active playlist', 'Activate a playlist in Collections → Playlists')
    }
  }, [pushToast])

  const saveSchedule = useCallback(
    (schedule: AutomationSchedule) => {
      void saveScheduleIPC(schedule)
      setSchedules((prev) => {
        const exists = prev.some((s) => s.id === schedule.id)
        return exists ? prev.map((s) => (s.id === schedule.id ? schedule : s)) : [schedule, ...prev]
      })
      pushToast(`Saved schedule "${schedule.name}"`, undefined, 'success')
    },
    [pushToast]
  )

  const deleteSchedule = useCallback(
    (id: string) => {
      void deleteScheduleIPC(id)
      setSchedules((prev) => prev.filter((s) => s.id !== id))
      pushToast('Schedule deleted')
    },
    [pushToast]
  )

  const getCustomization = useCallback(async (wallpaperId: string) => {
    const remote = await getWallpaperCustomizationIPC(wallpaperId)
    if (remote) return remote
    try {
      const raw = localStorage.getItem(`vistara.custom.${wallpaperId}`)
      if (raw) return JSON.parse(raw) as WallpaperCustomization
    } catch {
      // ignore
    }
    return defaultCustomization(wallpaperId)
  }, [])

  const saveCustomization = useCallback(
    async (custom: WallpaperCustomization) => {
      const ok = await saveWallpaperCustomizationIPC(custom)
      if (!ok) {
        pushToast('Failed to save customization preset', custom.wallpaperId, 'error')
        return
      }
      try {
        localStorage.setItem(`vistara.custom.${custom.wallpaperId}`, JSON.stringify(custom))
      } catch {
        // ignore
      }
      pushToast('Customization preset saved', custom.wallpaperId, 'success')
    },
    [pushToast]
  )

  const resetCustomization = useCallback(
    async (wallpaperId: string) => {
      try {
        localStorage.removeItem(`vistara.custom.${wallpaperId}`)
      } catch {
        // ignore
      }
      await resetWallpaperCustomizationIPC(wallpaperId)
      pushToast('Customization reset to defaults')
    },
    [pushToast]
  )

  const togglePluginEnabled = useCallback(
    (pluginId: string, enabled: boolean) => {
      void setPluginEnabledIPC(pluginId, enabled)
      setPlugins((prev) =>
        prev.map((p) => (p.manifest.id === pluginId ? { ...p, enabled } : p))
      )
      pushToast(enabled ? 'Plugin enabled' : 'Plugin disabled', pluginId)
    },
    [pushToast]
  )

  const installPluginFromPath = useCallback(
    async (sourceDir: string) => {
      const installed = await installPluginIPC(sourceDir)
      if (installed) {
        const list = await listPluginsIPC()
        if (list) setPlugins(list)
        pushToast(`Installed plugin "${installed.manifest.name}"`, undefined, 'success')
        return true
      }
      pushToast('Plugin install failed', 'Check vistara-plugin.json and permissions')
      return false
    },
    [pushToast]
  )

  const removePluginById = useCallback(
    (pluginId: string) => {
      void removePluginIPC(pluginId)
      setPlugins((prev) => prev.filter((p) => p.manifest.id !== pluginId))
      pushToast('Plugin removed', pluginId)
    },
    [pushToast]
  )

  const toggleGlobalPlayback = useCallback(() => {
    setGlobalPlaybackPaused((prev) => {
      const next = !prev
      void setEnginePlaybackPaused(next)
      pushToast(next ? 'Live wallpapers paused' : 'Live wallpapers resumed')
      return next
    })
  }, [pushToast])

  const settingsSaveSeqRef = useRef(0)
  const updateSettings = useCallback(
    (patch: Partial<AppSettings>) => {
      const seq = ++settingsSaveSeqRef.current
      const prevSnapshot = settings
      const nextSettings = { ...prevSnapshot, ...patch }
      setSettings(nextSettings)
      if (isTauriRuntime()) {
        void saveSettingsIPC(nextSettings).then((saved) => {
          if (!saved) {
            if (seq === settingsSaveSeqRef.current) {
              if (prevSnapshot) setSettings(prevSnapshot)
              pushToast('Failed to save settings', 'Changes reverted', 'error')
            }
            return
          }
          void getEffectiveEngineConfig().then((cfg) => {
            if (cfg) setEffectiveEngineConfig(cfg)
          })
        })
      }
    },
    [pushToast, settings]
  )

  const importFromPC = useCallback(async () => {
    if (isTauriRuntime()) {
      const picked = await pickLocalWallpaperFileIPC()
      if (!picked) return
      const rec = await importLocalWallpaperIPC(picked)
      if (!rec) {
        pushToast('Import failed', 'Unsupported file format or size (> 512 MB)')
        return
      }
      const mapped = await mapImportedRecord(rec)
      setImportedWallpapers((prev) => [mapped, ...prev.filter((w) => w.id !== mapped.id)])
      pushToast(`Imported "${mapped.title}"`, 'Saved to Vistara local library', 'success')
      return
    }

    // Browser preview fallback using <input type="file">
    const input = document.createElement('input')
    input.type = 'file'
    input.accept = '.jpg,.jpeg,.png,.webp,.bmp,.mp4,.webm'
    input.onchange = () => {
      const file = input.files?.[0]
      if (!file) return
      const url = URL.createObjectURL(file)
      const isLive = file.type.startsWith('video/') || /\.(mp4|webm)$/i.test(file.name)
      const wp: Wallpaper = {
        id: `local-${Date.now()}`,
        title: file.name.replace(/\.[^.]+$/, ''),
        author: 'Local PC',
        kind: isLive ? 'live' : 'static',
        liveRenderer: isLive ? 'video' : undefined,
        category: 'Minimal',
        collectionIds: [],
        imageUrl: url,
        thumbnailUrl: isLive ? undefined : url,
        sourceType: 'local',
        fileMissing: false,
        featured: false,
        fallbackGradient: 'linear-gradient(135deg, #141821 0%, #242b38 100%)',
        aspectRatio: '16:9',
        nativeResolution: '1920×1080',
        fps: isLive ? 60 : undefined,
        license: 'Local User File',
        downloads: 0,
        palette: ['#141821', '#242b38', '#8F96A4', '#E8EBF0'],
        tags: ['local-import', isLive ? 'live' : 'static'],
        sizesMb: {
          'live-1080': Math.max(1, Math.round(file.size / (1024 * 1024))),
          '2k': Math.max(1, Math.round(file.size / (1024 * 1024))),
          '4k': Math.max(1, Math.round(file.size / (1024 * 1024))),
        },
        provider: 'local-import',
      }
      setImportedWallpapers((prev) => [wp, ...prev])
      pushToast(`Imported "${wp.title}"`, 'Added to local library', 'success')
    }
    input.click()
  }, [mapImportedRecord, pushToast])

  const removeImportedWallpaper = useCallback(
    async (id: string) => {
      await removeImportedWallpaperIPC(id)
      setImportedWallpapers((prev) => prev.filter((w) => w.id !== id))
      pushToast('Removed from Vistara library', 'Original PC file was preserved')
    },
    [pushToast]
  )

  const combinedCatalog = useMemo(() => {
    const ids = new Set(importedWallpapers.map((w) => w.id))
    return [...importedWallpapers, ...catalogItems.filter((w) => !ids.has(w.id)), ...wallpaperMeta.filter((w) => !ids.has(w.id) && !catalogItems.some((c) => c.id === w.id))]
  }, [catalogItems, importedWallpapers, wallpaperMeta])

  const cacheUsedMb = useMemo(
    () => cached.reduce((sum, item) => sum + item.sizeMb, 0),
    [cached]
  )

  const value: VistaraContextValue = {
    view,
    setView,
    selectedCollectionId,
    setSelectedCollectionId,
    filters,
    setFilters,
    resetFilters,
    catalogItems: combinedCatalog,
    catalogLoading,
    catalogNote,
    refreshCatalog,
    selectedWallpaper,
    openWallpaperModal,
    closeWallpaperModal,
    commandOpen,
    setCommandOpen,
    favorites,
    toggleFavorite,
    monitors,
    refreshMonitors,
    targetMonitorId,
    setTargetMonitorId,
    updateMonitor,
    downloads,
    cached,
    cacheUsedMb,
    isCached,
    getActiveDownload,
    downloadAndApply,
    applyLocalWallpaper,
    removeWallpaper,
    applyingWallpaperId,
    runtimeDiagnostics,
    refreshRuntimeDiagnostics,
    applyCachedWallpaper,
    pauseDownload,
    resumeDownload,
    cancelDownload,
    removeCachedItem,
    clearUnusedCache,
    clearAllCache,
    verifyCacheIntegrity,
    playlists,
    savePlaylist,
    deletePlaylist,
    advancePlaylist,
    schedules,
    saveSchedule,
    deleteSchedule,
    getCustomization,
    saveCustomization,
    resetCustomization,
    plugins,
    togglePluginEnabled,
    installPluginFromPath,
    removePluginById,
    importedWallpapers,
    importFromPC,
    removeImportedWallpaper,
    effectiveEngineConfig,
    rendererCaps,
    systemMetrics,
    globalPlaybackPaused,
    toggleGlobalPlayback,
    settings,
    updateSettings,
    toasts,
    pushToast,
    dismissToast,
  }

  return <VistaraContext.Provider value={value}>{children}</VistaraContext.Provider>
}

export function useVistara(): VistaraContextValue {
  const ctx = useContext(VistaraContext)
  if (!ctx) throw new Error('useVistara must be used within VistaraProvider')
  return ctx
}
