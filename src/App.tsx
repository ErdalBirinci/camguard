import { useState } from "react";
import { AlertCircle } from "lucide-react";
import type { PageId } from "./types";
import { api } from "./services/api";
import { useSnapshot } from "./hooks/useSnapshot";
import { Sidebar, TopBar } from "./components/Layout";
import { Button, ErrorState, InfoNote, LoadingState } from "./components/ui";
import { DashboardPage } from "./pages/Dashboard";
import { CameraPage } from "./pages/CameraPage";
import { NetworkPage } from "./pages/NetworkPage";
import { MeetingPage } from "./pages/MeetingPage";
import { RecoveryPage } from "./pages/RecoveryPage";
import { IncidentsPage } from "./pages/IncidentsPage";
import { ReportsPage } from "./pages/ReportsPage";
import { SettingsPage } from "./pages/SettingsPage";
import { AboutPage } from "./pages/AboutPage";

export default function App() {
  const [page, setPage] = useState<PageId>("dashboard");
  const { snapshot, error, loading, refresh } = useSnapshot(1000);
  const [busy, setBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const togglePause = async () => {
    if (!snapshot) return;
    setBusy(true);
    setActionError(null);
    try {
      await api.setPaused(!snapshot.monitoring.paused);
      refresh();
    } catch (e) {
      setActionError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const setMeetingMode = async (active: boolean) => {
    setBusy(true);
    setActionError(null);
    try {
      await api.setMeetingMode(active);
      refresh();
    } catch (e) {
      setActionError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  if (!snapshot && loading) {
    return (
      <div className="flex h-full items-center justify-center bg-base-950">
        <LoadingState label="Starting CamGuard…" />
      </div>
    );
  }

  if (!snapshot && error) {
    return (
      <div className="flex h-full items-center justify-center bg-base-950 p-8">
        <div className="w-full max-w-lg rounded-2xl border border-base-700 bg-base-900 p-8">
          <ErrorState
            message={
              api.isAvailable()
                ? `CamGuard could not reach its monitoring service: ${error}`
                : "The CamGuard desktop backend is not available in this preview environment. Start the app with the Tauri desktop shell to see live monitoring data."
            }
            onRetry={api.isAvailable() ? refresh : undefined}
          />
        </div>
      </div>
    );
  }

  if (!snapshot) return null;

  return (
    <div className="flex h-full overflow-hidden bg-base-950 text-ink-100">
      <Sidebar page={page} onNavigate={setPage} snapshot={snapshot} />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar snapshot={snapshot} onTogglePause={togglePause} onSetMeetingMode={setMeetingMode} busy={busy} />
        {actionError && (
          <div className="px-6 pt-3">
            <InfoNote tone="crit">
              <span className="flex items-center gap-2 selectable">
                <AlertCircle size={13} /> {actionError}
                <Button size="sm" variant="ghost" className="ml-2" onClick={() => setActionError(null)}>
                  Dismiss
                </Button>
              </span>
            </InfoNote>
          </div>
        )}
        <main className="flex-1 overflow-y-auto px-6 py-5">
          <div className="mx-auto max-w-[1440px]">
            {page === "dashboard" && <DashboardPage snapshot={snapshot} onNavigate={setPage} />}
            {page === "camera" && <CameraPage snapshot={snapshot} />}
            {page === "network" && <NetworkPage snapshot={snapshot} />}
            {page === "meeting" && <MeetingPage snapshot={snapshot} onNavigate={setPage} />}
            {page === "recovery" && <RecoveryPage snapshot={snapshot} />}
            {page === "incidents" && <IncidentsPage />}
            {page === "reports" && <ReportsPage />}
            {page === "settings" && <SettingsPage />}
            {page === "about" && <AboutPage />}
          </div>
        </main>
        {error && (
          <div className="border-t border-base-800 bg-base-900/80 px-6 py-2 text-[11px] text-amber-300">
            Monitoring service connection interrupted: {error}
          </div>
        )}
      </div>
    </div>
  );
}
