import { invoke } from "@tauri-apps/api/core";
import type {
  ActionResult,
  AppInfo,
  CameraDevice,
  CameraEventBucket,
  EventFilter,
  EventItem,
  ExportResult,
  FrequencyBucket,
  IncidentDetail,
  IncidentFilter,
  IncidentSummary,
  NetworkPoint,
  OsEventInfo,
  Settings,
  Snapshot,
  SpeedTestResult,
} from "../types";

function hasTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!hasTauri()) {
    throw new Error("CamGuard backend is not available in this environment.");
  }
  return invoke<T>(cmd, args);
}

export const api = {
  isAvailable: hasTauri,

  getSnapshot: () => call<Snapshot>("get_snapshot"),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<Settings>("save_settings", { settings }),
  resetSettings: () => call<Settings>("reset_settings"),

  listCameras: () => call<CameraDevice[]>("list_cameras"),
  selectPreferredCamera: (instanceId: string) =>
    call<ActionResult>("select_preferred_camera", { instanceId }),
  verifyCameraNow: () => call<ActionResult>("verify_camera_now"),

  setMeetingMode: (active: boolean) => call<ActionResult>("set_meeting_mode", { active }),
  setPaused: (paused: boolean) => call<ActionResult>("set_paused", { paused }),

  restartController: () => call<ActionResult>("restart_controller"),

  approveRecovery: (incidentId: string, approve: boolean) =>
    call<ActionResult>("approve_recovery", { incidentId, approve }),

  getNetworkChart: (minutes: number) => call<NetworkPoint[]>("get_network_chart", { minutes }),
  getCameraEventChart: (hours: number) => call<CameraEventBucket[]>("get_camera_event_chart", { hours }),
  getIncidentFrequency: (days: number) => call<FrequencyBucket[]>("get_incident_frequency", { days }),

  listEvents: (filter: EventFilter) => call<EventItem[]>("list_events", { filter }),
  listIncidents: (filter: IncidentFilter) => call<IncidentSummary[]>("list_incidents", { filter }),
  getIncident: (id: string) => call<IncidentDetail>("get_incident", { id }),
  acknowledgeIncident: (id: string) => call<ActionResult>("acknowledge_incident", { id }),

  exportData: (format: "csv" | "json" | "report", kind: "incidents" | "events") =>
    call<ExportResult>("export_data", { format, kind }),
  exportIncidentReport: (id: string) =>
    call<ExportResult>("export_incident_report", { id }),
  revealPath: (path: string) => call<ActionResult>("reveal_path", { path }),

  runSpeedTest: () => call<SpeedTestResult>("run_speed_test"),
  getOsEvents: (limit?: number) => call<OsEventInfo[]>("get_os_events", { limit: limit ?? 50 }),

  getAppInfo: () => call<AppInfo>("get_app_info"),
  simulate: (action: string) => call<ActionResult>("simulate", { action }),

  minimizeToTray: () => call<ActionResult>("minimize_to_tray"),
  exitApp: () => call<ActionResult>("exit_app"),
};

export { hasTauri };
