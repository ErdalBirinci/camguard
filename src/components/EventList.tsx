import type { EventItem } from "../types";
import { categoryLabel, severityTone, type Tone } from "../lib/status";
import { formatDateTime, formatTime } from "../lib/format";
import { cx } from "./ui";

const DOT: Record<Tone, string> = {
  ok: "bg-emerald-400",
  warn: "bg-amber-400",
  crit: "bg-rose-400",
  info: "bg-sky-400",
  muted: "bg-slate-500",
};

export function EventRow({ event, showDate = false }: { event: EventItem; showDate?: boolean }) {
  const tone = severityTone(event.severity);
  return (
    <div className="flex items-start gap-3 border-b border-base-800/70 py-2 last:border-b-0">
      <span className="w-[70px] shrink-0 pt-0.5 font-mono text-[11px] text-ink-500">
        {showDate ? formatDateTime(event.ts).slice(0, 17) : formatTime(event.ts)}
      </span>
      <span className={cx("mt-[7px] h-1.5 w-1.5 shrink-0 rounded-full", DOT[tone])} />
      <div className="min-w-0 flex-1">
        <p className="text-[13px] leading-snug text-ink-200 selectable">{event.message}</p>
        <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[10px] text-ink-500">
          <span className="uppercase tracking-wider">{categoryLabel(event.category)}</span>
          <span>·</span>
          <span>{event.component}</span>
          <span>·</span>
          <span className="capitalize">{event.severity}</span>
          {event.recoveryStatus && (
            <>
              <span>·</span>
              <span className="text-ink-400">{event.recoveryStatus}</span>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

export function EventList({
  events,
  emptyLabel = "No events recorded.",
  showDate = false,
  className,
}: {
  events: EventItem[];
  emptyLabel?: string;
  showDate?: boolean;
  className?: string;
}) {
  if (!events.length) {
    return <p className={cx("py-4 text-center text-xs text-ink-500", className)}>{emptyLabel}</p>;
  }
  return (
    <div className={className}>
      {events.map((event) => (
        <EventRow key={event.id} event={event} showDate={showDate} />
      ))}
    </div>
  );
}
