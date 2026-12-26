import { useEffect, useState } from "react";
import {
  Bell,
  Camera,
  Cpu,
  Database,
  FlaskConical,
  Plus,
  RotateCcw,
  Save,
  ShieldCheck,
  Trash2,
  Users,
  Wifi,
} from "lucide-react";
import type { MeetingAppConfig, NetworkThresholds, Settings } from "../types";
import { api } from "../services/api";
import { useAsync } from "../hooks/useSnapshot";
import { PageHeader } from "../components/Layout";
import {
  Button,
  Field,
  InfoNote,
  LoadingState,
  Panel,
  Select,
  StatusBadge,
  TextInput,
  Toggle,
} from "../components/ui";

export function SettingsPage() {
  const loaded = useAsync(() => api.getSettings(), []);
  const [draft, setDraft] = useState<Settings | null>(null);
  const [baseline, setBaseline] = useState("");
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (loaded.data) {
      setDraft(loaded.data);
      setBaseline(JSON.stringify(loaded.data));
    }
  }, [loaded.data]);

  if (loaded.loading && !draft) {
    return (
      <div className="animate-fade-in">
        <PageHeader title="Settings" />
        <LoadingState label="Loading settings…" />
      </div>
    );
  }
  if (loaded.error && !draft) {
    return (
      <div className="animate-fade-in">
        <PageHeader title="Settings" />
        <InfoNote tone="crit">{loaded.error}</InfoNote>
      </div>
    );
  }
  if (!draft) return null;

  const d = draft;
  const isDirty = JSON.stringify(draft) !== baseline;

  const setGeneral = (p: Partial<Settings["general"]>) => setDraft({ ...d, general: { ...d.general, ...p } });
  const setCamera = (p: Partial<Settings["camera"]>) => setDraft({ ...d, camera: { ...d.camera, ...p } });
  const setNetwork = (p: Partial<Settings["network"]>) => setDraft({ ...d, network: { ...d.network, ...p } });
  const setThresholds = (p: Partial<NetworkThresholds>) =>
    setDraft({ ...d, network: { ...d.network, thresholds: { ...d.network.thresholds, ...p } } });
  const setRecovery = (p: Partial<Settings["recovery"]>) => setDraft({ ...d, recovery: { ...d.recovery, ...p } });
  const setLogging = (p: Partial<Settings["logging"]>) => setDraft({ ...d, logging: { ...d.logging, ...p } });
  const setNotifications = (p: Partial<Settings["notifications"]>) =>
    setDraft({ ...d, notifications: { ...d.notifications, ...p } });

  const save = async () => {
    setBusy(true);
    try {
      const saved = await api.saveSettings(draft);
      setDraft(saved);
      setBaseline(JSON.stringify(saved));
      setMessage({ ok: true, text: "Settings saved. Changes that affect monitoring are active immediately." });
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const restore = async () => {
    if (!window.confirm("Restore all settings to their default values?")) return;
    setBusy(true);
    try {
      const def = await api.resetSettings();
      setDraft(def);
      setBaseline(JSON.stringify(def));
      setMessage({ ok: true, text: "Default settings restored." });
    } catch (e) {
      setMessage({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const sensitivity = d.camera.disconnectDebounceMs >= 3000 ? "low" : d.camera.disconnectDebounceMs <= 800 ? "high" : "normal";

  return (
    <div className="animate-fade-in space-y-4">
      <PageHeader
        title="Settings"
        description="All settings are stored locally. Values are validated and clamped to safe ranges before they are saved."
        right={
          <>
            {isDirty && <StatusBadge status="warning" label="Unsaved changes" size="sm" />}
            <Button variant="secondary" size="sm" icon={<RotateCcw size={14} />} disabled={busy} onClick={restore}>
              Restore defaults
            </Button>
            <Button variant="primary" size="sm" icon={<Save size={14} />} disabled={busy || !isDirty} onClick={save}>
              {busy ? "Saving…" : "Save settings"}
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
        <Panel className="col-span-12 lg:col-span-6" title="General" icon={<Database size={15} />}>
          <Toggle
            checked={d.general.launchOnStartup}
            onChange={(v) => setGeneral({ launchOnStartup: v })}
            label="Launch on Windows startup"
            description="Starts CamGuard when you sign in to Windows. Applied when you save settings."
          />
          <Toggle
            checked={d.general.startMinimized}
            onChange={(v) => setGeneral({ startMinimized: v })}
            label="Start minimized to the system tray"
            description="Monitoring starts in the background without opening the window."
          />
          <Toggle
            checked={d.general.autoStartMonitoring}
            onChange={(v) => setGeneral({ autoStartMonitoring: v })}
            label="Start monitoring automatically"
            description="When off, CamGuard starts paused until you press Resume."
          />
          <Toggle
            checked={d.general.minimizeToTray}
            onChange={(v) => setGeneral({ minimizeToTray: v })}
            label="Keep running when the window is closed"
            description="Closing the window hides it to the system tray. Use Exit CamGuard in the tray menu to stop monitoring."
          />
          <Toggle
            checked={d.general.startControllerOnStartup}
            onChange={(v) => setGeneral({ startControllerOnStartup: v })}
            label="Start Insta360 Link Controller at startup"
            description="Starts the Controller once when CamGuard starts, if it is installed and not already running."
          />
        </Panel>

        <Panel className="col-span-12 lg:col-span-6" title="Camera" icon={<Camera size={15} />}>
          <Field
            label="Preferred camera"
            hint="Select the watched camera on the Camera page. The device is remembered by its Windows instance ID."
          >
            <TextInput
              readOnly
              value={d.camera.preferredCameraInstanceId ?? "Automatically selected"}
              className="font-mono text-xs text-ink-400"
            />
          </Field>
          <div className="mt-3 grid grid-cols-2 gap-4">
            <NumField
              label="Enumeration fallback interval"
              unit="ms"
              min={1000}
              max={30000}
              value={d.camera.pollIntervalMs}
              onChange={(v) => setCamera({ pollIntervalMs: v })}
              hint="Device notifications still trigger immediate checks."
            />
            <div>
              <Field label="Disconnect detection sensitivity" hint="How long a missing camera is tolerated before an incident opens.">
                <Select
                  value={sensitivity}
                  onChange={(e) => {
                    const v = e.target.value;
                    setCamera({ disconnectDebounceMs: v === "low" ? 4000 : v === "high" ? 500 : 1500 });
                  }}
                >
                  <option value="low">Low — wait 4 s (fewer false alarms)</option>
                  <option value="normal">Normal — wait 1.5 s</option>
                  <option value="high">High — confirm after 0.5 s</option>
                </Select>
              </Field>
            </div>
          </div>
          <Toggle
            checked={d.camera.verificationEnabled}
            onChange={(v) => setCamera({ verificationEnabled: v })}
            label="Verify camera stream health"
            description="Requests one frame from the camera when it is safe: no other app is using it and no meeting is active. Frames are never stored."
          />
          <NumField
            label="Stream verification interval"
            unit="ms"
            min={2000}
            max={60000}
            value={d.camera.verificationIntervalMs}
            onChange={(v) => setCamera({ verificationIntervalMs: v })}
            hint="Used only when verification is enabled and safe."
          />
        </Panel>

        <Panel className="col-span-12" title="Network" icon={<Wifi size={15} />}>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
            <NumField
              label="Diagnostic interval"
              unit="ms"
              min={2000}
              max={60000}
              value={d.network.intervalMs}
              onChange={(v) => setNetwork({ intervalMs: v })}
              hint="One light check per interval: a few pings, one DNS lookup, one HTTPS 204 request."
            />
            <div className="space-y-1">
              <Toggle
                checked={d.network.useCloudflare}
                onChange={(v) => setNetwork({ useCloudflare: v })}
                label="Cloudflare targets"
                description="1.1.1.1 (ICMP) and cp.cloudflare.com (HTTPS)."
              />
              <Toggle
                checked={d.network.useGoogle}
                onChange={(v) => setNetwork({ useGoogle: v })}
                label="Google targets"
                description="8.8.8.8 (ICMP) and connectivitycheck.gstatic.com (HTTPS)."
              />
            </div>
            <Field label="Custom HTTPS endpoint (optional)" hint="Must start with https://. Rotated with the other endpoints.">
              <TextInput
                value={d.network.customHttpsUrl ?? ""}
                placeholder="https://example.com/health"
                onChange={(e) => setNetwork({ customHttpsUrl: e.target.value.trim() === "" ? null : e.target.value })}
              />
            </Field>
          </div>

          <div className="mt-4 border-t border-base-800 pt-4">
            <div className="mb-3 text-xs font-semibold uppercase tracking-wider text-ink-400">Health thresholds</div>
            <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
              <NumField label="Latency warning" unit="ms" min={10} value={d.network.thresholds.latencyWarnMs} onChange={(v) => setThresholds({ latencyWarnMs: v })} />
              <NumField label="Latency critical" unit="ms" min={11} value={d.network.thresholds.latencyCritMs} onChange={(v) => setThresholds({ latencyCritMs: v })} />
              <NumField label="Jitter warning" unit="ms" min={1} value={d.network.thresholds.jitterWarnMs} onChange={(v) => setThresholds({ jitterWarnMs: v })} />
              <NumField label="Jitter critical" unit="ms" min={2} value={d.network.thresholds.jitterCritMs} onChange={(v) => setThresholds({ jitterCritMs: v })} />
              <NumField label="Packet loss warning" unit="%" min={0.1} step={0.1} value={d.network.thresholds.lossWarnPct} onChange={(v) => setThresholds({ lossWarnPct: v })} />
              <NumField label="Packet loss critical" unit="%" min={0.2} step={0.1} value={d.network.thresholds.lossCritPct} onChange={(v) => setThresholds({ lossCritPct: v })} />
              <NumField label="Interruption warning" unit="s" min={1} value={d.network.thresholds.outageWarnSeconds} onChange={(v) => setThresholds({ outageWarnSeconds: v })} />
              <NumField label="Interruption critical" unit="s" min={2} value={d.network.thresholds.outageCritSeconds} onChange={(v) => setThresholds({ outageCritSeconds: v })} />
            </div>
          </div>
        </Panel>

        <Panel className="col-span-12 lg:col-span-6" title="Recovery" icon={<ShieldCheck size={15} />}>
          <Toggle
            checked={d.recovery.autoRecoveryEnabled}
            onChange={(v) => setRecovery({ autoRecoveryEnabled: v })}
            label="Enable automatic recovery"
            description="Runs passive recovery, then permitted Controller recovery, with cooldown and retry limits."
          />
          <Toggle
            checked={d.recovery.controllerRestartAllowed}
            onChange={(v) => setRecovery({ controllerRestartAllowed: v })}
            label="Allow Insta360 Controller restart"
            description="Level 2 recovery may restart the Controller when the camera does not return and no active capture session would be interrupted."
          />
          <Toggle
            checked={d.recovery.advancedUsbRecoveryAllowed}
            onChange={(v) => setRecovery({ advancedUsbRecoveryAllowed: v })}
            label="Allow advanced device recovery"
            description="Level 3 recovery may disable and re-enable only the selected camera device. It always asks for your confirmation and requires administrator rights."
          />
          <Toggle
            checked={d.recovery.meetingSafeMode}
            onChange={(v) => setRecovery({ meetingSafeMode: v })}
            label="Meeting-safe recovery mode"
            description="When a meeting is active, CamGuard avoids disruptive operations and skips optional stream checks."
          />
          <div className="mt-3 grid grid-cols-2 gap-4">
            <NumField label="Maximum automatic attempts" min={1} max={5} value={d.recovery.maxRetries} onChange={(v) => setRecovery({ maxRetries: v })} />
            <NumField label="Cooldown after failure" unit="s" min={10} max={3600} value={d.recovery.cooldownSeconds} onChange={(v) => setRecovery({ cooldownSeconds: v })} />
            <NumField label="Initial passive wait" unit="s" min={1} max={60} value={d.recovery.passiveWaitSeconds} onChange={(v) => setRecovery({ passiveWaitSeconds: v })} />
            <NumField label="Second check delay" unit="s" min={1} max={120} value={d.recovery.recheckWaitSeconds} onChange={(v) => setRecovery({ recheckWaitSeconds: v })} />
            <NumField label="Controller recovery after" unit="s" min={5} max={600} value={d.recovery.controllerRecoveryAfterSeconds} onChange={(v) => setRecovery({ controllerRecoveryAfterSeconds: v })} />
          </div>
        </Panel>

        <Panel className="col-span-12 lg:col-span-6" title="Controller & Notifications" icon={<Bell size={15} />}>
          <Field label="Controller process names" hint="Comma-separated executable names. Used to detect whether the Controller is running.">
            <TextInput
              value={d.controllerProcessNames.join(", ")}
              onChange={(e) =>
                setDraft({
                  ...d,
                  controllerProcessNames: e.target.value.split(",").map((s) => s.trim()).filter(Boolean),
                })
              }
            />
          </Field>
          <Field label="Controller executable path (optional)" hint="Leave empty to detect the installation automatically.">
            <TextInput
              value={d.controllerExecutablePath ?? ""}
              placeholder="C:\\Program Files\\Insta360\\...\\Insta360 Link Controller.exe"
              onChange={(e) => setDraft({ ...d, controllerExecutablePath: e.target.value.trim() === "" ? null : e.target.value })}
            />
          </Field>
          <div className="mt-4 border-t border-base-800 pt-2">
            <div className="mb-1 text-xs font-semibold uppercase tracking-wider text-ink-400">Windows notifications</div>
            <Toggle checked={d.notifications.cameraDisconnected} onChange={(v) => setNotifications({ cameraDisconnected: v })} label="Camera disconnected" />
            <Toggle checked={d.notifications.cameraRecovered} onChange={(v) => setNotifications({ cameraRecovered: v })} label="Camera recovered" />
            <Toggle checked={d.notifications.networkInstability} onChange={(v) => setNotifications({ networkInstability: v })} label="Network instability detected" />
            <Toggle checked={d.notifications.controllerFailure} onChange={(v) => setNotifications({ controllerFailure: v })} label="Controller failure" />
            <Toggle checked={d.notifications.recoveryUnsuccessful} onChange={(v) => setNotifications({ recoveryUnsuccessful: v })} label="Recovery unsuccessful" />
            <Toggle checked={d.notifications.criticalIncident} onChange={(v) => setNotifications({ criticalIncident: v })} label="Critical incident / action required" />
            <NumField
              label="Minimum time between repeated notifications"
              unit="s"
              min={10}
              max={3600}
              value={d.notifications.dedupSeconds}
              onChange={(v) => setNotifications({ dedupSeconds: v })}
              hint="Prevents repetitive notifications."
            />
          </div>
        </Panel>

        <Panel className="col-span-12" title="Meeting Applications" icon={<Users size={15} />}>
          <p className="mb-3 text-xs leading-relaxed text-ink-400">
            Configure which processes suggest meeting activity. Process names are matched without the .exe extension.
            Browser processes (kind: browser) are treated as weaker evidence unless the browser is using the camera.
          </p>
          <MeetingAppsEditor
            apps={d.meetingApps}
            onChange={(apps) => setDraft({ ...d, meetingApps: apps })}
          />
        </Panel>

        <Panel className="col-span-12 lg:col-span-6" title="Logging, Retention & Privacy" icon={<Database size={15} />}>
          <div className="grid grid-cols-2 gap-4">
            <NumField label="Event and incident retention" unit="days" min={1} max={365} value={d.logging.retentionDays} onChange={(v) => setLogging({ retentionDays: v })} />
            <NumField label="Network sample retention" unit="hours" min={1} max={2160} value={d.logging.sampleRetentionHours} onChange={(v) => setLogging({ sampleRetentionHours: v })} />
          </div>
          <Field label="Export folder" hint="Reports and CSV/JSON exports are written here when you request them." className="mt-3">
            <TextInput value={d.logging.exportDirectory} onChange={(e) => setLogging({ exportDirectory: e.target.value })} />
          </Field>
        </Panel>

        <Panel className="col-span-12 lg:col-span-6" title="Advanced" icon={<FlaskConical size={15} />}>
          <Toggle
            checked={d.simulationMode}
            onChange={(v) => setDraft({ ...d, simulationMode: v })}
            label="Simulation Mode"
            description="Replaces real camera, process and network observations with a built-in simulator. Use it to test recovery behaviour safely. Simulated data is clearly marked in the dashboard."
          />
          <InfoNote tone="warn" className="mt-2">
            {d.simulationMode
              ? "Simulation Mode is ON. CamGuard is not observing your real webcam or network. Turn it off for real monitoring."
              : "Keep this off for normal use. CamGuard monitors real devices and the real network."}
          </InfoNote>
          <div className="mt-4 text-xs leading-relaxed text-ink-400">
            <div className="mb-1 flex items-center gap-2 font-medium text-ink-200">
              <Cpu size={13} /> Privacy commitments
            </div>
            CamGuard runs locally, needs no account and sends no telemetry. It never captures or stores webcam images,
            never records microphone audio and never reads meeting content or participants.
          </div>
        </Panel>
      </div>
    </div>
  );
}

function NumField({
  label,
  value,
  onChange,
  unit,
  min,
  max,
  step = 1,
  hint,
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
  unit?: string;
  min?: number;
  max?: number;
  step?: number;
  hint?: string;
}) {
  return (
    <Field label={unit ? `${label} (${unit})` : label} hint={hint}>
      <TextInput
        type="number"
        value={Number.isFinite(value) ? value : 0}
        min={min}
        max={max}
        step={step}
        onChange={(e) => {
          const n = e.target.value === "" ? 0 : Number(e.target.value);
          if (!Number.isNaN(n)) onChange(n);
        }}
      />
    </Field>
  );
}

function MeetingAppsEditor({
  apps,
  onChange,
}: {
  apps: MeetingAppConfig[];
  onChange: (apps: MeetingAppConfig[]) => void;
}) {
  const update = (index: number, patch: Partial<MeetingAppConfig>) => {
    onChange(apps.map((a, i) => (i === index ? { ...a, ...patch } : a)));
  };
  return (
    <div className="space-y-2">
      <div className="hidden grid-cols-12 gap-2 px-1 text-[10px] uppercase tracking-wider text-ink-500 md:grid">
        <span className="col-span-4">Name</span>
        <span className="col-span-2">Kind</span>
        <span className="col-span-4">Process names (comma separated)</span>
        <span className="col-span-1">Enabled</span>
        <span className="col-span-1" />
      </div>
      {apps.map((app, index) => (
        <div key={index} className="grid grid-cols-1 items-center gap-2 rounded-lg border border-base-800 bg-base-850/40 p-2.5 md:grid-cols-12">
          <div className="md:col-span-4">
            <TextInput value={app.name} onChange={(e) => update(index, { name: e.target.value })} placeholder="Application name" />
          </div>
          <div className="md:col-span-2">
            <Select value={app.kind} onChange={(e) => update(index, { kind: e.target.value })}>
              <option value="teams">teams</option>
              <option value="zoom">zoom</option>
              <option value="browser">browser</option>
              <option value="studio">studio</option>
              <option value="other">other</option>
            </Select>
          </div>
          <div className="md:col-span-4">
            <TextInput
              value={app.processNames.join(", ")}
              onChange={(e) =>
                update(index, {
                  processNames: e.target.value.split(",").map((s) => s.trim()).filter(Boolean),
                })
              }
              placeholder="e.g. Teams.exe, ms-teams.exe"
            />
          </div>
          <div className="flex items-center justify-center md:col-span-1">
            <input
              type="checkbox"
              checked={app.enabled}
              onChange={(e) => update(index, { enabled: e.target.checked })}
              className="h-4 w-4 accent-sky-400"
              aria-label={`Enable ${app.name}`}
            />
          </div>
          <div className="flex justify-end md:col-span-1">
            <Button
              size="sm"
              variant="ghost"
              aria-label={`Remove ${app.name}`}
              onClick={() => onChange(apps.filter((_, i) => i !== index))}
              icon={<Trash2 size={14} />}
            />
          </div>
        </div>
      ))}
      <Button
        size="sm"
        variant="secondary"
        icon={<Plus size={14} />}
        onClick={() => onChange([...apps, { name: "", kind: "other", processNames: [], enabled: true }])}
      >
        Add application
      </Button>
    </div>
  );
}
