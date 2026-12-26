import {
  Activity,
  AlertTriangle,
  Camera,
  ChevronRight,
  Clock,
  LifeBuoy,
  Network,
  ShieldCheck,
  Users,
} from "lucide-react";
import type { PageId, Snapshot } from "../types";
import { api } from "../services/api";
import { usePolledAsync } from "../hooks/useSnapshot";
import { CameraEventChart, IncidentFrequencyChart, LatencyChart, LossChart } from "../components/charts";
import { EventList } from "../components/EventList";
import { PageHeader } from "../components/Layout";
import { Button, cx, EmptyState, InfoNote, KeyValue, Metric, Panel, StatusBadge } from "../components/ui";
import {
  formatMs,
  formatPercent,
  formatRelative,
  formatShortTime,
} from "../lib/format";
import { incidentStatusTone, TONE_TEXT } from "../lib/status";

export function DashboardPage({
  snapshot,
  onNavigate,
}: {
  snapshot: Snapshot | null;
  onNavigate: (page: PageId) => void;
}) {
  const live = !!snapshot;
  const netChart = usePolledAsync(() => api.getNetworkChart(60), 5000, [], live);
  const camChart = usePolledAsync(() => api.getCameraEventChart(24), 15000, [], live);
  const freqChart = usePolledAsync(() => api.getIncidentFrequency(14), 30000, [], live);

  if (!snapshot) return null;
  const { camera, network, meeting, recovery } = snapshot;
  const preferred = camera.preferred;
  const controller = camera.controller;

  return (
    <div className="animate-fade-in space-y-4" data-testid="dashboard">
      <PageHeader
        title="Dashboard"
        description="Live camera, network, meeting and recovery status. Every value is measured locally — nothing is sent to the cloud."
        right={
          <>
            <StatusBadge status={camera.status} label={`Camera: ${camera.statusLabel}`} pulse={camera.status === "recovering"} />
            <StatusBadge status={network.status} label={`Network: ${network.statusLabel}`} />
          </>
        }
      />

      {snapshot.activeIncident && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-rose-400/25 bg-rose-400/[0.06] px-5 py-3.5">
          <div className="flex items-start gap-3">
            <AlertTriangle size={17} className="mt-0.5 shrink-0 text-rose-300" />
            <div>
              <div className="text-[13px] font-medium text-rose-100">
                Active incident · {snapshot.activeIncident.classificationLabel}
              </div>
              <div className="mt-0.5 max-w-3xl text-xs leading-relaxed text-rose-100/70 selectable">
                {snapshot.activeIncident.summary}
              </div>
            </div>
          </div>
          <Button size="sm" variant="danger" onClick={() => onNavigate("recovery")} icon={<ChevronRight size={14} />}>
            Open Recovery Center
          </Button>
        </div>
      )}

      <div className="grid grid-cols-12 gap-4">
        {/* Camera status */}
        <Panel
          className="col-span-12 lg:col-span-5"
          title="Camera Status"
          icon={<Camera size={15} />}
          action={
            <Button size="sm" variant="ghost" onClick={() => onNavigate("camera")}>
              Details
            </Button>
          }
        >
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0">
              <div className="truncate text-base font-semibold text-ink-100">
                {preferred?.friendlyName ?? "No camera selected"}
              </div>
              <div className="mt-0.5 truncate font-mono text-[11px] text-ink-500">
                {preferred?.instanceId ?? "A camera is selected automatically after the first scan"}
              </div>
            </div>
            <StatusBadge
              status={camera.status}
              label={camera.status === "healthy" ? "Healthy" : undefined}
              pulse={camera.status === "recovering"}
            />
          </div>
          <p className="mt-2 text-xs leading-relaxed text-ink-400">{camera.statusLabel}</p>

          <div className="mt-4 grid grid-cols-2 gap-x-6 gap-y-1">
            <KeyValue label="Device available">
              {camera.present ? "Yes" : preferred ? "No" : "Unknown"}
            </KeyValue>
            <KeyValue label="Stream verification">
              <span className="capitalize">{camera.stream.state.replace("_", " ")}</span>
            </KeyValue>
            <KeyValue label="Controller">
              <span className="inline-flex items-center gap-1.5">
                <StatusBadge status={controller.status} size="sm" label={controller.statusLabel} />
              </span>
            </KeyValue>
            <KeyValue label="In use by">
              {camera.cameraInUseBy ?? "No application"}
            </KeyValue>
            <KeyValue label="Last disconnect">
              {camera.lastDisconnectAt ? formatRelative(camera.lastDisconnectAt) : "None recorded"}
            </KeyValue>
            <KeyValue label="Disconnects today">{camera.disconnectsToday}</KeyValue>
          </div>
          {camera.stream.state !== "verified" && camera.present && (
            <InfoNote tone={camera.stream.state === "failed" ? "crit" : "muted"} className="mt-3">
              {camera.stream.state === "in_use"
                ? "Another application is using the camera. CamGuard does not open a second capture session."
                : camera.stream.state === "failed"
                  ? `Stream verification failed: ${camera.stream.detail}`
                  : "Stream state is unknown or unverified. CamGuard never shows Healthy without supporting evidence."}
            </InfoNote>
          )}
        </Panel>

        {/* Network status */}
        <Panel
          className="col-span-12 lg:col-span-4"
          title="Network Status"
          icon={<Network size={15} />}
          action={
            <Button size="sm" variant="ghost" onClick={() => onNavigate("network")}>
              Details
            </Button>
          }
        >
          <div className="flex items-center justify-between gap-3">
            <div className="min-w-0">
              <div className="truncate text-sm font-medium text-ink-100">
                {network.interfaceName ?? "No active interface"}
              </div>
              <div className="mt-0.5 text-[11px] uppercase tracking-wider text-ink-500">
                {network.interfaceType}
                {network.gateway ? ` · gateway ${network.gateway}` : ""}
              </div>
            </div>
            <StatusBadge status={network.status} />
          </div>
          <div className="mt-4 grid grid-cols-2 gap-x-6 gap-y-1">
            <KeyValue label="Internet">{flag(network.internetAvailable)}</KeyValue>
            <KeyValue label="Gateway">{flag(network.gatewayReachable)}</KeyValue>
            <KeyValue label="Latency">{formatMs(network.latencyMs)}</KeyValue>
            <KeyValue label="Jitter">{formatMs(network.jitterMs)}</KeyValue>
            <KeyValue label="Packet loss">{formatPercent(network.lossPct)}</KeyValue>
            <KeyValue label="DNS">
              {network.dnsOk === null ? "Unknown" : network.dnsOk ? `OK${network.dnsMs !== null ? ` · ${network.dnsMs} ms` : ""}` : "Failing"}
            </KeyValue>
            <KeyValue label="HTTPS check">
              {network.httpsOk === null ? "Unknown" : network.httpsOk ? `OK${network.httpsMs !== null ? ` · ${network.httpsMs} ms` : ""}` : "Failing"}
            </KeyValue>
            <KeyValue label="Last check">{formatShortTime(network.lastCheckAt)}</KeyValue>
          </div>
          <p className="mt-3 text-xs leading-relaxed text-ink-400">{network.diagnosis}</p>
        </Panel>

        {/* Recovery status */}
        <Panel
          className="col-span-12 lg:col-span-3"
          title="Recovery Status"
          icon={<LifeBuoy size={15} />}
          action={
            <Button size="sm" variant="ghost" onClick={() => onNavigate("recovery")}>
              Center
            </Button>
          }
        >
          <div className="text-sm font-medium text-ink-100">{recovery.stateLabel}</div>
          <div className="mt-1 flex items-center gap-2">
            <StatusBadge
              status={
                recovery.state === "idle"
                  ? "monitoring"
                  : recovery.state === "manual_required"
                    ? "warning"
                    : recovery.state === "cooldown"
                      ? "warning"
                      : "recovering"
              }
              label={recovery.autoRecoveryEnabled ? "Automatic recovery on" : "Automatic recovery off"}
              size="sm"
            />
          </div>
          <div className="mt-4 space-y-1">
            <KeyValue label="Last attempt">
              {recovery.lastAttemptAt ? formatRelative(recovery.lastAttemptAt) : "None"}
            </KeyValue>
            <KeyValue label="Last success">
              {recovery.lastSuccessAt ? formatRelative(recovery.lastSuccessAt) : "None"}
            </KeyValue>
            <KeyValue label="Success rate">
              {recovery.successRate === null ? "No incidents yet" : formatPercent(recovery.successRate * 100, 0)}
            </KeyValue>
            <KeyValue label="Recovered incidents">
              {recovery.successes} / {recovery.attemptsTotal} attempts
            </KeyValue>
          </div>
        </Panel>

        {/* Meeting status */}
        <Panel
          className="col-span-12 lg:col-span-4"
          title="Meeting Status"
          icon={<Users size={15} />}
          action={
            <Button size="sm" variant="ghost" onClick={() => onNavigate("meeting")}>
              Details
            </Button>
          }
        >
          <div className="flex items-center justify-between gap-3">
            <div className="text-sm font-medium text-ink-100">{meeting.confidenceLabel}</div>
            <StatusBadge
              status={meeting.confidence === "confirmed" ? "healthy" : meeting.active ? "monitoring" : "unknown"}
              label={meeting.active ? "Active" : "Inactive"}
              size="sm"
            />
          </div>
          <div className="mt-3 space-y-1">
            <KeyValue label="Manual meeting mode">{meeting.manual ? "On" : "Off"}</KeyValue>
            <KeyValue label="Meeting-safe policy">{meeting.safeMode ? "Enabled" : "Not active"}</KeyValue>
            <KeyValue label="Active monitoring">{snapshot.monitoring.paused ? "Paused" : "Running"}</KeyValue>
          </div>
          <div className="mt-3">
            {meeting.apps.filter((a) => a.running).length === 0 ? (
              <p className="text-xs text-ink-500">No configured meeting application is running.</p>
            ) : (
              <ul className="space-y-1.5">
                {meeting.apps
                  .filter((a) => a.running)
                  .map((a) => (
                    <li key={a.name} className="flex items-center justify-between gap-2 text-xs">
                      <span className="truncate text-ink-200">{a.name}</span>
                      <span className="shrink-0 font-mono text-[10px] text-ink-500">{a.process}</span>
                    </li>
                  ))}
              </ul>
            )}
          </div>
        </Panel>

        <Panel
          className="col-span-12 lg:col-span-8"
          title="Network Latency & Jitter"
          subtitle="Last 60 minutes · one diagnostic cycle every few seconds · no bandwidth tests"
          icon={<Activity size={15} />}
          padded={false}
        >
          <div className="px-3 pb-3 pt-2">
            <LatencyChart data={netChart.data ?? []} height={200} />
          </div>
        </Panel>

        <Panel className="col-span-12 md:col-span-4" title="Packet Loss" subtitle="Last 60 minutes" icon={<Clock size={15} />} padded={false}>
          <div className="px-3 pb-3 pt-2">
            <LossChart data={netChart.data ?? []} height={200} />
          </div>
        </Panel>

        <Panel
          className="col-span-12 md:col-span-4"
          title="Camera Connection Events"
          subtitle="Last 24 hours, per hour"
          icon={<ShieldCheck size={15} />}
          padded={false}
        >
          <div className="px-3 pb-3 pt-2">
            <CameraEventChart data={camChart.data ?? []} height={185} />
          </div>
        </Panel>

        <Panel
          className="col-span-12 md:col-span-4"
          title="Incident Frequency"
          subtitle="Last 14 days"
          icon={<AlertTriangle size={15} />}
          padded={false}
        >
          <div className="px-3 pb-3 pt-2">
            <IncidentFrequencyChart data={freqChart.data ?? []} height={185} />
          </div>
        </Panel>

        <Panel
          className="col-span-12 md:col-span-4"
          title="Recent Incidents"
          icon={<LifeBuoy size={15} />}
          action={
            <Button size="sm" variant="ghost" onClick={() => onNavigate("incidents")}>
              All
            </Button>
          }
          padded={false}
        >
          {snapshot.recentIncidents.length === 0 ? (
            <EmptyState
              title="No incidents recorded"
              description="CamGuard is monitoring. Disconnections and correlated failures appear here."
            />
          ) : (
            <ul className="max-h-[220px] overflow-y-auto px-4 py-2">
              {snapshot.recentIncidents.slice(0, 6).map((inc) => (
                <li key={inc.id} className="border-b border-base-800/70 py-2.5 last:border-b-0">
                  <button
                    type="button"
                    onClick={() => onNavigate("incidents")}
                    className="flex w-full items-start justify-between gap-2 text-left"
                  >
                    <span className="min-w-0">
                      <span className="block truncate text-[13px] font-medium text-ink-200">
                        {inc.classificationLabel}
                      </span>
                      <span className="mt-0.5 block text-[11px] text-ink-500">
                        {formatRelative(inc.startedAt)}
                        {inc.cameraName ? ` · ${inc.cameraName}` : ""}
                      </span>
                    </span>
                    <span className={cx("shrink-0 text-[11px] font-medium", TONE_TEXT[incidentStatusTone(inc.status)])}>
                      {inc.statusLabel}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </Panel>

        <Panel
          className="col-span-12 lg:col-span-6"
          title="Recent Events"
          subtitle="Newest first"
          icon={<Activity size={15} />}
          padded={false}
        >
          <div className="max-h-[260px] overflow-y-auto px-4 py-2">
            <EventList events={snapshot.recentEvents.slice(0, 12)} emptyLabel="No events recorded yet." />
          </div>
        </Panel>

        <Panel
          className="col-span-12 lg:col-span-6"
          title="System Resources"
          icon={<Activity size={15} />}
        >
          <div className="grid grid-cols-3 gap-6">
            <Metric label="CPU" value={snapshot.resources.cpuPct === null ? "—" : snapshot.resources.cpuPct.toFixed(1)} unit="%" />
            <Metric
              label="Memory"
              value={snapshot.resources.memPct === null ? "—" : snapshot.resources.memPct.toFixed(1)}
              unit="%"
              sub={
                snapshot.resources.memUsedMb !== null && snapshot.resources.memTotalMb !== null
                  ? `${Math.round(snapshot.resources.memUsedMb)} / ${Math.round(snapshot.resources.memTotalMb)} MB`
                  : undefined
              }
            />
            <Metric
              label="Resource pressure"
              value={snapshot.resources.pressure ? "High" : snapshot.resources.updatedAt ? "Normal" : "—"}
              tone={snapshot.resources.pressure ? "warn" : undefined}
            />
          </div>
          <p className="mt-4 text-xs leading-relaxed text-ink-400">
            High CPU or memory usage is recorded as context around camera incidents. It is never treated as proof of a
            camera failure.
          </p>
        </Panel>
      </div>
    </div>
  );
}

function flag(value: boolean | null): string {
  if (value === null) return "Unknown";
  return value ? "Reachable" : "Unreachable";
}
