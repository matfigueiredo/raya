// In-app updates: checks the signed update feed, downloads with progress, installs and restarts.
import { invoke, Channel } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { isPreview } from "./preview";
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
      updater.available = { version: "0.1.2", notes: "Ajustes na Tela livre e nas configurações." };
    }
    return;
  }
  updater.current = await getVersion().catch(() => "");
  setTimeout(() => checkForUpdate(true), 4000);
  setInterval(() => checkForUpdate(true), 6 * 60 * 60 * 1000);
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
