import { useState } from "react";
import { Activity, Clock, Gauge, Network, Wifi } from "lucide-react";
import type { Snapshot } from "../types";
import { api } from "../services/api";
import { usePolledAsync } from "../hooks/useSnapshot";
import { LatencyChart, LossChart } from "../components/charts";
import { PageHeader } from "../components/Layout";
import { Button, InfoNote, KeyValue, Metric, Panel, Segmented, StatusBadge } from "../components/ui";
import { formatPercent, formatRelative, formatShortTime } from "../lib/format";

export function NetworkPage({ snapshot }: { snapshot: Snapshot | null }) {
  const [range, setRange] = useState<"15" | "60" | "360" | "1440">("60");
  const [speed, setSpeed] = useState<{ running: boolean; ok?: boolean; text?: string }>({ running: false });
  const live = !!snapshot;
  const minutes = Number(range);
  const chart = usePolledAsync(() => api.getNetworkChart(minutes), 5000, [minutes], live);

  if (!snapshot) return null;
  const net = snapshot.network;
  const t = net.thresholds;

  const runSpeedTest = async () => {
    setSpeed({ running: true });
    try {
      const res = await api.runSpeedTest();
      setSpeed({
        running: false,
        ok: res.ok,
        text: res.ok
          ? `${res.downloadMbps?.toFixed(1)} Mbps download${res.latencyMs !== null ? ` · ${Math.round(res.latencyMs)} ms latency` : ""}`
          : res.message,
      });
    } catch (e) {
      setSpeed({ running: false, ok: false, text: e instanceof Error ? e.message : String(e) });
    }
  };

  return (
    <div className="animate-fade-in space-y-4">
      <PageHeader
        title="Network Diagnostics"
        description="Network monitoring is independent of camera monitoring. It uses small ICMP, DNS, TCP and HTTPS checks — never continuous bandwidth tests."
        right={
          <>
            <StatusBadge status={net.status} label={net.statusLabel} />
            <Button size="sm" variant="secondary" icon={<Gauge size={14} />} disabled={speed.running} onClick={runSpeedTest}>
              {speed.running ? "Testing…" : "Manual speed test"}
            </Button>
          </>
        }
      />

      {speed.text && (
        <InfoNote tone={speed.ok ? "info" : "warn"} className="selectable">
          {speed.text}
          {speed.ok && <span className="text-ink-500"> · Speed test started by you. It is never run automatically.</span>}
        </InfoNote>
      )}

      <div className="grid grid-cols-12 gap-4">
        <Panel
          className="col-span-12 lg:col-span-4"
          title="Connection"
          icon={<Network size={15} />}
        >
          <div className="flex items-center justify-between gap-3">
            <div className="min-w-0">
              <div className="truncate text-base font-semibold text-ink-100">
                {net.interfaceName ?? "No active interface"}
              </div>
              <div className="mt-0.5 truncate text-[11px] text-ink-500">
                {net.interfaceDescription ?? "Waiting for the first network check"}
              </div>
            </div>
            <StatusBadge status={net.status} />
          </div>
          <p className="mt-2 text-xs leading-relaxed text-ink-400 selectable">{net.diagnosis}</p>
          <div className="mt-3">
            <KeyValue label="Interface type">
              <span className="capitalize">{net.interfaceType}</span>
            </KeyValue>
            <KeyValue label="Default gateway">{net.gateway ?? "—"}</KeyValue>
            <KeyValue label="Gateway reachable">{flag(net.gatewayReachable)}</KeyValue>
            <KeyValue label="Internet available">{flag(net.internetAvailable)}</KeyValue>
            <KeyValue label="DNS resolution">
              {net.dnsOk === null ? "Unknown" : net.dnsOk ? `OK · ${net.dnsMs ?? "—"} ms` : "Failing"}
            </KeyValue>
            <KeyValue label="HTTPS health check">
              {net.httpsOk === null ? "Unknown" : net.httpsOk ? `OK · ${net.httpsMs ?? "—"} ms` : "Failing"}
            </KeyValue>
            <KeyValue label="Last check">{formatShortTime(net.lastCheckAt)}</KeyValue>
            <KeyValue label="Check interval">{(net.intervalMs / 1000).toFixed(0)} s</KeyValue>
            <KeyValue label="Last outage">
              {net.lastOutageAt ? `${formatRelative(net.lastOutageAt)} · ${Math.round((net.lastOutageDurationMs ?? 0) / 1000)} s` : "None recorded"}
            </KeyValue>
            <KeyValue label="Outages today">{net.outagesToday}</KeyValue>
            <KeyValue label="Last speed test">
              {net.lastSpeedTestAt && net.lastSpeedTestMbps !== null
                ? `${net.lastSpeedTestMbps.toFixed(1)} Mbps · ${formatRelative(net.lastSpeedTestAt)}`
                : "Not run"}
            </KeyValue>
          </div>
        </Panel>

        <div className="col-span-12 space-y-4 lg:col-span-8">
          <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
            <Panel>
              <Metric
                label="Latency"
                value={net.latencyMs === null ? "—" : net.latencyMs.toFixed(0)}
                unit="ms"
                tone={toneFor(net.latencyMs, t.latencyWarnMs, t.latencyCritMs)}
                sub={`warn ${t.latencyWarnMs} · crit ${t.latencyCritMs} ms`}
              />
            </Panel>
            <Panel>
              <Metric
                label="Jitter"
                value={net.jitterMs === null ? "—" : net.jitterMs.toFixed(0)}
                unit="ms"
                tone={toneFor(net.jitterMs, t.jitterWarnMs, t.jitterCritMs)}
                sub={`warn ${t.jitterWarnMs} · crit ${t.jitterCritMs} ms`}
              />
            </Panel>
            <Panel>
              <Metric
                label="Packet loss"
                value={net.lossPct === null ? "—" : formatPercent(net.lossPct, 1).replace("%", "")}
                unit="%"
                tone={toneFor(net.lossPct, t.lossWarnPct, t.lossCritPct)}
                sub={`warn ${t.lossWarnPct}% · crit ${t.lossCritPct}%`}
              />
            </Panel>
            <Panel>
              <Metric
                label="Internet"
                value={net.internetAvailable === null ? "—" : net.internetAvailable ? "Up" : "Down"}
                tone={net.internetAvailable === null ? undefined : net.internetAvailable ? "ok" : "crit"}
                sub={net.gatewayReachable === false ? "Gateway unreachable" : "Gateway OK"}
              />
            </Panel>
          </div>

          <Panel
            title="Latency & Jitter"
            subtitle={`Last ${minutes >= 1440 ? "24 hours" : minutes >= 360 ? "6 hours" : minutes + " minutes"}`}
            icon={<Activity size={15} />}
            action={
              <Segmented
                value={range}
                onChange={setRange}
                options={[
                  { value: "15", label: "15 m" },
                  { value: "60", label: "1 h" },
                  { value: "360", label: "6 h" },
                  { value: "1440", label: "24 h" },
                ]}
              />
            }
            padded={false}
          >
            <div className="px-3 pb-3 pt-2">
              <LatencyChart data={chart.data ?? []} height={220} />
            </div>
          </Panel>

          <Panel title="Packet Loss" subtitle="Percentage per diagnostic cycle" icon={<Clock size={15} />} padded={false}>
            <div className="px-3 pb-3 pt-2">
              <LossChart data={chart.data ?? []} height={180} />
            </div>
          </Panel>
        </div>

        <Panel className="col-span-12" title="Health Thresholds" subtitle="Configurable in Settings → Network" icon={<Wifi size={15} />} padded={false}>
          <div className="grid grid-cols-1 gap-0 md:grid-cols-2">
            <table className="w-full text-left text-xs">
              <thead className="border-b border-base-800 text-[10px] uppercase tracking-wider text-ink-500">
                <tr>
                  <th className="px-5 py-2.5 font-medium">Metric</th>
                  <th className="px-3 py-2.5 font-medium">Warning</th>
                  <th className="px-3 py-2.5 font-medium">Critical</th>
                </tr>
              </thead>
              <tbody>
                <ThresholdRow label="Latency" warn={`${t.latencyWarnMs} ms`} crit={`${t.latencyCritMs} ms`} />
                <ThresholdRow label="Packet loss" warn={`${t.lossWarnPct}%`} crit={`${t.lossCritPct}%`} />
                <ThresholdRow label="Jitter" warn={`${t.jitterWarnMs} ms`} crit={`${t.jitterCritMs} ms`} />
                <ThresholdRow label="Internet interruption" warn={`${t.outageWarnSeconds} s`} crit={`${t.outageCritSeconds} s`} />
              </tbody>
            </table>
            <div className="border-t border-base-800 px-5 py-4 text-xs leading-relaxed text-ink-400 md:border-l md:border-t-0">
              <p className="mb-2 font-medium text-ink-200">How the checks work</p>
              <ul className="list-disc space-y-1.5 pl-4">
                <li>Gateway, Cloudflare and Google targets are checked with small ICMP echo requests. One endpoint is never trusted alone.</li>
                <li>DNS resolution and one HTTPS health request return an empty 204 response — very little traffic.</li>
                <li>If the gateway answers but the internet does not, the problem is reported as a WAN/provider problem. If the gateway does not answer, the problem is reported as local.</li>
                <li>If ICMP is blocked, the diagnosis says so and relies on TCP and HTTPS timing.</li>
              </ul>
            </div>
          </div>
        </Panel>
      </div>
    </div>
  );
}

function flag(value: boolean | null): string {
  if (value === null) return "Unknown";
  return value ? "Yes" : "No";
}

function toneFor(value: number | null, warn: number, crit: number): "ok" | "warn" | "crit" | undefined {
  if (value === null) return undefined;
  if (value >= crit) return "crit";
  if (value >= warn) return "warn";
  return "ok";
}

function ThresholdRow({ label, warn, crit }: { label: string; warn: string; crit: string }) {
  return (
    <tr className="border-b border-base-800/60 last:border-b-0">
      <td className="px-5 py-2.5 text-ink-200">{label}</td>
      <td className="px-3 py-2.5 tabular-nums text-amber-300">{warn}</td>
      <td className="px-3 py-2.5 tabular-nums text-rose-300">{crit}</td>
    </tr>
  );
}
