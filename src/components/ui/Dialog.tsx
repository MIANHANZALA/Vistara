import { type ReactNode, useEffect, useRef } from 'react'
import { createPortal } from 'react-dom'
import { cn } from '../../lib/cn'

interface DialogProps {
  onClose: () => void
  labelledBy?: string
  align?: 'center' | 'top'
  className?: string
  children: ReactNode
}

export default function Dialog({
  onClose,
  labelledBy,
  align = 'center',
  className,
  children,
}: DialogProps) {
  const onCloseRef = useRef(onClose)
  onCloseRef.current = onClose

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onCloseRef.current()
    }
    document.addEventListener('keydown', onKey)
    const previousOverflow = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    return () => {
      document.removeEventListener('keydown', onKey)
      document.body.style.overflow = previousOverflow
    }
  }, [])

  return createPortal(
    <div
      className={cn(
        'fixed inset-0 z-50 flex justify-center p-3 sm:p-5',
        align === 'top' ? 'items-start pt-[11vh]' : 'items-center'
      )}
    >
      <div
        className="animate-fade-in absolute inset-0 bg-black/65 backdrop-blur-sm"
        onClick={onClose}
      />
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={labelledBy}
        className={cn(
          'glass animate-dialog-in relative max-h-[calc(100dvh-2rem)] w-full overflow-y-auto rounded-[24px] [--g-glass:var(--g-glass-strong)]',
          className
        )}
      >
        {children}
      </div>
    </div>,
    document.body
  )
}
