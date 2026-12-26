// Browser-only preview with sample data, so the UI can be seen and screenshotted without the
// desktop app (open http://localhost:1420 with `npm run dev`). Never loaded inside Tauri.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";

import { isPreview } from "./env";
import { sampleDeals, samplePlan } from "./previewPlans";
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
// `?view=multi…`: also a folder that groups repositories (front, back, functions).
const multiView = typeof location !== "undefined" && (new URLSearchParams(location.search).get("view") ?? "").startsWith("multi");
const projects: Record<string, unknown>[] = [
  { id: "p1", name: "shop-web", location: { kind: "wsl", distro: "Ubuntu-22.04", path: "/home/dev/shop-web" }, base_branch: "main", git: true, board },
  { id: "p2", name: "docs-site", location: { kind: "windows", path: "C:\\code\\docs-site" }, base_branch: "main", git: true, board },
];
if (multiView) {
  projects.unshift({
    id: "p3",
    name: "daily-report",
    location: { kind: "wsl", distro: "Ubuntu-22.04", path: "/home/dev/daily-report" },
    base_branch: "",
    git: false,
    board,
    repos: [
      { dir: "acme-daily-report-back", base_branch: "main" },
      { dir: "acme-daily-report-front", base_branch: "main" },
      { dir: "acme-daily-report-functions", base_branch: "dev" },
    ],
  });
}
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
  in_project: false,
});
const draft = (id: string, title: string, agent: string, mins: number) => ({
  ...task(id, "p1", title, agent, 0, "", "backlog", mins),
  branch: "",
  worktree: "",
  started: false,
  draft: { branch: null, existing_branch: false, install_deps: true },
});
// Sample texts follow `?lang=en`, so screenshots can be taken in either language.
const en = typeof location !== "undefined" && new URLSearchParams(location.search).get("lang") === "en";
const L = (pt: string, enText: string) => (en ? enText : pt);
const tasks: (ReturnType<typeof task> & { repos?: { dir: string; base_branch: string }[]; after?: unknown })[] = [
  task("t1", "p1", L("Pagamento via Pix no checkout", "Pix payment at checkout"), "claude", 3101, L("pagamento-via-pix-no-checkout", "pix-payment-at-checkout"), "progress", 12),
  task("t2", "p1", L("Corrigir loop no login", "Fix the login redirect loop"), "claude", 3102, L("corrigir-loop-no-login", "fix-login-redirect-loop"), "waiting", 2),
  task("t3", "p1", L("Tipos da API", "API types"), "codex", 3103, L("tipos-da-api", "api-types"), "review", 25, { number: 142, state: "open", url: "", checked_at: 0 }),
  task("t4", "p2", L("Página de preços", "Pricing page"), "claude", 3104, L("pagina-de-precos", "pricing-page"), "review", 40),
  task("t5", "p1", L("Frete grátis acima de R$ 200", "Free shipping over $50"), "opencode", 3105, L("frete-gratis", "free-shipping"), "review", 65),
  task("t6", "p1", L("Ajustar o header no mobile", "Fix the header on mobile"), "antigravity", 3106, L("header-mobile", "mobile-header"), "done", 1500, { number: 139, state: "merged", url: "", checked_at: 0 }),
  task("t7", "p1", L("Webhook do gateway de pagamento", "Payment gateway webhook"), "codex", 3107, "webhook-gateway", "progress", 4),
  draft("t8", L("Exportar pedidos em CSV", "Export orders as CSV"), "codex", 1440),
  { ...draft("t9", L("Tela de cupons no checkout", "Coupons at checkout"), "claude", 180), after: { task: "t3", base: "" } },
];
if (multiView) {
  const slug = L("relatorio-pdf-semanal", "weekly-pdf-report");
  tasks.unshift(
    {
      ...task("t10", "p3", L("Relatório em PDF semanal", "Weekly PDF report"), "claude", 3110, slug, "progress", 8),
      worktree: `/home/dev/raya/daily-report/${slug}/daily-report`,
      repos: [
        { dir: "acme-daily-report-back", base_branch: "main" },
        { dir: "acme-daily-report-front", base_branch: "main" },
        { dir: "acme-daily-report-functions", base_branch: "dev" },
      ],
    },
    { ...task("t11", "p3", L("Revisar textos do e-mail", "Review the email copy"), "codex", 3111, "", "review", 30), branch: "", worktree: "/home/dev/daily-report", in_project: true },
  );
}

const pad = (text: string) => text.padEnd(45, " ");
export const previewOutput = [
  `\x1b[32mdev@ubuntu\x1b[0m:\x1b[90m~/raya/shop-web/${tasks[0].branch.slice(5)}$\x1b[0m claude\r\n\r\n`,
  "\x1b[90m╭──────────────────────────────────────────────╮\x1b[0m\r\n",
  `\x1b[90m│\x1b[0m ${pad("> " + tasks[0].title)}\x1b[90m│\x1b[0m\r\n`,
  "\x1b[90m╰──────────────────────────────────────────────╯\x1b[0m\r\n\r\n",
  `\x1b[32m●\x1b[0m ${L("Lendo", "Reading")} src/checkout/PaymentStep.tsx\r\n`,
  `\x1b[32m●\x1b[0m ${L("Lendo", "Reading")} src/api/payments.ts\r\n`,
  `\x1b[32m●\x1b[0m ${L("Editando", "Editing")} src/api/payments.ts \x1b[32m+48\x1b[0m \x1b[31m-6\x1b[0m\r\n`,
  `\x1b[32m●\x1b[0m ${L("Rodando", "Running")} npm test -- payments\r\n`,
  `    \x1b[90m${L("14 testes passaram", "14 tests passed")}\x1b[0m\r\n`,
  `\x1b[32m●\x1b[0m ${L("Editando", "Editing")} src/checkout/PaymentStep.tsx \x1b[32m+73\x1b[0m \x1b[31m-12\x1b[0m\r\n`,
  `\x1b[33m◐\x1b[0m ${L("Criando", "Creating")} src/checkout/PixQrCode.tsx …\r\n`,
].join("");

// The notes the preview's project folder holds.
const notes = new Map<string, string>([
  ["README.md", L("# Loja\n\nCheckout com Pix e cartão.\n", "# Shop\n\nCheckout with Pix and cards.\n")],
  [
    "plano.md",
    L(
      "# Plano do checkout\n\n## Para hoje\n- Webhook do gateway com `assinatura` validada\n- **Testes** de ponta a ponta\n- [x] Revisar o `README` com o agente\n- [ ] Abrir o PR\n\n> Perguntar ao time sobre o prazo.\n\nDocs: https://docs.example.com/pix\n",
      "# Checkout plan\n\n## Today\n- Gateway webhook with a validated `signature`\n- End-to-end **tests**\n- [x] Review the `README` with the agent\n- [ ] Open the PR\n\n> Ask the team about the deadline.\n\nDocs: https://docs.example.com/pix\n",
    ),
  ],
]);

const view = typeof location !== "undefined" ? (new URLSearchParams(location.search).get("view") ?? "") : "";
let deals = sampleDeals(view, L);
const plan = samplePlan(view, L);
const plans = plan ? [plan] : [];
if (plan)
  tasks.push({
    ...task(plan.lead, "p1", plan.title, "claude", 3120, "", plan.phase === "running" ? "progress" : "waiting", 3),
    branch: plan.skill === "mergulho" ? "main" : "raya/" + L("cupom", "coupon"),
    in_project: plan.skill === "mergulho",
  });
for (const x of plan?.phase === "running" ? plan.tasks : [])
  if (x.task_id && !tasks.some((tk) => tk.id === x.task_id))
    tasks.push(x.after.length ? draft(x.task_id, x.title, x.agent ?? "claude", 3) : task(x.task_id, "p1", x.title, x.agent ?? "claude", 3121 + tasks.length, x.key, x.landed ? "done" : "progress", 3));

if (isPreview) {
  mockWindows("main");
  mockIPC((cmd, args) => {
    switch (cmd) {
      case "get_state":
        return {
          projects,
          tasks,
          plans,
          deals,
          statuses: { lead: view === "plan-answer" || view === "plan-delivered" ? "done" : view === "plan" ? "working" : plan?.phase === "running" && !plan.finding && !plan.proposal ? "idle" : "waiting", pt1: "idle", pt2: "working", pt4: "working", t1: "working", t2: "waiting", t3: "done", t4: "idle", t5: "done", t6: "idle", t7: "working", t10: "working", t11: "waiting" },
          distros: ["Ubuntu-22.04"],
          links: new URLSearchParams(location.search).get("links") ? [{ id: "l1", from: "t1", to: "t2", msgs: 2, tokens: 75 }] : [],
          handles: { t1: L("pagamento-via-pix", "pix-payment"), t2: L("corrigir-loop", "fix-login-loop"), t3: L("tipos-api", "api-types"), t4: L("pagina-precos", "pricing-page") },
          links_paused: false,
          settings: { language: new URLSearchParams(location.search).get("lang") ?? "auto", ui_font: "Inter", term_font: "JetBrains Mono", term_font_size: 13, default_agent: "claude", install_deps: true, notifications: true, auto_update: true, agent_hooks: true },
        };
      case "task_changes":
        if ((args as { taskId: string }).taskId === "t10")
          return { failed: null, files: [
            { path: "src/reports/weekly.ts", added: 64, removed: 3, kind: "changed", repo: "acme-daily-report-back" },
            { path: "src/routes/reports.ts", added: 12, removed: 0, kind: "changed", repo: "acme-daily-report-back" },
            { path: "src/pages/Reports.tsx", added: 41, removed: 9, kind: "changed", repo: "acme-daily-report-front" },
            { path: "src/components/PdfButton.tsx", added: null, removed: null, kind: "new", repo: "acme-daily-report-front" },
            { path: "sendWeeklyReport.ts", added: 27, removed: 2, kind: "changed", repo: "acme-daily-report-functions" },
            { path: "docs/migrations/to-deploy/202612171200.add_weekly_report_view.sql", added: null, removed: null, kind: "new", repo: "acme-daily-report-functions" },
          ] };
        return { failed: null, files: [
          { path: "src/api/payments.ts", added: 48, removed: 6, kind: "changed" },
          { path: "src/checkout/PaymentStep.tsx", added: 73, removed: 12, kind: "changed" },
          { path: "src/checkout/PixQrCode.tsx", added: null, removed: null, kind: "new" },
        ] };
      case "list_branches":
        return ["main", L("feat/novo-checkout", "feat/new-checkout"), "fix/login-timeout"];
      case "link_log":
        return [
          { dir: "to", text: `[from @${L("pagamento-via-pix", "pix-payment")} via Raya; your final reply goes back to them] ${L("Corrija o loop de login quando o token expira.", "Fix the login loop when the token expires.")}`, tokens: 40, at: 0 },
          { dir: "from", text: `@${L("corrigir-loop", "fix-login-loop")} finished (1m 12s):\n${L("O refresh do token agora roda uma vez só. 3 testes passando.", "The token refresh now runs only once. 3 tests passing.")}`, tokens: 35, at: 0 },
        ];
      case "link_create":
        return { links: [{ id: "l1", from: "t1", to: "t2", msgs: 0, tokens: 0 }], handles: { t1: L("pagamento-via-pix", "pix-payment"), t2: L("corrigir-loop", "fix-login-loop") } };
      case "memory_mb":
        return 125; // what the real app showed with four tasks open
      case "available_agents": {
        const missing = new URLSearchParams(location.search).get("missing");
        return ["claude", "codex", "antigravity", "opencode", "copilot"].filter((a) => a !== missing);
      }
      case "claude_usage": {
        const now = Math.floor(Date.now() / 1000);
        return { session: { used: 23, resets_at: now + 2 * 3600 }, week: { used: 84, resets_at: now + 3 * 86400 }, updated: now - 120 };
      }
      // Plans: enough for every screen to be tried. The agent's side does not answer.
      case "plan_create": {
        const a = args as { projectId: string; ask: string; skill: "rasante" | "mergulho" };
        const made = { ...task("lead2", a.projectId, a.ask, "claude", 3130, "", "progress", 0), in_project: a.skill === "mergulho" };
        tasks.push(made);
        plans.push({ ...samplePlan("plan", L)!, id: "plan2", lead: made.id, title: a.ask, ask: a.ask, skill: a.skill, questions: [], known: [], assumed: [], open: [], context: [] });
        return { plans, tasks: [made], gone: [], start: [] };
      }
      case "paste_image":
        return `/home/dev/.raya/context/image-${Date.now()}.png`;
      case "plan_note_add":
      case "plan_note_send":
      case "plan_note_remove": {
        const a = args as { planId: string; text: string; files: string[]; id: string; send: boolean };
        const p = plans.find((x) => x.id === a.planId)!;
        if (cmd === "plan_note_add") p.context = [...p.context, { id: `n${Date.now()}`, text: a.text, files: a.files, private: !a.send }];
        else if (cmd === "plan_note_send") p.context = p.context.map((n) => (n.id === a.id ? { ...n, private: false } : n));
        else p.context = p.context.filter((n) => n.id !== a.id);
        return { plans: structuredClone(plans), tasks: [], gone: [], start: [] };
      }
      case "plan_attach": {
        const a = args as { taskId: string; ask: string; skill: "rasante" | "mergulho" };
        const lead = tasks.find((x) => x.id === a.taskId)!;
        plans.push({ ...samplePlan("plan", L)!, id: "plan3", lead: lead.id, title: lead.title, ask: a.ask, skill: a.skill, questions: [], known: [], assumed: [], open: [], context: [] });
        return { plans, tasks: [], gone: [], start: [] };
      }
      case "plan_say": {
        const a = args as { planId: string; text: string };
        const p = plans.find((x) => x.id === a.planId)!;
        p.talk = [...p.talk, { user: true, text: a.text }];
        return { plans: structuredClone(plans), tasks: [], gone: [], start: [] };
      }
      case "plan_answer": {
        const a = args as { planId: string; answers: Record<string, string> };
        const p = plans.find((x) => x.id === a.planId)!;
        p.questions = p.questions.map((q) => ({ ...q, answer: q.answer ?? a.answers[q.id] ?? null }));
        return { plans, tasks: [], gone: [], start: [] };
      }
      case "plan_start": {
        const a = args as { planId: string; tasks: typeof plans[0]["tasks"] };
        const p = plans.find((x) => x.id === a.planId)!;
        p.phase = "running";
        p.tasks = a.tasks.map((x, i) => ({ ...x, task_id: `s${i}` }));
        const cards = p.tasks.map((x) => draft(x.task_id!, x.title, x.agent ?? "claude", 0));
        tasks.push(...cards);
        return { plans, tasks: cards, gone: [], start: p.tasks.filter((x) => !x.after.length).map((x) => x.task_id) };
      }
      case "plan_answer_finding": {
        const p = plans.find((x) => x.id === (args as { planId: string }).planId)!;
        p.finding = { ...p.finding!, question: { ...p.finding!.question, answer: (args as { answer: string }).answer } };
        return { plans, tasks: [], gone: [], start: [] };
      }
      case "plan_change": {
        const a = args as { planId: string; apply: boolean };
        const p = plans.find((x) => x.id === a.planId)!;
        const gone = a.apply ? p.tasks.filter((x) => !p.proposal!.some((n) => n.key === x.key)).map((x) => x.task_id) : [];
        if (a.apply) p.tasks = p.proposal!;
        p.proposal = p.finding = null;
        return { plans, tasks: [], gone, start: [] };
      }
      case "deal_send":
      case "deal_retire":
      case "deal_judge": {
        const a = args as { id: string; retired: boolean; ok: boolean };
        const next = (d: (typeof deals.list)[0]) => (cmd === "deal_send" ? { state: "sent" as const, sent: d.helper } : cmd === "deal_judge" ? { state: a.ok ? ("seen" as const) : ("broken" as const) } : { state: a.retired ? ("retired" as const) : ("holds" as const) });
        return (deals = { ...deals, list: deals.list.map((d) => (d.id === a.id ? { ...d, ...next(d) } : d)) });
      }
      case "deal_image": {
        const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120"><rect width="320" height="120" fill="#fff"/><rect x="20" y="26" width="280" height="36" rx="6" fill="none" stroke="#cfd4dc"/><text x="32" y="49" font-family="sans-serif" font-size="14">NATAL10</text><text x="20" y="84" font-family="sans-serif" font-size="13" fill="#a3261c">${L("Cupom vencido", "Expired coupon")}</text></svg>`;
        const canvas = new OffscreenCanvas(320, 120);
        const img = new Image();
        img.src = `data:image/svg+xml,${encodeURIComponent(svg)}`;
        return img.decode().then(async () => (canvas.getContext("2d")!.drawImage(img, 0, 0), (await canvas.convertToBlob()).arrayBuffer()));
      }
      case "method_get":
        return { text: L("# Rasante\n\nLeia o código antes de perguntar.\n", "# Rasante\n\nRead the code before asking.\n"), mine: false };
      case "user_skills":
        return [{ name: "revisar-pr", description: L("Revisa um pull request antes de pedir a alguém.", "Reviews a pull request before asking someone.") }];
      case "port_open":
        return false;
      case "current_branch":
        return "main";
      case "base_status":
        return { behind: { t1: 2, t7: 1, t10: 3 }, ready: [], told: [] };
      case "agent_install_command":
        // The same commands the app uses on WSL/Linux.
        return {
          claude: "curl -fsSL https://claude.ai/install.sh | bash",
          codex: "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
          gemini: "npm install -g @google/gemini-cli",
          opencode: "curl -fsSL https://opencode.ai/v2/install | bash",
          copilot: "curl -fsSL https://gh.io/copilot-install | bash",
          antigravity: "curl -fsSL https://antigravity.google/cli/install.sh | bash",
        }[(args as { agent: string }).agent] ?? null;
      case "task_move": {
        const tk = tasks.find((x) => x.id === (args as { taskId: string }).taskId)!;
        return { ...tk, column: (args as { columnId: string }).columnId, column_since: minsAgo(0), pinned: true };
      }
      case "task_start": {
        const tk = tasks.find((x) => x.id === (args as { taskId: string }).taskId)!;
        return { ...tk, draft: null, started: true, branch: "raya/" + tk.title.toLowerCase().replace(/[^a-z0-9]+/g, "-"), column: "progress", column_since: minsAgo(0) };
      }
      // Enough of create and delete for the flows to be tried in the browser.
      case "create_task": {
        const i = (args as { input: { project_id: string; prompt: string; agent: string; in_project?: boolean } }).input;
        const title = i.prompt.trim() || L("tarefa", "task");
        const made = task(`n${Date.now().toString(36)}`, i.project_id, title, i.agent, 3190, title.toLowerCase().replace(/[^a-z0-9]+/g, "-"), "progress", 0);
        return { ...made, in_project: !!i.in_project };
      }
      // A question (delete this task?) is answered yes: the plugin compares with the button's label.
      case "plugin:dialog|message": {
        const b = (args as { buttons?: { OkCancelCustom?: [string, string]; OkCustom?: string } | string }).buttons;
        return typeof b === "object" ? (b.OkCancelCustom?.[0] ?? b.OkCustom ?? "Ok") : "Yes";
      }
      // Voice: the model counts as downloaded; the audio received is kept for the tests.
      case "voice_state":
        return new URLSearchParams(location.search).has("novoice") ? { model: null, size_mb: 0, cpu_ok: true } : { model: "balanced", size_mb: 190, cpu_ok: true };
      // `?dlfail`: a network that lets nothing through.
      case "voice_download":
        if (new URLSearchParams(location.search).has("dlfail")) throw "VOICE_NETWORK";
        return null;
      case "voice_transcribe": {
        const bytes = args as unknown as Uint8Array;
        (window as unknown as { __voiceBytes?: number }).__voiceBytes = bytes.byteLength;
        return L("Cria um endpoint de webhook no backend e depois abre um pull request.", "Add a webhook endpoint to the backend, then open a pull request.");
      }
      // Notes: files kept in memory, two already in the folder.
      case "md_create": {
        const base = (args as { base: string }).base;
        let name = `${base}.md`;
        for (let n = 2; notes.has(name); n++) name = `${base}-${n}.md`;
        notes.set(name, "");
        return { name, path: `/home/dev/shop-web/${name}` };
      }
      case "md_list":
        return [...notes.keys()].sort().map((name) => ({ name, path: `/home/dev/shop-web/${name}` }));
      case "md_read":
        return { text: notes.get((args as { name: string }).name) ?? "", stamp: "1" };
      case "md_write": {
        const a = args as { name: string; text: string; expected: string | null };
        // `window.__conflict`: the next save finds the file written by someone else.
        const w = window as unknown as { __conflict?: boolean };
        if (w.__conflict && a.expected !== null) throw "MD_CHANGED";
        notes.set(a.name, a.text);
        (window as unknown as { __notes?: Map<string, string> }).__notes = notes;
        return null;
      }
      case "md_rename": {
        const a = args as { from: string; to: string };
        if (notes.has(a.to)) throw "MD_EXISTS";
        notes.set(a.to, notes.get(a.from) ?? "");
        notes.delete(a.from);
        return { name: a.to, path: `/home/dev/shop-web/${a.to}` };
      }
      case "md_discard_if_empty": {
        const n = (args as { name: string }).name;
        if (notes.get(n) === "") notes.delete(n);
        return null;
      }
      case "task_rename":
        return { title: (args as { title: string }).title };
      case "board_set_columns":
      case "task_pr_status":
      case "task_update_draft":
        return null;
      default:
        return null;
    }
  });
}
