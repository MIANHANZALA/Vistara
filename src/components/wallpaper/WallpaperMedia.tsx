import { AlertTriangle, Film, Image as ImageIcon } from 'lucide-react'
import { useEffect, useRef, useState, type CSSProperties } from 'react'
import { cn } from '../../lib/cn'
import type { FitMode, Wallpaper } from '../../types/vistara'

export function isLocalWallpaper(wp: Pick<Wallpaper, 'sourceType' | 'provider'>): boolean {
  return wp.sourceType === 'local' || wp.provider === 'local-import'
}

const videoPosterCache = new Map<string, string>()

function mapObjectFitClass(fitMode?: FitMode): string {
  switch (fitMode) {
    case 'fit':
      return 'object-contain'
    case 'stretch':
      return 'object-fill'
    case 'center':
      return 'object-none'
    case 'fill':
    case 'span':
    default:
      return 'object-cover'
  }
}

interface WallpaperMediaProps {
  wallpaper: Wallpaper
  mode: 'card' | 'detail' | 'thumb'
  hovered?: boolean
  globalPlaybackPaused?: boolean
  fitMode?: FitMode
  filter?: string
  muted?: boolean
  volume?: number
  speed?: number
  className?: string
  style?: CSSProperties
}

export default function WallpaperMedia({
  wallpaper,
  mode,
  hovered = false,
  globalPlaybackPaused = false,
  fitMode = 'fill',
  filter,
  muted = true,
  volume = 0.35,
  speed = 1,
  className,
  style,
}: WallpaperMediaProps) {
  const isLocal = isLocalWallpaper(wallpaper)
  const isLocalVideo = isLocal && wallpaper.kind === 'live'
  const mediaSrc =
    mode === 'detail'
      ? wallpaper.imageUrl
      : wallpaper.thumbnailUrl || wallpaper.imageUrl

  const [loadFailed, setLoadFailed] = useState(false)
  const [posterUrl, setPosterUrl] = useState<string | null>(() =>
    mediaSrc ? videoPosterCache.get(mediaSrc) ?? null : null
  )
  const [docHidden, setDocHidden] = useState(() =>
    typeof document !== 'undefined' ? document.hidden : false
  )
  const videoRef = useRef<HTMLVideoElement | null>(null)

  useEffect(() => {
    const onVis = () => setDocHidden(document.hidden)
    document.addEventListener('visibilitychange', onVis)
    return () => document.removeEventListener('visibilitychange', onVis)
  }, [])

  useEffect(() => {
    setLoadFailed(false)
    setPosterUrl(mediaSrc ? videoPosterCache.get(mediaSrc) ?? null : null)
  }, [wallpaper.id, mediaSrc, wallpaper.fileMissing])

  const shouldMountLiveVideo =
    isLocalVideo &&
    !wallpaper.fileMissing &&
    Boolean(mediaSrc) &&
    (mode === 'detail' ||
      (mode === 'card' && hovered && !globalPlaybackPaused && !docHidden) ||
      !posterUrl)

  useEffect(() => {
    if (!shouldMountLiveVideo) return
    const el = videoRef.current
    if (!el) return

    if (docHidden) {
      el.pause()
      return
    }

    if (mode === 'detail') {
      el.muted = muted
      el.volume = Math.max(0, Math.min(1, volume))
      el.playbackRate = Math.max(0.25, Math.min(2.5, speed))
      if (globalPlaybackPaused) {
        el.pause()
      } else {
        void el.play().catch(() => {})
      }
      return
    }

    el.muted = true
    if (mode === 'card' && hovered && !globalPlaybackPaused) {
      void el.play().catch(() => {})
    } else {
      el.pause()
    }
  }, [shouldMountLiveVideo, mode, hovered, globalPlaybackPaused, docHidden, muted, volume, speed, mediaSrc])

  if (wallpaper.fileMissing || loadFailed || !mediaSrc) {
    const isMissing = Boolean(wallpaper.fileMissing)
    return (
      <div
        className={cn(
          'flex size-full flex-col items-center justify-center gap-1.5 px-3 text-center text-white/75 select-none',
          className
        )}
        style={{ background: wallpaper.fallbackGradient, ...style }}
      >
        {isMissing ? (
          <AlertTriangle className={cn(mode === 'thumb' ? 'size-4 text-amber-300' : 'size-6 text-amber-300')} />
        ) : wallpaper.kind === 'live' ? (
          <Film className={cn(mode === 'thumb' ? 'size-4 opacity-70' : 'size-6 opacity-70')} />
        ) : (
          <ImageIcon className={cn(mode === 'thumb' ? 'size-4 opacity-70' : 'size-6 opacity-70')} />
        )}
        {mode !== 'thumb' && (
          <span className="max-w-[200px] truncate text-[11px] font-medium text-white/75">
            {isMissing ? 'Local file missing' : 'Preview unavailable'}
          </span>
        )}
      </div>
    )
  }

  const fitClass = mode === 'detail' ? mapObjectFitClass(fitMode) : 'object-cover'

  if (isLocalVideo) {
    if (mode !== 'detail' && posterUrl && !(mode === 'card' && hovered && !globalPlaybackPaused && !docHidden)) {
      return (
        <img
          src={posterUrl}
          alt={wallpaper.title}
          style={{ filter, ...style }}
          className={cn('size-full', fitClass, className)}
        />
      )
    }

    return (
      <video
        ref={videoRef}
        src={mediaSrc}
        muted={mode === 'detail' ? muted : true}
        loop={mode !== 'thumb'}
        playsInline
        preload="metadata"
        onLoadedMetadata={(e) => {
          const v = e.currentTarget
          if (v.currentTime === 0 && v.duration > 0.25) {
            try {
              v.currentTime = 0.1
            } catch {
              // ignore seek errors
            }
          }
        }}
        onSeeked={(e) => {
          if (mode === 'detail' || posterUrl || !mediaSrc) return
          const v = e.currentTarget
          if (v.videoWidth > 0 && v.videoHeight > 0) {
            try {
              const canvas = document.createElement('canvas')
              canvas.width = 320
              canvas.height = Math.max(180, Math.round((320 * v.videoHeight) / v.videoWidth))
              const ctx = canvas.getContext('2d')
              if (ctx) {
                ctx.drawImage(v, 0, 0, canvas.width, canvas.height)
                const dataUrl = canvas.toDataURL('image/jpeg', 0.78)
                videoPosterCache.set(mediaSrc, dataUrl)
                setPosterUrl(dataUrl)
              }
            } catch {
              // ignore tainted canvas on cross-origin streams
            }
          }
        }}
        onError={() => setLoadFailed(true)}
        style={{ filter, ...style }}
        className={cn('size-full', fitClass, className)}
      />
    )
  }

  return (
    <img
      src={mediaSrc}
      alt={wallpaper.title}
      loading={mode === 'card' ? 'lazy' : undefined}
      onError={() => setLoadFailed(true)}
      style={{ filter, ...style }}
      className={cn(
        'size-full',
        fitClass,
        mode === 'card' &&
          wallpaper.kind === 'live' &&
          hovered &&
          !globalPlaybackPaused &&
          'live-ambient-motion',
        mode === 'detail' &&
          wallpaper.kind === 'live' &&
          !globalPlaybackPaused &&
          'live-ambient-motion',
        className
      )}
    />
  )
}
