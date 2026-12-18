export type WallpaperKind = 'live' | 'static'

export type QualityTier = 'live-1080' | '2k' | '4k' | 'custom'

export type FitMode = 'fill' | 'fit' | 'stretch' | 'center' | 'span'

export type PerformanceProfile = 'performance' | 'balanced' | 'quality' | 'custom'

export type TransitionType = 'fade' | 'crossfade' | 'instant'

export type CatalogProviderMode = 'all' | 'vistara-open' | 'wallhaven'

export type NavView =
  | 'discover'
  | 'live'
  | 'static'
  | 'collections'
  | 'playlists'
  | 'favorites'
  | 'downloads'
  | 'monitors'
  | 'settings'

export type ThemeMode = 'dark' | 'light'

export interface CustomQualitySpec {
  width: number
  height: number
  fps: number
}

export interface WallpaperCustomization {
  wallpaperId: string
  blurPx: number
  brightness: number
  contrast: number
  saturation: number
  hueDeg: number
  speed: number
  parallaxStrength: number
  particleCount: number
  mouseInteractive: boolean
  volume: number
  muted: boolean
  overlayText: string
  overlayOpacity: number
}

export interface AutomationSchedule {
  id: string
  name: string
  monitorId: string
  playlistId: string
  daysMask: number
  startHour: number
  endHour: number
  powerTrigger: 'always' | 'ac-only' | 'battery-friendly'
  transition: TransitionType
  transitionMs: number
  enabled: boolean
}

export interface RendererCapabilities {
  activeLiveBackend: string
  staticBackend: string
  gpuAdapter: string
  libmpvAvailable: boolean
  wgpuReady: boolean
  perMonitorStaticSupported: boolean
}

export interface EffectiveEngineConfig {
  profile: PerformanceProfile
  effectiveFps: number
  renderScale: number
  maxParticles: number
  blurAllowed: boolean
  gpuPreference: string
  gpuRegistryValue: string
  gpuRegistryApplied: boolean
  gpuAdapter: string
}

export interface ImportedWallpaperRecord {
  id: string
  title: string
  kind: WallpaperKind
  filePath: string
  mimeType: string
  width: number
  height: number
  sizeBytes: number
  sha256: string
  createdAt: number
  thumbnailPath?: string | null
  fileExists?: boolean
}

export interface Wallpaper {
  id: string
  title: string
  author: string
  kind: WallpaperKind
  liveRenderer?: string
  shaderPreset?: string
  category: string
  collectionIds: string[]
  imageUrl: string
  sourceUrls?: Record<string, string>
  fallbackGradient: string
  aspectRatio: '16:9' | '21:9' | '32:9' | string
  nativeResolution: string
  fps?: number
  motionStyle?: string
  durationSec?: number
  license: string
  downloads: number
  featured?: boolean
  palette: string[]
  tags: string[]
  sizesMb: Record<Exclude<QualityTier, 'custom'>, number>
  provider?: 'vistara-open' | 'wallhaven' | string
  sourceType?: 'local' | 'remote'
  localFilePath?: string
  thumbnailUrl?: string
  mimeType?: string
  fileMissing?: boolean
}

export interface Collection {
  id: string
  title: string
  subtitle: string
  curator: string
  coverUrl: string
  fallbackGradient: string
  tags: string[]
}

export type DownloadStatus = 'queued' | 'downloading' | 'paused' | 'completed' | 'failed'

export interface DownloadItem {
  id: string
  wallpaperId: string
  quality: QualityTier
  customSpec?: CustomQualitySpec
  targetMonitorId: string | 'all'
  progress: number
  totalMb: number
  downloadedMb: number
  speedMbps: number
  etaSeconds: number
  status: DownloadStatus
  autoApply: boolean
  addedAt: number
  sha256?: string
  error?: string
}

export interface CachedWallpaper {
  key: string
  wallpaperId: string
  quality: QualityTier
  customSpec?: CustomQualitySpec
  filePath?: string
  mimeType?: string
  sha256?: string
  sizeMb: number
  cachedAt: number
}

export interface MonitorConfig {
  id: string
  name: string
  x?: number
  y?: number
  width: number
  height: number
  refreshHz: number
  isPrimary: boolean
  aspectRatio?: string
  recommendedQuality?: QualityTier
  activeWallpaperId: string
  activeQuality: QualityTier
  customSpec?: CustomQualitySpec
  fitMode: FitMode
  paused: boolean
  fpsOverride?: number
  volume?: number
}

export interface PlaylistRecord {
  id: string
  name: string
  rotationMinutes: number
  shuffle: boolean
  transition: TransitionType | string
  dayStartHour?: number
  nightStartHour?: number
  active: boolean
  items: string[]
}

export interface InstalledPlugin {
  manifest: {
    id: string
    name: string
    version: string
    apiVersion: string
    author: string
    kind: string
    entry: string
    permissions: string[]
    description: string
  }
  enabled: boolean
  compatible: boolean
  compatibilityNote?: string
  entryPath: string
}

export interface SystemMetrics {
  cpuUsagePct: number
  memoryUsedMb: number
  memoryTotalMb: number
  fullscreenDetected: boolean
  batterySaverDetected: boolean
  netRxKbps?: number
  netTxKbps?: number
  gpuAdapter?: string
  onBattery?: boolean
}

export interface EngineStatusDTO {
  backend: string
  ready: boolean
  playbackPaused: boolean
  pauseReason?: string | null
  activeMonitors: number
  liveHosts?: number
  note: string
  appliedWidth?: number | null
  appliedHeight?: number | null
  appliedFps?: number | null
  verified?: boolean
}

export interface LiveHostDiagnostics {
  monitorId: string
  wallpaperId: string
  applyStatus: string
  hwnd?: number | null
  attached: boolean
  requestedWidth: number
  requestedHeight: number
  actualWidth: number
  actualHeight: number
  requestedFps: number
  actualFps: number
  renderer: string
  videoState: string
  lastError?: string | null
  updatedAt: number
}

export interface RuntimeDiagnostics {
  hosts: LiveHostDiagnostics[]
  activeLiveHosts: number
  webviewProcessCount: number
  lastLifecycleError?: string | null
}

export interface SearchFilters {
  query: string
  kind: 'all' | WallpaperKind
  category: string
  aspectRatio: 'all' | '16:9' | '21:9' | '32:9'
  minResolution: 'all' | '1080p' | '2k' | '4k'
  sort: 'trending' | 'newest' | 'downloads'
  provider: CatalogProviderMode
}

export interface AppSettings {
  theme: ThemeMode
  reducedMotion: boolean
  launchOnStartup: boolean
  minimizeToTray: boolean
  defaultQuality: QualityTier
  customQualitySpec: CustomQualitySpec
  performanceProfile: PerformanceProfile
  pauseOnFullscreen: boolean
  pauseOnBattery: boolean
  hardwareAcceleration: boolean
  fpsCap: 30 | 60 | 120
  cacheDirectory: string
  maxCacheGb: number
  autoPruneCache: boolean
  concurrentDownloads: 1 | 2 | 3
  spanAcrossMonitors: boolean
  volume: number
  muted: boolean
  wallhavenApiKey: string
  gpuPreference?: 'auto' | 'integrated' | 'dedicated'
  scheduleSuspended?: boolean
  transitionType?: TransitionType
  transitionDurationMs?: number
}

export interface ToastMessage {
  id: string
  title: string
  detail?: string
  tone?: 'neutral' | 'success' | 'info' | 'error'
}
