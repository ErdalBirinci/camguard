import { useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FileText,
  History,
  Search,
} from "lucide-react";
import type { IncidentDetail, IncidentFilter, EventFilter } from "../types";
import { api } from "../services/api";
import { useAsync, usePolledAsync } from "../hooks/useSnapshot";
import { EventList } from "../components/EventList";
import { PageHeader } from "../components/Layout";
import { ConfidenceBar } from "../components/charts";
import {
  Button,
  cx,
  EmptyState,
  ErrorState,
  InfoNote,
  KeyValue,
  LoadingState,
  Panel,
  Segmented,
  StatusBadge,
  TextInput,
  TonePill,
} from "../components/ui";
import {
  formatConfidence,
  formatDateTime,
  localDayEndIso,
  localDayStartIso,
} from "../lib/format";
import {
  CLASSIFICATION_FILTERS,
  EVENT_CATEGORIES,
  INCIDENT_STATUS_FILTERS,
  TONE_TEXT,
  categoryLabel,
  incidentStatusTone,
} from "../lib/status";

interface ExportMessage {
  ok: boolean;
  text: string;
  path?: string | null;
}

function ExportBar({ message, onReveal }: { message: ExportMessage | null; onReveal: (path: string) => void }) {
  if (!message) return null;
  return (
    <InfoNote tone={message.ok ? "info" : "warn"} className="selectable">
      <span>{message.text}</span>
      {message.path && (
        <>
          <span className="ml-2 break-all font-mono text-[11px] text-ink-400">{message.path}</span>
          <button
            type="button"
            className="ml-2 underline decoration-dotted underline-offset-2 hover:text-ink-100"
            onClick={() => onReveal(message.path as string)}
          >
            Show in folder
          </button>
        </>
      )}
    </InfoNote>
  );
}

export function IncidentsPage() {
  const [tab, setTab] = useState<"incidents" | "events">("incidents");
  const [exportMsg, setExportMsg] = useState<ExportMessage | null>(null);

  // Incident filters
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [status, setStatus] = useState("all");
  const [classification, setClassification] = useState("all");
  const [search, setSearch] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // Event filters
  const [evFrom, setEvFrom] = useState("");
  const [evTo, setEvTo] = useState("");
  const [evSeverity, setEvSeverity] = useState("all");
  const [evCategory, setEvCategory] = useState("all");
  const [evSearch, setEvSearch] = useState("");

  const incidentFilter: IncidentFilter = {
    from: localDayStartIso(from),
    to: localDayEndIso(to),
    statuses: status !== "all" ? [status] : null,
    classifications: classification !== "all" ? [classification] : null,
    search: search.trim() || null,
    limit: 200,
  };

  const incidents = usePolledAsync(() => api.listIncidents(incidentFilter), 5000, [
    from,
    to,
    status,
    classification,
    search,
  ]);

  useEffect(() => {
    const list = incidents.data;
    if (list && list.length > 0 && (!selectedId || !list.some((i) => i.id === selectedId))) {
      setSelectedId(list[0].id);
    }
  }, [incidents.data, selectedId]);

  const detail = useAsync<IncidentDetail | null>(
    () => (selectedId ? api.getIncident(selectedId) : Promise.resolve(null)),
    [selectedId],
    { enabled: !!selectedId },
  );

  const eventFilter: EventFilter = {
    from: localDayStartIso(evFrom),
    to: localDayEndIso(evTo),
    severities: evSeverity !== "all" ? [evSeverity] : null,
    categories: evCategory !== "all" ? [evCategory] : null,
    search: evSearch.trim() || null,
    limit: 500,
  };

  const events = usePolledAsync(() => api.listEvents(eventFilter), 5000, [
    evFrom,
    evTo,
    evSeverity,
    evCategory,
    evSearch,
  ], tab === "events");

  const reveal = async (path: string) => {
    const res = await api.revealPath(path);
    if (!res.ok) setExportMsg({ ok: false, text: res.message });
  };

  const exportIncident = async (id: string) => {
    setBusy(true);
    try {
      const res = await api.exportIncidentReport(id);
      setExportMsg({ ok: res.ok, text: res.message, path: res.path });
    } catch (e) {
      setExportMsg({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const acknowledge = async (id: string) => {
    setBusy(true);
    try {
      const res = await api.acknowledgeIncident(id);
      setExportMsg({ ok: res.ok, text: res.message });
      detail.reload();
      incidents.reload();
    } catch (e) {
      setExportMsg({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  const exportList = async (format: "csv" | "json", kind: "incidents" | "events") => {
    setBusy(true);
    try {
      const res = await api.exportData(format, kind);
      setExportMsg({ ok: res.ok, text: res.message, path: res.path });
    } catch (e) {
      setExportMsg({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="animate-fade-in space-y-4">
      <PageHeader
        title="Incident History"
        description="Every disconnection, correlated event and recovery attempt is stored locally in SQLite. Data is kept for the configured retention period."
        right={
          <Segmented
            value={tab}
            onChange={setTab}
            options={[
              { value: "incidents", label: "Incidents" },
              { value: "events", label: "All events" },
            ]}
          />
        }
      />

      <ExportBar message={exportMsg} onReveal={reveal} />

      {tab === "incidents" ? (
        <>
          <Panel padded={false}>
            <div className="flex flex-wrap items-end gap-3 px-5 py-3.5">
              <label className="text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">From</span>
                <TextInput type="date" value={from} onChange={(e) => setFrom(e.target.value)} className="w-[150px]" />
              </label>
              <label className="text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">To</span>
                <TextInput type="date" value={to} onChange={(e) => setTo(e.target.value)} className="w-[150px]" />
              </label>
              <label className="text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">Status</span>
                <select
                  value={status}
                  onChange={(e) => setStatus(e.target.value)}
                  className="h-[38px] w-[190px] rounded-lg border border-base-600/80 bg-base-850 px-2.5 text-sm text-ink-100 focus:border-accent-400 focus:outline-none"
                >
                  <option value="all">All statuses</option>
                  {INCIDENT_STATUS_FILTERS.map((s) => (
                    <option key={s.value} value={s.value}>
                      {s.label}
                    </option>
                  ))}
                </select>
              </label>
              <label className="text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">Classification</span>
                <select
                  value={classification}
                  onChange={(e) => setClassification(e.target.value)}
                  className="h-[38px] w-[230px] rounded-lg border border-base-600/80 bg-base-850 px-2.5 text-sm text-ink-100 focus:border-accent-400 focus:outline-none"
                >
                  <option value="all">All classifications</option>
                  {CLASSIFICATION_FILTERS.map((c) => (
                    <option key={c} value={c}>
                      {c.replace(/_/g, " ")}
                    </option>
                  ))}
                </select>
              </label>
              <label className="min-w-[200px] flex-1 text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">Search</span>
                <div className="relative">
                  <Search size={14} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-ink-500" />
                  <TextInput
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Summary, camera or classification"
                    className="pl-8"
                  />
                </div>
              </label>
              <div className="flex gap-2">
                <Button size="sm" variant="secondary" icon={<Download size={13} />} disabled={busy} onClick={() => exportList("csv", "incidents")}>
                  CSV
                </Button>
                <Button size="sm" variant="secondary" icon={<Download size={13} />} disabled={busy} onClick={() => exportList("json", "incidents")}>
                  JSON
                </Button>
              </div>
            </div>
          </Panel>

          <div className="grid grid-cols-12 gap-4">
            <Panel className="col-span-12 lg:col-span-4" title="Incidents" subtitle={`${incidents.data?.length ?? 0} matching`} icon={<History size={15} />} padded={false}>
              {incidents.loading && !incidents.data ? (
                <LoadingState />
              ) : incidents.error ? (
                <ErrorState message={incidents.error} onRetry={incidents.reload} />
              ) : !incidents.data || incidents.data.length === 0 ? (
                <EmptyState
                  title="No incidents match the filters"
                  description="Try a wider date range, or clear the filters. New incidents appear automatically."
                />
              ) : (
                <ul className="max-h-[640px] overflow-y-auto">
                  {incidents.data.map((inc) => (
                    <li key={inc.id} className="border-b border-base-800/60 last:border-b-0">
                      <button
                        type="button"
                        onClick={() => setSelectedId(inc.id)}
                        className={cx(
                          "w-full px-5 py-3 text-left transition-colors",
                          selectedId === inc.id ? "bg-accent-500/[0.08]" : "hover:bg-base-850/70",
                        )}
                      >
                        <div className="flex items-start justify-between gap-2">
                          <span className="text-[13px] font-medium text-ink-100">{inc.classificationLabel}</span>
                          <span className={cx("shrink-0 text-[11px] font-medium", TONE_TEXT[incidentStatusTone(inc.status)])}>
                            {inc.statusLabel}
                          </span>
                        </div>
                        <div className="mt-1 line-clamp-2 text-xs leading-relaxed text-ink-400">{inc.summary}</div>
                        <div className="mt-1.5 flex flex-wrap items-center gap-2 text-[10px] text-ink-500">
                          <span>{formatDateTime(inc.startedAt)}</span>
                          {inc.cameraName && <span>· {inc.cameraName}</span>}
                          <span>· {formatConfidence(inc.confidence)} confidence</span>
                          {!inc.acknowledged && (
                            <span className="rounded bg-amber-400/10 px-1.5 text-amber-300">unreviewed</span>
                          )}
                        </div>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </Panel>

            <div className="col-span-12 space-y-4 lg:col-span-8">
              {!selectedId ? (
                <Panel>
                  <EmptyState title="Select an incident" description="Choose an incident on the left to see the evidence timeline and diagnosis factors." icon={<FileText size={18} />} />
                </Panel>
              ) : detail.loading && !detail.data ? (
                <Panel>
                  <LoadingState label="Loading incident…" />
                </Panel>
              ) : detail.error ? (
                <Panel>
                  <ErrorState message={detail.error} onRetry={detail.reload} />
                </Panel>
              ) : detail.data ? (
                <IncidentDetailView
                  detail={detail.data}
                  busy={busy}
                  onExport={() => exportIncident(detail.data!.incident.id)}
                  onAcknowledge={() => acknowledge(detail.data!.incident.id)}
                />
              ) : null}
            </div>
          </div>
        </>
      ) : (
        <>
          <Panel padded={false}>
            <div className="flex flex-wrap items-end gap-3 px-5 py-3.5">
              <label className="text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">From</span>
                <TextInput type="date" value={evFrom} onChange={(e) => setEvFrom(e.target.value)} className="w-[150px]" />
              </label>
              <label className="text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">To</span>
                <TextInput type="date" value={evTo} onChange={(e) => setEvTo(e.target.value)} className="w-[150px]" />
              </label>
              <label className="text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">Severity</span>
                <select
                  value={evSeverity}
                  onChange={(e) => setEvSeverity(e.target.value)}
                  className="h-[38px] w-[150px] rounded-lg border border-base-600/80 bg-base-850 px-2.5 text-sm text-ink-100 focus:border-accent-400 focus:outline-none"
                >
                  <option value="all">All</option>
                  <option value="info">Info</option>
                  <option value="warning">Warning</option>
                  <option value="critical">Critical</option>
                </select>
              </label>
              <label className="text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">Component</span>
                <select
                  value={evCategory}
                  onChange={(e) => setEvCategory(e.target.value)}
                  className="h-[38px] w-[160px] rounded-lg border border-base-600/80 bg-base-850 px-2.5 text-sm text-ink-100 focus:border-accent-400 focus:outline-none"
                >
                  <option value="all">All components</option>
                  {EVENT_CATEGORIES.map((c) => (
                    <option key={c} value={c}>
                      {categoryLabel(c)}
                    </option>
                  ))}
                </select>
              </label>
              <label className="min-w-[200px] flex-1 text-xs text-ink-400">
                <span className="mb-1 block text-[10px] uppercase tracking-wider text-ink-500">Search</span>
                <div className="relative">
                  <Search size={14} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-ink-500" />
                  <TextInput value={evSearch} onChange={(e) => setEvSearch(e.target.value)} placeholder="Message or component" className="pl-8" />
                </div>
              </label>
              <div className="flex gap-2">
                <Button size="sm" variant="secondary" icon={<Download size={13} />} disabled={busy} onClick={() => exportList("csv", "events")}>
                  CSV
                </Button>
                <Button size="sm" variant="secondary" icon={<Download size={13} />} disabled={busy} onClick={() => exportList("json", "events")}>
                  JSON
                </Button>
              </div>
            </div>
          </Panel>

          <Panel padded={false} title="Events" subtitle={`${events.data?.length ?? 0} matching events`} icon={<History size={15} />}>
            {events.loading && !events.data ? (
              <LoadingState />
            ) : events.error ? (
              <ErrorState message={events.error} onRetry={events.reload} />
            ) : !events.data || events.data.length === 0 ? (
              <EmptyState title="No events match the filters" description="Adjust the filters or wait for new monitoring events." />
            ) : (
              <div className="max-h-[640px] overflow-y-auto px-5 py-1">
                <EventList events={events.data} showDate />
              </div>
            )}
          </Panel>
        </>
      )}
    </div>
  );
}

function IncidentDetailView({
  detail,
  busy,
  onExport,
  onAcknowledge,
}: {
  detail: IncidentDetail;
  busy: boolean;
  onExport: () => void;
  onAcknowledge: () => void;
}) {
  const inc = detail.incident;
  return (
    <>
      <Panel
        title="Incident Summary"
        icon={<AlertTriangle size={15} />}
        action={
          <div className="flex gap-2">
            {!inc.acknowledged && (
              <Button size="sm" variant="secondary" icon={<CheckCircle2 size={13} />} disabled={busy} onClick={onAcknowledge}>
                Acknowledge
              </Button>
            )}
            <Button size="sm" variant="secondary" icon={<Download size={13} />} disabled={busy} onClick={onExport}>
              Export report
            </Button>
          </div>
        }
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <div className="text-base font-semibold text-ink-100">{inc.classificationLabel}</div>
            <div className="mt-0.5 break-all font-mono text-[11px] text-ink-500 selectable">{inc.id}</div>
          </div>
          <div className="flex items-center gap-2">
            <ConfidenceBar value={inc.confidence} />
            <TonePill tone={incidentStatusTone(inc.status)}>{inc.statusLabel}</TonePill>
          </div>
        </div>
        <p className="mt-3 text-[13px] leading-relaxed text-ink-200 selectable">{inc.summary}</p>
        <div className="mt-3 grid grid-cols-1 gap-x-8 sm:grid-cols-2">
          <KeyValue label="Started">{formatDateTime(inc.startedAt)}</KeyValue>
          <KeyValue label="Closed">{inc.closedAt ? formatDateTime(inc.closedAt) : "Still open"}</KeyValue>
          <KeyValue label="Camera">{inc.cameraName ?? "Unknown"}</KeyValue>
          <KeyValue label="Evidence events">{inc.evidenceCount}</KeyValue>
        </div>
        {detail.reportText && (
          <details className="mt-4 rounded-lg border border-base-800 bg-base-850/60">
            <summary className="cursor-pointer px-3.5 py-2.5 text-xs font-medium text-ink-300">
              Markdown diagnostic report
            </summary>
            <pre className="selectable max-h-[320px] overflow-auto border-t border-base-800 px-3.5 py-3 font-mono text-[11px] leading-relaxed text-ink-300 whitespace-pre-wrap">
              {detail.reportText}
            </pre>
          </details>
        )}
      </Panel>

      <Panel title="Diagnosis Factors" subtitle="Evidence-based assessment — not a confirmed root cause" icon={<FileText size={15} />} padded={false}>
        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead className="border-b border-base-800 text-[10px] uppercase tracking-wider text-ink-500">
              <tr>
                <th className="px-5 py-2.5 font-medium">Category</th>
                <th className="px-3 py-2.5 font-medium">Role</th>
                <th className="px-3 py-2.5 font-medium">Confidence</th>
                <th className="px-5 py-2.5 font-medium">Evidence</th>
              </tr>
            </thead>
            <tbody>
              {detail.factors.map((f) => (
                <tr key={f.category} className={cx("border-b border-base-800/60 last:border-b-0", f.role === "excluded" && "opacity-50")}>
                  <td className="whitespace-nowrap px-5 py-3 font-medium text-ink-200">{f.label}</td>
                  <td className="px-3 py-3">
                    <TonePill tone={f.role === "primary" ? "crit" : f.role === "contributing" ? "warn" : "muted"}>
                      {f.role}
                    </TonePill>
                  </td>
                  <td className="whitespace-nowrap px-3 py-3 tabular-nums text-ink-300">{formatConfidence(f.confidence)}</td>
                  <td className="px-5 py-3 leading-relaxed text-ink-300 selectable">{f.description}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Panel>

      <Panel title="Event Timeline" subtitle={`${detail.events.length} linked events`} icon={<History size={15} />} padded={false}>
        <div className="max-h-[420px] overflow-y-auto px-5 py-2">
          <EventList events={detail.events} showDate emptyLabel="No linked events." />
        </div>
      </Panel>

      <Panel title="Recovery Attempts" icon={<CheckCircle2 size={15} />} padded={false}>
        {detail.recoveryAttempts.length === 0 ? (
          <p className="px-5 py-5 text-center text-xs text-ink-500">No recovery actions were recorded.</p>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="border-b border-base-800 text-[10px] uppercase tracking-wider text-ink-500">
              <tr>
                <th className="px-5 py-2.5 font-medium">Level</th>
                <th className="px-3 py-2.5 font-medium">Action</th>
                <th className="px-3 py-2.5 font-medium">Started</th>
                <th className="px-3 py-2.5 font-medium">Outcome</th>
                <th className="px-5 py-2.5 font-medium">Detail</th>
              </tr>
            </thead>
            <tbody>
              {detail.recoveryAttempts.map((a) => (
                <tr key={a.id} className="border-b border-base-800/60 last:border-b-0">
                  <td className="px-5 py-2.5 text-ink-300">{a.level}</td>
                  <td className="whitespace-nowrap px-3 py-2.5 font-medium text-ink-200">{a.action.replace(/_/g, " ")}</td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-ink-400">{formatDateTime(a.startedAt)}</td>
                  <td className="px-3 py-2.5">
                    <TonePill tone={a.outcome === "success" ? "ok" : a.outcome === "failed" ? "crit" : a.outcome === "skipped" ? "warn" : "info"}>
                      {a.outcome.replace(/_/g, " ")}
                    </TonePill>
                  </td>
                  <td className="px-5 py-2.5 leading-relaxed text-ink-400 selectable">{a.detail}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Panel>

      <div className="flex items-center gap-2 text-[11px] text-ink-500">
        <StatusBadge status={incidentStatusTone(inc.status) === "ok" ? "healthy" : "unknown"} label="Local data only" size="sm" />
        No camera images, audio or meeting content are stored with this incident.
      </div>
    </>
  );
}

