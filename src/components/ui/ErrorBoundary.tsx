import { Component, type ErrorInfo, type ReactNode } from 'react'

interface Props {
  children: ReactNode
}

interface State {
  hasError: boolean
  message: string
}

export default class ErrorBoundary extends Component<Props, State> {
  state: State = { hasError: false, message: '' }

  static getDerivedStateFromError(error: Error): State {
    return { hasError: true, message: error?.message || 'Unexpected rendering error' }
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error('[Vistara ErrorBoundary]', error, info.componentStack)
  }

  handleRecover = () => {
    this.setState({ hasError: false, message: '' })
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="flex h-full w-full flex-col items-center justify-center bg-bg p-6 text-center text-fg">
          <div className="max-w-md rounded-2xl border border-line-2 bg-surface p-6 shadow-xl">
            <h2 className="text-[18px] font-semibold">Something went wrong in the UI</h2>
            <p className="mt-2 text-[13px] text-fg-2">
              {this.state.message || 'An unexpected error occurred while rendering this view.'}
            </p>
            <div className="mt-5 flex justify-center gap-2">
              <button
                type="button"
                onClick={this.handleRecover}
                className="cursor-pointer rounded-xl bg-fg px-4 py-2 text-[13px] font-semibold text-bg hover:opacity-90"
              >
                Try Again
              </button>
              <button
                type="button"
                onClick={() => window.location.reload()}
                className="cursor-pointer rounded-xl border border-line-2 bg-raised px-4 py-2 text-[13px] font-medium text-fg hover:bg-raised/80"
              >
                Reload UI
              </button>
            </div>
          </div>
        </div>
      )
    }
    return this.props.children
  }
}
