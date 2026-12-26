// Shared types between the CamGuard Rust backend and the React frontend.
// All field names mirror the serde camelCase output of the backend.

export type Status =
  | "healthy"
  | "monitoring"
  | "warning"
  | "critical"
  | "disconnected"
  | "recovering"
  | "recovered"
  | "unverified"
  | "unknown";

export type Severity = "info" | "warning" | "critical";

export type EventCategory =
  | "camera"
  | "device"
  | "network"
  | "controller"
  | "meeting"
  | "recovery"
  | "system"
  | "resource";

export type Confidence = "none" | "app_detected" | "potential" | "confirmed";

export interface CameraDevice {
  instanceId: string;
  friendlyName: string;
  manufacturer: string | null;
  isInsta360: boolean;
  present: boolean;
  isPreferred: boolean;
  firstSeen: string;
  lastSeen: string;
  visibleToCaptureStack: boolean | null;
}

export interface StreamInfo {
  state: "verified" | "unverified" | "unknown" | "failed" | "in_use";
  detail: string;
  lastVerifiedAt: string | null;
}

export interface ControllerInfo {
  installed: boolean;
  installedPath: string | null;
  running: boolean;
  processes: string[];
  status: Status;
  statusLabel: string;
  lastStartAt: string | null;
  lastExitAt: string | null;
  restartsToday: number;
  lastRestartAt: string | null;
  autoRestart: boolean;
}

export interface CameraSection {
  devices: CameraDevice[];
  preferred: CameraDevice | null;
  status: Status;
  statusLabel: string;
  present: boolean;
  stream: StreamInfo;
  controller: ControllerInfo;
  lastDisconnectAt: string | null;
  disconnectsToday: number;
  verificationEnabled: boolean;
  cameraInUseBy: string | null;
}

export interface MeetingAppDetection {
  name: string;
  kind: string;
  running: boolean;
  process: string | null;
  confidence: Confidence;
}

export interface MeetingSection {
  active: boolean;
  manual: boolean;
  confidence: Confidence;
  confidenceLabel: string;
  apps: MeetingAppDetection[];
  safeMode: boolean;
  since: string | null;
}

export interface NetworkThresholds {
  latencyWarnMs: number;
  latencyCritMs: number;
  jitterWarnMs: number;
  jitterCritMs: number;
  lossWarnPct: number;
  lossCritPct: number;
  outageWarnSeconds: number;
  outageCritSeconds: number;
}

export interface NetworkSection {
  status: Status;
  statusLabel: string;
  interfaceName: string | null;
  interfaceDescription: string | null;
  interfaceType: string;
  gateway: string | null;
  gatewayReachable: boolean | null;
  internetAvailable: boolean | null;
  dnsOk: boolean | null;
  httpsOk: boolean | null;
  latencyMs: number | null;
  jitterMs: number | null;
  lossPct: number | null;
  dnsMs: number | null;
  httpsMs: number | null;
  diagnosis: string;
  lastOutageAt: string | null;
  lastOutageDurationMs: number | null;
  outagesToday: number;
  lastCheckAt: string | null;
  thresholds: NetworkThresholds;
  intervalMs: number;
  lastSpeedTestAt: string | null;
  lastSpeedTestMbps: number | null;
}

export interface ResourcesSection {
  cpuPct: number | null;
  memPct: number | null;
  memUsedMb: number | null;
  memTotalMb: number | null;
  pressure: boolean;
  updatedAt: string | null;
}

export interface RecoveryProposal {
  incidentId: string;
  deviceInstanceId: string;
  deviceName: string;
  action: string;
  reason: string;
  createdAt: string;
}

export interface RecoverySection {
  state: string;
  stateLabel: string;
  activeIncidentId: string | null;
  lastAttemptAt: string | null;
  lastSuccessAt: string | null;
  attemptsTotal: number;
  successes: number;
  successRate: number | null;
  pendingProposal: RecoveryProposal | null;
  nextRetryAt: string | null;
  autoRecoveryEnabled: boolean;
  controllerRestartAllowed: boolean;
  advancedRecoveryAllowed: boolean;
  isElevated: boolean;
  controllerRecoveryAvailable: boolean;
  advancedRecoveryAvailable: boolean;
}

export interface DiagnosisFactor {
  category: string;
  label: string;
  confidence: number;
  role: "primary" | "contributing" | "excluded";
  description: string;
}

export interface IncidentSummary {
  id: string;
  startedAt: string;
  closedAt: string | null;
  classification: string;
  classificationLabel: string;
  status: string;
  statusLabel: string;
  summary: string;
  confidence: number;
  cameraName: string | null;
  evidenceCount: number;
  acknowledged: boolean;
}

export interface EventItem {
  id: string;
  ts: string;
  category: EventCategory;
  severity: Severity;
  component: string;
  message: string;
  metadata: Record<string, unknown> | null;
  incidentId: string | null;
  recoveryStatus: string | null;
}

export interface Snapshot {
  generatedAt: string;
  monitoring: {
    paused: boolean;
    simulation: boolean;
    startedAt: string;
  };
  camera: CameraSection;
  meeting: MeetingSection;
  network: NetworkSection;
  resources: ResourcesSection;
  recovery: RecoverySection;
  activeIncident: IncidentSummary | null;
  recentEvents: EventItem[];
  recentIncidents: IncidentSummary[];
}

export interface MeetingAppConfig {
  name: string;
  kind: string;
  processNames: string[];
  enabled: boolean;
}

export interface NotificationSettings {
  cameraDisconnected: boolean;
  cameraRecovered: boolean;
  networkInstability: boolean;
  controllerFailure: boolean;
  recoveryUnsuccessful: boolean;
  criticalIncident: boolean;
  dedupSeconds: number;
}

export interface Settings {
  general: {
    launchOnStartup: boolean;
    startMinimized: boolean;
    autoStartMonitoring: boolean;
    minimizeToTray: boolean;
    startControllerOnStartup: boolean;
  };
  camera: {
    preferredCameraInstanceId: string | null;
    pollIntervalMs: number;
    disconnectDebounceMs: number;
    verificationEnabled: boolean;
    verificationIntervalMs: number;
  };
  network: {
    intervalMs: number;
    thresholds: NetworkThresholds;
    useCloudflare: boolean;
    useGoogle: boolean;
    customHttpsUrl: string | null;
  };
  recovery: {
    autoRecoveryEnabled: boolean;
    controllerRestartAllowed: boolean;
    advancedUsbRecoveryAllowed: boolean;
    maxRetries: number;
    cooldownSeconds: number;
    passiveWaitSeconds: number;
    recheckWaitSeconds: number;
    controllerRecoveryAfterSeconds: number;
    meetingSafeMode: boolean;
  };
  logging: {
    retentionDays: number;
    sampleRetentionHours: number;
    exportDirectory: string;
  };
  meetingApps: MeetingAppConfig[];
  controllerProcessNames: string[];
  controllerExecutablePath: string | null;
  notifications: NotificationSettings;
  simulationMode: boolean;
}

export interface ActionResult {
  ok: boolean;
  message: string;
}

export interface SpeedTestResult {
  ok: boolean;
  downloadMbps: number | null;
  latencyMs: number | null;
  bytes: number | null;
  durationMs: number | null;
  message: string;
}

export interface ExportResult {
  ok: boolean;
  path: string | null;
  count: number;
  message: string;
}

export interface IncidentDetail {
  incident: IncidentSummary;
  events: EventItem[];
  recoveryAttempts: RecoveryAttempt[];
  factors: DiagnosisFactor[];
  reportText: string;
}

export interface RecoveryAttempt {
  id: number;
  incidentId: string;
  level: number;
  action: string;
  startedAt: string;
  finishedAt: string | null;
  outcome: string;
  detail: string;
}

export interface NetworkPoint {
  ts: string;
  latencyMs: number | null;
  jitterMs: number | null;
  lossPct: number | null;
  dnsMs: number | null;
  httpsMs: number | null;
  status: string;
}

export interface CameraEventBucket {
  label: string;
  disconnects: number;
  recoveries: number;
}

export interface FrequencyBucket {
  label: string;
  count: number;
}

export interface EventFilter {
  from?: string | null;
  to?: string | null;
  severities?: string[] | null;
  categories?: string[] | null;
  components?: string[] | null;
  search?: string | null;
  limit?: number | null;
}

export interface IncidentFilter {
  from?: string | null;
  to?: string | null;
  statuses?: string[] | null;
  classifications?: string[] | null;
  search?: string | null;
  limit?: number | null;
}

export interface OsEventInfo {
  eventId: number;
  provider: string;
  level: string;
  message: string;
  deviceInstanceId: string | null;
  ts: string;
  kind: string;
}

export interface AppInfo {
  name: string;
  version: string;
  subtitle: string;
  tauriVersion: string;
  os: string;
  arch: string;
  dataDir: string;
  dbPath: string;
  logPath: string;
  isElevated: boolean;
}

export type PageId =
  | "dashboard"
  | "camera"
  | "network"
  | "meeting"
  | "recovery"
  | "incidents"
  | "reports"
  | "settings"
  | "about";

export interface StatusMeta {
  label: string;
  tone: "ok" | "warn" | "crit" | "info" | "muted";
  dot: string;
}
