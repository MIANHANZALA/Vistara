import type { ButtonHTMLAttributes, ReactNode } from 'react'
import { cn } from '../../lib/cn'

type Variant = 'primary' | 'secondary' | 'ghost' | 'danger' | 'glass'
type Size = 'sm' | 'md' | 'lg'

const VARIANTS: Record<Variant, string> = {
  primary: 'btn-ink hover:-translate-y-px',
  secondary:
    'border border-line-2 bg-[var(--g-ghost-hover)]/60 text-fg backdrop-blur-sm hover:-translate-y-px hover:border-[var(--g-ghost-border)] hover:bg-[var(--g-ghost-hover)]',
  ghost: 'text-fg-2 hover:bg-[var(--g-ghost-hover)] hover:text-fg',
  danger:
    'bg-hot text-white shadow-[0_10px_24px_-10px_var(--g-hot)] hover:-translate-y-px hover:brightness-110',
  glass:
    'glass text-fg hover:-translate-y-px hover:border-line-2',
}

const SIZES: Record<Size, string> = {
  sm: 'h-8 px-3 text-[12px] gap-1.5 rounded-[10px]',
  md: 'h-9 px-4 text-[13px] gap-2 rounded-xl',
  lg: 'h-11 px-5 text-[13.5px] gap-2 rounded-xl',
}

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant
  size?: Size
  magnetic?: boolean
  children: ReactNode
}

export default function Button({
  variant = 'primary',
  size = 'md',
  magnetic = false,
  className,
  type = 'button',
  children,
  ...props
}: ButtonProps) {
  return (
    <button
      type={type}
      data-magnetic={magnetic ? 'true' : undefined}
      className={cn(
        'relative inline-flex shrink-0 cursor-pointer items-center justify-center font-semibold whitespace-nowrap transition-[transform,translate,box-shadow,background,border-color,color,filter] duration-300 ease-brand select-none active:translate-y-0 active:scale-[0.97] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:pointer-events-none disabled:opacity-45',
        VARIANTS[variant],
        SIZES[size],
        className
      )}
      {...props}
    >
      {children}
    </button>
  )
}
