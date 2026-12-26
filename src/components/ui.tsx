import type { ButtonHTMLAttributes, InputHTMLAttributes, ReactNode, SelectHTMLAttributes } from "react";
import { AlertCircle, AlertTriangle, Inbox, Loader2 } from "lucide-react";
import type { Status } from "../types";
import { STATUS_META, TONE_BG, TONE_TEXT, statusMeta } from "../lib/status";

export function cx(...parts: Array<string | false | null | undefined>): string {
  return parts.filter(Boolean).join(" ");
}

// ---------------------------------------------------------------------------
// Panel
// ---------------------------------------------------------------------------

export function Panel({
  title,
  subtitle,
  icon,
  action,
  children,
  className,
  padded = true,
}: {
  title?: ReactNode;
  subtitle?: ReactNode;
  icon?: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
  padded?: boolean;
}) {
  return (
    <section
      className={cx(
        "rounded-xl border border-base-700/70 bg-base-900/80 shadow-[inset_0_1px_0_rgba(255,255,255,0.03)]",
        className,
      )}
    >
      {(title || action) && (
        <header className="flex items-start justify-between gap-3 border-b border-base-800 px-5 py-3.5">
          <div className="flex min-w-0 items-start gap-2.5">
            {icon && <span className="mt-0.5 shrink-0 text-accent-400">{icon}</span>}
            <div className="min-w-0">
              <h2 className="text-[13px] font-semibold tracking-wide text-ink-100">{title}</h2>
              {subtitle && <p className="mt-0.5 text-xs leading-relaxed text-ink-400">{subtitle}</p>}
            </div>
          </div>
          {action && <div className="shrink-0">{action}</div>}
        </header>
      )}
      <div className={padded ? "p-5" : undefined}>{children}</div>
    </section>
  );
}

// ---------------------------------------------------------------------------
// Status badge
// ---------------------------------------------------------------------------

export function StatusBadge({
  status,
  label,
  pulse = false,
  size = "md",
  className,
}: {
  status: Status | string;
  label?: string;
  pulse?: boolean;
  size?: "sm" | "md";
  className?: string;
}) {
  const meta = statusMeta(status);
  return (
    <span
      className={cx(
        "inline-flex items-center gap-1.5 whitespace-nowrap rounded-full border px-2.5 py-0.5 font-medium",
        TONE_BG[meta.tone],
        TONE_TEXT[meta.tone],
        size === "sm" ? "text-[11px]" : "text-xs",
        className,
      )}
    >
      <span className={cx("h-1.5 w-1.5 rounded-full", meta.dot, pulse && "animate-pulse-soft")} />
      {label ?? meta.label}
    </span>
  );
}

export function TonePill({ tone, children }: { tone: "ok" | "warn" | "crit" | "info" | "muted"; children: ReactNode }) {
  return (
    <span className={cx("inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium", TONE_BG[tone], TONE_TEXT[tone])}>
      {children}
    </span>
  );
}

// ---------------------------------------------------------------------------
// Button
// ---------------------------------------------------------------------------

type ButtonVariant = "primary" | "secondary" | "ghost" | "danger" | "success";

export function Button({
  variant = "secondary",
  size = "md",
  icon,
  children,
  className,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant;
  size?: "sm" | "md";
  icon?: ReactNode;
}) {
  const base =
    "inline-flex items-center justify-center gap-2 rounded-lg font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-45 focus-visible:outline-2";
  const sizes = size === "sm" ? "px-2.5 py-1.5 text-xs" : "px-3.5 py-2 text-sm";
  const variants: Record<ButtonVariant, string> = {
    primary: "bg-accent-500 text-base-950 hover:bg-accent-400",
    secondary: "border border-base-600 bg-base-800 text-ink-100 hover:border-base-600 hover:bg-base-700",
    ghost: "text-ink-300 hover:bg-base-800 hover:text-ink-100",
    danger: "border border-rose-500/40 bg-rose-500/10 text-rose-200 hover:bg-rose-500/20",
    success: "border border-emerald-500/40 bg-emerald-500/10 text-emerald-200 hover:bg-emerald-500/20",
  };
  return (
    <button type="button" className={cx(base, sizes, variants[variant], className)} {...rest}>
      {icon}
      {children}
    </button>
  );
}

// ---------------------------------------------------------------------------
// Form controls
// ---------------------------------------------------------------------------

export function Toggle({
  checked,
  onChange,
  label,
  description,
  disabled,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: ReactNode;
  description?: ReactNode;
  disabled?: boolean;
}) {
  return (
    <label className={cx("flex items-start justify-between gap-4 py-2.5", disabled && "opacity-50")}>
      <span className="min-w-0">
        <span className="block text-sm text-ink-100">{label}</span>
        {description && <span className="mt-0.5 block text-xs leading-relaxed text-ink-400">{description}</span>}
      </span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={typeof label === "string" ? label : "Toggle"}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cx(
          "relative mt-0.5 h-5 w-9 shrink-0 rounded-full border transition-colors",
          checked ? "border-accent-400 bg-accent-500/80" : "border-base-600 bg-base-800",
        )}
      >
        <span
          className={cx(
            "absolute top-0.5 h-3.5 w-3.5 rounded-full bg-white transition-transform",
            checked ? "translate-x-[18px]" : "translate-x-0.5",
          )}
        />
      </button>
    </label>
  );
}

export function Field({
  label,
  hint,
  error,
  children,
  className,
}: {
  label: ReactNode;
  hint?: ReactNode;
  error?: string | null;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div className={cx("space-y-1.5", className)}>
      <div className="text-xs font-medium uppercase tracking-wider text-ink-400">{label}</div>
      {children}
      {hint && !error && <p className="text-[11px] leading-relaxed text-ink-500">{hint}</p>}
      {error && <p className="text-[11px] text-rose-300">{error}</p>}
    </div>
  );
}

const inputClass =
  "w-full rounded-lg border border-base-600/80 bg-base-850 px-3 py-2 text-sm text-ink-100 placeholder:text-ink-500 focus:border-accent-400 focus:outline-none disabled:opacity-50";

export function TextInput(props: InputHTMLAttributes<HTMLInputElement>) {
  const { className, ...rest } = props;
  return <input className={cx(inputClass, className)} {...rest} />;
}

export function Select({
  className,
  children,
  ...rest
}: SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <select className={cx(inputClass, "appearance-none pr-8", className)} {...rest}>
      {children}
    </select>
  );
}

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  className,
}: {
  options: { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
  className?: string;
}) {
  return (
    <div className={cx("inline-flex rounded-lg border border-base-700 bg-base-850 p-0.5", className)}>
      {options.map((opt) => (
        <button
          key={opt.value}
          type="button"
          onClick={() => onChange(opt.value)}
          className={cx(
            "rounded-md px-2.5 py-1 text-xs font-medium transition-colors",
            value === opt.value ? "bg-base-700 text-ink-100" : "text-ink-400 hover:text-ink-200",
          )}
        >
          {opt.label}
        </button>
      ))}
    </div>
  );
}

// ---------------------------------------------------------------------------
// Metrics
// ---------------------------------------------------------------------------

export function Metric({
  label,
  value,
  unit,
  sub,
  tone,
  className,
}: {
  label: ReactNode;
  value: ReactNode;
  unit?: string;
  sub?: ReactNode;
  tone?: "ok" | "warn" | "crit" | "info" | "muted";
  className?: string;
}) {
  return (
    <div className={cx("min-w-0", className)}>
      <div className="text-[11px] font-medium uppercase tracking-wider text-ink-400">{label}</div>
      <div className="mt-1 flex items-baseline gap-1">
        <span className={cx("text-xl font-semibold tabular-nums tracking-tight text-ink-100", tone && TONE_TEXT[tone])}>
          {value}
        </span>
        {unit && <span className="text-xs text-ink-400">{unit}</span>}
      </div>
      {sub && <div className="mt-0.5 truncate text-[11px] text-ink-500">{sub}</div>}
    </div>
  );
}

export function KeyValue({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-4 border-b border-base-800/80 py-2 last:border-b-0">
      <span className="shrink-0 text-xs text-ink-400">{label}</span>
      <span className="min-w-0 text-right text-xs font-medium text-ink-200">{children}</span>
    </div>
  );
}

export function InfoNote({
  tone = "info",
  children,
  className,
}: {
  tone?: "info" | "warn" | "crit" | "muted";
  children: ReactNode;
  className?: string;
}) {
  const border = {
    info: "border-sky-400/20 bg-sky-400/[0.06] text-sky-100/90",
    warn: "border-amber-400/25 bg-amber-400/[0.07] text-amber-100/90",
    crit: "border-rose-400/25 bg-rose-400/[0.07] text-rose-100/90",
    muted: "border-base-700 bg-base-850/70 text-ink-300",
  }[tone];
  const Icon = tone === "warn" || tone === "crit" ? AlertTriangle : AlertCircle;
  return (
    <div className={cx("flex items-start gap-2.5 rounded-lg border px-3.5 py-2.5 text-xs leading-relaxed", border, className)}>
      <Icon size={14} className="mt-0.5 shrink-0 opacity-80" />
      <div className="min-w-0">{children}</div>
    </div>
  );
}

export function EmptyState({
  title,
  description,
  icon,
  action,
  className,
}: {
  title: string;
  description?: string;
  icon?: ReactNode;
  action?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cx("flex flex-col items-center justify-center px-6 py-10 text-center", className)}>
      <div className="mb-3 flex h-10 w-10 items-center justify-center rounded-full border border-base-700 bg-base-850 text-ink-400">
        {icon ?? <Inbox size={18} />}
      </div>
      <div className="text-sm font-medium text-ink-200">{title}</div>
      {description && <p className="mt-1 max-w-sm text-xs leading-relaxed text-ink-400">{description}</p>}
      {action && <div className="mt-4">{action}</div>}
    </div>
  );
}

export function LoadingState({ label = "Loading…", className }: { label?: string; className?: string }) {
  return (
    <div className={cx("flex items-center justify-center gap-2.5 px-6 py-10 text-xs text-ink-400", className)}>
      <Loader2 size={15} className="animate-spin text-accent-400" />
      {label}
    </div>
  );
}

export function ErrorState({
  message,
  onRetry,
  className,
}: {
  message: string;
  onRetry?: () => void;
  className?: string;
}) {
  return (
    <div className={cx("flex flex-col items-center justify-center gap-3 px-6 py-10 text-center", className)}>
      <div className="flex h-10 w-10 items-center justify-center rounded-full border border-rose-400/30 bg-rose-400/10 text-rose-300">
        <AlertCircle size={18} />
      </div>
      <div>
        <div className="text-sm font-medium text-ink-100">Something went wrong</div>
        <p className="mt-1 max-w-md text-xs leading-relaxed text-ink-400 selectable">{message}</p>
      </div>
      {onRetry && (
        <Button size="sm" onClick={onRetry}>
          Try again
        </Button>
      )}
    </div>
  );
}

export function SectionTitle({ children, right }: { children: ReactNode; right?: ReactNode }) {
  return (
    <div className="mb-3 flex items-center justify-between gap-3">
      <h3 className="text-xs font-semibold uppercase tracking-wider text-ink-400">{children}</h3>
      {right}
    </div>
  );
}

export function statusFromKnown(status: Status): string {
  return STATUS_META[status]?.label ?? "Unknown";
}
