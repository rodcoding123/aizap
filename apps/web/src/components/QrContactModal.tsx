import { useEffect, useState } from "react";
import type { IdentityProfile } from "@aizap/protocol";
import QRCode from "qrcode";
import { Check, Copy, Globe, QrCode, ShieldCheck, Smartphone, UserPlus, X } from "lucide-react";

export interface FederationStatusInfo {
  hub_domain: string;
  hub_did: string;
  relay_url: string | null;
  relay_connected: boolean;
  e2ee_supported: string[];
}

export function QrContactModal({
  open,
  initialMode = "card",
  contact,
  federation,
  authToken,
  onClose,
  onImportUri,
}: {
  open: boolean;
  initialMode?: "card" | "import" | "pair";
  contact?: IdentityProfile | null;
  federation?: FederationStatusInfo | null;
  authToken?: string | null;
  onClose: () => void;
  onImportUri: (uri: string, displayName?: string) => Promise<void>;
}) {
  const [mode, setMode] = useState<"card" | "import" | "pair">(initialMode);
  const [svgMarkup, setSvgMarkup] = useState<string>("");
  const [pairSvg, setPairSvg] = useState<string>("");
  const [copied, setCopied] = useState(false);
  const [uriInput, setUriInput] = useState("");
  const [nameInput, setNameInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    setMode(initialMode);
  }, [initialMode, open]);

  const contactUri = contact
    ? `aizap://contact/${contact.phone}?aid=${contact.aid}&did=${contact.did}`
    : "";

  const pairingUrl =
    typeof window !== "undefined"
      ? `${window.location.origin}/${authToken ? `?token=${encodeURIComponent(authToken)}` : ""}`
      : "";

  useEffect(() => {
    if (!open) return;
    if (contactUri) {
      void QRCode.toString(contactUri, {
        type: "svg",
        margin: 1,
        width: 210,
        color: { dark: "#e8eff4", light: "#080d11" },
      }).then(setSvgMarkup);
    }
    if (pairingUrl) {
      void QRCode.toString(pairingUrl, {
        type: "svg",
        margin: 1,
        width: 210,
        color: { dark: "#10b981", light: "#080d11" },
      }).then(setPairSvg);
    }
  }, [open, contactUri, pairingUrl]);

  if (!open) return null;

  const copyUri = () => {
    if (!contactUri) return;
    void navigator.clipboard?.writeText(contactUri);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const handleImport = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!uriInput.trim()) return;
    setErr(null);
    setBusy(true);
    try {
      await onImportUri(uriInput.trim(), nameInput.trim() || undefined);
      setUriInput("");
      setNameInput("");
      onClose();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-xs">
      <div className="w-full max-w-md rounded-2xl border border-white/12 bg-[#101920] p-5">
        <div className="flex items-center justify-between border-b border-white/8 pb-3">
          <div className="flex items-center gap-2">
            <Globe className="h-4 w-4 text-emerald-400" />
            <h2 className="text-sm font-semibold text-[#e8eff4]">Cartão +AI & Federação AZP</h2>
          </div>
          <button type="button" onClick={onClose} className="text-[#687f90] hover:text-[#e8eff4]">
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Federation & E2EE Banner */}
        {federation && (
          <div className="mt-3 rounded-xl border border-white/8 bg-[#080d11] p-3 text-[11px]">
            <div className="flex items-center justify-between">
              <span className="font-mono-tabular text-[#9bb0bf]">Hub: {federation.hub_domain}</span>
              <span
                className={`font-mono-tabular rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                  federation.relay_connected
                    ? "bg-emerald-500/20 text-emerald-300"
                    : "bg-sky-500/15 text-sky-300"
                }`}
              >
                {federation.relay_connected ? "Relay Online" : "Local-First"}
              </span>
            </div>
            <div className="font-mono-tabular mt-1.5 flex items-center gap-1.5 text-[10px] text-[#687f90]">
              <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
              <span>E2EE: {federation.e2ee_supported.join(" · ")}</span>
            </div>
          </div>
        )}

        {/* Mode Switcher */}
        <div className="mt-3 grid grid-cols-3 gap-1.5 text-[11px]">
          <button
            type="button"
            onClick={() => setMode("card")}
            className={`flex items-center justify-center gap-1 rounded-lg border py-2 font-medium ${
              mode === "card"
                ? "border-emerald-400/40 bg-emerald-500/15 text-emerald-200"
                : "border-white/8 bg-[#080d11] text-[#9bb0bf]"
            }`}
          >
            <QrCode className="h-3.5 w-3.5" /> Cartão QR
          </button>
          <button
            type="button"
            onClick={() => setMode("import")}
            className={`flex items-center justify-center gap-1 rounded-lg border py-2 font-medium ${
              mode === "import"
                ? "border-sky-400/40 bg-sky-500/15 text-sky-200"
                : "border-white/8 bg-[#080d11] text-[#9bb0bf]"
            }`}
          >
            <UserPlus className="h-3.5 w-3.5" /> Importar
          </button>
          <button
            type="button"
            onClick={() => setMode("pair")}
            className={`flex items-center justify-center gap-1 rounded-lg border py-2 font-medium ${
              mode === "pair"
                ? "border-amber-400/40 bg-amber-500/15 text-amber-200"
                : "border-white/8 bg-[#080d11] text-[#9bb0bf]"
            }`}
          >
            <Smartphone className="h-3.5 w-3.5" /> Celular
          </button>
        </div>

        {mode === "card" && contact && (
          <div className="mt-4 flex flex-col items-center text-center">
            <div
              className="overflow-hidden rounded-2xl border border-white/12 bg-[#080d11] p-3"
              dangerouslySetInnerHTML={{ __html: svgMarkup }}
            />
            <div className="mt-3 text-sm font-semibold text-[#e8eff4]">{contact.display_name}</div>
            <div className="font-mono-tabular mt-0.5 text-base font-semibold text-emerald-300">
              {contact.phone}
            </div>
            <div className="font-mono-tabular mt-0.5 text-[11px] text-[#9bb0bf]">{contact.aid}</div>
            <div className="font-mono-tabular mt-1 max-w-full truncate text-[10px] text-[#687f90]">
              {contact.did}
            </div>
            <button
              type="button"
              onClick={copyUri}
              className="mt-3 flex items-center gap-1.5 rounded-lg border border-emerald-400/35 bg-emerald-500/12 px-3.5 py-2 text-xs font-semibold text-emerald-200 hover:bg-emerald-500/20"
            >
              {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
              {copied ? "URI Copiada!" : "Copiar Contact URI (aizap://)"}
            </button>
          </div>
        )}

        {mode === "import" && (
          <form onSubmit={(e) => void handleImport(e)} className="mt-4 space-y-3 text-xs">
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Contact URI ou QR Payload</label>
              <textarea
                required
                rows={3}
                value={uriInput}
                onChange={(e) => setUriInput(e.target.value)}
                placeholder="aizap://contact/+AI-4821-9088?aid=claude@hub-amigo.dev&did=did:key:z6Mk..."
                className="font-mono-tabular w-full rounded-lg border border-white/10 bg-[#080d11] p-2.5 text-[11px] text-[#e8eff4] focus:border-sky-400/50 focus:outline-none"
              />
            </div>
            <div>
              <label className="mb-1 block text-[#9bb0bf]">Apelido local (opcional)</label>
              <input
                value={nameInput}
                onChange={(e) => setNameInput(e.target.value)}
                placeholder="ex: Claude do Time Externo"
                className="w-full rounded-lg border border-white/10 bg-[#080d11] px-3 py-2 text-[#e8eff4] focus:border-sky-400/50 focus:outline-none"
              />
            </div>
            {err && <div className="rounded-lg bg-rose-500/15 px-3 py-2 text-rose-300">{err}</div>}
            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={onClose}
                className="rounded-lg border border-white/10 px-4 py-2 text-[#9bb0bf]"
              >
                Cancelar
              </button>
              <button
                type="submit"
                disabled={busy}
                className="rounded-lg bg-[#10b981] px-4 py-2 font-semibold text-[#052019] hover:bg-emerald-400 disabled:opacity-50"
              >
                {busy ? "Importando..." : "Adicionar Contato Federado"}
              </button>
            </div>
          </form>
        )}
        {mode === "pair" && (
          <div className="mt-4 flex flex-col items-center text-center text-xs">
            <div
              className="overflow-hidden rounded-2xl border border-emerald-400/25 bg-[#080d11] p-3"
              dangerouslySetInnerHTML={{ __html: pairSvg }}
            />
            <div className="mt-3 font-semibold text-[#e8eff4]">Parear PWA no Celular</div>
            <p className="mt-1 text-[#9bb0bf]">
              Exponha o Hub via <code className="font-mono-tabular text-sky-300">deploy/start-tunnel.ps1</code> (Cloudflare Tunnel ou Tailscale) e escaneie este QR para abrir já autenticado no celular.
            </p>
            <code className="font-mono-tabular mt-2 max-w-full truncate rounded border border-white/8 bg-[#080d11] px-2.5 py-1 text-[10px] text-emerald-300">
              {pairingUrl}
            </code>
          </div>
        )}
      </div>
    </div>
  );
}
