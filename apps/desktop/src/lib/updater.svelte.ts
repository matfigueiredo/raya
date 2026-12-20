// In-app updates: checks the signed update feed, downloads with progress, installs and restarts.
import { invoke, Channel } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { isPreview } from "./env";
import { settings } from "./settings.svelte";

export const updater = $state<{
  current: string;
  available: { version: string; notes: string } | null;
  phase: "idle" | "checking" | "downloading" | "installing" | "uptodate" | "error";
  progress: number; // 0..1
  error: string;
  dismissed: boolean;
  /** Installed from the Microsoft Store: the Store updates it, the app never checks. */
  store: boolean;
}>({ current: "", available: null, phase: "idle", progress: 0, error: "", dismissed: false, store: false });


export async function initUpdater() {
  if (isPreview) {
    updater.current = "0.1.1";
    if (new URLSearchParams(location.search).get("update")) {
      updater.available = {
        version: "0.1.2",
        notes:
          "- GitHub Copilot entrou como agente: começa com a sua mensagem, retoma a conversa da tarefa e move o card sozinho.\n- A escolha de agente virou uma lista com o ícone de cada um e a instalação dentro da própria linha.\n- Textos longos nas configurações não são mais cortados em janelas baixas.\n---\n- GitHub Copilot joins as an agent: it starts on your message, resumes the task's conversation and moves its card by itself.\n- Picking an agent is now a list with each one's mark and the install right in its row.\n- Long text in Settings is no longer clipped in short windows.",
      };
    }
    return;
  }
  updater.current = await getVersion().catch(() => "");
  setTimeout(() => checkForUpdate(true), 4000);
  setInterval(() => checkForUpdate(true), 6 * 60 * 60 * 1000);
}

/**
 * What a release changed, as a list for the update notice. Notes are plain text: one item per
 * line ("- " optional), with an English version after a line of "---". Older notes are one
 * paragraph: one item per sentence then.
 */
export function releaseNotes(notes: string, lang: "pt" | "en"): string[] {
  const parts = notes.split(/\r?\n\s*---\s*\r?\n/);
  const text = (lang === "en" && parts[1]?.trim() ? parts[1] : parts[0]).trim();
  const lines = text.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  if (lines.length > 1 || /^[-•]\s/.test(lines[0] ?? "")) return lines.map((l) => l.replace(/^[-•]\s+/, ""));
  return text.split(/(?<=[.!?])\s+(?=\p{Lu})/u).map((s) => s.trim()).filter(Boolean);
}

/** quiet: background check that never shows errors. */
export async function checkForUpdate(quiet = false) {
  if (isPreview || updater.phase === "downloading" || updater.phase === "installing") return;
  // Background checks respect the setting; "Check now" always runs.
  if (quiet && !settings.auto_update) return;
  if (updater.store) return;
  updater.phase = "checking";
  updater.error = "";
  try {
    const u = await invoke<{ version: string; notes: string } | null>("update_check");
    if (u) {
      updater.available = { version: u.version, notes: u.notes };
      updater.dismissed = false;
      updater.phase = "idle";
    } else {
      updater.available = null;
      updater.phase = quiet ? "idle" : "uptodate";
    }
  } catch (e) {
    updater.phase = quiet ? "idle" : "error";
    updater.error = String(e);
  }
}

export async function installUpdate() {
  if (!updater.available) return;
  updater.phase = "downloading";
  updater.progress = 0;
  const ch = new Channel<{ got?: number; total?: number | null; finished?: boolean }>();
  ch.onmessage = (m) => {
    if (m.finished) updater.phase = "installing";
    else if (m.total) updater.progress = Math.min(1, (m.got ?? 0) / m.total);
  };
  try {
    // The app restarts by itself once the new version is installed.
    await invoke("update_install", { onEvent: ch });
  } catch (e) {
    updater.phase = "error";
    updater.error = String(e);
  }
}
