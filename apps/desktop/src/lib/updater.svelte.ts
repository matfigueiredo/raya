// In-app updates: checks the signed update feed, downloads with progress, installs and restarts.
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";
import { isPreview } from "./preview";

export const updater = $state<{
  current: string;
  available: { version: string; notes: string } | null;
  phase: "idle" | "checking" | "downloading" | "installing" | "uptodate" | "error";
  progress: number; // 0..1
  error: string;
  dismissed: boolean;
}>({ current: "", available: null, phase: "idle", progress: 0, error: "", dismissed: false });

let pending: Update | null = null;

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
  updater.phase = "checking";
  updater.error = "";
  try {
    const u = await check();
    if (u) {
      pending = u;
      updater.available = { version: u.version, notes: u.body ?? "" };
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
  if (!pending) return;
  let total = 0;
  let got = 0;
  updater.phase = "downloading";
  updater.progress = 0;
  try {
    await pending.downloadAndInstall((ev) => {
      if (ev.event === "Started") total = ev.data.contentLength ?? 0;
      else if (ev.event === "Progress") {
        got += ev.data.chunkLength;
        updater.progress = total ? Math.min(1, got / total) : 0;
      } else if (ev.event === "Finished") updater.phase = "installing";
    });
    await relaunch();
  } catch (e) {
    updater.phase = "error";
    updater.error = String(e);
  }
}
