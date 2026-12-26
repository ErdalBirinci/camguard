import type { Severity, Status, StatusMeta } from "../types";

export type Tone = StatusMeta["tone"];

export const STATUS_META: Record<Status, StatusMeta> = {
  healthy: { label: "Healthy", tone: "ok", dot: "bg-emerald-400" },
  monitoring: { label: "Monitoring", tone: "info", dot: "bg-sky-400" },
  warning: { label: "Warning", tone: "warn", dot: "bg-amber-400" },
  critical: { label: "Critical", tone: "crit", dot: "bg-rose-400" },
  disconnected: { label: "Disconnected", tone: "crit", dot: "bg-rose-400" },
  recovering: { label: "Recovering", tone: "info", dot: "bg-sky-400" },
  recovered: { label: "Recovered", tone: "ok", dot: "bg-emerald-400" },
  unverified: { label: "Unverified", tone: "info", dot: "bg-sky-400" },
  unknown: { label: "Unknown", tone: "muted", dot: "bg-slate-500" },
};

export const TONE_TEXT: Record<Tone, string> = {
  ok: "text-emerald-300",
  warn: "text-amber-300",
  crit: "text-rose-300",
  info: "text-sky-300",
  muted: "text-slate-400",
};

export const TONE_BG: Record<Tone, string> = {
  ok: "bg-emerald-400/10 border-emerald-400/25",
  warn: "bg-amber-400/10 border-amber-400/25",
  crit: "bg-rose-400/10 border-rose-400/25",
  info: "bg-sky-400/10 border-sky-400/25",
  muted: "bg-slate-400/10 border-slate-400/20",
};

export const TONE_HEX: Record<Tone, string> = {
  ok: "#34d399",
  warn: "#fbbf24",
  crit: "#fb7185",
  info: "#38bdf8",
  muted: "#64748b",
};

export function statusMeta(status: Status | string): StatusMeta {
  return STATUS_META[(status as Status) ?? "unknown"] ?? STATUS_META.unknown;
}

export function severityTone(severity: Severity | string): Tone {
  switch (severity) {
    case "critical":
      return "crit";
    case "warning":
      return "warn";
    case "info":
      return "info";
    default:
      return "muted";
  }
}

export const CATEGORY_LABELS: Record<string, string> = {
  camera: "Camera",
  device: "Device",
  network: "Network",
  controller: "Controller",
  meeting: "Meeting",
  recovery: "Recovery",
  system: "System",
  resource: "Resources",
};

export function categoryLabel(category: string): string {
  return CATEGORY_LABELS[category] ?? category;
}

export const EVENT_CATEGORIES = Object.keys(CATEGORY_LABELS);

export const SEVERITY_LABELS: Record<string, string> = {
  info: "Info",
  warning: "Warning",
  critical: "Critical",
};

export function severityLabel(severity: string): string {
  return SEVERITY_LABELS[severity] ?? severity;
}

export const CLASSIFICATION_FILTERS = [
  "NETWORK_INSTABILITY",
  "USB_DEVICE_REMOVAL",
  "CAMERA_DRIVER_FAILURE",
  "CONTROLLER_PROCESS_FAILURE",
  "VIDEO_CAPTURE_FAILURE",
  "CONFERENCING_APPLICATION_ISSUE",
  "SYSTEM_RESOURCE_PRESSURE",
  "UNKNOWN_FAILURE",
];

export const INCIDENT_STATUS_FILTERS: { value: string; label: string }[] = [
  { value: "open", label: "Under investigation" },
  { value: "recovering", label: "Recovering" },
  { value: "recovered", label: "Recovered" },
  { value: "recovered_unverified", label: "Recovered · stream unverified" },
  { value: "unresolved", label: "Recovery unsuccessful" },
  { value: "manual_required", label: "Manual action required" },
];

export function incidentStatusTone(status: string): Tone {
  switch (status) {
    case "recovered":
      return "ok";
    case "recovered_unverified":
      return "info";
    case "unresolved":
      return "crit";
    case "manual_required":
      return "warn";
    case "recovering":
      return "info";
    default:
      return "muted";
  }
}

export const RECOVERY_STATE_STEPS: { value: string; label: string }[] = [
  { value: "idle", label: "Idle" },
  { value: "passive_wait", label: "Passive wait" },
  { value: "recheck", label: "Re-check" },
  { value: "controller_recovery", label: "Controller recovery" },
  { value: "verifying", label: "Verification" },
  { value: "advanced_pending", label: "Confirmation" },
  { value: "advanced_recovery", label: "Device reset" },
  { value: "cooldown", label: "Cooldown" },
  { value: "manual_required", label: "Manual action" },
];
