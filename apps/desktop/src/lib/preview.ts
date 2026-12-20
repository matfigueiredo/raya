// Browser-only preview with sample data, so the UI can be seen and screenshotted without the
// desktop app (open http://localhost:1420 with `npm run dev`). Never loaded inside Tauri.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";

import { isPreview } from "./env";
export { isPreview };

const board = {
  columns: [
    { id: "backlog", name: "", color: "#9aa3b2", rule: "note" },
    { id: "progress", name: "", color: "#9ec0f5", rule: "working" },
    { id: "waiting", name: "", color: "#f2b661", rule: "waiting" },
    { id: "review", name: "", color: "#7dd3a8", rule: "done" },
    { id: "done", name: "", color: "#6b7380", rule: null },
  ],
};
const projects = [
  { id: "p1", name: "shop-web", location: { kind: "wsl", distro: "Ubuntu-22.04", path: "/home/dev/shop-web" }, base_branch: "main", git: true, board },
  { id: "p2", name: "docs-site", location: { kind: "windows", path: "C:\\code\\docs-site" }, base_branch: "main", git: true, board },
];
const minsAgo = (m: number) => Math.floor(Date.now() / 1000) - m * 60;
const task = (id: string, project_id: string, title: string, agent: string, port: number, slug: string, column = "progress", mins = 5, pr: unknown = null) => ({
  id,
  project_id,
  title,
  prompt: title,
  branch: `raya/${slug}`,
  worktree: project_id === "p1" ? `/home/dev/raya/shop-web/${slug}` : `C:\\Users\\dev\\raya\\docs-site\\${slug}`,
  agent,
  port,
  install_deps: true,
  created_at: 0,
  started: true,
  column,
  column_since: minsAgo(mins),
  pinned: false,
  pr,
  draft: null as unknown,
});
const draft = (id: string, title: string, agent: string, mins: number) => ({
  ...task(id, "p1", title, agent, 0, "", "backlog", mins),
  branch: "",
  worktree: "",
  started: false,
  draft: { branch: null, existing_branch: false, install_deps: true },
});
const tasks = [
  task("t1", "p1", "Pagamento via Pix no checkout", "claude", 3101, "pagamento-via-pix-no-checkout", "progress", 12),
  task("t2", "p1", "Corrigir loop no login", "claude", 3102, "corrigir-loop-no-login", "waiting", 2),
  task("t3", "p1", "Tipos da API", "codex", 3103, "tipos-da-api", "review", 25, { number: 142, state: "open", url: "", checked_at: 0 }),
  task("t4", "p2", "Página de preços", "claude", 3104, "pagina-de-precos", "review", 40),
  task("t5", "p1", "Frete grátis acima de R$ 200", "opencode", 3105, "frete-gratis", "review", 65),
  task("t6", "p1", "Ajustar o header no mobile", "gemini", 3106, "header-mobile", "done", 1500, { number: 139, state: "merged", url: "", checked_at: 0 }),
  task("t7", "p1", "Webhook do gateway de pagamento", "codex", 3107, "webhook-gateway", "progress", 4),
  draft("t8", "Exportar pedidos em CSV", "codex", 1440),
  draft("t9", "Tela de cupons no checkout", "claude", 180),
];

export const previewOutput = [
  "\x1b[32mdev@ubuntu\x1b[0m:\x1b[90m~/raya/shop-web/pagamento-via-pix-no-checkout$\x1b[0m claude\r\n\r\n",
  "\x1b[90m╭────────────────────────────────────────────────────────────────╮\x1b[0m\r\n",
  "\x1b[90m│\x1b[0m > Pagamento via Pix no checkout                                 \x1b[90m│\x1b[0m\r\n",
  "\x1b[90m╰────────────────────────────────────────────────────────────────╯\x1b[0m\r\n\r\n",
  "\x1b[32m●\x1b[0m Lendo src/checkout/PaymentStep.tsx\r\n",
  "\x1b[32m●\x1b[0m Lendo src/api/payments.ts\r\n",
  "\x1b[32m●\x1b[0m Editando src/api/payments.ts \x1b[32m+48\x1b[0m \x1b[31m-6\x1b[0m\r\n",
  "\x1b[32m●\x1b[0m Rodando npm test -- payments\r\n",
  "    \x1b[90m14 testes passaram\x1b[0m\r\n",
  "\x1b[32m●\x1b[0m Editando src/checkout/PaymentStep.tsx \x1b[32m+73\x1b[0m \x1b[31m-12\x1b[0m\r\n",
  "\x1b[33m◐\x1b[0m Criando src/checkout/PixQrCode.tsx …\r\n",
].join("");

if (isPreview) {
  mockWindows("main");
  mockIPC((cmd, args) => {
    switch (cmd) {
      case "get_state":
        return {
          projects,
          tasks,
          statuses: { t1: "working", t2: "waiting", t3: "done", t4: "idle", t5: "done", t6: "idle", t7: "working" },
          distros: ["Ubuntu-22.04"],
          links: new URLSearchParams(location.search).get("links") ? [{ id: "l1", from: "t1", to: "t2", msgs: 2, tokens: 75 }] : [],
          handles: { t1: "pagamento-via-pix", t2: "corrigir-loop", t3: "tipos-api", t4: "pagina-precos" },
          links_paused: false,
          settings: { language: new URLSearchParams(location.search).get("lang") ?? "auto", ui_font: "Inter", term_font: "JetBrains Mono", term_font_size: 13, default_agent: "claude", install_deps: true, notifications: true, auto_update: true, agent_hooks: true },
        };
      case "task_changes":
        return [
          { path: "src/api/payments.ts", added: 48, removed: 6, kind: "changed" },
          { path: "src/checkout/PaymentStep.tsx", added: 73, removed: 12, kind: "changed" },
          { path: "src/checkout/PixQrCode.tsx", added: null, removed: null, kind: "new" },
        ];
      case "list_branches":
        return ["main", "feat/novo-checkout", "fix/login-timeout"];
      case "link_log":
        return [
          { dir: "to", text: "[from @pagamento-via-pix via Raya; your final reply goes back to them] Corrija o loop de login quando o token expira.", tokens: 40, at: 0 },
          { dir: "from", text: "@corrigir-loop finished (1m 12s):\nO refresh do token agora roda uma vez só. 3 testes passando.", tokens: 35, at: 0 },
        ];
      case "link_create":
        return { links: [{ id: "l1", from: "t1", to: "t2", msgs: 0, tokens: 0 }], handles: { t1: "pagamento-via-pix", t2: "corrigir-loop" } };
      case "memory_mb":
        return 74;
      case "available_agents":
        return ["claude", "codex", "gemini", "opencode"];
      case "task_move": {
        const tk = tasks.find((x) => x.id === (args as { taskId: string }).taskId)!;
        return { ...tk, column: (args as { columnId: string }).columnId, column_since: minsAgo(0), pinned: true };
      }
      case "task_start": {
        const tk = tasks.find((x) => x.id === (args as { taskId: string }).taskId)!;
        return { ...tk, draft: null, started: true, branch: "raya/" + tk.title.toLowerCase().replace(/[^a-z0-9]+/g, "-"), column: "progress", column_since: minsAgo(0) };
      }
      case "board_set_columns":
      case "task_pr_status":
      case "task_update_draft":
        return null;
      default:
        return null;
    }
  });
}
