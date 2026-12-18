import { Sliders } from 'lucide-react'
import { useEffect, useState } from 'react'
import type { CustomQualitySpec, QualityTier } from '../../types/vistara'
import { cn } from '../../lib/cn'

export const CUSTOM_LIMITS = {
  width: { min: 640, max: 7680, fallback: 3840 },
  height: { min: 360, max: 4320, fallback: 2160 },
  fps: { min: 15, max: 144, fallback: 60 },
} as const

export function parseClampedDimension(
  raw: string,
  min: number,
  max: number,
  fallback: number
): number {
  const digits = raw.replace(/[^\d]/g, '')
  if (!digits) return fallback
  const n = Number.parseInt(digits, 10)
  if (!Number.isFinite(n)) return fallback
  return Math.max(min, Math.min(max, n))
}

function isInRange(raw: string, min: number, max: number): boolean {
  if (!raw.trim()) return false
  const n = Number.parseInt(raw, 10)
  return Number.isFinite(n) && n >= min && n <= max
}

interface QualitySelectorProps {
  value: QualityTier
  onChange: (tier: QualityTier) => void
  customSpec: CustomQualitySpec
  onCustomChange: (spec: CustomQualitySpec) => void
  sizesMb?: Record<Exclude<QualityTier, 'custom'>, number>
  isLive?: boolean
  compact?: boolean
  className?: string
}

const QUALITY_OPTIONS: Array<{ tier: QualityTier; label: string; sub: string }> = [
  { tier: 'live-1080', label: 'Live 1080', sub: '1920×1080' },
  { tier: '2k', label: '2K', sub: '2560×1440' },
  { tier: '4k', label: '4K', sub: '3840×2160' },
  { tier: 'custom', label: 'Custom', sub: 'Manual' },
]

export function estimateCustomSizeMb(
  spec: CustomQualitySpec,
  base4kMb = 36,
  isLive = false
): number {
  const pixelsRatio = (spec.width * spec.height) / (3840 * 2160)
  const fpsFactor = isLive ? spec.fps / 60 : 1
  return Math.max(4, Math.round(base4kMb * pixelsRatio * fpsFactor))
}

export default function QualitySelector({
  value,
  onChange,
  customSpec,
  onCustomChange,
  sizesMb,
  isLive = false,
  compact = false,
  className,
}: QualitySelectorProps) {
  const [focusedField, setFocusedField] = useState<'width' | 'height' | 'fps' | null>(null)
  const [widthDraft, setWidthDraft] = useState(() => String(customSpec.width))
  const [heightDraft, setHeightDraft] = useState(() => String(customSpec.height))
  const [fpsDraft, setFpsDraft] = useState(() => String(customSpec.fps))

  useEffect(() => {
    if (focusedField !== 'width') setWidthDraft(String(customSpec.width))
  }, [customSpec.width, focusedField])

  useEffect(() => {
    if (focusedField !== 'height') setHeightDraft(String(customSpec.height))
  }, [customSpec.height, focusedField])

  useEffect(() => {
    if (focusedField !== 'fps') setFpsDraft(String(customSpec.fps))
  }, [customSpec.fps, focusedField])

  const handleDraftChange = (field: 'width' | 'height' | 'fps', raw: string) => {
    const cleaned = raw.replace(/[^\d]/g, '')
    if (field === 'width') {
      setWidthDraft(cleaned)
      if (isInRange(cleaned, CUSTOM_LIMITS.width.min, CUSTOM_LIMITS.width.max)) {
        onCustomChange({ ...customSpec, width: Number.parseInt(cleaned, 10) })
      }
    } else if (field === 'height') {
      setHeightDraft(cleaned)
      if (isInRange(cleaned, CUSTOM_LIMITS.height.min, CUSTOM_LIMITS.height.max)) {
        onCustomChange({ ...customSpec, height: Number.parseInt(cleaned, 10) })
      }
    } else {
      setFpsDraft(cleaned)
      if (isInRange(cleaned, CUSTOM_LIMITS.fps.min, CUSTOM_LIMITS.fps.max)) {
        onCustomChange({ ...customSpec, fps: Number.parseInt(cleaned, 10) })
      }
    }
  }

  const commitField = (field: 'width' | 'height' | 'fps') => {
    setFocusedField((prev) => (prev === field ? null : prev))
    if (field === 'width') {
      const next = parseClampedDimension(
        widthDraft,
        CUSTOM_LIMITS.width.min,
        CUSTOM_LIMITS.width.max,
        CUSTOM_LIMITS.width.fallback
      )
      setWidthDraft(String(next))
      if (next !== customSpec.width) onCustomChange({ ...customSpec, width: next })
    } else if (field === 'height') {
      const next = parseClampedDimension(
        heightDraft,
        CUSTOM_LIMITS.height.min,
        CUSTOM_LIMITS.height.max,
        CUSTOM_LIMITS.height.fallback
      )
      setHeightDraft(String(next))
      if (next !== customSpec.height) onCustomChange({ ...customSpec, height: next })
    } else {
      const next = parseClampedDimension(
        fpsDraft,
        CUSTOM_LIMITS.fps.min,
        CUSTOM_LIMITS.fps.max,
        CUSTOM_LIMITS.fps.fallback
      )
      setFpsDraft(String(next))
      if (next !== customSpec.fps) onCustomChange({ ...customSpec, fps: next })
    }
  }

  const widthInvalid =
    widthDraft.length > 0 &&
    !isInRange(widthDraft, CUSTOM_LIMITS.width.min, CUSTOM_LIMITS.width.max)
  const heightInvalid =
    heightDraft.length > 0 &&
    !isInRange(heightDraft, CUSTOM_LIMITS.height.min, CUSTOM_LIMITS.height.max)
  const fpsInvalid =
    fpsDraft.length > 0 && !isInRange(fpsDraft, CUSTOM_LIMITS.fps.min, CUSTOM_LIMITS.fps.max)

  return (
    <div className={cn('space-y-2.5', className)}>
      <div className="grid grid-cols-4 gap-1.5">
        {QUALITY_OPTIONS.map((opt) => {
          const active = value === opt.tier
          const sizeLabel =
            opt.tier === 'custom'
              ? `${estimateCustomSizeMb(customSpec, sizesMb?.['4k'] ?? 32, isLive)} MB`
              : sizesMb
                ? `${sizesMb[opt.tier]} MB`
                : opt.sub

          return (
            <button
              key={opt.tier}
              type="button"
              onClick={() => onChange(opt.tier)}
              className={cn(
                'flex cursor-pointer flex-col items-start rounded-xl border px-2.5 py-2 text-left transition-all duration-250 ease-brand',
                active
                  ? 'border-[var(--g-chip-border)] bg-bg text-fg shadow-card'
                  : 'border-line bg-bg/40 text-fg-3 hover:border-line-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg-2'
              )}
            >
              <span className="flex items-center gap-1 text-[12px] font-semibold">
                {opt.tier === 'custom' && <Sliders className="size-3" />}
                {opt.label}
              </span>
              {!compact && (
                <span className="mt-0.5 font-mono text-[10px] text-fg-3 tabular-nums">
                  {sizeLabel}
                </span>
              )}
            </button>
          )
        })}
      </div>

      {value === 'custom' && (
        <div className="grid grid-cols-3 gap-2 rounded-xl border border-line bg-bg/55 p-2.5">
          <label className="block">
            <span className="block font-mono text-[10px] text-fg-3">Width (px)</span>
            <input
              type="text"
              inputMode="numeric"
              aria-label="Custom width in pixels"
              value={widthDraft}
              onFocus={() => setFocusedField('width')}
              onChange={(e) => handleDraftChange('width', e.target.value)}
              onBlur={() => commitField('width')}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  commitField('width')
                  e.currentTarget.blur()
                }
              }}
              className={cn(
                'mt-1 h-8 w-full rounded-lg border bg-surface px-2 font-mono text-[12px] text-fg tabular-nums focus:outline-none',
                widthInvalid ? 'border-amber-400/70' : 'border-line-2'
              )}
            />
          </label>
          <label className="block">
            <span className="block font-mono text-[10px] text-fg-3">Height (px)</span>
            <input
              type="text"
              inputMode="numeric"
              aria-label="Custom height in pixels"
              value={heightDraft}
              onFocus={() => setFocusedField('height')}
              onChange={(e) => handleDraftChange('height', e.target.value)}
              onBlur={() => commitField('height')}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  commitField('height')
                  e.currentTarget.blur()
                }
              }}
              className={cn(
                'mt-1 h-8 w-full rounded-lg border bg-surface px-2 font-mono text-[12px] text-fg tabular-nums focus:outline-none',
                heightInvalid ? 'border-amber-400/70' : 'border-line-2'
              )}
            />
          </label>
          <label className="block">
            <span className="block font-mono text-[10px] text-fg-3">
              {isLive ? 'Target FPS' : 'Scale FPS'}
            </span>
            <input
              type="text"
              inputMode="numeric"
              aria-label="Custom target FPS"
              value={fpsDraft}
              onFocus={() => setFocusedField('fps')}
              onChange={(e) => handleDraftChange('fps', e.target.value)}
              onBlur={() => commitField('fps')}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  commitField('fps')
                  e.currentTarget.blur()
                }
              }}
              className={cn(
                'mt-1 h-8 w-full rounded-lg border bg-surface px-2 font-mono text-[12px] text-fg tabular-nums focus:outline-none',
                fpsInvalid ? 'border-amber-400/70' : 'border-line-2'
              )}
            />
          </label>
        </div>
      )}
    </div>
  )
}
