import { useState } from "react";
import { Camera, Cpu, Eye, Play, RotateCcw, ShieldAlert, Wrench } from "lucide-react";
import type { Snapshot } from "../types";
import { api } from "../services/api";
import { PageHeader } from "../components/Layout";
import { Button, cx, InfoNote, KeyValue, Panel, StatusBadge } from "../components/ui";
import { formatDateTime, formatRelative } from "../lib/format";

export function CameraPage({ snapshot }: { snapshot: Snapshot | null }) {
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  if (!snapshot) return null;
  const { camera } = snapshot;
  const preferred = camera.preferred;
  const controller = camera.controller;

  const run = async (fn: () => Promise<{ ok: boolean; message: string }>) => {
    setBusy(true);
    try {
      const res = await fn();
      setMessage({ ok: res.ok, text: res.message });
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const simulate = async (action: string) => {
    setBusy(true);
    try {
      const res = await api.simulate(action);
      setMessage({ ok: res.ok, text: res.message });
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="animate-fade-in space-y-4">
      <PageHeader
        title="Camera Monitoring"
        description="The camera watchdog uses Windows device notifications and a polling fallback. It checks stream health only when it is safe to do so."
        right={
          <>
            <StatusBadge status={camera.status} label={camera.statusLabel} pulse={camera.status === "recovering"} />
            <Button
              size="sm"
              icon={<Eye size={14} />}
              disabled={busy}
              onClick={() => run(() => api.verifyCameraNow())}
            >
              Verify stream now
            </Button>
          </>
        }
      />

      {message && (
        <InfoNote tone={message.ok ? "info" : "warn"} className="selectable">
          {message.text}
        </InfoNote>
      )}

      <div className="grid grid-cols-12 gap-4">
        <Panel className="col-span-12 lg:col-span-7" title="Watched Camera" icon={<Camera size={15} />}>
          <div className="flex items-start justify-between gap-4">
            <div className="min-w-0">
              <div className="truncate text-lg font-semibold text-ink-100">
                {preferred?.friendlyName ?? "No camera selected"}
              </div>
              <div className="mt-1 break-all font-mono text-[11px] text-ink-500 selectable">
                {preferred?.instanceId ?? "CamGuard selects an Insta360 camera automatically when one appears."}
              </div>
            </div>
            <StatusBadge status={camera.status} />
          </div>

          <div className="mt-4 grid grid-cols-1 gap-x-8 sm:grid-cols-2">
            <div>
              <KeyValue label="Device available in Windows">
                {camera.present ? "Yes" : preferred ? "No — disconnected" : "Unknown"}
              </KeyValue>
              <KeyValue label="Visible to capture stack">
                {preferred?.visibleToCaptureStack === null || preferred?.visibleToCaptureStack === undefined
                  ? "Unknown"
                  : preferred.visibleToCaptureStack
                    ? "Yes (Media Foundation)"
                    : "No — driver or capture stack issue"}
              </KeyValue>
              <KeyValue label="Stream state">
                <span className="capitalize">{camera.stream.state.replace("_", " ")}</span>
              </KeyValue>
              <KeyValue label="Stream detail">
                <span className="selectable">{camera.stream.detail}</span>
              </KeyValue>
              <KeyValue label="Last stream verification">
                {camera.stream.lastVerifiedAt ? formatRelative(camera.stream.lastVerifiedAt) : "Never"}
              </KeyValue>
            </div>
            <div>
              <KeyValue label="In use by other application">{camera.cameraInUseBy ?? "None detected"}</KeyValue>
              <KeyValue label="Last disconnect">
                {camera.lastDisconnectAt ? formatDateTime(camera.lastDisconnectAt) : "None recorded"}
              </KeyValue>
              <KeyValue label="Disconnects today">{camera.disconnectsToday}</KeyValue>
              <KeyValue label="Stream verification setting">
                {camera.verificationEnabled ? "Enabled" : "Disabled"}
              </KeyValue>
              <KeyValue label="Insta360 device">
                {preferred ? (preferred.isInsta360 ? "Yes" : "No") : "—"}
              </KeyValue>
            </div>
          </div>

          <InfoNote tone="muted" className="mt-4">
            CamGuard never opens a second capture session while another application uses the camera or a meeting is in
            progress. If an independent stream check is not possible, the stream state is reported as{" "}
            <strong>unverified</strong>, never as Healthy. CamGuard does not store any video frames.
          </InfoNote>
        </Panel>

        <Panel className="col-span-12 lg:col-span-5" title="Insta360 Link Controller" icon={<Cpu size={15} />}>
          <div className="flex items-center justify-between gap-3">
            <div className="text-sm font-medium text-ink-100">
              {controller.installed ? "Installed" : "Not found"}
            </div>
            <StatusBadge status={controller.status} label={controller.statusLabel} />
          </div>
          <div className="mt-3 break-all font-mono text-[11px] text-ink-500 selectable">
            {controller.installedPath ?? "Executable path not detected. You can set it in Settings."}
          </div>
          <div className="mt-3">
            <KeyValue label="Process running">{controller.running ? "Yes" : "No"}</KeyValue>
            <KeyValue label="Processes">
              {controller.processes.length ? controller.processes.join(", ") : "None"}
            </KeyValue>
            <KeyValue label="Last start">
              {controller.lastStartAt ? formatRelative(controller.lastStartAt) : "Unknown"}
            </KeyValue>
            <KeyValue label="Last exit">
              {controller.lastExitAt ? formatRelative(controller.lastExitAt) : "None observed"}
            </KeyValue>
            <KeyValue label="Restarts today">{controller.restartsToday}</KeyValue>
            <KeyValue label="Auto restart policy">
              {controller.autoRestart ? "Allowed by settings" : "Not allowed"}
            </KeyValue>
          </div>
          <div className="mt-4 flex flex-wrap gap-2">
            <Button
              variant="secondary"
              icon={<RotateCcw size={14} />}
              disabled={busy}
              onClick={() => run(() => api.restartController())}
            >
              {controller.running ? "Restart Controller" : "Start Controller"}
            </Button>
          </div>
          <p className="mt-3 text-[11px] leading-relaxed text-ink-500">
            The Controller is restarted only when CamGuard can do so without interrupting a functioning capture
            session. If the camera is in use, the action is blocked.
          </p>
        </Panel>

        <Panel
          className="col-span-12 lg:col-span-7"
          title="Camera Devices"
          subtitle="Select the camera CamGuard should watch. Devices are remembered by their Windows instance ID."
          icon={<Camera size={15} />}
          padded={false}
        >
          {camera.devices.length === 0 ? (
            <div className="px-5 py-8 text-center text-xs text-ink-500">
              No camera devices have been seen yet. Connect a webcam and CamGuard will detect it automatically.
            </div>
          ) : (
            <table className="w-full text-left text-xs">
              <thead className="border-b border-base-800 text-[10px] uppercase tracking-wider text-ink-500">
                <tr>
                  <th className="px-5 py-2.5 font-medium">Device</th>
                  <th className="px-3 py-2.5 font-medium">Status</th>
                  <th className="px-3 py-2.5 font-medium">Last seen</th>
                  <th className="px-5 py-2.5 text-right font-medium">Watch</th>
                </tr>
              </thead>
              <tbody>
                {camera.devices.map((d) => (
                  <tr key={d.instanceId} className="border-b border-base-800/60 last:border-b-0">
                    <td className="px-5 py-3">
                      <div className="flex items-center gap-2">
                        <span className="font-medium text-ink-100">{d.friendlyName}</span>
                        {d.isInsta360 && (
                          <span className="rounded border border-accent-400/25 bg-accent-400/10 px-1.5 py-0.5 text-[10px] font-medium text-accent-300">
                            Insta360
                          </span>
                        )}
                        {d.isPreferred && (
                          <span className="rounded border border-emerald-400/25 bg-emerald-400/10 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
                            Watched
                          </span>
                        )}
                      </div>
                      <div className="mt-0.5 break-all font-mono text-[10px] text-ink-500">{d.instanceId}</div>
                    </td>
                    <td className="px-3 py-3">
                      <StatusBadge status={d.present ? "healthy" : "disconnected"} label={d.present ? "Present" : "Not present"} size="sm" />
                    </td>
                    <td className="px-3 py-3 text-ink-400">{formatRelative(d.lastSeen)}</td>
                    <td className="px-5 py-3 text-right">
                      <Button
                        size="sm"
                        variant={d.isPreferred ? "ghost" : "secondary"}
                        disabled={busy || d.isPreferred}
                        onClick={() => run(() => api.selectPreferredCamera(d.instanceId))}
                      >
                        {d.isPreferred ? "Watching" : "Watch this"}
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Panel>

        <div className="col-span-12 space-y-4 lg:col-span-5">
          <Panel title="Recovery Guidance" icon={<ShieldAlert size={15} />}>
            <ul className="space-y-2.5 text-xs leading-relaxed text-ink-300">
              <li>
                When the camera returns, CamGuard verifies the device first. The stream is reported as{" "}
                <span className="text-ink-100">verified</span> only after a frame is delivered safely.
              </li>
              <li>
                CamGuard cannot restore the video inside your meeting application. If video does not resume, reselect
                the camera or switch the camera off and on in Teams, Zoom, Meet or OBS.
              </li>
              <li>
                If recovery fails, check the USB cable and port, then use the Recovery Center for the next permitted
                action.
              </li>
            </ul>
          </Panel>

          {snapshot.monitoring.simulation && (
            <Panel title="Simulation Controls" subtitle="Visible only in Simulation Mode" icon={<Wrench size={15} />}>
              <div className="grid grid-cols-2 gap-2">
                <Button size="sm" disabled={busy} onClick={() => simulate("remove_camera")}>
                  Simulate camera removal
                </Button>
                <Button size="sm" disabled={busy} onClick={() => simulate("restore_camera")}>
                  Simulate camera return
                </Button>
                <Button size="sm" disabled={busy} onClick={() => simulate("fail_stream")}>
                  Simulate stream failure
                </Button>
                <Button size="sm" disabled={busy} onClick={() => simulate("fix_stream")}>
                  Fix simulated stream
                </Button>
                <Button size="sm" disabled={busy} onClick={() => simulate("crash_controller")}>
                  Simulate Controller crash
                </Button>
                <Button size="sm" disabled={busy} icon={<Play size={13} />} onClick={() => simulate("start_controller")}>
                  Start Controller
                </Button>
                <Button size="sm" variant="ghost" className="col-span-2" disabled={busy} onClick={() => simulate("reset")}>
                  Reset simulation
                </Button>
              </div>
            </Panel>
          )}
        </div>
      </div>
      <div className={cx("text-[11px] text-ink-500", busy && "animate-pulse-soft")}>
        {busy ? "Working…" : "All device checks are read-only unless you approve a recovery action."}
      </div>
    </div>
  );
}
