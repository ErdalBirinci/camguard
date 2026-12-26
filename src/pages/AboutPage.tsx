import { Database, FileText, FolderOpen, Lock, ShieldCheck } from "lucide-react";
import { api } from "../services/api";
import { useAsync } from "../hooks/useSnapshot";
import { usePolledAsync } from "../hooks/useSnapshot";
import { PageHeader } from "../components/Layout";
import { ErrorState, InfoNote, KeyValue, LoadingState, Panel, StatusBadge } from "../components/ui";

export function AboutPage() {
  const info = useAsync(() => api.getAppInfo(), []);
  const snap = usePolledAsync(() => api.getSnapshot(), 2000, []);
  const data = info.data;

  return (
    <div className="animate-fade-in space-y-4">
      <PageHeader title="About CamGuard" description="Intelligent Webcam Monitoring & Recovery" />

      <div className="grid grid-cols-12 gap-4">
        <Panel className="col-span-12 lg:col-span-6" title="CamGuard" icon={<ShieldCheck size={15} />}>
          {info.loading && !data ? (
            <LoadingState />
          ) : info.error ? (
            <ErrorState message={info.error} onRetry={info.reload} />
          ) : data ? (
            <>
              <div className="flex items-start gap-4">
                <div className="flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl border border-accent-400/30 bg-accent-500/10 text-accent-300">
                  <ShieldCheck size={28} />
                </div>
                <div className="min-w-0">
                  <div className="text-lg font-semibold text-ink-100">{data.name}</div>
                  <div className="text-xs text-ink-400">{data.subtitle}</div>
                  <div className="mt-1.5 flex flex-wrap items-center gap-2">
                    <StatusBadge status="monitoring" label={`Version ${data.version}`} size="sm" />
                    <StatusBadge status={data.isElevated ? "healthy" : "unknown"} label={data.isElevated ? "Running as administrator" : "Standard user"} size="sm" />
                    {snap.data?.monitoring.simulation && <StatusBadge status="warning" label="Simulation mode" size="sm" />}
                  </div>
                </div>
              </div>
              <div className="mt-4">
                <KeyValue label="Platform">{data.os} · {data.arch}</KeyValue>
                <KeyValue label="Desktop framework">Tauri {data.tauriVersion} · Rust + React + TypeScript</KeyValue>
                <KeyValue label="Data folder">
                  <span className="break-all font-mono text-[11px] selectable">{data.dataDir}</span>
                </KeyValue>
                <KeyValue label="Database">
                  <span className="break-all font-mono text-[11px] selectable">{data.dbPath}</span>
                </KeyValue>
                <KeyValue label="Local log file">
                  <span className="break-all font-mono text-[11px] selectable">{data.logPath}</span>
                </KeyValue>
              </div>
            </>
          ) : null}
        </Panel>

        <Panel className="col-span-12 lg:col-span-6" title="Privacy by Design" icon={<Lock size={15} />}>
          <ul className="space-y-2.5 text-xs leading-relaxed text-ink-300">
            <li className="flex gap-2"><span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-emerald-400" />Runs fully locally. No account, no cloud backend, no telemetry, no analytics.</li>
            <li className="flex gap-2"><span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-emerald-400" />Never captures or stores webcam images. Stream checks read one frame and discard it immediately.</li>
            <li className="flex gap-2"><span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-emerald-400" />Never records microphone audio, meeting content or participant information.</li>
            <li className="flex gap-2"><span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-emerald-400" />Never stores passwords or credentials.</li>
            <li className="flex gap-2"><span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-emerald-400" />Exports happen only when you request them. Files stay in your export folder.</li>
            <li className="flex gap-2"><span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-emerald-400" />Administrator rights are requested only for optional advanced device recovery.</li>
          </ul>
          <InfoNote tone="muted" className="mt-4">
            All monitoring data is stored in a local SQLite database on this computer. Events and incidents older than
            the configured retention period are removed automatically.
          </InfoNote>
        </Panel>

        <Panel className="col-span-12 lg:col-span-6" title="How CamGuard Works" icon={<Database size={15} />}>
          <div className="space-y-3 text-xs leading-relaxed text-ink-300">
            <p>
              <span className="font-medium text-ink-100">Camera watchdog.</span> Enumerates Windows imaging devices
              through SetupAPI, receives device notifications on arrival and removal, and verifies frames through Media
              Foundation only when the camera is not in use and no meeting is active.
            </p>
            <p>
              <span className="font-medium text-ink-100">Network watchdog.</span> Measures gateway reachability, internet
              reachability, DNS resolution, TCP connect time, HTTPS health, latency, jitter and packet loss against
              multiple targets. It never runs continuous bandwidth tests.
            </p>
            <p>
              <span className="font-medium text-ink-100">Correlation engine.</span> Links camera, device, controller,
              meeting, network and resource events in a time window and produces an evidence-based classification.
              A temporal association is never presented as a confirmed root cause.
            </p>
            <p>
              <span className="font-medium text-ink-100">Recovery engine.</span> Passive wait, then re-enumeration, then
              a controlled Controller restart (meeting-safe), then an optional user-confirmed device reset. Retry limits,
              exponential cooldown and a full recovery history apply.
            </p>
          </div>
          <InfoNote tone="warn" className="mt-3">
            CamGuard can restore camera availability in Windows. It cannot force your meeting application to resume its
            old video session — reselect or toggle the camera in the app if needed. USB and network connectivity are
            separate systems: a network interruption does not by itself disconnect a USB camera.
          </InfoNote>
        </Panel>

        <Panel className="col-span-12 lg:col-span-6" title="Documentation" icon={<FileText size={15} />}>
          <div className="space-y-2 text-xs leading-relaxed text-ink-300">
            <p>The project folder includes full documentation:</p>
            <ul className="space-y-1.5 pl-4 list-disc">
              <li><span className="font-mono text-ink-200">docs/ARCHITECTURE.md</span> — modules, data flow, database schema</li>
              <li><span className="font-mono text-ink-200">docs/INSTALLATION.md</span> — installer and build steps</li>
              <li><span className="font-mono text-ink-200">docs/USER_GUIDE.md</span> — pages, settings, recovery policies</li>
              <li><span className="font-mono text-ink-200">docs/TROUBLESHOOTING.md</span> — common problems and limits</li>
              <li><span className="font-mono text-ink-200">docs/SECURITY.md</span> — privacy, permissions and threat notes</li>
            </ul>
          </div>
          <div className="mt-4 flex flex-wrap gap-2">
            <StatusBadge status="healthy" label="No cloud connection required" size="sm" />
            <StatusBadge status="healthy" label="Local SQLite storage" size="sm" />
            <StatusBadge status="monitoring" label="Inno Setup not required · NSIS installer" size="sm" />
          </div>
          <div className="mt-3 flex items-center gap-2 text-[11px] text-ink-500">
            <FolderOpen size={12} /> © 2026 CamGuard
          </div>
        </Panel>
      </div>
    </div>
  );
}
