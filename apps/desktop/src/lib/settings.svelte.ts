import { api, type Agent } from "./api";
import { i18n, resolveLang } from "./i18n.svelte";

export interface Settings {
  language: string;
  ui_font: string;
  term_font: string;
  term_font_size: number;
  default_agent: Agent;
  install_deps: boolean;
  notifications: boolean;
  auto_update: boolean;
  /** Small status hooks in the user's Antigravity, Gemini CLI, OpenCode and GitHub Copilot setup (their cards move by themselves). */
  agent_hooks: boolean;
  /** The Claude plan's session and weekly usage in the status bar. */
  claude_usage: boolean;
  /** The language spoken to the agents ("pt", "en", "es"); "auto": Whisper works it out, which takes a pass over the audio of its own. */
  voice_language: string;
}

export const uiFonts = ["Inter", "Segoe UI Variable Text", "system"];
/** Languages offered for speech, in their own names. */
export const voiceLanguages: [string, string][] = [
  ["pt", "Português"],
  ["en", "English"],
  ["es", "Español"],
];
export const termFonts = ["JetBrains Mono", "Cascadia Code", "Cascadia Mono", "Consolas"];

export const settings = $state<Settings>({
  language: "auto",
  ui_font: "Inter",
  term_font: "JetBrains Mono",
  term_font_size: 13,
  default_agent: "claude",
  install_deps: true,
  notifications: true,
  auto_update: true,
  agent_hooks: true,
  claude_usage: true,
  voice_language: "auto",
});

export function uiFontStack(name: string): string {
  if (name === "system") return 'system-ui, "Segoe UI", sans-serif';
  if (name === "Inter") return '"Inter Variable", Inter, "Segoe UI", sans-serif';
  return `"${name}", "Segoe UI", sans-serif`;
}

export function termFontStack(name: string): string {
  const real = name === "JetBrains Mono" ? '"JetBrains Mono Variable", "JetBrains Mono"' : `"${name}"`;
  return `${real}, "Cascadia Mono", Consolas, monospace`;
}

/** Applies settings to the page: language and fonts. */
export function applySettings() {
  i18n.lang = resolveLang(settings.language);
  api.setLanguage(i18n.lang).catch(() => {});
  document.documentElement.lang = i18n.lang === "pt" ? "pt-BR" : "en";
  document.documentElement.style.setProperty("--ui-font", uiFontStack(settings.ui_font));
  document.documentElement.style.setProperty("--mono", termFontStack(settings.term_font));
}

export function loadSettings(s: Partial<Settings> | undefined) {
  if (s) Object.assign(settings, s);
  applySettings();
}

export async function saveSettings(next: Settings) {
  Object.assign(settings, next);
  applySettings();
  await api.saveSettings({ ...settings });
}
