import { ChevronDown, Check } from 'lucide-react'
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { cn } from '../../lib/cn'

export interface SelectOption<T extends string> {
  value: T
  label: string
}

export interface DropdownPosition {
  top: number
  left: number
  minWidth: number
  maxHeight: number
  openUpward: boolean
}

export function computeDropdownPosition(
  rect: Pick<DOMRect, 'top' | 'bottom' | 'left' | 'right' | 'width'>,
  viewportWidth: number,
  viewportHeight: number,
  optionCount: number
): DropdownPosition {
  const minWidth = Math.max(176, Math.round(rect.width))
  const estimatedHeight = Math.min(280, optionCount * 32 + 16)
  const spaceBelow = viewportHeight - rect.bottom - 10
  const spaceAbove = rect.top - 10
  const openUpward = spaceBelow < estimatedHeight && spaceAbove > spaceBelow
  const maxHeight = Math.max(120, Math.min(300, openUpward ? spaceAbove : spaceBelow))
  const top = openUpward
    ? Math.max(8, rect.top - Math.min(estimatedHeight, maxHeight) - 6)
    : Math.min(viewportHeight - 128, rect.bottom + 6)
  const left = Math.max(8, Math.min(rect.left, viewportWidth - minWidth - 8))

  return { top, left, minWidth, maxHeight, openUpward }
}

interface SelectProps<T extends string> {
  options: SelectOption<T>[]
  value: T
  onChange: (value: T) => void
  ariaLabel: string
  className?: string
}

export default function Select<T extends string>({
  options,
  value,
  onChange,
  ariaLabel,
  className,
}: SelectProps<T>) {
  const [open, setOpen] = useState(false)
  const [pos, setPos] = useState<DropdownPosition | null>(null)
  const buttonRef = useRef<HTMLButtonElement>(null)
  const menuRef = useRef<HTMLDivElement>(null)
  const active = options.find((o) => o.value === value) ?? options[0]

  const updatePos = useCallback(() => {
    const btn = buttonRef.current
    if (!btn) return
    const rect = btn.getBoundingClientRect()
    setPos(
      computeDropdownPosition(
        rect,
        window.innerWidth,
        window.innerHeight,
        options.length
      )
    )
  }, [options.length])

  useLayoutEffect(() => {
    if (!open) return
    updatePos()
  }, [open, updatePos])

  useEffect(() => {
    if (!open) return
    const onDocClick = (e: MouseEvent) => {
      const target = e.target as Node
      if (
        buttonRef.current?.contains(target) ||
        menuRef.current?.contains(target)
      ) {
        return
      }
      setOpen(false)
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false)
    }
    const onReposition = () => updatePos()
    document.addEventListener('mousedown', onDocClick)
    document.addEventListener('keydown', onKey)
    window.addEventListener('resize', onReposition)
    window.addEventListener('scroll', onReposition, true)
    return () => {
      document.removeEventListener('mousedown', onDocClick)
      document.removeEventListener('keydown', onKey)
      window.removeEventListener('resize', onReposition)
      window.removeEventListener('scroll', onReposition, true)
    }
  }, [open, updatePos])

  return (
    <div className={cn('relative inline-block', className)}>
      <button
        ref={buttonRef}
        type="button"
        aria-label={ariaLabel}
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className="flex h-8 w-full cursor-pointer items-center justify-between gap-2 rounded-full border border-line-2 bg-bg/60 px-3 text-[12px] font-medium text-fg-2 transition-colors hover:border-[var(--g-ghost-border)] hover:text-fg"
      >
        <span className="truncate">{active?.label}</span>
        <ChevronDown
          className={cn(
            'size-3.5 shrink-0 text-fg-3 transition-transform duration-200',
            open && 'rotate-180'
          )}
        />
      </button>

      {open &&
        pos &&
        createPortal(
          <div
            ref={menuRef}
            style={{
              position: 'fixed',
              top: pos.top,
              left: pos.left,
              minWidth: pos.minWidth,
              maxHeight: pos.maxHeight,
              zIndex: 9999,
            }}
            className="glass animate-pop-in overflow-y-auto rounded-[16px] border border-line-2 bg-surface/95 p-1.5 shadow-pop [--g-glass:var(--g-glass-strong)]"
          >
            {options.map((opt) => {
              const selected = opt.value === value
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => {
                    onChange(opt.value)
                    setOpen(false)
                  }}
                  className={cn(
                    'flex w-full cursor-pointer items-center justify-between gap-2 rounded-[10px] px-2.5 py-1.5 text-left text-[12px] transition-colors',
                    selected
                      ? 'bg-raised font-semibold text-fg'
                      : 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg'
                  )}
                >
                  <span className="truncate">{opt.label}</span>
                  {selected && <Check className="size-3.5 shrink-0 text-fg" />}
                </button>
              )
            })}
          </div>,
          document.body
        )}
    </div>
  )
}
