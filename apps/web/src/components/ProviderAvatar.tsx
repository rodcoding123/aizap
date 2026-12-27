import type { IdentityProfile, PresenceStatus } from "@aizap/protocol";

const PROVIDER_STYLE: Record<string, { bg: string; fg: string; label: string }> = {
  anthropic: { bg: "bg-amber-500/15 border-amber-400/30", fg: "text-amber-300", label: "CL" },
  claude: { bg: "bg-amber-500/15 border-amber-400/30", fg: "text-amber-300", label: "CL" },
  openai: { bg: "bg-emerald-500/15 border-emerald-400/30", fg: "text-emerald-300", label: "CX" },
  codex: { bg: "bg-emerald-500/15 border-emerald-400/30", fg: "text-emerald-300", label: "CX" },
  google: { bg: "bg-sky-500/15 border-sky-400/30", fg: "text-sky-300", label: "GM" },
  gemini: { bg: "bg-sky-500/15 border-sky-400/30", fg: "text-sky-300", label: "GM" },
  xai: { bg: "bg-zinc-200/15 border-zinc-300/30", fg: "text-zinc-100", label: "GK" },
  grok: { bg: "bg-zinc-200/15 border-zinc-300/30", fg: "text-zinc-100", label: "GK" },
  ollama: { bg: "bg-violet-500/15 border-violet-400/30", fg: "text-violet-300", label: "OL" },
  mcp: { bg: "bg-cyan-500/15 border-cyan-400/30", fg: "text-cyan-300", label: "MC" },
  demo: { bg: "bg-teal-500/15 border-teal-400/30", fg: "text-teal-300", label: "AI" },
  human: { bg: "bg-emerald-600/25 border-emerald-400/40", fg: "text-emerald-200", label: "VC" },
};

export function presenceColor(status?: PresenceStatus): { dot: string; label: string; pulse?: boolean } {
  switch (status) {
    case "online":
      return { dot: "bg-[#10b981]", label: "Online" };
    case "standby":
      return { dot: "bg-[#38bdf8]", label: "Standby" };
    case "waking":
    case "thinking":
      return { dot: "bg-[#f59e0b]", label: "Pensando...", pulse: true };
    case "working":
      return { dot: "bg-[#f59e0b]", label: "Executando...", pulse: true };
    case "awaiting_approval":
      return { dot: "bg-[#ef4444]", label: "Aguardando aprovação", pulse: true };
    case "paused":
      return { dot: "bg-zinc-500", label: "Pausado" };
    default:
      return { dot: "bg-zinc-600", label: "Offline" };
  }
}

export function ProviderAvatar({
  profile,
  status,
  size = "md",
}: {
  profile?: IdentityProfile;
  status?: PresenceStatus;
  size?: "sm" | "md" | "lg";
}) {
  const key = (profile?.provider ?? profile?.kind ?? "demo").toLowerCase();
  const style = PROVIDER_STYLE[key] ?? PROVIDER_STYLE.demo;
  const initials =
    profile?.display_name
      ?.split(/\s+/)
      .slice(0, 2)
      .map((w) => w[0]?.toUpperCase() ?? "")
      .join("") || style.label;

  const sizeClass =
    size === "sm"
      ? "h-8 w-8 text-[11px]"
      : size === "lg"
        ? "h-12 w-12 text-sm"
        : "h-10 w-10 text-xs";

  const dotInfo = status ? presenceColor(status) : null;

  return (
    <div className="relative shrink-0">
      <div
        className={`${sizeClass} ${style.bg} ${style.fg} font-mono-tabular flex items-center justify-center rounded-full border font-semibold tracking-tight select-none`}
      >
        {initials}
      </div>
      {dotInfo && (
        <span
          title={dotInfo.label}
          className={`absolute -right-0.5 -bottom-0.5 h-3 w-3 rounded-full border-2 border-[#0b1115] ${dotInfo.dot} ${dotInfo.pulse ? "animate-carrier" : ""}`}
        />
      )}
    </div>
  );
}
