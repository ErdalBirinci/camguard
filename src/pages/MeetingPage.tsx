import { useState } from "react";
import { Info, Settings2, Users, Video } from "lucide-react";
import type { PageId, Snapshot } from "../types";
import { api } from "../services/api";
import { PageHeader } from "../components/Layout";
import { Button, cx, InfoNote, KeyValue, Panel, StatusBadge, TonePill } from "../components/ui";
import { formatDateTime } from "../lib/format";

const CONFIDENCE_INFO: { value: string; label: string; description: string }[] = [
  {
    value: "app_detected",
    label: "Application detected",
    description: "A configured meeting application process is running. This is evidence of use, not proof that a meeting is active.",
  },
  {
    value: "potential",
    label: "Potential meeting",
    description: "A browser that can host a meeting is currently using the camera. The session may be a meeting.",
  },
  {
    value: "confirmed",
    label: "User-confirmed meeting",
    description: "You enabled Meeting in Progress. CamGuard treats the meeting as active and applies meeting-safe policies.",
  },
];

export function MeetingPage({
  snapshot,
  onNavigate,
}: {
  snapshot: Snapshot | null;
  onNavigate: (page: PageId) => void;
}) {
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  if (!snapshot) return null;
  const meeting = snapshot.meeting;

  const toggle = async (active: boolean) => {
    setBusy(true);
    try {
      const res = await api.setMeetingMode(active);
      setMessage({ ok: res.ok, text: res.message });
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const activeApp = meeting.apps.find((a) => a.running);

  return (
    <div className="animate-fade-in space-y-4">
      <PageHeader
        title="Meeting Detection"
        description="CamGuard detects meeting applications by process and adds a manual Meeting in Progress switch. It never reads meeting content or participant information."
        right={
          <>
            <StatusBadge status={meeting.active ? "healthy" : "unknown"} label={meeting.active ? "Meeting active" : "No meeting"} />
            <Button size="sm" variant="ghost" icon={<Settings2 size={14} />} onClick={() => onNavigate("settings")}>
              Configure applications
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
        <Panel className="col-span-12 lg:col-span-6" title="Meeting in Progress" icon={<Users size={15} />}>
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="min-w-0">
              <div className="text-base font-semibold text-ink-100">{meeting.confidenceLabel}</div>
              <p className="mt-1 max-w-md text-xs leading-relaxed text-ink-400">
                Turn this on when you join a meeting. CamGuard then applies meeting-safe recovery policies: it avoids
                disruptive operations, skips optional stream checks and reports problems with higher priority.
              </p>
            </div>
            <button
              type="button"
              disabled={busy}
              onClick={() => toggle(!meeting.manual)}
              className={cx(
                "relative inline-flex h-9 w-16 shrink-0 items-center rounded-full border transition-colors disabled:opacity-50",
                meeting.manual ? "border-emerald-400/50 bg-emerald-500/30" : "border-base-600 bg-base-800",
              )}
              aria-pressed={meeting.manual}
              aria-label="Meeting in Progress"
            >
              <span
                className={cx(
                  "inline-block h-7 w-7 rounded-full bg-white shadow transition-transform",
                  meeting.manual ? "translate-x-8" : "translate-x-1",
                )}
              />
            </button>
          </div>

          <div className="mt-4">
            <KeyValue label="Manual meeting mode">{meeting.manual ? "On" : "Off"}</KeyValue>
            <KeyValue label="Detection confidence">
              <TonePill tone={meeting.confidence === "confirmed" ? "ok" : meeting.confidence === "app_detected" ? "warn" : meeting.confidence === "potential" ? "info" : "muted"}>
                {meeting.confidenceLabel}
              </TonePill>
            </KeyValue>
            <KeyValue label="Meeting active since">
              {meeting.since ? formatDateTime(meeting.since) : "—"}
            </KeyValue>
            <KeyValue label="Meeting-safe policy">{meeting.safeMode ? "Active" : "Not active"}</KeyValue>
            <KeyValue label="Active camera session">
              {snapshot.camera.cameraInUseBy ? `In use by ${snapshot.camera.cameraInUseBy}` : "Not detected"}
            </KeyValue>
          </div>

          <InfoNote tone="muted" className="mt-4">
            Meeting-safe policies: passive recovery runs first. Restarting the Controller is skipped when it could
            interrupt an active capture session. Advanced device recovery always requires your explicit confirmation.
            CamGuard never closes or restarts your meeting application.
          </InfoNote>
        </Panel>

        <Panel className="col-span-12 lg:col-span-6" title="Configured Applications" subtitle="Process names are configurable in Settings" icon={<Video size={15} />} padded={false}>
          <table className="w-full text-left text-xs">
            <thead className="border-b border-base-800 text-[10px] uppercase tracking-wider text-ink-500">
              <tr>
                <th className="px-5 py-2.5 font-medium">Application</th>
                <th className="px-3 py-2.5 font-medium">Kind</th>
                <th className="px-3 py-2.5 font-medium">Process</th>
                <th className="px-5 py-2.5 text-right font-medium">State</th>
              </tr>
            </thead>
            <tbody>
              {meeting.apps.map((app) => (
                <tr key={app.name} className="border-b border-base-800/60 last:border-b-0">
                  <td className="px-5 py-3 font-medium text-ink-200">{app.name}</td>
                  <td className="px-3 py-3 capitalize text-ink-400">{app.kind}</td>
                  <td className="px-3 py-3 font-mono text-[11px] text-ink-500">{app.process ?? "—"}</td>
                  <td className="px-5 py-3 text-right">
                    <StatusBadge
                      status={app.running ? (app.confidence === "potential" ? "monitoring" : "healthy") : "unknown"}
                      label={app.running ? (app.confidence === "potential" ? "Using camera" : "Running") : "Not running"}
                      size="sm"
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {activeApp && (
            <div className="px-5 pb-5 pt-3 text-[11px] text-ink-500">
              Detected process: <span className="font-mono text-ink-300">{activeApp.process}</span>
            </div>
          )}
        </Panel>

        <Panel className="col-span-12" title="Confidence Levels" icon={<Info size={15} />}>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
            {CONFIDENCE_INFO.map((c) => (
              <div key={c.value} className="rounded-lg border border-base-800 bg-base-850/60 p-4">
                <div className="text-sm font-medium text-ink-100">{c.label}</div>
                <p className="mt-1.5 text-xs leading-relaxed text-ink-400">{c.description}</p>
              </div>
            ))}
          </div>
          <p className="mt-4 text-xs leading-relaxed text-ink-400">
            Google Chrome or Microsoft Edge running in the background does not prove that a Google Meet session is
            active. CamGuard therefore treats browser processes as weak evidence unless the browser is actually using
            the camera, or you confirm the meeting manually.
          </p>
        </Panel>
      </div>
    </div>
  );
}
