import type {
  AppSettings,
  AutomationSchedule,
  CatalogProviderMode,
  CustomQualitySpec,
  EffectiveEngineConfig,
  EngineStatusDTO,
  FitMode,
  ImportedWallpaperRecord,
  InstalledPlugin,
  MonitorConfig,
  PlaylistRecord,
  QualityTier,
  RendererCapabilities,
  RuntimeDiagnostics,
  SystemMetrics,
  Wallpaper,
  WallpaperCustomization,
} from '../types/vistara'

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

async function invokeSafe<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!isTauriRuntime()) return null
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    return await invoke<T>(cmd, args)
  } catch (err) {
    console.warn(`[tauriBridge] ${cmd} failed:`, err)
    return null
  }
}

export async function listenSafe<T>(
  event: string,
  handler: (payload: T) => void
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {}
  try {
    const { listen } = await import('@tauri-apps/api/event')
    const unlisten = await listen<T>(event, (e) => handler(e.payload))
    return unlisten
  } catch {
    return () => {}
  }
}

export async function getEngineStatus(): Promise<EngineStatusDTO> {
  const res = await invokeSafe<EngineStatusDTO>('get_engine_status')
  if (res) return res
  return {
    backend: 'browser-preview',
    ready: false,
    playbackPaused: false,
    pauseReason: null,
    activeMonitors: 2,
    liveHosts: 0,
    note: 'Running in browser preview mode. Native Windows IDesktopWallpaper + WorkerW active in Tauri desktop.',
  }
}

export async function getRendererCapabilities(): Promise<RendererCapabilities> {
  const res = await invokeSafe<RendererCapabilities>('get_renderer_capabilities')
  if (res) return res
  return {
    activeLiveBackend: 'WebView2WorkerW',
    staticBackend: 'IDesktopWallpaper COM + SPI fallback',
    gpuAdapter: 'Detected in Tauri desktop runtime',
    libmpvAvailable: false,
    wgpuReady: false,
    perMonitorStaticSupported: true,
  }
}

export async function fetchMonitors(): Promise<MonitorConfig[] | null> {
  return invokeSafe<MonitorConfig[]>('list_monitors')
}

export async function refreshMonitors(): Promise<MonitorConfig[] | null> {
  return invokeSafe<MonitorConfig[]>('refresh_monitors')
}

export type ApplyWallpaperResult =
  | { ok: true; status: EngineStatusDTO }
  | { ok: false; error: string }

export async function applyWallpaperToEngineDetailed(params: {
  wallpaper: Wallpaper
  monitorId: string | null
  quality: QualityTier
  customSpec: CustomQualitySpec
  fitMode: FitMode
  filePath?: string
  volume?: number
  muted?: boolean
  speed?: number
  mouseInteractive?: boolean
}): Promise<ApplyWallpaperResult | null> {
  if (!isTauriRuntime()) return null
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const status = await invoke<EngineStatusDTO>('apply_wallpaper', {
      request: {
        wallpaperId: params.wallpaper.id,
        monitorId: params.monitorId,
        quality: params.quality,
        customSpec: params.quality === 'custom' ? params.customSpec : null,
        fitMode: params.fitMode,
        isLive: params.wallpaper.kind === 'live',
        liveRenderer: params.wallpaper.liveRenderer ?? null,
        shaderPreset: params.wallpaper.shaderPreset ?? null,
        filePath: params.filePath ?? null,
        imageUrl: params.wallpaper.imageUrl,
        volume: params.volume ?? null,
        muted: params.muted ?? null,
        speed: params.speed ?? null,
        mouseInteractive: params.mouseInteractive ?? null,
      },
    })
    return { ok: true, status }
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err)
    console.warn('[tauriBridge] apply_wallpaper failed:', message)
    return { ok: false, error: message }
  }
}

export async function applyWallpaperToEngine(params: {
  wallpaper: Wallpaper
  monitorId: string | null
  quality: QualityTier
  customSpec: CustomQualitySpec
  fitMode: FitMode
  filePath?: string
  volume?: number
  muted?: boolean
  speed?: number
  mouseInteractive?: boolean
}): Promise<EngineStatusDTO | null> {
  const res = await applyWallpaperToEngineDetailed(params)
  return res?.ok ? res.status : null
}

export async function removeWallpaperFromEngine(
  monitorId: string | null
): Promise<ApplyWallpaperResult | null> {
  if (!isTauriRuntime()) return null
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const status = await invoke<EngineStatusDTO>('remove_wallpaper', { monitorId })
    return { ok: true, status }
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err)
    console.warn('[tauriBridge] remove_wallpaper failed:', message)
    return { ok: false, error: message }
  }
}

export async function getRuntimeDiagnosticsIPC(): Promise<RuntimeDiagnostics | null> {
  return invokeSafe<RuntimeDiagnostics>('get_runtime_diagnostics')
}

export async function setEnginePlaybackPaused(paused: boolean): Promise<EngineStatusDTO | null> {
  return invokeSafe<EngineStatusDTO>('set_playback_state', { paused })
}

export async function updateMonitorConfigIPC(params: {
  monitorId: string
  fitMode?: FitMode
  paused?: boolean
  volume?: number
  fpsOverride?: number
}): Promise<MonitorConfig[] | null> {
  return invokeSafe<MonitorConfig[]>('set_monitor_config', params)
}

export async function getSystemMetrics(): Promise<SystemMetrics | null> {
  return invokeSafe<SystemMetrics>('get_system_metrics')
}

export async function searchCatalogIPC(query: {
  query: string
  kind: string
  category: string
  aspectRatio: string
  minResolution: string
  sort: string
  provider: CatalogProviderMode
  page: number
}): Promise<{ items: Wallpaper[]; providerNote?: string; wallhavenActive: boolean } | null> {
  return invokeSafe('catalog_search', { query })
}

export async function startDownloadIPC(params: {
  wallpaper: Wallpaper
  quality: QualityTier
  customSpec?: CustomQualitySpec
  targetMonitorId: string
  autoApply: boolean
  fitMode?: FitMode
  volume?: number
  muted?: boolean
  speed?: number
  mouseInteractive?: boolean
}): Promise<string | null> {
  return invokeSafe<string>('start_download', {
    wallpaper: {
      ...params.wallpaper,
      sourceUrls: params.wallpaper.sourceUrls ?? {
        'live-1080': params.wallpaper.imageUrl,
        '2k': params.wallpaper.imageUrl,
        '4k': params.wallpaper.imageUrl,
      },
      provider: params.wallpaper.provider ?? 'vistara-open',
    },
    quality: params.quality,
    customSpec: params.quality === 'custom' ? params.customSpec ?? null : null,
    targetMonitorId: params.targetMonitorId,
    autoApply: params.autoApply,
    fitMode: params.fitMode ?? null,
    volume: params.volume ?? null,
    muted: params.muted ?? null,
    speed: params.speed ?? null,
    mouseInteractive: params.mouseInteractive ?? null,
  })
}

export async function pauseDownloadIPC(id: string): Promise<boolean | null> {
  return invokeSafe<boolean>('pause_download', { id })
}

export async function resumeDownloadIPC(id: string): Promise<boolean | null> {
  return invokeSafe<boolean>('resume_download', { id })
}

export async function cancelDownloadIPC(id: string): Promise<boolean | null> {
  return invokeSafe<boolean>('cancel_download', { id })
}

export async function listCacheIPC(): Promise<
  Array<{
    cacheKey: string
    wallpaperId: string
    quality: QualityTier
    customSpec?: CustomQualitySpec
    filePath: string
    mimeType: string
    sizeBytes: number
    sha256: string
    cachedAt: number
  }> | null
> {
  return invokeSafe('list_cache')
}

export async function deleteCacheItemIPC(cacheKey: string): Promise<boolean> {
  if (!isTauriRuntime()) return true
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('delete_cache_item', { cacheKey })
    return true
  } catch (err) {
    console.warn('[tauriBridge] delete_cache_item failed:', err)
    return false
  }
}

export async function clearUnusedCacheIPC(): Promise<number | null> {
  return invokeSafe<number>('clear_unused_cache')
}

export async function clearAllCacheIPC(): Promise<boolean> {
  if (!isTauriRuntime()) return true
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('clear_all_cache')
    return true
  } catch (err) {
    console.warn('[tauriBridge] clear_all_cache failed:', err)
    return false
  }
}

export async function verifyCacheIntegrityIPC(): Promise<{ valid: number; removed: number } | null> {
  return invokeSafe('verify_cache_integrity')
}

export async function getFavoritesIPC(): Promise<string[] | null> {
  return invokeSafe<string[]>('get_favorites')
}

export async function toggleFavoriteIPC(wallpaperId: string): Promise<boolean | null> {
  return invokeSafe<boolean>('toggle_favorite', { wallpaperId })
}

export async function getSettingsIPC(): Promise<AppSettings | null> {
  return invokeSafe<AppSettings>('get_settings')
}

export async function saveSettingsIPC(settings: AppSettings): Promise<AppSettings | null> {
  return invokeSafe<AppSettings>('save_settings', { settings })
}

export async function backupDatabaseIPC(): Promise<string | null> {
  return invokeSafe<string>('backup_database')
}

export async function listPlaylistsIPC(): Promise<PlaylistRecord[] | null> {
  return invokeSafe<PlaylistRecord[]>('list_playlists')
}

export async function savePlaylistIPC(playlist: PlaylistRecord): Promise<void> {
  await invokeSafe('save_playlist', { playlist })
}

export async function deletePlaylistIPC(id: string): Promise<void> {
  await invokeSafe('delete_playlist', { id })
}

export async function advanceActivePlaylistIPC(): Promise<string | null> {
  return invokeSafe<string | null>('advance_active_playlist')
}

export async function getWallpaperCustomizationIPC(
  wallpaperId: string
): Promise<WallpaperCustomization | null> {
  return invokeSafe<WallpaperCustomization>('get_wallpaper_customization', { wallpaperId })
}

export async function saveWallpaperCustomizationIPC(
  customization: WallpaperCustomization
): Promise<boolean> {
  if (!isTauriRuntime()) return true
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('save_wallpaper_customization', { custom: customization })
    return true
  } catch (err) {
    console.warn('[tauriBridge] save_wallpaper_customization failed:', err)
    return false
  }
}

export async function resetWallpaperCustomizationIPC(wallpaperId: string): Promise<void> {
  await invokeSafe('reset_wallpaper_customization', { wallpaperId })
}

export async function listSchedulesIPC(): Promise<AutomationSchedule[] | null> {
  return invokeSafe<AutomationSchedule[]>('list_schedules')
}

export async function saveScheduleIPC(schedule: AutomationSchedule): Promise<void> {
  await invokeSafe('save_schedule', { schedule })
}

export async function deleteScheduleIPC(id: string): Promise<void> {
  await invokeSafe('delete_schedule', { id })
}

export async function listPluginsIPC(): Promise<InstalledPlugin[] | null> {
  return invokeSafe<InstalledPlugin[]>('list_plugins')
}

export async function setPluginEnabledIPC(pluginId: string, enabled: boolean): Promise<void> {
  await invokeSafe('set_plugin_enabled', { pluginId, enabled })
}

export async function installPluginIPC(sourceDir: string): Promise<InstalledPlugin | null> {
  return invokeSafe<InstalledPlugin>('install_plugin', { sourceDir })
}

export async function removePluginIPC(pluginId: string): Promise<void> {
  await invokeSafe('remove_plugin', { pluginId })
}

export async function getEffectiveEngineConfig(): Promise<EffectiveEngineConfig | null> {
  return invokeSafe<EffectiveEngineConfig>('get_effective_engine_config')
}

export async function pickLocalWallpaperFileIPC(): Promise<string | null> {
  return invokeSafe<string>('pick_local_wallpaper_file')
}

export async function importLocalWallpaperIPC(
  sourcePath: string
): Promise<ImportedWallpaperRecord | null> {
  return invokeSafe<ImportedWallpaperRecord>('import_local_wallpaper', { sourcePath })
}

export async function listImportedWallpapersIPC(): Promise<ImportedWallpaperRecord[] | null> {
  return invokeSafe<ImportedWallpaperRecord[]>('list_imported_wallpapers')
}

export async function removeImportedWallpaperIPC(id: string): Promise<void> {
  await invokeSafe('remove_imported_wallpaper', { id })
}

export async function toAssetUrl(filePath: string): Promise<string> {
  if (!isTauriRuntime()) return filePath
  try {
    const { convertFileSrc } = await import('@tauri-apps/api/core')
    return convertFileSrc(filePath)
  } catch {
    return filePath
  }
}
