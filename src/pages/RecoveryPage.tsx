import { useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Clock,
  LifeBuoy,
  RotateCcw,
  ShieldAlert,
  XCircle,
} from "lucide-react";
import type { Snapshot } from "../types";
import { api } from "../services/api";
import { useAsync } from "../hooks/useSnapshot";
import { PageHeader } from "../components/Layout";
import { Button, cx, InfoNote, KeyValue, Metric, Panel, StatusBadge } from "../components/ui";
import { ConfidenceBar } from "../components/charts";
import { formatDateTime, formatRelative, formatTime } from "../lib/format";
import { RECOVERY_STATE_STEPS, TONE_TEXT } from "../lib/status";

export function RecoveryPage({ snapshot }: { snapshot: Snapshot | null }) {
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const incidentId = snapshot?.recovery.activeIncidentId ?? null;
  const detail = useAsync(
    () => (incidentId ? api.getIncident(incidentId) : Promise.resolve(null)),
    [incidentId],
    { enabled: !!incidentId },
  );

  if (!snapshot) return null;
  const rec = snapshot.recovery;
  const incident = detail.data;

  const approve = async (ok: boolean) => {
    if (!rec.pendingProposal) return;
    setBusy(true);
    try {
      const res = await api.approveRecovery(rec.pendingProposal.incidentId, ok);
      setMessage({ ok: res.ok, text: res.message });
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const manualRestart = async () => {
    setBusy(true);
    try {
      const res = await api.restartController();
      setMessage({ ok: res.ok, text: res.message });
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const currentStepIndex = stepIndex(rec.state);

  return (
    <div className="animate-fade-in space-y-4">
      <PageHeader
        title="Recovery Center"
        description="Safe, permission-controlled recovery of camera availability. Every step is recorded with its outcome."
        right={
          <>
            <StatusBadge
              status={
                rec.state === "idle"
                  ? "monitoring"
                  : rec.state === "cooldown" || rec.state === "manual_required"
                    ? "warning"
                    : "recovering"
              }
              label={rec.stateLabel}
              pulse={rec.state !== "idle" && rec.state !== "manual_required"}
            />
            <Button size="sm" variant="secondary" icon={<RotateCcw size={14} />} disabled={busy} onClick={manualRestart}>
              {snapshot.camera.controller.running ? "Restart Controller" : "Start Controller"}
            </Button>
          </>
        }
      />

      {message && (
        <InfoNote tone={message.ok ? "info" : "warn"} className="selectable">
          {message.text}
        </InfoNote>
      )}

      {rec.pendingProposal && (
        <div className="rounded-xl border border-amber-400/40 bg-amber-400/[0.07] p-5">
          <div className="flex items-start gap-3">
            <ShieldAlert size={20} className="mt-0.5 shrink-0 text-amber-300" />
            <div className="min-w-0 flex-1">
              <div className="text-sm font-semibold text-amber-100">Confirmation required: advanced device recovery</div>
              <p className="mt-1.5 text-xs leading-relaxed text-amber-100/80">
                Automatic recovery could not bring the camera back. CamGuard proposes one controlled action that affects
                only the selected camera device.
              </p>
              <div className="mt-3 rounded-lg border border-amber-400/20 bg-base-900/60 p-3.5">
                <KeyValue label="Device">{rec.pendingProposal.deviceName}</KeyValue>
                <KeyValue label="Instance ID">
                  <span className="font-mono text-[11px] selectable">{rec.pendingProposal.deviceInstanceId}</span>
                </KeyValue>
                <KeyValue label="Proposed action">{rec.pendingProposal.action}</KeyValue>
                <div className="pt-2 text-xs leading-relaxed text-ink-300">{rec.pendingProposal.reason}</div>
              </div>
              {!rec.isElevated && (
                <InfoNote tone="warn" className="mt-3">
                  Administrator privileges are required for this action. Exit CamGuard, start it as administrator, and
                  try again. Other recovery options remain available.
                </InfoNote>
              )}
              <div className="mt-3 flex flex-wrap gap-2">
                <Button variant="primary" disabled={busy || !rec.isElevated} icon={<CheckCircle2 size={14} />} onClick={() => approve(true)}>
                  Approve device reset
                </Button>
                <Button variant="secondary" disabled={busy} icon={<XCircle size={14} />} onClick={() => approve(false)}>
                  Decline
                </Button>
              </div>
            </div>
          </div>
        </div>
      )}

      <div className="grid grid-cols-12 gap-4">
        <Panel className="col-span-12 lg:col-span-8" title="Recovery Engine" icon={<LifeBuoy size={15} />}>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <div className="text-base font-semibold text-ink-100">{rec.stateLabel}</div>
              <div className="mt-0.5 text-xs text-ink-400">
                {rec.autoRecoveryEnabled
                  ? "Automatic recovery is enabled. Each step obeys the configured permissions and cooldown."
                  : "Automatic recovery is disabled. You can still run permitted manual actions."}
              </div>
            </div>
            {rec.nextRetryAt && (
              <div className="text-right text-xs text-ink-400">
                <div className="flex items-center justify-end gap-1.5">
                  <Clock size={12} />
                  Next scheduled step
                </div>
                <div className="mt-0.5 font-mono text-ink-200">{formatTime(rec.nextRetryAt)}</div>
              </div>
            )}
          </div>

          <ol className="mt-5 grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-8">
            {RECOVERY_STATE_STEPS.map((step, index) => {
              const active = index === currentStepIndex;
              const passed = currentStepIndex >= 0 && index < currentStepIndex && rec.state !== "idle";
              return (
                <li
                  key={step.value}
                  className={cx(
                    "rounded-lg border px-2.5 py-2 text-[11px] leading-tight",
                    active
                      ? "border-accent-400/50 bg-accent-400/10 text-accent-100"
                      : passed
                        ? "border-base-700 bg-base-850 text-ink-300"
                        : "border-base-800 bg-base-900/40 text-ink-500",
                  )}
                >
                  <div className="mb-1 font-mono text-[10px] opacity-70">{index + 1}</div>
                  {step.label}
                </li>
              );
            })}
          </ol>

          <div className="mt-5 grid grid-cols-2 gap-6 border-t border-base-800 pt-4 sm:grid-cols-4">
            <Metric label="Attempts recorded" value={rec.attemptsTotal} />
            <Metric label="Recovered incidents" value={rec.successes} tone="ok" />
            <Metric
              label="Recovery success rate"
              value={rec.successRate === null ? "—" : `${Math.round(rec.successRate * 100)}%`}
            />
            <Metric
              label="Last success"
              value={rec.lastSuccessAt ? formatRelative(rec.lastSuccessAt) : "—"}
              sub={rec.lastAttemptAt ? `Last attempt ${formatRelative(rec.lastAttemptAt)}` : undefined}
            />
          </div>
        </Panel>

        <Panel className="col-span-12 lg:col-span-4" title="Recovery Permissions" icon={<ShieldAlert size={15} />}>
          <KeyValue label="Automatic recovery">
            {rec.autoRecoveryEnabled ? "Enabled" : "Disabled"}
          </KeyValue>
          <KeyValue label="Controller restart">
            {rec.controllerRestartAllowed ? (rec.controllerRecoveryAvailable ? "Allowed" : "Allowed · Controller not installed") : "Not allowed"}
          </KeyValue>
          <KeyValue label="Advanced device reset">
            {rec.advancedRecoveryAllowed ? (rec.isElevated ? "Allowed (administrator)" : "Allowed · needs administrator") : "Not allowed"}
          </KeyValue>
          <KeyValue label="Meeting-safe policy">{snapshot.meeting.safeMode ? "Active" : "Applies when a meeting is detected"}</KeyValue>
          <InfoNote tone="muted" className="mt-3">
            CamGuard never restarts Windows, never power-cycles hardware and never disables unrelated USB devices. A
            failed action is not repeated in a tight loop: cooldowns and retry limits apply.
          </InfoNote>
        </Panel>

        {snapshot.activeIncident && (
          <Panel
            className="col-span-12 lg:col-span-7"
            title="Active Incident"
            icon={<AlertTriangle size={15} />}
            action={<StatusBadge status="recovering" label={snapshot.activeIncident.statusLabel} size="sm" />}
          >
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <div className="text-sm font-semibold text-ink-100">
                {snapshot.activeIncident.classificationLabel}
              </div>
              <ConfidenceBar value={snapshot.activeIncident.confidence} />
            </div>
            <p className="mt-2 text-[13px] leading-relaxed text-ink-300 selectable">
              {snapshot.activeIncident.summary}
            </p>
            <div className="mt-3">
              <KeyValue label="Started">{formatDateTime(snapshot.activeIncident.startedAt)}</KeyValue>
              <KeyValue label="Camera">{snapshot.activeIncident.cameraName ?? "Unknown"}</KeyValue>
              <KeyValue label="Evidence events">{snapshot.activeIncident.evidenceCount}</KeyValue>
              <KeyValue label="Incident ID">
                <span className="font-mono text-[11px] selectable">{snapshot.activeIncident.id}</span>
              </KeyValue>
            </div>
          </Panel>
        )}

        <Panel
          className={cx("col-span-12", snapshot.activeIncident ? "lg:col-span-5" : "lg:col-span-12")}
          title="Recovery Attempts for Active Incident"
          icon={<Clock size={15} />}
          padded={false}
        >
          {!incident ? (
            <p className="px-5 py-6 text-center text-xs text-ink-500">
              No active incident. Recovery attempts appear here while an incident is in progress.
            </p>
          ) : incident.recoveryAttempts.length === 0 ? (
            <p className="px-5 py-6 text-center text-xs text-ink-500">No recovery step has run yet.</p>
          ) : (
            <ul className="max-h-[260px] overflow-y-auto px-5 py-2">
              {incident.recoveryAttempts.map((a) => (
                <li key={a.id} className="border-b border-base-800/70 py-2.5 last:border-b-0">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[13px] font-medium text-ink-200">
                      Level {a.level} · {a.action.replace(/_/g, " ")}
                    </span>
                    <span
                      className={cx(
                        "text-[11px] font-medium capitalize",
                        TONE_TEXT[a.outcome === "success" ? "ok" : a.outcome === "failed" ? "crit" : a.outcome === "skipped" ? "warn" : "info"],
                      )}
                    >
                      {a.outcome.replace(/_/g, " ")}
                    </span>
                  </div>
                  <div className="mt-0.5 text-[11px] text-ink-500">
                    {formatTime(a.startedAt)} · {a.detail}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </Panel>
      </div>
    </div>
  );
}

function stepIndex(state: string): number {
  switch (state) {
    case "idle":
      return -1;
    case "passive_wait":
      return 1;
    case "recheck":
      return 2;
    case "controller_recovery":
      return 3;
    case "verifying":
      return 4;
    case "advanced_pending":
      return 5;
    case "advanced_recovery":
      return 6;
    case "cooldown":
      return 7;
    case "manual_required":
      return 7;
    default:
      return -1;
  }
}
