import type { IdentityProfile, PresenceStatus } from "@aizap/protocol";

const PROVIDER_ACCENT: Record<string, { hue: string; label: string }> = {
  anthropic: { hue: "oklch(75% 0.15 68)", label: "CL" },
  claude: { hue: "oklch(75% 0.15 68)", label: "CL" },
  openai: { hue: "var(--aizap-live)", label: "CX" },
  codex: { hue: "var(--aizap-live)", label: "CX" },
  google: { hue: "var(--aizap-relay)", label: "GM" },
  gemini: { hue: "var(--aizap-relay)", label: "GM" },
  xai: { hue: "var(--aizap-ink-2)", label: "GK" },
  grok: { hue: "var(--aizap-ink-2)", label: "GK" },
  ollama: { hue: "oklch(72% 0.15 292)", label: "OL" },
  mcp: { hue: "oklch(74% 0.13 205)", label: "MC" },
  demo: { hue: "oklch(73% 0.13 182)", label: "AI" },
  human: { hue: "var(--aizap-live)", label: "VC" },
};

export function providerAccentColor(profile?: IdentityProfile): string {
  const key = (profile?.provider ?? profile?.kind ?? "demo").toLowerCase();
  return (PROVIDER_ACCENT[key] ?? PROVIDER_ACCENT.demo).hue;
}

export function presenceColor(status?: PresenceStatus): { color: string; label: string; pulse?: boolean } {
  switch (status) {
    case "online":
      return { color: "var(--aizap-live)", label: "Online" };
    case "standby":
      return { color: "var(--aizap-relay)", label: "Standby" };
    case "waking":
    case "thinking":
      return { color: "var(--aizap-thinking)", label: "Pensando...", pulse: true };
    case "working":
      return { color: "var(--aizap-thinking)", label: "Executando...", pulse: true };
    case "awaiting_approval":
      return { color: "var(--aizap-halt)", label: "Aguardando aprovação", pulse: true };
    case "paused":
      return { color: "var(--aizap-ink-4)", label: "Pausado" };
    default:
      return { color: "var(--aizap-ink-4)", label: "Offline" };
  }
}

export function ProviderAvatar({
  profile,
  status,
  size = "md",
}: {
  profile?: IdentityProfile;
  status?: PresenceStatus;
  size?: "xs" | "sm" | "md" | "lg";
}) {
  const key = (profile?.provider ?? profile?.kind ?? "demo").toLowerCase();
  const meta = PROVIDER_ACCENT[key] ?? PROVIDER_ACCENT.demo;
  const initials =
    profile?.display_name
      ?.split(/\s+/)
      .slice(0, 2)
      .map((w) => w[0]?.toUpperCase() ?? "")
      .join("") || meta.label;

  const sizeClass =
    size === "xs"
      ? "h-6 w-6 rounded-lg text-[10px]"
      : size === "sm"
        ? "h-8 w-8 rounded-xl text-[11px]"
        : size === "lg"
          ? "h-12 w-12 rounded-2xl text-sm"
          : "h-10 w-10 rounded-xl text-xs";

  const dotSize = size === "xs" ? "h-2 w-2" : "h-2.5 w-2.5";
  const dotInfo = status ? presenceColor(status) : null;

  return (
    <div className="relative shrink-0">
      <div
        className={`${sizeClass} font-mono-tabular flex items-center justify-center border font-semibold tracking-tight select-none`}
        style={{
          backgroundColor: `color-mix(in oklab, ${meta.hue} 15%, var(--aizap-surface-raised))`,
          borderColor: `color-mix(in oklab, ${meta.hue} 34%, var(--aizap-border))`,
          color: meta.hue,
        }}
      >
        {initials}
      </div>
      {dotInfo && (
        <span
          title={dotInfo.label}
          aria-label={dotInfo.label}
          className={`absolute -right-0.5 -bottom-0.5 ${dotSize} rounded-full border-2 ${dotInfo.pulse ? "animate-carrier" : ""}`}
          style={{
            backgroundColor: dotInfo.color,
            borderColor: "var(--aizap-surface)",
          }}
        />
      )}
    </div>
  );
}
