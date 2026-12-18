import { useEffect, useState } from 'react'
import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  CalendarClock,
  Clock,
  FolderKanban,
  Play,
  Plus,
  Shuffle,
  SkipForward,
  Trash2,
} from 'lucide-react'
import { COLLECTIONS, WALLPAPERS } from '../data/catalog'
import { useVistara } from '../state/VistaraContext'
import type { AutomationSchedule, TransitionType } from '../types/vistara'
import Badge from '../components/ui/Badge'
import Button from '../components/ui/Button'
import ConfirmDialog from '../components/ui/ConfirmDialog'
import Segmented from '../components/ui/Segmented'
import Select from '../components/ui/Select'
import Switch from '../components/ui/Switch'
import { Panel } from '../components/ui/Surface'
import WallpaperCard from '../components/wallpaper/WallpaperCard'

const DAY_LABELS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']

export default function CollectionsView({
  initialTab = 'collections',
}: {
  initialTab?: 'collections' | 'playlists' | 'schedules'
}) {
  const {
    selectedCollectionId,
    setSelectedCollectionId,
    playlists,
    savePlaylist,
    deletePlaylist,
    advancePlaylist,
    schedules,
    saveSchedule,
    deleteSchedule,
    monitors,
    favorites,
    settings,
    updateSettings,
  } = useVistara()

  const [tab, setTab] = useState<'collections' | 'playlists' | 'schedules'>(initialTab)

  useEffect(() => {
    setTab(initialTab)
  }, [initialTab])
  const [newName, setNewName] = useState('')
  const [rotationMin, setRotationMin] = useState(30)
  const [shuffleNew, setShuffleNew] = useState(false)
  const [transitionNew, setTransitionNew] = useState<TransitionType>('fade')
  const [dayStart, setDayStart] = useState(7)
  const [nightStart, setNightStart] = useState(19)
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null)

  const [schedName, setSchedName] = useState('')
  const [schedStart, setSchedStart] = useState(9)
  const [schedEnd, setSchedEnd] = useState(18)
  const [schedDaysMask, setSchedDaysMask] = useState(127)
  const [schedPower, setSchedPower] = useState<AutomationSchedule['powerTrigger']>('always')
  const [schedMonitor, setSchedMonitor] = useState<string>('all')

  const activeCollection = COLLECTIONS.find((c) => c.id === selectedCollectionId) ?? null

  if (activeCollection) {
    const items = WALLPAPERS.filter((w) => w.collectionIds.includes(activeCollection.id))
    return (
      <div className="view-enter space-y-5 pb-8">
        <button
          type="button"
          onClick={() => setSelectedCollectionId(null)}
          className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-line-2 bg-bg/60 px-3 py-1.5 text-[12px] font-medium text-fg-2 transition-colors hover:text-fg"
        >
          <ArrowLeft className="size-3.5" />
          All Collections
        </button>

        <section
          className="card relative overflow-hidden rounded-[22px] p-6"
          style={{ background: activeCollection.fallbackGradient }}
        >
          <img
            src={activeCollection.coverUrl}
            alt={activeCollection.title}
            className="absolute inset-0 size-full object-cover opacity-50"
          />
          <div className="absolute inset-0 bg-gradient-to-r from-black/85 via-black/60 to-transparent" />
          <div className="relative z-10 max-w-2xl space-y-2">
            <p className="font-mono text-[11px] text-white/70">
              CURATED BY {activeCollection.curator.toUpperCase()}
            </p>
            <h1 className="font-display text-[28px] font-bold tracking-[-0.025em] text-white">
              {activeCollection.title}
            </h1>
            <p className="text-[13.5px] text-white/80">{activeCollection.subtitle}</p>
            <div className="flex flex-wrap gap-1.5 pt-1">
              {activeCollection.tags.map((t) => (
                <Badge key={t} className="border-white/15 bg-black/50 text-white">
                  {t}
                </Badge>
              ))}
            </div>
          </div>
        </section>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
          {items.map((wp) => (
            <WallpaperCard key={wp.id} wallpaper={wp} />
          ))}
        </div>
      </div>
    )
  }

  const handleCreatePlaylist = () => {
    const title = newName.trim() || `Custom Cycle ${playlists.length + 1}`
    const pool =
      favorites.length >= 2
        ? favorites
        : ['obsidian-ridges', 'nordic-fjord-mist', 'carina-deep-field']
    savePlaylist({
      id: `pl-${Date.now()}`,
      name: title,
      rotationMinutes: rotationMin,
      shuffle: shuffleNew,
      transition: transitionNew,
      dayStartHour: dayStart,
      nightStartHour: nightStart,
      active: playlists.length === 0,
      items: pool,
    })
    setNewName('')
  }

  const moveItem = (plId: string, idx: number, dir: -1 | 1) => {
    const pl = playlists.find((p) => p.id === plId)
    if (!pl) return
    const nextIdx = idx + dir
    if (nextIdx < 0 || nextIdx >= pl.items.length) return
    const copy = [...pl.items]
    const [item] = copy.splice(idx, 1)
    copy.splice(nextIdx, 0, item)
    savePlaylist({ ...pl, items: copy })
  }

  const handleCreateSchedule = () => {
    const targetPl = playlists[0]?.id ?? 'pl-day-night'
    saveSchedule({
      id: `sched-${Date.now()}`,
      name: schedName.trim() || `Schedule ${schedules.length + 1}`,
      monitorId: schedMonitor,
      playlistId: targetPl,
      daysMask: schedDaysMask,
      startHour: schedStart,
      endHour: schedEnd,
      powerTrigger: schedPower,
      transition: settings.transitionType ?? 'fade',
      transitionMs: settings.transitionDurationMs ?? 450,
      enabled: true,
    })
    setSchedName('')
  }

  return (
    <div className="view-enter space-y-5 pb-8">
      <div className="card flex flex-wrap items-center justify-between gap-4 rounded-[20px] px-5 py-4">
        <div>
          <p className="kicker">Curated Themes & Automation</p>
          <h1 className="mt-0.5 font-display text-[22px] font-bold tracking-[-0.025em] text-fg">
            Collections, Playlists & Schedules
          </h1>
          <p className="mt-0.5 text-[12.5px] text-fg-3">
            Explore curated themes or automate wallpaper rotation with day/night and weekly rules.
          </p>
        </div>

        <Segmented
          label="Collections, Playlists, or Schedules"
          value={tab}
          onChange={setTab}
          options={[
            { value: 'collections', label: 'Collections', icon: FolderKanban },
            { value: 'playlists', label: 'Playlists', icon: Clock, count: playlists.length },
            {
              value: 'schedules',
              label: 'Schedules',
              icon: CalendarClock,
              count: schedules.length,
            },
          ]}
        />
      </div>

      {tab === 'collections' && (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {COLLECTIONS.map((col) => {
            const count = WALLPAPERS.filter((w) => w.collectionIds.includes(col.id)).length
            return (
              <button
                key={col.id}
                type="button"
                onClick={() => setSelectedCollectionId(col.id)}
                className="card group relative flex h-[210px] cursor-pointer flex-col justify-end overflow-hidden rounded-[20px] p-5 text-left transition-transform duration-300 ease-brand hover:-translate-y-0.5"
                style={{ background: col.fallbackGradient }}
              >
                <img
                  src={col.coverUrl}
                  alt={col.title}
                  loading="lazy"
                  className="absolute inset-0 size-full object-cover opacity-80 transition-transform duration-500 group-hover:scale-105"
                />
                <div className="absolute inset-0 bg-gradient-to-t from-black/90 via-black/40 to-transparent" />
                <div className="relative z-10 space-y-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono text-[10.5px] text-white/75">{col.curator}</span>
                    <Badge className="border-white/15 bg-black/55 text-white">{count} items</Badge>
                  </div>
                  <h2 className="font-display text-[19px] font-bold text-white">{col.title}</h2>
                  <p className="line-clamp-2 text-[12px] text-white/75">{col.subtitle}</p>
                </div>
              </button>
            )
          })}
        </div>
      )}

      {tab === 'playlists' && (
        <div className="space-y-4">
          <Panel className="p-5">
            <h2 className="font-display text-[16px] font-bold text-fg">
              Create Scheduled Playlist
            </h2>
            <p className="mt-0.5 text-[12px] text-fg-3">
              Uses your Favorites (or curated defaults) with configurable rotation, shuffle, and transitions.
            </p>
            <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-4">
              <input
                type="text"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder="Playlist name (e.g. Workday)"
                className="h-9 rounded-xl border border-line-2 bg-bg/60 px-3 text-[12.5px] text-fg sm:col-span-2"
              />
              <label className="flex items-center justify-between gap-2 rounded-xl border border-line bg-bg/50 px-3 text-[12px] text-fg-2">
                <span>Every (min)</span>
                <input
                  type="number"
                  min={5}
                  max={240}
                  value={rotationMin}
                  onChange={(e) => setRotationMin(Number(e.target.value) || 30)}
                  className="w-14 bg-transparent text-right font-mono text-fg"
                />
              </label>
              <Button variant="primary" size="md" onClick={handleCreatePlaylist}>
                <Plus className="size-4" />
                Create Playlist
              </Button>
            </div>
            <div className="mt-3 flex flex-wrap items-center gap-4 text-[12px] text-fg-3">
              <label className="flex items-center gap-2">
                <span>Day start:</span>
                <input
                  type="number"
                  min={0}
                  max={23}
                  value={dayStart}
                  onChange={(e) => setDayStart(Number(e.target.value) || 7)}
                  className="h-7 w-14 rounded-lg border border-line bg-bg/60 px-2 font-mono text-fg"
                />
              </label>
              <label className="flex items-center gap-2">
                <span>Night start:</span>
                <input
                  type="number"
                  min={0}
                  max={23}
                  value={nightStart}
                  onChange={(e) => setNightStart(Number(e.target.value) || 19)}
                  className="h-7 w-14 rounded-lg border border-line bg-bg/60 px-2 font-mono text-fg"
                />
              </label>
              <Select
                ariaLabel="Playlist transition"
                value={transitionNew}
                onChange={setTransitionNew}
                className="w-[130px]"
                options={[
                  { value: 'fade', label: 'Fade' },
                  { value: 'crossfade', label: 'Crossfade' },
                  { value: 'instant', label: 'Instant' },
                ]}
              />
              <button
                type="button"
                onClick={() => setShuffleNew((s) => !s)}
                className={`inline-flex h-7.5 cursor-pointer items-center gap-1.5 rounded-full border px-3 text-[11.5px] font-medium ${
                  shuffleNew
                    ? 'border-[var(--g-chip-border)] bg-bg text-fg'
                    : 'border-line bg-bg/40 text-fg-3'
                }`}
              >
                <Shuffle className="size-3" />
                Shuffle
              </button>
            </div>
          </Panel>

          <div className="space-y-2.5">
            {playlists.map((pl) => (
              <Panel key={pl.id} className="space-y-3 p-4">
                <div className="flex flex-wrap items-center justify-between gap-4">
                  <div>
                    <div className="flex items-center gap-2">
                      <h3 className="text-[14.5px] font-semibold text-fg">{pl.name}</h3>
                      {pl.active && <Badge tone="ok">ACTIVE</Badge>}
                      {pl.shuffle && <Badge tone="info">SHUFFLE</Badge>}
                    </div>
                    <p className="mt-0.5 font-mono text-[11.5px] text-fg-3">
                      {pl.items.length} wallpapers · Every {pl.rotationMinutes}m · {pl.transition} ·
                      Day {pl.dayStartHour ?? 7}:00 / Night {pl.nightStartHour ?? 19}:00
                    </p>
                  </div>

                  <div className="flex items-center gap-2">
                    {!pl.active ? (
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => savePlaylist({ ...pl, active: true })}
                      >
                        <Play className="size-3.5" />
                        Activate
                      </Button>
                    ) : (
                      <Button variant="secondary" size="sm" onClick={() => void advancePlaylist()}>
                        <SkipForward className="size-3.5" />
                        Next Now
                      </Button>
                    )}
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => setConfirmDeleteId(pl.id)}
                      aria-label="Delete playlist"
                    >
                      <Trash2 className="size-3.5 text-fg-3 hover:text-hot" />
                    </Button>
                  </div>
                </div>

                {/* Reorder items */}
                <div className="flex flex-wrap gap-1.5 border-t border-line pt-2.5">
                  {pl.items.map((wpId, idx) => (
                    <div
                      key={`${wpId}-${idx}`}
                      className="inline-flex items-center gap-1 rounded-full border border-line bg-bg/50 px-2.5 py-1 text-[11px] text-fg-2"
                    >
                      <span>{wpId}</span>
                      <button
                        type="button"
                        onClick={() => moveItem(pl.id, idx, -1)}
                        className="cursor-pointer text-fg-3 hover:text-fg"
                        title="Move earlier"
                      >
                        <ArrowUp className="size-3" />
                      </button>
                      <button
                        type="button"
                        onClick={() => moveItem(pl.id, idx, 1)}
                        className="cursor-pointer text-fg-3 hover:text-fg"
                        title="Move later"
                      >
                        <ArrowDown className="size-3" />
                      </button>
                    </div>
                  ))}
                </div>
              </Panel>
            ))}
          </div>
        </div>
      )}

      {tab === 'schedules' && (
        <div className="space-y-4">
          <Panel className="p-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="font-display text-[16px] font-bold text-fg">
                  Automation Schedules
                </h2>
                <p className="mt-0.5 text-[12px] text-fg-3">
                  Schedule per-monitor playlist rules by day of week, time window, and power state.
                </p>
              </div>
              <div className="flex items-center gap-2 rounded-full border border-line bg-bg/50 px-3 py-1.5">
                <span className="text-[12px] text-fg-2">Suspend All Schedules</span>
                <Switch
                  label="Suspend All Schedules"
                  checked={Boolean(settings.scheduleSuspended)}
                  onChange={(scheduleSuspended) => updateSettings({ scheduleSuspended })}
                />
              </div>
            </div>

            <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-4">
              <input
                type="text"
                value={schedName}
                onChange={(e) => setSchedName(e.target.value)}
                placeholder="Schedule name (e.g. Evening Focus)"
                className="h-9 rounded-xl border border-line-2 bg-bg/60 px-3 text-[12.5px] text-fg sm:col-span-2"
              />
              <Select
                ariaLabel="Schedule target monitor"
                value={schedMonitor}
                onChange={setSchedMonitor}
                options={[
                  { value: 'all', label: 'All Monitors' },
                  ...monitors.map((m) => ({ value: m.id, label: m.name })),
                ]}
              />
              <Button variant="primary" onClick={handleCreateSchedule}>
                <Plus className="size-4" />
                Add Schedule
              </Button>
            </div>

            <div className="mt-3 flex flex-wrap items-center gap-3 text-[12px] text-fg-3">
              <div className="flex items-center gap-1">
                {DAY_LABELS.map((d, i) => {
                  const bit = 1 << i
                  const on = (schedDaysMask & bit) !== 0
                  return (
                    <button
                      key={d}
                      type="button"
                      onClick={() => setSchedDaysMask((m) => m ^ bit)}
                      className={`h-7 cursor-pointer rounded-full border px-2.5 text-[11px] font-medium ${
                        on
                          ? 'border-[var(--g-chip-border)] bg-bg text-fg'
                          : 'border-line bg-bg/35 text-fg-3'
                      }`}
                    >
                      {d}
                    </button>
                  )
                })}
              </div>
              <label className="flex items-center gap-1.5">
                <span>From</span>
                <input
                  type="number"
                  min={0}
                  max={23}
                  value={schedStart}
                  onChange={(e) => setSchedStart(Number(e.target.value) || 0)}
                  className="h-7 w-12 rounded-lg border border-line bg-bg/60 px-1.5 font-mono text-fg"
                />
                <span>to</span>
                <input
                  type="number"
                  min={0}
                  max={23}
                  value={schedEnd}
                  onChange={(e) => setSchedEnd(Number(e.target.value) || 23)}
                  className="h-7 w-12 rounded-lg border border-line bg-bg/60 px-1.5 font-mono text-fg"
                />
              </label>
              <Select
                ariaLabel="Power trigger"
                value={schedPower}
                onChange={setSchedPower}
                className="w-[150px]"
                options={[
                  { value: 'always', label: 'Power: Always' },
                  { value: 'ac-only', label: 'Power: AC Only' },
                  { value: 'battery-friendly', label: 'Battery Friendly' },
                ]}
              />
            </div>
          </Panel>

          <div className="space-y-2">
            {schedules.map((s) => (
              <Panel key={s.id} className="flex flex-wrap items-center justify-between gap-3 p-4">
                <div>
                  <div className="flex items-center gap-2">
                    <span className="text-[14px] font-semibold text-fg">{s.name}</span>
                    <Badge tone={s.enabled ? 'ok' : 'neutral'}>
                      {s.enabled ? 'ENABLED' : 'PAUSED'}
                    </Badge>
                  </div>
                  <p className="mt-0.5 font-mono text-[11px] text-fg-3">
                    {s.monitorId} · {s.startHour}:00–{s.endHour}:00 · {s.powerTrigger}
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <Switch
                    label={`Enable ${s.name}`}
                    checked={s.enabled}
                    onChange={(enabled) => saveSchedule({ ...s, enabled })}
                  />
                  <Button variant="ghost" size="sm" onClick={() => deleteSchedule(s.id)}>
                    <Trash2 className="size-3.5 text-fg-3 hover:text-hot" />
                  </Button>
                </div>
              </Panel>
            ))}
          </div>
        </div>
      )}

      <ConfirmDialog
        open={confirmDeleteId !== null}
        title="Delete Playlist?"
        description="This removes the scheduled rotation playlist from your local SQLite database."
        confirmLabel="Delete"
        danger
        onConfirm={() => {
          if (confirmDeleteId) deletePlaylist(confirmDeleteId)
        }}
        onCancel={() => setConfirmDeleteId(null)}
      />
    </div>
  )
}
