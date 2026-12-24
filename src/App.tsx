import { useEffect } from 'react'
import CommandPalette from './components/layout/CommandPalette'
import Sidebar from './components/layout/Sidebar'
import TopBar from './components/layout/TopBar'
import ToastContainer from './components/ui/ToastContainer'
import ErrorBoundary from './components/ui/ErrorBoundary'
import WallpaperDetailModal from './components/wallpaper/WallpaperDetailModal'
import { installFx } from './lib/fx'
import { VistaraProvider, useVistara } from './state/VistaraContext'
import CollectionsView from './views/CollectionsView'
import DiscoverView from './views/DiscoverView'
import DownloadsView from './views/DownloadsView'
import FavoritesView from './views/FavoritesView'
import LiveWallpapersView from './views/LiveWallpapersView'
import MonitorsView from './views/MonitorsView'
import SettingsView from './views/SettingsView'
import StaticWallpapersView from './views/StaticWallpapersView'

function VistaraShell() {
  const { view, toasts, dismissToast } = useVistara()

  useEffect(() => {
    return installFx()
  }, [])

  const renderView = () => {
    switch (view) {
      case 'discover':
        return <DiscoverView />
      case 'live':
        return <LiveWallpapersView />
      case 'static':
        return <StaticWallpapersView />
      case 'collections':
        return <CollectionsView initialTab="collections" />
      case 'playlists':
        return <CollectionsView initialTab="playlists" />
      case 'favorites':
        return <FavoritesView />
      case 'downloads':
        return <DownloadsView />
      case 'monitors':
        return <MonitorsView />
      case 'settings':
        return <SettingsView />
    }
  }

  return (
    <div className="relative flex h-full w-full flex-col bg-bg text-fg">
      {/* Subtle atmospheric canvas wash (no heavy neon glows) */}
      <div
        aria-hidden="true"
        className="pointer-events-none fixed inset-0 z-0 opacity-60"
        style={{
          background:
            'radial-gradient(900px 520px at 14% -10%, rgb(130 155 205 / 0.08), transparent 65%), radial-gradient(800px 480px at 90% 105%, rgb(140 165 210 / 0.06), transparent 65%)',
        }}
      />

      <TopBar />

      <div className="relative z-10 flex min-h-0 flex-1 gap-3 p-3">
        <Sidebar />
        <main className="no-scrollbar min-w-0 flex-1 overflow-y-auto pr-1">{renderView()}</main>
      </div>

      <WallpaperDetailModal />
      <CommandPalette />
      <ToastContainer toasts={toasts} onDismiss={dismissToast} />
    </div>
  )
}

export default function App() {
  return (
    <ErrorBoundary>
      <VistaraProvider>
        <VistaraShell />
      </VistaraProvider>
    </ErrorBoundary>
  )
}
