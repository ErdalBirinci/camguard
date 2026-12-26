import { useState, type ReactNode } from "react";
import { Download, FileText, FolderOpen, RefreshCw, ShieldCheck, Terminal } from "lucide-react";
import { api } from "../services/api";
import { useAsync, usePolledAsync } from "../hooks/useSnapshot";
import { PageHeader } from "../components/Layout";
import { Button, EmptyState, InfoNote, LoadingState, Panel } from "../components/ui";
import { formatDateTime } from "../lib/format";

interface ExportState {
  busy: boolean;
  ok?: boolean;
  text?: string;
  path?: string | null;
}

export function ReportsPage() {
  const settings = useAsync(() => api.getSettings(), []);
  const osEvents = usePolledAsync(() => api.getOsEvents(40), 10000, []);
  const [state, setState] = useState<ExportState>({ busy: false });
  const exportDir = settings.data?.logging.exportDirectory ?? "";

  const doExport = async (format: "csv" | "json" | "report", kind: "incidents" | "events", label: string) => {
    setState({ busy: true });
    try {
      const res = await api.exportData(format, kind);
      setState({
        busy: false,
        ok: res.ok,
        text: res.ok ? `${label}: ${res.message}` : res.message,
        path: res.path,
      });
    } catch (e) {
      setState({ busy: false, ok: false, text: e instanceof Error ? e.message : String(e) });
    }
  };

  const reveal = async () => {
    if (state.path) {
      const res = await api.revealPath(state.path);
      if (!res.ok) setState((s) => ({ ...s, text: res.message }));
    }
  };

  return (
    <div className="animate-fade-in space-y-4">
      <PageHeader
        title="Diagnostic Reports"
        description="Reports are generated from local data only and are written only when you click an export button."
      />

      <div className="grid grid-cols-12 gap-4">
        <Panel className="col-span-12 lg:col-span-7" title="Exports" icon={<Download size={15} />}>
          <div className="space-y-3">
            <ExportRow
              title="Diagnostic report (Markdown)"
              description="Full local report: system overview, configuration, network quality statistics, incidents with evidence and recovery attempts, and recent events. Recommended when you ask for help."
              buttonLabel="Export diagnostic report"
              icon={<FileText size={15} />}
              busy={state.busy}
              onClick={() => doExport("report", "incidents", "Diagnostic report")}
            />
            <ExportRow
              title="Incidents (CSV)"
              description="One row per incident with timestamps, classification, status, confidence and summary."
              buttonLabel="Export CSV"
              busy={state.busy}
              onClick={() => doExport("csv", "incidents", "Incidents CSV")}
            />
            <ExportRow
              title="Incidents (JSON)"
              description="Incidents with diagnosis factors in structured JSON."
              buttonLabel="Export JSON"
              busy={state.busy}
              onClick={() => doExport("json", "incidents", "Incidents JSON")}
            />
            <ExportRow
              title="Events (CSV)"
              description="Full chronological event log: camera, device, network, controller, meeting, recovery and resource events."
              buttonLabel="Export CSV"
              busy={state.busy}
              onClick={() => doExport("csv", "events", "Events CSV")}
            />
            <ExportRow
              title="Events (JSON)"
              description="All events with their technical metadata."
              buttonLabel="Export JSON"
              busy={state.busy}
              onClick={() => doExport("json", "events", "Events JSON")}
            />
          </div>

          {state.text && (
            <InfoNote tone={state.ok ? "info" : "warn"} className="mt-4 selectable">
              <div>{state.text}</div>
              {state.path && (
                <div className="mt-1.5 flex flex-wrap items-center gap-2">
                  <span className="break-all font-mono text-[11px] text-ink-400">{state.path}</span>
                  <Button size="sm" variant="ghost" icon={<FolderOpen size={13} />} onClick={reveal}>
                    Show in folder
                  </Button>
                </div>
              )}
            </InfoNote>
          )}

          <div className="mt-4 rounded-lg border border-base-800 bg-base-850/50 px-3.5 py-3 text-xs text-ink-400">
            <div className="flex items-center gap-2 text-ink-300">
              <FolderOpen size={13} /> Export folder
            </div>
            <div className="mt-1 break-all font-mono text-[11px] selectable">{exportDir || "Loading…"}</div>
            <div className="mt-1 text-[11px] text-ink-500">Change this folder in Settings → Logging &amp; Privacy.</div>
          </div>
        </Panel>

        <div className="col-span-12 space-y-4 lg:col-span-5">
          <Panel title="What a Diagnostic Report Contains" icon={<ShieldCheck size={15} />}>
            <ul className="list-disc space-y-2 pl-4 text-xs leading-relaxed text-ink-300">
              <li>Operating system and CamGuard version.</li>
              <li>Monitoring configuration: intervals, thresholds, recovery permissions and retention.</li>
              <li>Network quality statistics: latency, jitter, packet loss and unhealthy sample share.</li>
              <li>Incident summaries, diagnosis factors, event timelines and recovery attempts.</li>
              <li>Camera device names and Windows device instance IDs.</li>
            </ul>
            <InfoNote tone="muted" className="mt-3">
              It never contains camera images, microphone audio, meeting content, participant names, passwords or
              account information. Nothing is uploaded. Files stay in the export folder until you delete them.
            </InfoNote>
          </Panel>

          <Panel
            title="Windows Event Log (Kernel-PnP)"
            subtitle="Camera device start, problem and deletion events read from Windows"
            icon={<Terminal size={15} />}
            action={
              <Button size="sm" variant="ghost" icon={<RefreshCw size={13} />} onClick={osEvents.reload}>
                Refresh
              </Button>
            }
            padded={false}
          >
            {osEvents.loading && !osEvents.data ? (
              <LoadingState />
            ) : !osEvents.data || osEvents.data.length === 0 ? (
              <EmptyState
                title="No camera device events found"
                description="The Kernel-PnP channel may be disabled or no camera device event has occurred since CamGuard started."
                icon={<Terminal size={18} />}
              />
            ) : (
              <ul className="max-h-[300px] overflow-y-auto px-5 py-2">
                {osEvents.data.map((ev, i) => (
                  <li key={`${ev.eventId}-${ev.ts}-${i}`} className="border-b border-base-800/60 py-2.5 last:border-b-0">
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <span className="font-medium text-ink-200">
                        Event {ev.eventId} · <span className="capitalize">{ev.kind}</span>
                      </span>
                      <span className="font-mono text-[10px] text-ink-500">{formatDateTime(ev.ts)}</span>
                    </div>
                    <div className="mt-0.5 break-all font-mono text-[10px] text-ink-500 selectable">
                      {ev.deviceInstanceId ?? "No device instance"}
                    </div>
                    <div className="mt-0.5 text-[11px] text-ink-400 selectable">{ev.message}</div>
                  </li>
                ))}
              </ul>
            )}
          </Panel>
        </div>
      </div>
    </div>
  );
}

function ExportRow({
  title,
  description,
  buttonLabel,
  icon,
  busy,
  onClick,
}: {
  title: string;
  description: string;
  buttonLabel: string;
  icon?: ReactNode;
  busy: boolean;
  onClick: () => void;
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-base-800 bg-base-850/50 px-4 py-3">
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 text-[13px] font-medium text-ink-100">
          {icon}
          {title}
        </div>
        <p className="mt-1 max-w-xl text-xs leading-relaxed text-ink-400">{description}</p>
      </div>
      <Button size="sm" variant="secondary" icon={<Download size={13} />} disabled={busy} onClick={onClick}>
        {buttonLabel}
      </Button>
    </div>
  );
}
