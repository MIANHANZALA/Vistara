import { cn } from '../../lib/cn'

interface SwitchProps {
  checked: boolean
  onChange: (checked: boolean) => void
  label: string
  disabled?: boolean
  className?: string
}

export default function Switch({ checked, onChange, label, disabled, className }: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cn(
        'relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border transition-colors duration-300 ease-brand focus-visible:outline-2 focus-visible:outline-accent disabled:pointer-events-none disabled:opacity-45',
        checked ? 'border-transparent bg-fg' : 'border-line-2 bg-[var(--g-ghost-hover)]',
        className
      )}
    >
      <span
        className={cn(
          'inline-block size-[18px] rounded-full shadow-card transition-transform duration-300 ease-brand',
          checked ? 'translate-x-[22px] bg-bg' : 'translate-x-[2px] bg-fg-3'
        )}
      />
    </button>
  )
}
