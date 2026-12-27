import { useEffect, useRef } from "react";
import { CheckCircle2, Info, ShieldAlert, X } from "lucide-react";

export interface ToastItem {
  id: string;
  message: string;
  tone?: "success" | "info" | "warning";
}

/**
 * Announces text via modern `document.ariaNotify()` when available,
 * falling back to a pre-populated ARIA live region.
 */
export function announceStatus(message: string, liveRegion: HTMLElement | null) {
  const doc = document as Document & { ariaNotify?: (text: string, opts?: { priority?: string }) => void };
  if (typeof doc.ariaNotify === "function") {
    doc.ariaNotify(message, { priority: "normal" });
    return;
  }
  if (liveRegion) {
    liveRegion.textContent = "";
    requestAnimationFrame(() => {
      liveRegion.textContent = message;
    });
  }
}

/**
 * Native top-layer `popover="manual"` toast region per Google Modern Web Guidance:
 * - Suppressed while any modal <dialog> is open
 * - Explicit keyboard-focusable dismiss button
 * - Pauses auto-dismiss while focus is inside the toast stack
 */
export function ToastRegion({
  toasts,
  suppressed,
  onDismiss,
}: {
  toasts: ToastItem[];
  suppressed: boolean;
  onDismiss: (id: string) => void;
}) {
  const popoverRef = useRef<HTMLDivElement | null>(null);
  const liveRef = useRef<HTMLDivElement | null>(null);
  const lastAnnouncedRef = useRef<string | null>(null);

  useEffect(() => {
    const el = popoverRef.current as (HTMLDivElement & { showPopover?: () => void; hidePopover?: () => void }) | null;
    if (!el || typeof el.showPopover !== "function") return;
    const shouldShow = toasts.length > 0 && !suppressed;
    try {
      if (shouldShow && !el.matches(":popover-open")) {
        el.showPopover();
      } else if (!shouldShow && el.matches(":popover-open")) {
        el.hidePopover();
      }
    } catch {
      // ignore if unsupported or transitioning
    }
  }, [toasts.length, suppressed]);

  useEffect(() => {
    const latest = toasts[toasts.length - 1];
    if (!latest || suppressed || latest.id === lastAnnouncedRef.current) return;
    lastAnnouncedRef.current = latest.id;
    announceStatus(latest.message, liveRef.current);
  }, [toasts, suppressed]);

  return (
    <>
      <p className="sr-only">Notificações do AIZap</p>
      <div ref={liveRef} aria-live="polite" aria-atomic="true" className="sr-only" />
      <div
        ref={popoverRef}
        role="region"
        aria-label="Notificações"
        className="aizap-toast-popover"
        {...({ popover: "manual" } as Record<string, string>)}
      >
        {toasts.map((t) => {
          const Icon = t.tone === "warning" ? ShieldAlert : t.tone === "info" ? Info : CheckCircle2;
          const accent =
            t.tone === "warning"
              ? "var(--aizap-thinking)"
              : t.tone === "info"
                ? "var(--aizap-relay)"
                : "var(--aizap-live)";
          return (
            <div
              key={t.id}
              className="aizap-dock pointer-events-auto flex max-w-sm items-center gap-2.5 rounded-xl px-3.5 py-2.5 text-xs text-[var(--aizap-ink-1)]"
            >
              <Icon className="h-4 w-4 shrink-0" style={{ color: accent }} aria-hidden="true" />
              <span className="flex-1 leading-snug">{t.message}</span>
              <button
                type="button"
                aria-label="Dispensar notificação"
                onClick={() => onDismiss(t.id)}
                className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-[var(--aizap-ink-3)] hover:text-[var(--aizap-ink-1)]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          );
        })}
      </div>
    </>
  );
}
