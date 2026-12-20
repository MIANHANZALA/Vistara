import { useEffect, useState } from 'react'
import {
  Cpu,
  Database,
  HardDrive,
  Monitor,
  Plus,
  Puzzle,
  RefreshCw,
  Settings as SettingsIcon,
  Trash2,
} from 'lucide-react'
import { backupDatabaseIPC, getEngineStatus } from '../lib/tauriBridge'
import { useVistara } from '../state/VistaraContext'
import type { EngineStatusDTO, PerformanceProfile, TransitionType } from '../types/vistara'
import Badge from '../components/ui/Badge'
import BrandLogo from '../components/ui/BrandLogo'
import Button from '../components/ui/Button'
import ConfirmDialog from '../components/ui/ConfirmDialog'
import QualitySelector from '../components/ui/QualitySelector'
import Select from '../components/ui/Select'
import Switch from '../components/ui/Switch'
import { Panel, PanelHeader } from '../components/ui/Surface'

export default function SettingsView() {
  const {
    settings,
    updateSettings,
    cacheUsedMb,
    clearAllCache,
    clearUnusedCache,
    plugins,
    togglePluginEnabled,
    installPluginFromPath,
    removePluginById,
    effectiveEngineConfig,
    rendererCaps,
    systemMetrics,
    runtimeDiagnostics,
    refreshRuntimeDiagnostics,
    pushToast,
  } = useVistara()
  const [engineStatus, setEngineStatus] = useState<EngineStatusDTO | null>(null)
  const [confirmClearAll, setConfirmClearAll] = useState(false)
  const [pluginPath, setPluginPath] = useState('')

  useEffect(() => {
    void getEngineStatus().then(setEngineStatus)
    void refreshRuntimeDiagnostics()
  }, [refreshRuntimeDiagnostics])

  const handleBackup = async () => {
    const path = await backupDatabaseIPC()
    if (path) {
      pushToast('SQLite backup saved', path, 'success')
    } else {
      pushToast('Backup available in Tauri desktop runtime')
    }
  }

  const handleInstallPlugin = async () => {
    if (!pluginPath.trim()) return
    const ok = await installPluginFromPath(pluginPath.trim())
    if (ok) setPluginPath('')
  }

  return (
    <div className="view-enter space-y-5 pb-8">
      <Panel className="p-5">
        <div className="flex items-center gap-3.5">
          <div className="flex size-11 items-center justify-center rounded-2xl border border-line-2 bg-raised text-fg">
            <SettingsIcon className="size-5" />
          </div>
          <div>
            <p className="kicker">Preferences & System</p>
            <h1 className="font-display text-[21px] font-bold tracking-[-0.02em] text-fg">
              Settings
            </h1>
          </div>
        </div>
      </Panel>

      <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
        {/* General & Appearance */}
        <Panel>
          <PanelHeader eyebrow="Interface" title="General & Appearance" />
          <div className="space-y-4 p-5 pt-2">
            <div className="flex items-center justify-between gap-4">
              <div>
                <p className="text-[13px] font-semibold text-fg">Appearance Theme</p>
                <p className="text-[12px] text-fg-3">Dark-first Graphite surface or Light mode</p>
              </div>
              <Select
                ariaLabel="Theme mode"
                value={settings.theme}
                onChange={(theme) => updateSettings({ theme })}
                className="w-[130px]"
                options={[
                  { value: 'dark', label: 'Dark Mode' },
                  { value: 'light', label: 'Light Mode' },
                ]}
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-line pt-3.5">
              <div>
                <p className="text-[13px] font-semibold text-fg">Default Transition</p>
                <p className="text-[12px] text-fg-3">Wallpaper switch transition ({settings.transitionDurationMs ?? 450}ms)</p>
              </div>
              <Select
                ariaLabel="Transition type"
                value={settings.transitionType ?? 'fade'}
                onChange={(transitionType: TransitionType) => updateSettings({ transitionType })}
                className="w-[130px]"
                options={[
                  { value: 'fade', label: 'Fade' },
                  { value: 'crossfade', label: 'Crossfade' },
                  { value: 'instant', label: 'Instant' },
                ]}
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-line pt-3.5">
              <div>
                <p className="text-[13px] font-semibold text-fg">Launch on Windows Startup</p>
                <p className="text-[12px] text-fg-3">Register Vistara in HKCU Run key (--minimized)</p>
              </div>
              <Switch
                label="Launch on Windows Startup"
                checked={settings.launchOnStartup}
                onChange={(launchOnStartup) => updateSettings({ launchOnStartup })}
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-line pt-3.5">
              <div>
                <p className="text-[13px] font-semibold text-fg">Minimize to System Tray</p>
                <p className="text-[12px] text-fg-3">Keep Vistara lightweight in background</p>
              </div>
              <Switch
                label="Minimize to System Tray"
                checked={settings.minimizeToTray}
                onChange={(minimizeToTray) => updateSettings({ minimizeToTray })}
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-line pt-3.5">
              <div>
                <p className="text-[13px] font-semibold text-fg">Reduced Motion</p>
                <p className="text-[12px] text-fg-3">Disable UI transitions and ambient preview pan</p>
              </div>
              <Switch
                label="Reduced Motion"
                checked={settings.reducedMotion}
                onChange={(reducedMotion) => updateSettings({ reducedMotion })}
              />
            </div>
          </div>
        </Panel>

        {/* Quality & Performance */}
        <Panel>
          <PanelHeader eyebrow="Performance" title="Quality, GPU & Playback" />
          <div className="space-y-4 p-5 pt-2">
            <div className="flex items-center justify-between gap-4">
              <div>
                <p className="text-[13px] font-semibold text-fg">Performance Profile</p>
                <p className="text-[12px] text-fg-3">Balances GPU power draw and frame rate</p>
              </div>
              <Select
                ariaLabel="Performance profile"
                value={settings.performanceProfile}
                onChange={(performanceProfile: PerformanceProfile) =>
                  updateSettings({ performanceProfile })
                }
                className="w-[140px]"
                options={[
                  { value: 'performance', label: 'Performance' },
                  { value: 'balanced', label: 'Balanced' },
                  { value: 'quality', label: 'Quality' },
                  { value: 'custom', label: 'Custom' },
                ]}
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-line pt-3.5">
              <div>
                <p className="text-[13px] font-semibold text-fg">GPU Preference</p>
                <p className="text-[12px] text-fg-3">Select preferred graphics adapter policy</p>
              </div>
              <Select
                ariaLabel="GPU preference"
                value={settings.gpuPreference ?? 'auto'}
                onChange={(gpuPreference: 'auto' | 'integrated' | 'dedicated') =>
                  updateSettings({ gpuPreference })
                }
                className="w-[140px]"
                options={[
                  { value: 'auto', label: 'Auto' },
                  { value: 'integrated', label: 'Integrated' },
                  { value: 'dedicated', label: 'Dedicated' },
                ]}
              />
            </div>

            <div className="space-y-2 border-t border-line pt-3.5">
              <p className="text-[13px] font-semibold text-fg">Default Download Quality</p>
              <QualitySelector
                value={settings.defaultQuality}
                onChange={(defaultQuality) => updateSettings({ defaultQuality })}
                customSpec={settings.customQualitySpec}
                onCustomChange={(customQualitySpec) => updateSettings({ customQualitySpec })}
                isLive
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-line pt-3.5">
              <div>
                <p className="text-[13px] font-semibold text-fg">Pause on Fullscreen / Game</p>
                <p className="text-[12px] text-fg-3">Zero GPU usage while gaming or watching video</p>
              </div>
              <Switch
                label="Pause on Fullscreen App"
                checked={settings.pauseOnFullscreen}
                onChange={(pauseOnFullscreen) => updateSettings({ pauseOnFullscreen })}
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-line pt-3.5">
              <div>
                <p className="text-[13px] font-semibold text-fg">Pause on Battery Saver</p>
                <p className="text-[12px] text-fg-3">Freeze live loops when laptop is on battery saver</p>
              </div>
              <Switch
                label="Pause on Battery Power"
                checked={settings.pauseOnBattery}
                onChange={(pauseOnBattery) => updateSettings({ pauseOnBattery })}
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-line pt-3.5">
              <div>
                <p className="text-[13px] font-semibold text-fg">Live Frame Rate Cap</p>
                <p className="text-[12px] text-fg-3">Maximum FPS for live wallpaper loops</p>
              </div>
              <Select
                ariaLabel="FPS Cap"
                value={String(settings.fpsCap)}
                onChange={(v) => updateSettings({ fpsCap: Number(v) as 30 | 60 | 120 })}
                className="w-[120px]"
                options={[
                  { value: '30', label: '30 FPS' },
                  { value: '60', label: '60 FPS' },
                  { value: '120', label: '120 FPS' },
                ]}
              />
            </div>
          </div>
        </Panel>

        {/* Downloads, Cache & Online Provider */}
        <Panel>
          <PanelHeader
            eyebrow="Storage & Online Catalog"
            title="Downloads, Cache & API"
            action={<HardDrive className="size-4 text-fg-3" />}
          />
          <div className="space-y-4 p-5 pt-2">
            <label className="block">
              <span className="text-[12.5px] font-semibold text-fg">Cache Directory</span>
              <input
                type="text"
                value={settings.cacheDirectory}
                onChange={(e) => updateSettings({ cacheDirectory: e.target.value })}
                className="mt-1.5 h-9 w-full rounded-xl border border-line-2 bg-bg/60 px-3 font-mono text-[12px] text-fg"
              />
            </label>

            <label className="block">
              <span className="text-[12.5px] font-semibold text-fg">
                Wallhaven API Key (Optional)
              </span>
              <input
                type="password"
                value={settings.wallhavenApiKey}
                onChange={(e) => updateSettings({ wallhavenApiKey: e.target.value })}
                placeholder="Optional — public SFW feed works without a key"
                className="mt-1.5 h-9 w-full rounded-xl border border-line-2 bg-bg/60 px-3 font-mono text-[12px] text-fg"
              />
            </label>

            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-[12.5px]">
                <span className="font-semibold text-fg">Max Cache Size</span>
                <span className="font-mono text-fg-2 tabular-nums">
                  {settings.maxCacheGb} GB (Used: {cacheUsedMb} MB)
                </span>
              </div>
              <input
                type="range"
                min={2}
                max={32}
                step={2}
                value={settings.maxCacheGb}
                onChange={(e) => updateSettings({ maxCacheGb: Number(e.target.value) })}
                className="w-full cursor-pointer accent-fg"
              />
            </div>

            <div className="flex items-center justify-between gap-4 border-t border-line pt-3.5">
              <div>
                <p className="text-[13px] font-semibold text-fg">Auto-Prune Oldest Cache</p>
                <p className="text-[12px] text-fg-3">Keep active display wallpapers pinned</p>
              </div>
              <Switch
                label="Auto-Prune Oldest Cache"
                checked={settings.autoPruneCache}
                onChange={(autoPruneCache) => updateSettings({ autoPruneCache })}
              />
            </div>

            <div className="flex flex-wrap gap-2 pt-1">
              <Button variant="secondary" size="sm" onClick={clearUnusedCache}>
                Clear Unused
              </Button>
              <Button variant="danger" size="sm" onClick={() => setConfirmClearAll(true)}>
                <Trash2 className="size-3.5" />
                Clear All Cache
              </Button>
              <Button variant="secondary" size="sm" onClick={() => void handleBackup()}>
                <Database className="size-3.5" />
                Backup SQLite
              </Button>
            </div>
          </div>
        </Panel>

        {/* Architecture, Plugins & Capabilities */}
        <Panel>
          <PanelHeader
            eyebrow="Open Source"
            title="Engine, Plugins & Capabilities"
            action={<Cpu className="size-4 text-fg-3" />}
          />
          <div className="space-y-4 p-5 pt-2">
            <div className="flex items-center justify-between rounded-2xl border border-line bg-bg/45 p-3.5">
              <BrandLogo size={34} subtitle="v1.1.0 · MIT Open Source" />
              <Badge tone="neutral">Tauri 2 + Rust</Badge>
            </div>

            {effectiveEngineConfig && (
              <div className="rounded-2xl border border-line bg-bg/45 p-3 text-[11.5px] space-y-1">
                <div className="flex items-center justify-between font-semibold text-fg">
                  <span>Active Engine Policy ({effectiveEngineConfig.profile})</span>
                  <span className="font-mono text-ok">
                    {effectiveEngineConfig.effectiveFps} FPS · {Math.round(effectiveEngineConfig.renderScale * 100)}% scale
                  </span>
                </div>
                <p className="font-mono text-[10.5px] text-fg-3">
                  Max particles: {effectiveEngineConfig.maxParticles} · Blur:{' '}
                  {effectiveEngineConfig.blurAllowed ? 'enabled' : 'disabled'} · GPU:{' '}
                  {effectiveEngineConfig.gpuPreference} ({effectiveEngineConfig.gpuRegistryValue})
                </p>
              </div>
            )}

            <div className="space-y-1.5 rounded-2xl border border-line bg-bg/45 p-3.5">
              <div className="flex items-center justify-between">
                <span className="flex items-center gap-2 text-[12.5px] font-semibold text-fg">
                  <Monitor className="size-3.5 text-fg-3" />
                  Rendering Engine
                </span>
                <Badge tone={engineStatus?.ready ? 'ok' : 'warn'}>
                  {engineStatus?.backend ?? 'browser-preview'}
                </Badge>
              </div>
              {rendererCaps && (
                <p className="font-mono text-[11px] text-fg-3">
                  Static: {rendererCaps.staticBackend} · GPU: {rendererCaps.gpuAdapter} · libmpv:{' '}
                  {rendererCaps.libmpvAvailable ? 'detected' : 'not installed'}
                </p>
              )}
              {systemMetrics && (
                <p className="font-mono text-[11px] text-fg-2">
                  CPU {systemMetrics.cpuUsagePct.toFixed(1)}% · RAM {systemMetrics.memoryUsedMb}/
                  {systemMetrics.memoryTotalMb} MB · Net {(systemMetrics.netRxKbps ?? 0).toFixed(0)}
                  KB/s
                </p>
              )}
            </div>

            {/* Plugin Manager */}
            <div className="space-y-2.5 rounded-2xl border border-line bg-bg/45 p-3.5">
              <div className="flex items-center justify-between">
                <span className="flex items-center gap-2 text-[12.5px] font-semibold text-fg">
                  <Puzzle className="size-3.5 text-fg-3" />
                  Sandboxed Plugins ({plugins.length})
                </span>
                <span className="font-mono text-[10.5px] text-fg-3">API v1.x</span>
              </div>

              <div className="flex gap-2">
                <input
                  type="text"
                  value={pluginPath}
                  onChange={(e) => setPluginPath(e.target.value)}
                  placeholder="Path to plugin folder (e.g. C:\Vistara\plugins\examples\minimal-clock-overlay)"
                  className="h-8 flex-1 rounded-xl border border-line bg-surface px-2.5 font-mono text-[11px] text-fg"
                />
                <Button variant="secondary" size="sm" onClick={() => void handleInstallPlugin()}>
                  <Plus className="size-3.5" />
                  Install
                </Button>
              </div>

              {plugins.length === 0 ? (
                <p className="text-[11.5px] text-fg-3">
                  Built-in shader, telemetry, and audio renderers active in Tauri runtime.
                </p>
              ) : (
                <div className="space-y-1.5">
                  {plugins.map((p) => (
                    <div
                      key={p.manifest.id}
                      className="flex items-center justify-between gap-2 rounded-xl border border-line bg-bg/50 px-2.5 py-1.5 text-[11.5px]"
                    >
                      <div className="min-w-0">
                        <span className="font-medium text-fg">{p.manifest.name}</span>
                        <span className="ml-2 font-mono text-[10px] text-fg-3">
                          v{p.manifest.version} · {p.manifest.permissions.join(', ')}
                        </span>
                      </div>
                      <div className="flex items-center gap-2">
                        <Switch
                          label={`Toggle ${p.manifest.name}`}
                          checked={p.enabled}
                          onChange={(en) => togglePluginEnabled(p.manifest.id, en)}
                        />
                        {!p.entryPath.startsWith('builtin://') && (
                          <button
                            type="button"
                            onClick={() => removePluginById(p.manifest.id)}
                            className="cursor-pointer text-fg-3 hover:text-hot"
                            title="Remove plugin"
                          >
                            <Trash2 className="size-3.5" />
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {import.meta.env.DEV && (
              <div className="space-y-2 rounded-2xl border border-line bg-bg/45 p-3.5">
                <div className="flex items-center justify-between">
                  <span className="text-[12.5px] font-semibold text-fg">
                    Runtime Diagnostics (Dev)
                  </span>
                  <div className="flex items-center gap-2">
                    <Badge tone="neutral">
                      WebViews: {runtimeDiagnostics?.webviewProcessCount ?? 0}
                    </Badge>
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() => void refreshRuntimeDiagnostics()}
                    >
                      <RefreshCw className="size-3" />
                      Refresh
                    </Button>
                  </div>
                </div>
                {runtimeDiagnostics?.lastLifecycleError && (
                  <p className="font-mono text-[11px] text-hot">
                    Lifecycle error: {runtimeDiagnostics.lastLifecycleError}
                  </p>
                )}
                {!runtimeDiagnostics || runtimeDiagnostics.hosts.length === 0 ? (
                  <p className="font-mono text-[11px] text-fg-3">
                    No active live hosts reported yet.
                  </p>
                ) : (
                  <div className="space-y-1.5">
                    {runtimeDiagnostics.hosts.map((h) => (
                      <div
                        key={h.monitorId}
                        className="rounded-xl border border-line bg-surface/60 p-2.5 font-mono text-[10.5px] text-fg-2"
                      >
                        <div className="flex items-center justify-between text-fg">
                          <span>
                            {h.monitorId} · {h.wallpaperId}
                          </span>
                          <Badge tone={h.attached && !h.lastError ? 'ok' : 'warn'}>
                            {h.applyStatus} · {h.attached ? 'attached' : 'detached'}
                          </Badge>
                        </div>
                        <p className="mt-1 text-fg-3">
                          HWND: {h.hwnd ?? 'n/a'} · Req {h.requestedWidth}×{h.requestedHeight} @{' '}
                          {h.requestedFps} FPS → Actual {h.actualWidth}×{h.actualHeight} @{' '}
                          {h.actualFps} FPS · {h.renderer} ({h.videoState})
                        </p>
                        {h.lastError && <p className="mt-0.5 text-hot">Error: {h.lastError}</p>}
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}
          </div>
        </Panel>
      </div>

      <ConfirmDialog
        open={confirmClearAll}
        title="Clear Entire Wallpaper Cache?"
        description="This deletes all downloaded wallpaper files from disk. Wallpapers will need to be re-downloaded when applied."
        confirmLabel="Clear All"
        danger
        onConfirm={clearAllCache}
        onCancel={() => setConfirmClearAll(false)}
      />
    </div>
  )
}
