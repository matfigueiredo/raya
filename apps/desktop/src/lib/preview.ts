// Browser-only preview with sample data, so the UI can be seen and screenshotted without the
// desktop app (open http://localhost:1420 with `npm run dev`). Never loaded inside Tauri.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";

export const isPreview = !("__TAURI_INTERNALS__" in window);

const projects = [
  { id: "p1", name: "shop-web", location: { kind: "wsl", distro: "Ubuntu-22.04", path: "/home/dev/shop-web" }, base_branch: "main", git: true },
  { id: "p2", name: "docs-site", location: { kind: "windows", path: "C:\\code\\docs-site" }, base_branch: "main", git: true },
];
const task = (id: string, project_id: string, title: string, agent: string, port: number, slug: string) => ({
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
});
const tasks = [
  task("t1", "p1", "Pagamento via Pix no checkout", "claude", 3101, "pagamento-via-pix-no-checkout"),
  task("t2", "p1", "Corrigir loop no login", "claude", 3102, "corrigir-loop-no-login"),
  task("t3", "p1", "Tipos da API", "codex", 3103, "tipos-da-api"),
  task("t4", "p2", "Página de preços", "claude", 3104, "pagina-de-precos"),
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
  mockIPC((cmd) => {
    switch (cmd) {
      case "get_state":
        return {
          projects,
          tasks,
          statuses: { t1: "working", t2: "waiting", t3: "done", t4: "idle" },
          distros: ["Ubuntu-22.04"],
          links: new URLSearchParams(location.search).get("links") ? [{ id: "l1", from: "t1", to: "t2", msgs: 2, tokens: 75 }] : [],
          handles: { t1: "pagamento-via-pix", t2: "corrigir-loop", t3: "tipos-api", t4: "pagina-precos" },
          links_paused: false,
          settings: { language: new URLSearchParams(location.search).get("lang") ?? "auto", ui_font: "Inter", term_font: "JetBrains Mono", term_font_size: 13, default_agent: "claude", install_deps: true, notifications: true, auto_update: true },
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
        return ["claude", "codex"];
      default:
        return null;
    }
  });
}
