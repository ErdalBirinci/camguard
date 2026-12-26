import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  Legend,
  Line,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type { CameraEventBucket, FrequencyBucket, NetworkPoint } from "../types";
import { EmptyState } from "./ui";

const GRID = "#1c2837";
const AXIS = "#4b5d72";
const TOOLTIP_STYLE = {
  backgroundColor: "#0f1620",
  border: "1px solid #1c2837",
  borderRadius: 10,
  fontSize: 12,
  color: "#e8eef5",
};

function timeLabel(ts: string): string {
  const d = new Date(ts);
  if (Number.isNaN(d.getTime())) return ts;
  return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

export function LatencyChart({ data, height = 190 }: { data: NetworkPoint[]; height?: number }) {
  if (!data.length) {
    return <EmptyState title="No network samples yet" description="Latency appears here after the first diagnostic check completes." />;
  }
  const points = data.map((p) => ({
    time: timeLabel(p.ts),
    latency: p.latencyMs === null ? null : Math.round(p.latencyMs * 10) / 10,
    jitter: p.jitterMs === null ? null : Math.round(p.jitterMs * 10) / 10,
  }));
  return (
    <div style={{ height }}>
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={points} margin={{ top: 6, right: 8, left: -14, bottom: 0 }}>
          <defs>
            <linearGradient id="latencyFill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="#38bdf8" stopOpacity={0.35} />
              <stop offset="100%" stopColor="#38bdf8" stopOpacity={0.02} />
            </linearGradient>
          </defs>
          <CartesianGrid stroke={GRID} strokeDasharray="3 3" vertical={false} />
          <XAxis dataKey="time" tick={{ fill: AXIS, fontSize: 11 }} tickLine={false} axisLine={{ stroke: GRID }} minTickGap={40} />
          <YAxis tick={{ fill: AXIS, fontSize: 11 }} tickLine={false} axisLine={false} width={48} unit=" ms" />
          <Tooltip contentStyle={TOOLTIP_STYLE} labelStyle={{ color: "#93a4b8" }} formatter={(value, name) => [`${value} ms`, name === "latency" ? "Latency" : "Jitter"]} />
          <Area type="monotone" dataKey="latency" stroke="#38bdf8" strokeWidth={2} fill="url(#latencyFill)" connectNulls={false} dot={false} isAnimationActive={false} />
          <Line type="monotone" dataKey="jitter" stroke="#fbbf24" strokeWidth={1.5} dot={false} isAnimationActive={false} connectNulls={false} />
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}

export function LossChart({ data, height = 170 }: { data: NetworkPoint[]; height?: number }) {
  if (!data.length) {
    return <EmptyState title="No packet loss samples yet" description="Packet loss appears here after network checks start." />;
  }
  const points = data.map((p) => ({
    time: timeLabel(p.ts),
    loss: p.lossPct === null ? 0 : Math.round(p.lossPct * 10) / 10,
    status: p.status,
  }));
  return (
    <div style={{ height }}>
      <ResponsiveContainer width="100%" height="100%">
        <BarChart data={points} margin={{ top: 6, right: 8, left: -14, bottom: 0 }}>
          <CartesianGrid stroke={GRID} strokeDasharray="3 3" vertical={false} />
          <XAxis dataKey="time" tick={{ fill: AXIS, fontSize: 11 }} tickLine={false} axisLine={{ stroke: GRID }} minTickGap={40} />
          <YAxis tick={{ fill: AXIS, fontSize: 11 }} tickLine={false} axisLine={false} width={48} unit=" %" />
          <Tooltip contentStyle={TOOLTIP_STYLE} labelStyle={{ color: "#93a4b8" }} formatter={(value) => [`${value}%`, "Packet loss"]} />
          <Bar dataKey="loss" fill="#f59e0b" radius={[2, 2, 0, 0]} isAnimationActive={false} />
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
}

export function CameraEventChart({ data, height = 190 }: { data: CameraEventBucket[]; height?: number }) {
  const hasData = data.some((d) => d.disconnects > 0 || d.recoveries > 0);
  if (!data.length) return <EmptyState title="No camera events yet" />;
  return (
    <div style={{ height }}>
      <ResponsiveContainer width="100%" height="100%">
        <BarChart data={data} margin={{ top: 6, right: 8, left: -20, bottom: 0 }} barGap={2}>
          <CartesianGrid stroke={GRID} strokeDasharray="3 3" vertical={false} />
          <XAxis dataKey="label" tick={{ fill: AXIS, fontSize: 11 }} tickLine={false} axisLine={{ stroke: GRID }} minTickGap={20} />
          <YAxis tick={{ fill: AXIS, fontSize: 11 }} tickLine={false} axisLine={false} width={40} allowDecimals={false} />
          <Tooltip contentStyle={TOOLTIP_STYLE} labelStyle={{ color: "#93a4b8" }} />
          <Legend wrapperStyle={{ fontSize: 11, color: "#93a4b8" }} />
          <Bar dataKey="disconnects" name="Disconnections" fill="#fb7185" radius={[2, 2, 0, 0]} isAnimationActive={false} />
          <Bar dataKey="recoveries" name="Recoveries" fill="#34d399" radius={[2, 2, 0, 0]} isAnimationActive={false} />
        </BarChart>
      </ResponsiveContainer>
      {!hasData && <div className="-mt-2 text-center text-[11px] text-ink-500">No camera disconnections in this period.</div>}
    </div>
  );
}

export function IncidentFrequencyChart({ data, height = 170 }: { data: FrequencyBucket[]; height?: number }) {
  if (!data.length) return <EmptyState title="No incident data yet" />;
  return (
    <div style={{ height }}>
      <ResponsiveContainer width="100%" height="100%">
        <BarChart data={data} margin={{ top: 6, right: 8, left: -20, bottom: 0 }}>
          <CartesianGrid stroke={GRID} strokeDasharray="3 3" vertical={false} />
          <XAxis dataKey="label" tick={{ fill: AXIS, fontSize: 11 }} tickLine={false} axisLine={{ stroke: GRID }} minTickGap={12} />
          <YAxis tick={{ fill: AXIS, fontSize: 11 }} tickLine={false} axisLine={false} width={40} allowDecimals={false} />
          <Tooltip contentStyle={TOOLTIP_STYLE} labelStyle={{ color: "#93a4b8" }} formatter={(value) => [`${value}`, "Incidents"]} />
          <Bar dataKey="count" fill="#38bdf8" radius={[2, 2, 0, 0]} isAnimationActive={false} />
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
}

export function ConfidenceBar({ value }: { value: number }) {
  const pct = Math.round(Math.max(0, Math.min(1, value)) * 100);
  const color = pct >= 70 ? "bg-emerald-400" : pct >= 50 ? "bg-amber-400" : "bg-rose-400";
  return (
    <div className="flex items-center gap-2">
      <div className="h-1.5 w-24 overflow-hidden rounded-full bg-base-700">
        <div className={`h-full rounded-full ${color}`} style={{ width: `${pct}%` }} />
      </div>
      <span className="text-xs tabular-nums text-ink-300">{pct}%</span>
    </div>
  );
}
