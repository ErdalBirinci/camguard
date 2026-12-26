import type { ReactNode } from "react";
import {
  Camera,
  FileText,
  History,
  Info,
  LayoutDashboard,
  LifeBuoy,
  Pause,
  Play,
  Settings,
  ShieldCheck,
  Users,
  Wifi,
} from "lucide-react";
import type { PageId, Snapshot } from "../types";
import { cx, StatusBadge } from "./ui";
import { statusMeta } from "../lib/status";
import { formatUptime } from "../lib/format";

interface NavItem {
  id: PageId;
  label: string;
  icon: ReactNode;
}

const NAV_GROUPS: { title: string; items: NavItem[] }[] = [
  {
    title: "Monitoring",
    items: [
      { id: "dashboard", label: "Dashboard", icon: <LayoutDashboard size={16} /> },
      { id: "camera", label: "Camera", icon: <Camera size={16} /> },
      { id: "network", label: "Network", icon: <Wifi size={16} /> },
      { id: "meeting", label: "Meeting", icon: <Users size={16} /> },
      { id: "recovery", label: "Recovery Center", icon: <LifeBuoy size={16} /> },
    ],
  },
  {
    title: "Records",
    items: [
      { id: "incidents", label: "Incident History", icon: <History size={16} /> },
      { id: "reports", label: "Diagnostic Reports", icon: <FileText size={16} /> },
    ],
  },
  {
    title: "System",
    items: [
      { id: "settings", label: "Settings", icon: <Settings size={16} /> },
      { id: "about", label: "About CamGuard", icon: <Info size={16} /> },
    ],
  },
];

export function Sidebar({
  page,
  onNavigate,
  snapshot,
}: {
  page: PageId;
  onNavigate: (page: PageId) => void;
  snapshot: Snapshot | null;
}) {
  const camStatus = snapshot?.camera.status;
  const netStatus = snapshot?.network.status;
  return (
    <aside className="flex w-[228px] shrink-0 flex-col border-r border-base-800 bg-base-900/70">
      <div className="flex items-center gap-3 px-5 pb-5 pt-6">
        <div className="flex h-9 w-9 items-center justify-center rounded-xl border border-accent-400/30 bg-accent-500/10 text-accent-300">
          <ShieldCheck size={19} />
        </div>
        <div className="min-w-0">
          <div className="text-[15px] font-semibold tracking-tight text-ink-100">CamGuard</div>
          <div className="truncate text-[10px] uppercase tracking-wider text-ink-500">Webcam Monitor</div>
        </div>
      </div>

      <nav className="flex-1 space-y-5 overflow-y-auto px-3 pb-4">
        {NAV_GROUPS.map((group) => (
          <div key={group.title}>
            <div className="mb-1.5 px-2.5 text-[10px] font-semibold uppercase tracking-[0.14em] text-ink-500">
              {group.title}
            </div>
            <div className="space-y-0.5">
              {group.items.map((item) => {
                const active = page === item.id;
                const badge =
                  item.id === "dashboard" && snapshot ? (
                    <span
                      className={cx(
                        "ml-auto h-1.5 w-1.5 rounded-full",
                        statusMeta(camStatus ?? "unknown").dot,
                      )}
                    />
                  ) : item.id === "incidents" && snapshot?.activeIncident ? (
                    <span className="ml-auto rounded-full bg-rose-400/15 px-1.5 text-[10px] font-semibold text-rose-300">
                      live
                    </span>
                  ) : null;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => onNavigate(item.id)}
                    className={cx(
                      "flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-[13px] font-medium transition-colors",
                      active
                        ? "bg-accent-500/10 text-accent-200 shadow-[inset_0_0_0_1px_rgba(56,189,248,0.18)]"
                        : "text-ink-300 hover:bg-base-800 hover:text-ink-100",
                    )}
                  >
                    <span className={active ? "text-accent-300" : "text-ink-500"}>{item.icon}</span>
                    {item.label}
                    {badge}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </nav>

      <div className="border-t border-base-800 px-4 py-3.5">
        <div className="flex items-center justify-between text-[11px] text-ink-500">
          <span>Camera</span>
          <StatusBadge status={camStatus ?? "unknown"} size="sm" />
        </div>
        <div className="mt-1.5 flex items-center justify-between text-[11px] text-ink-500">
          <span>Network</span>
          <StatusBadge status={netStatus ?? "unknown"} size="sm" />
        </div>
      </div>
    </aside>
  );
}

export function TopBar({
  snapshot,
  onTogglePause,
  onSetMeetingMode,
  busy,
}: {
  snapshot: Snapshot | null;
  onTogglePause: () => void;
  onSetMeetingMode: (active: boolean) => void;
  busy: boolean;
}) {
  const paused = snapshot?.monitoring.paused ?? false;
  const meeting = snapshot?.meeting;
  const simulation = snapshot?.monitoring.simulation ?? false;
  return (
    <header className="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-base-800 bg-base-900/50 px-6">
      <div className="flex min-w-0 items-center gap-3">
        <span className="text-[13px] font-medium text-ink-200">
          {paused ? "Monitoring paused" : "Monitoring active"}
        </span>
        {snapshot && (
          <span className="hidden text-[11px] text-ink-500 sm:inline">
            Uptime {formatUptime(snapshot.monitoring.startedAt)}
          </span>
        )}
        {simulation && (
          <span className="rounded-full border border-amber-400/30 bg-amber-400/10 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-amber-300">
            Simulation mode
          </span>
        )}
        {paused && <StatusBadge status="monitoring" label="Paused" size="sm" />}
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          disabled={busy || !snapshot}
          onClick={() => onSetMeetingMode(!(meeting?.manual ?? false))}
          className={cx(
            "inline-flex items-center gap-2 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors disabled:opacity-50",
            meeting?.manual
              ? "border-emerald-400/40 bg-emerald-400/10 text-emerald-200"
              : "border-base-600 bg-base-800 text-ink-200 hover:bg-base-700",
          )}
          title="Tell CamGuard that a meeting is in progress. This enables meeting-safe recovery policies."
        >
          <span
            className={cx(
              "h-1.5 w-1.5 rounded-full",
              meeting?.manual ? "bg-emerald-300" : "bg-ink-500",
            )}
          />
          {meeting?.manual ? "Meeting in Progress: ON" : "Meeting in Progress"}
        </button>
        <button
          type="button"
          disabled={busy || !snapshot}
          onClick={onTogglePause}
          className="inline-flex items-center gap-2 rounded-lg border border-base-600 bg-base-800 px-3 py-1.5 text-xs font-medium text-ink-200 transition-colors hover:bg-base-700 disabled:opacity-50"
        >
          {paused ? <Play size={13} /> : <Pause size={13} />}
          {paused ? "Resume" : "Pause"}
        </button>
      </div>
    </header>
  );
}

export function PageHeader({
  title,
  description,
  right,
}: {
  title: string;
  description?: string;
  right?: ReactNode;
}) {
  return (
    <div className="mb-5 flex flex-wrap items-end justify-between gap-3">
      <div>
        <h1 className="text-xl font-semibold tracking-tight text-ink-100">{title}</h1>
        {description && <p className="mt-1 max-w-2xl text-[13px] leading-relaxed text-ink-400">{description}</p>}
      </div>
      {right && <div className="flex flex-wrap items-center gap-2">{right}</div>}
    </div>
  );
}
