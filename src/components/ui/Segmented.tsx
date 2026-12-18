import { useLayoutEffect, useRef, useState } from 'react'
import type { LucideIcon } from 'lucide-react'
import { cn } from '../../lib/cn'

export interface SegmentedOption<T extends string> {
  value: T
  label: string
  icon?: LucideIcon
  count?: number
}

interface SegmentedProps<T extends string> {
  options: SegmentedOption<T>[]
  value: T
  onChange: (value: T) => void
  label: string
  size?: 'sm' | 'md'
  className?: string
}

export default function Segmented<T extends string>({
  options,
  value,
  onChange,
  label,
  size = 'md',
  className,
}: SegmentedProps<T>) {
  const ref = useRef<HTMLDivElement>(null)
  const [thumb, setThumb] = useState<{ x: number; w: number } | null>(null)

  useLayoutEffect(() => {
    const root = ref.current
    if (!root) return
    const place = () => {
      const el = root.querySelector<HTMLElement>('[data-on="true"]')
      if (el) setThumb({ x: el.offsetLeft, w: el.offsetWidth })
    }
    place()
    const ro = new ResizeObserver(place)
    ro.observe(root)
    return () => ro.disconnect()
  }, [value, options.length])

  return (
    <div
      ref={ref}
      role="radiogroup"
      aria-label={label}
      className={cn(
        'relative inline-flex items-center rounded-full border border-line-2 bg-[var(--g-ghost-hover)]/70 p-[3px] shadow-[inset_0_1px_0_var(--g-rim-low)] backdrop-blur-sm',
        size === 'sm' ? 'h-8' : 'h-9',
        className
      )}
    >
      {thumb && (
        <span
          aria-hidden="true"
          className="absolute top-[3px] bottom-[3px] left-0 rounded-full border border-[var(--g-chip-border)] bg-bg shadow-[inset_0_1px_0_var(--g-rim),0_4px_12px_rgb(0_0_0/0.16)] transition-[transform,width] duration-450 ease-brand"
          style={{ width: thumb.w, transform: `translateX(${thumb.x}px)` }}
        />
      )}
      {options.map((o) => {
        const on = o.value === value
        const Icon = o.icon
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={on}
            data-on={on}
            onClick={() => onChange(o.value)}
            className={cn(
              'relative z-10 inline-flex h-full cursor-pointer items-center gap-1.5 rounded-full font-semibold whitespace-nowrap transition-colors duration-250 focus-visible:outline-2 focus-visible:outline-accent',
              size === 'sm' ? 'px-2.5 text-[11.5px]' : 'px-3.5 text-[12.5px]',
              on ? 'text-fg' : 'text-fg-3 hover:text-fg'
            )}
          >
            {Icon && <Icon className="size-3.5" />}
            <span>{o.label}</span>
            {o.count !== undefined && (
              <span className="font-mono text-[10.5px] text-fg-3 tabular-nums">{o.count}</span>
            )}
          </button>
        )
      })}
    </div>
  )
}
