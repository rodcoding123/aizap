import { useEffect, useId, useRef, type ReactNode } from "react";
import { X } from "lucide-react";

let cachedDisplayTransitionSupport: boolean | undefined;

function canTransitionDisplay(): boolean {
  if (cachedDisplayTransitionSupport !== undefined) return cachedDisplayTransitionSupport;
  if (
    typeof window === "undefined" ||
    !window.CSS?.supports?.("transition-behavior", "allow-discrete") ||
    !document.body
  ) {
    return false;
  }
  const probe = document.createElement("div");
  probe.style.cssText = "transition: display 1s allow-discrete !important; display: block;";
  document.body.appendChild(probe);
  getComputedStyle(probe).display;
  probe.style.display = "none";
  cachedDisplayTransitionSupport = getComputedStyle(probe).display === "block";
  probe.remove();
  return cachedDisplayTransitionSupport;
}

function supportsTopLayerExit(): boolean {
  return Boolean(
    typeof window !== "undefined" &&
      window.CSS?.supports?.("overlay", "auto") &&
      canTransitionDisplay(),
  );
}

/**
 * Native top-layer <dialog> implementing Google Modern Web Guidance:
 * - showModal() top layer + inert background + native focus return
 * - closedby="any"|"none" with pointerdown/pointerup fallback when closedBy is unsupported
 * - @starting-style + transition-behavior: allow-discrete + overlay with data-closing fallback
 * - No redundant role="dialog", aria-modal, or manual Esc trap
 */
export function NativeDialog({
  open,
  title,
  subtitle,
  icon,
  maxWidth = "34rem",
  dismissible = true,
  onClose,
  children,
}: {
  open: boolean;
  title: string;
  subtitle?: string;
  icon?: ReactNode;
  maxWidth?: string;
  dismissible?: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement | null>(null);
  const titleId = useId();
  const closingRef = useRef(false);

  const animatedClose = async () => {
    const dialog = ref.current;
    if (!dialog || !dialog.open || closingRef.current) return;
    closingRef.current = true;
    try {
      if (!supportsTopLayerExit()) {
        dialog.setAttribute("data-closing", "");
        const anims = dialog.getAnimations({ subtree: true });
        if (anims.length > 0) {
          await Promise.race([
            Promise.allSettled(anims.map((a) => a.finished)),
            new Promise((r) => setTimeout(r, 320)),
          ]);
        }
        dialog.removeAttribute("data-closing");
      }
      if (dialog.open) {
        dialog.returnValue = "";
        dialog.close();
      }
    } finally {
      closingRef.current = false;
    }
  };

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    if (open) {
      dialog.removeAttribute("data-closing");
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      void animatedClose();
    }
  }, [open]);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;

    const handleCancel = (ev: Event) => {
      if (!dismissible) {
        ev.preventDefault();
        return;
      }
      if (!supportsTopLayerExit()) {
        ev.preventDefault();
        void animatedClose().then(onClose);
      }
    };

    const handleNativeClose = () => {
      dialog.returnValue = "";
      if (open) onClose();
    };

    // Fallback light-dismiss when native closedby="any" is unsupported (e.g., Safari)
    let pressedOutside = false;
    const isOutside = (e: PointerEvent) => {
      const r = dialog.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    const handlePointerDown = (e: PointerEvent) => {
      if (!dismissible || "closedBy" in HTMLDialogElement.prototype) return;
      pressedOutside = isOutside(e);
    };
    const handlePointerUp = (e: PointerEvent) => {
      if (!dismissible || "closedBy" in HTMLDialogElement.prototype) return;
      if (pressedOutside && isOutside(e)) {
        void animatedClose().then(onClose);
      }
      pressedOutside = false;
    };

    dialog.addEventListener("cancel", handleCancel);
    dialog.addEventListener("close", handleNativeClose);
    dialog.addEventListener("pointerdown", handlePointerDown);
    dialog.addEventListener("pointerup", handlePointerUp);
    return () => {
      dialog.removeEventListener("cancel", handleCancel);
      dialog.removeEventListener("close", handleNativeClose);
      dialog.removeEventListener("pointerdown", handlePointerDown);
      dialog.removeEventListener("pointerup", handlePointerUp);
    };
  }, [dismissible, onClose, open]);

  return (
    <dialog
      ref={ref}
      aria-labelledby={titleId}
      style={{ ["--dialog-max-w" as string]: maxWidth }}
      className="aizap-dialog"
      {...({ closedby: dismissible ? "any" : "none" } as Record<string, string>)}
    >
      <div
        className="flex shrink-0 items-center justify-between gap-3 border-b px-5 py-4"
        style={{ borderColor: "var(--aizap-border)" }}
      >
        <div className="flex min-w-0 items-center gap-2.5">
          {icon && (
            <div
              className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border"
              style={{
                backgroundColor: "color-mix(in oklab, var(--aizap-live) 14%, transparent)",
                borderColor: "color-mix(in oklab, var(--aizap-live) 32%, transparent)",
                color: "var(--aizap-live)",
              }}
            >
              {icon}
            </div>
          )}
          <div className="min-w-0">
            <h1 id={titleId} className="truncate text-sm font-semibold tracking-tight text-[var(--aizap-ink-1)]">
              {title}
            </h1>
            {subtitle && (
              <p className="truncate text-[11px] text-[var(--aizap-ink-3)]">{subtitle}</p>
            )}
          </div>
        </div>
        {dismissible && (
          <button
            type="button"
            aria-label="Fechar janela"
            onClick={() => void animatedClose().then(onClose)}
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border text-[var(--aizap-ink-3)] hover:text-[var(--aizap-ink-1)]"
            style={{
              borderColor: "var(--aizap-border)",
              backgroundColor: "var(--aizap-well)",
            }}
          >
            <X className="h-4 w-4" />
          </button>
        )}
      </div>
      {open ? children : null}
    </dialog>
  );
}
