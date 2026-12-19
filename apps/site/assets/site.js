/* Raya — site. Todos os textos da página ficam aqui (en / pt).
   O HTML traz o inglês como fallback sem JavaScript; este dicionário é a fonte. */
var STRINGS = {
  "en": {
    "meta.title": "Raya: run coding agents in parallel on Windows and WSL",
    "nav.skip": "Skip to content",
    "nav.how": "How it works",
    "nav.features": "Features",
    "cta.follow": "Follow the project",
    "hero.title": "Run coding agents in parallel on Windows and WSL.",
    "hero.sub": "Each task gets its own git worktree, branch and terminal. Put Claude Code on three tasks, keep working on a fourth, and review every change when it’s ready.",
    "cta.soon": "Coming soon for Windows &amp; Linux",
    "cta.how": "See how it works",
    "hero.meta": "Pre-release · Written in Rust",
    "app.tabs": "Tabs",
    "app.canvas": "Canvas",
    "app.search": "Search tasks, projects or commands",
    "app.projects": "Projects",
    "app.t1": "Claude Code · editing 3 files",
    "app.waiting": "waiting for you",
    "app.t2": "Claude Code · asked for permission",
    "app.t3": "Claude Code · done",
    "app.newtask": "New task",
    "app.port": "port",
    "app.prompt": "&gt; Handle the payment gateway webhook and show the order status on the confirmation page.",
    "app.read": "Reading",
    "app.edit": "Editing",
    "app.run": "Running",
    "app.tests": "14 tests passed",
    "app.create": "Creating",
    "app.input": "Message the agent for this task…",
    "app.enter": "Enter sends · Shift Enter new line",
    "app.changes": "Changes · 3 files",
    "app.new": "new",
    "app.diff": "View diff",
    "app.vscode": "Open in VS Code",
    "app.merge": "Merge into main",
    "app.pr": "Open PR",
    "app.env": "Task environment",
    "app.devserver": "Dev server",
    "app.envcopy": "copied from main",
    "app.db": "Database",
    "app.disk": "Disk",
    "app.diskv": "Linux (fast)",
    "app.wtitle": "login-loop is waiting for you",
    "app.wbody": "Claude wants to run <code>npm run db:migrate</code>.",
    "app.wopen": "Open task",
    "app.wlater": "Later",
    "cv.l1": "reviews when done",
    "cv.l2": "port 3101",
    "cv.l3": "context",
    "st.work": "working",
    "cv.input": "Message the agent…",
    "cv.rev": "reviewer",
    "cv.hold": "on hold",
    "cv.rev1": "Role: review the checkout-webhook diff",
    "cv.rev2": "Starts when the linked task is done.",
    "cv.rev3": "Checklist: tests · webhook security · copy",
    "cv.preview": "Preview",
    "cv.order": "Order #1042",
    "cv.paid": "Payment confirmed",
    "cv.track": "Track order",
    "cv.plan": "Plan: payment webhook",
    "cv.p1": "Webhook route",
    "cv.p2": "Payment tests",
    "cv.p3": "Order status page",
    "cv.p4": "Payment approved message",
    "st.done": "done",
    "cv.files7": "7 files",
    "cv.clickdiff": "Click to review the diff",
    "cv.addnote": "+ Note",
    "cv.addprev": "+ Preview",
    "cv.connect": "Connect",
    "cv.arrange": "Arrange in tabs",
    "app.s1": "WSL Ubuntu-24.04 connected",
    "app.s2": "2 agents running",
    "app.s3": "1 waiting for you",
    "app.s4": "Raya using 68 MB",
    "hero.caption": "Design preview of the main window switching between Tabs and Canvas. Raya is in development; the projects and numbers on screen are examples.",
    "problem.title": "There are good tools for this on a Mac. On Windows, you make do.",
    "problem.p1": "Orca, Conductor and Maestri made it normal to run several agents side by side on macOS. On Windows and WSL, what exists is slow or arrives later as an afterthought.",
    "problem.p2": "In practice that means four terminal windows, worktrees made by hand, two dev servers fighting over port 3000 and a repo under <code>/mnt/c</code> that takes forever to install.",
    "problem.p3": "Raya is built for that side first.",
    "how.title": "From task to merge in four steps",
    "how.s1t": "Create a task",
    "how.s1p": "Name it and pick the project. Raya creates a git worktree and a branch just for it.",
    "how.s2t": "It gets its own environment",
    "how.s2p": "A port for the dev server, a copy of your <code>.env</code> and, if you want, a database of its own.",
    "how.s3t": "The agent works",
    "how.s3p": "Claude Code runs in an interactive terminal inside the worktree. Type to it when you need to, or move on to the next task.",
    "how.s4t": "You review and merge",
    "how.s4p": "Read the diff, open it in VS Code, then merge into main or open a pull request.",
    "how.files": "3 files",
    "feat.title": "Everything a task needs, in one window",
    "feat.canvas.t": "Use tabs to focus, or a canvas to spread out",
    "feat.canvas.p": "Two views over the same work. Tabs keep one agent in front of you. Canvas lets you lay out terminals, notes and a live preview freely, the way you’d spread papers on a desk.",
    "feat.canvas.note": "Note",
    "feat.canvas.notep": "Check the webhook retry before merging",
    "feat.status.t": "You hear about it when an agent stops",
    "feat.status.p": "Every task shows whether it’s working, waiting for you or done. When an agent needs an answer, Windows tells you, even with Raya in the background.",
    "st.wait": "waiting for you",
    "feat.env.t": "Tasks don’t step on each other",
    "feat.env.p": "Each task has its own worktree and branch, its own port for the dev server and its own copy of <code>.env</code>. Need separate data too? Give it a database of its own.",
    "feat.env.branch": "Branch",
    "feat.changes.t": "Review before anything touches main",
    "feat.changes.p": "The changes panel lists what the agent touched. See the diff, open the worktree in VS Code, merge, or open a pull request.",
    "feat.term.t": "Real terminals",
    "feat.term.p": "The agent runs in an interactive terminal you can type into. Open a plain shell next to it whenever you need one.",
    "feat.agents.t": "Claude Code first, Codex next",
    "feat.agents.p": "Raya starts with Claude Code. Codex support is the next agent on the list.",
    "feat.list.t": "Every project in one list",
    "feat.list.p": "Projects and their tasks sit in the sidebar with a status dot each, so you can tell at a glance who’s waiting on you.",
    "wsl.title": "On WSL, Raya works inside Linux",
    "wsl.p1": "When a project lives in WSL, Raya runs the agent inside Linux and keeps its worktrees on the Linux disk. Installs, builds and tests stay on the fast side.",
    "wsl.p2": "Going through <code>/mnt/c</code> means every file read crosses from Linux to Windows, which is why big installs there crawl. Raya keeps the work off that path. Native Windows projects work too.",
    "wsl.linux": "Linux disk · where Raya puts worktrees",
    "wsl.mnt": "Windows disk seen from WSL · slow for this",
    "light.title": "Light enough to leave open all day",
    "light.p1": "Raya is written in Rust with Tauri. It draws its interface with the WebView that already ships with Windows, instead of carrying its own copy of Chromium the way Electron apps do.",
    "light.p2": "Our target is under 100 MB of RAM while idle. We haven’t measured it on a release build yet, and we’ll publish the numbers when we do.",
    "light.core": "Core",
    "light.ui": "Interface",
    "light.uiv": "Tauri + system WebView",
    "light.mem": "Memory target",
    "light.memv": "under 100 MB idle (goal)",
    "light.plat": "Platforms",
    "light.platv": "Windows and WSL first · Linux next · Mac later",
    "end.title": "Coming soon for Windows and Linux",
    "end.p": "Raya is in development. Follow the project to hear when the first build is out.",
    "foot.tag": "Parallel coding agents for Windows and WSL. Pre-release.",
    "meta.description": "Raya is a light desktop app for running several coding agents at once on Windows and WSL. Each task gets its own git worktree, branch and terminal. Pre-release.",
    "nav.label": "Main",
    "lang.label": "Language",
    "app.modeLabel": "View mode",
    "feat.env.aria": "Example task environment",
    "wsl.aria": "Where worktrees live"
  },
  "pt": {
    "meta.title": "Raya: agentes de código em paralelo no Windows e no WSL",
    "meta.description": "Raya é um app de desktop leve para rodar vários agentes de código ao mesmo tempo no Windows e no WSL. Cada tarefa ganha sua própria worktree, branch e terminal. Em desenvolvimento.",
    "nav.skip": "Pular para o conteúdo",
    "nav.label": "Principal",
    "nav.how": "Como funciona",
    "nav.features": "Recursos",
    "lang.label": "Idioma",
    "cta.follow": "Acompanhar o projeto",
    "cta.soon": "Em breve para Windows e Linux",
    "cta.how": "Ver como funciona",
    "hero.title": "Rode vários agentes de código ao mesmo tempo no Windows e no WSL.",
    "hero.sub": "Cada tarefa ganha sua própria worktree, branch e terminal. Você põe o Claude Code em três frentes, segue mexendo numa quarta e revisa cada mudança quando ela fica pronta.",
    "hero.meta": "Em desenvolvimento · Feito em Rust",
    "hero.caption": "Prévia do design da janela principal, trocando entre Abas e Tela livre. O Raya ainda está em desenvolvimento; os projetos e números na tela são exemplos.",
    "app.tabs": "Abas",
    "app.canvas": "Tela livre",
    "app.search": "Buscar tarefa, projeto ou comando",
    "app.projects": "Projetos",
    "app.t1": "Claude Code · editando 3 arquivos",
    "app.waiting": "esperando você",
    "app.t2": "Claude Code · pediu permissão",
    "app.t3": "Claude Code · pronto",
    "app.newtask": "Nova tarefa",
    "app.port": "porta",
    "app.prompt": "&gt; Tratar o webhook do gateway de pagamento e mostrar o status do pedido na página de confirmação.",
    "app.read": "Lendo",
    "app.edit": "Editando",
    "app.run": "Rodando",
    "app.tests": "14 testes passaram",
    "app.create": "Criando",
    "app.input": "Escreva para o agente desta tarefa…",
    "app.enter": "Enter envia · Shift Enter quebra linha",
    "app.changes": "Mudanças · 3 arquivos",
    "app.new": "novo",
    "app.diff": "Ver diff",
    "app.vscode": "Abrir no VS Code",
    "app.merge": "Juntar na main",
    "app.pr": "Abrir PR",
    "app.env": "Ambiente da tarefa",
    "app.devserver": "Servidor dev",
    "app.envcopy": "copiado da main",
    "app.db": "Banco",
    "app.disk": "Disco",
    "app.diskv": "Linux (rápido)",
    "app.wtitle": "login-loop está esperando você",
    "app.wbody": "O Claude quer rodar <code>npm run db:migrate</code>.",
    "app.wopen": "Abrir tarefa",
    "app.wlater": "Depois",
    "app.s1": "WSL Ubuntu-24.04 conectado",
    "app.s2": "2 agentes rodando",
    "app.s3": "1 esperando você",
    "app.s4": "Raya usando 68 MB",
    "problem.title": "No Mac já tem ferramenta boa pra isso. No Windows, a gente se vira.",
    "problem.p1": "Orca, Conductor e Maestri deixaram normal rodar vários agentes lado a lado no macOS. No Windows e no WSL, o que existe é lento ou chega depois, adaptado às pressas.",
    "problem.p2": "Na prática, são quatro janelas de terminal abertas, worktree criada na mão, dois servidores dev brigando pela porta 3000 e um repositório em <code>/mnt/c</code> que leva uma eternidade pra instalar.",
    "problem.p3": "O Raya foi pensado primeiro pra esse lado.",
    "how.title": "Da tarefa ao merge em quatro passos",
    "how.s1t": "Crie uma tarefa",
    "how.s1p": "Dê um nome e escolha o projeto. O Raya cria uma worktree e uma branch só pra ela.",
    "how.s2t": "Ela ganha um ambiente próprio",
    "how.s2p": "Uma porta para o servidor dev, uma cópia do seu <code>.env</code> e, se você quiser, um banco de dados separado.",
    "how.s3t": "O agente trabalha",
    "how.s3p": "O Claude Code roda num terminal interativo dentro da worktree. Fale com ele quando precisar ou passe para a próxima tarefa.",
    "how.s4t": "Você revisa e junta",
    "how.s4p": "Leia o diff, abra no VS Code e depois junte na main ou abra um pull request.",
    "how.files": "3 arquivos",
    "st.work": "trabalhando",
    "st.wait": "esperando você",
    "st.done": "pronto",
    "feat.title": "Tudo o que uma tarefa precisa, numa janela só",
    "feat.canvas.t": "Abas pra focar, tela livre pra espalhar tudo",
    "feat.canvas.p": "Duas formas de ver o mesmo trabalho. Nas abas, um agente de cada vez na sua frente. Na tela livre, você arruma terminais, notas e uma prévia ao vivo do jeito que quiser, como papéis espalhados na mesa.",
    "feat.canvas.note": "Nota",
    "feat.canvas.notep": "Conferir o retry do webhook antes do merge",
    "feat.status.t": "Agente parado, você fica sabendo",
    "feat.status.p": "Cada tarefa mostra se está trabalhando, esperando você ou pronta. Quando um agente precisa de resposta, o Windows avisa, mesmo com o Raya em segundo plano.",
    "feat.env.t": "Uma tarefa não pisa na outra",
    "feat.env.p": "Cada tarefa tem sua worktree e sua branch, sua porta para o servidor dev e sua cópia do <code>.env</code>. Precisa de dados separados também? Dá pra criar um banco só pra ela.",
    "feat.env.aria": "Exemplo de ambiente de uma tarefa",
    "feat.env.branch": "Branch",
    "feat.changes.t": "Revise antes de qualquer coisa chegar na main",
    "feat.changes.p": "O painel de mudanças lista o que o agente mexeu. Dá pra ver o diff, abrir a worktree no VS Code, juntar na main ou abrir um pull request.",
    "feat.term.t": "Terminais de verdade",
    "feat.term.p": "O agente roda num terminal interativo em que você pode digitar. E quando precisar, abre um shell comum do lado.",
    "feat.agents.t": "Claude Code primeiro, Codex em seguida",
    "feat.agents.p": "O Raya começa com o Claude Code. O Codex é o próximo agente da fila.",
    "feat.list.t": "Todos os projetos numa lista",
    "feat.list.p": "Projetos e tarefas ficam na barra lateral, cada um com seu indicador de status. Bate o olho e já vê quem está esperando você.",
    "wsl.title": "No WSL, o Raya trabalha dentro do Linux",
    "wsl.p1": "Quando o projeto está no WSL, o Raya roda o agente dentro do Linux e guarda as worktrees no disco do Linux. Instalação, build e testes ficam do lado rápido.",
    "wsl.p2": "Passar por <code>/mnt/c</code> faz cada leitura de arquivo atravessar do Linux para o Windows, e é por isso que instalação grande ali se arrasta. O Raya mantém o trabalho fora desse caminho. Projetos nativos do Windows também funcionam.",
    "wsl.aria": "Onde ficam as worktrees",
    "wsl.linux": "Disco do Linux · onde o Raya põe as worktrees",
    "wsl.mnt": "Disco do Windows visto pelo WSL · lento pra isso",
    "light.title": "Leve pra deixar aberto o dia inteiro",
    "light.p1": "O Raya é feito em Rust com Tauri. A interface usa o WebView que já vem no Windows, em vez de carregar uma cópia própria do Chromium como fazem os apps em Electron.",
    "light.p2": "A meta é ficar abaixo de 100 MB de RAM parado. Ainda não medimos isso numa versão de lançamento; quando medirmos, os números vão estar aqui.",
    "light.core": "Núcleo",
    "light.ui": "Interface",
    "light.uiv": "Tauri + WebView do sistema",
    "light.mem": "Meta de memória",
    "light.memv": "abaixo de 100 MB parado (meta)",
    "light.plat": "Plataformas",
    "light.platv": "Windows e WSL primeiro · Linux em seguida · Mac depois",
    "foot.tag": "Agentes de código em paralelo para Windows e WSL. Em desenvolvimento.",
    "app.modeLabel": "Modo de visualização",
    "end.title": "Em breve para Windows e Linux",
    "end.p": "O Raya está em desenvolvimento. Acompanhe o projeto pra saber quando sair a primeira versão.",
    "cv.l1": "revisa quando terminar",
    "cv.l2": "porta 3101",
    "cv.l3": "contexto",
    "cv.input": "Escreva para o agente…",
    "cv.rev": "revisor",
    "cv.hold": "aguardando",
    "cv.rev1": "Papel: revisar o diff de checkout-webhook",
    "cv.rev2": "Começa quando a tarefa ligada terminar.",
    "cv.rev3": "Checklist: testes · segurança do webhook · textos",
    "cv.preview": "Prévia",
    "cv.order": "Pedido #1042",
    "cv.paid": "Pagamento confirmado",
    "cv.track": "Acompanhar pedido",
    "cv.plan": "Plano: webhook de pagamento",
    "cv.p1": "Rota do webhook",
    "cv.p2": "Testes de pagamento",
    "cv.p3": "Página de status do pedido",
    "cv.p4": "Mensagem de pagamento aprovado",
    "cv.files7": "7 arquivos",
    "cv.clickdiff": "Clique para revisar o diff",
    "cv.addnote": "+ Nota",
    "cv.addprev": "+ Prévia",
    "cv.connect": "Ligar",
    "cv.arrange": "Organizar em abas"
  }
};

/* ------------------------------------------------------------------ */
/* Idioma: ?lang=pt|en > escolha salva > idioma do navegador (pt* → pt) */
(function () {
  var KEY = 'raya-lang';
  var SUPPORTED = { en: 1, pt: 1 };

  function pick() {
    try {
      var q = new URLSearchParams(location.search).get('lang');
      if (q && SUPPORTED[q]) return q;
    } catch (e) {}
    try {
      var saved = localStorage.getItem(KEY);
      if (saved && SUPPORTED[saved]) return saved;
    } catch (e) {}
    var langs = navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || 'en'];
    for (var i = 0; i < langs.length; i++) {
      if (/^pt\b/i.test(langs[i])) return 'pt';
    }
    return 'en';
  }

  function apply(lang) {
    var dict = STRINGS[lang] || STRINGS.en;
    document.documentElement.lang = lang === 'pt' ? 'pt-BR' : 'en';
    document.querySelectorAll('[data-i18n]').forEach(function (el) {
      var v = dict[el.getAttribute('data-i18n')];
      if (v == null) return;
      if (el.tagName === 'TITLE') document.title = v.replace(/&amp;/g, '&');
      else el.innerHTML = v;
    });
    document.querySelectorAll('[data-i18n-aria]').forEach(function (el) {
      var v = dict[el.getAttribute('data-i18n-aria')];
      if (v != null) el.setAttribute('aria-label', v);
    });
    document.querySelectorAll('[data-i18n-content]').forEach(function (el) {
      var v = dict[el.getAttribute('data-i18n-content')];
      if (v != null) el.setAttribute('content', v);
    });
    document.querySelectorAll('[data-lang]').forEach(function (b) {
      b.setAttribute('aria-pressed', b.getAttribute('data-lang') === lang ? 'true' : 'false');
    });
  }

  function init() {
    apply(pick());
    document.querySelectorAll('[data-lang]').forEach(function (b) {
      b.addEventListener('click', function () {
        var lang = b.getAttribute('data-lang');
        try { localStorage.setItem(KEY, lang); } catch (e) {}
        apply(lang);
      });
    });
    var nav = document.querySelector('.nav');
    if (nav) {
      var onScroll = function () { nav.classList.toggle('nav--scrolled', window.scrollY > 8); };
      window.addEventListener('scroll', onScroll, { passive: true });
      onScroll();
    }
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();

/* ------------------------------------------------------------------ */
/* Demo da janela do hero: Abas -> Tela livre -> Abas, em loop.
   Tudo é calculado a partir de um único tempo t (ms), então a mesma
   função desenha a animação ao vivo e os quadros do GIF de prévia.   */
(function () {
  var app = document.querySelector('.app');
  if (!app) return;

  var L = 10000;                       // duração de um ciclo (ms)
  var STAGE_W = 1160, STAGE_H = 530;
  var tabsView = app.querySelector('.app__tabsview');
  var canvas = app.querySelector('.app__canvas');
  var viewport = app.querySelector('.cvs-viewport');
  var stage = app.querySelector('.stage');
  var cards = Array.prototype.slice.call(stage.querySelectorAll('.card'));
  var late = Array.prototype.slice.call(canvas.querySelectorAll('.fade-late'));
  var tabs = Array.prototype.slice.call(app.querySelectorAll('.tabs .tab'));
  var ctx = app.querySelector('.ctx');
  var segBtns = Array.prototype.slice.call(app.querySelectorAll('.seg__btn'));
  var cursor = app.querySelector('.demo-cursor');
  var ring = app.querySelector('.demo-click');
  var reduce = window.matchMedia('(prefers-reduced-motion: reduce)');

  function clamp(x) { return x < 0 ? 0 : x > 1 ? 1 : x; }
  function easeOut(x) { return 1 - Math.pow(1 - x, 4); }
  function easeInOut(x) { return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2; }
  function seg(t, a, b) { return clamp((t - a) / (b - a)); }

  var scale = 1, offX = 0, offY = 0;
  function layout() {
    var w = viewport.clientWidth, h = viewport.clientHeight;
    if (!w || !h) return;
    var fit = Math.min(w / STAGE_W, h / STAGE_H);
    scale = Math.min(1.1, Math.max(fit, Math.min(0.55, h / STAGE_H)));
    offX = Math.max(0, (w - STAGE_W * scale) / 2);
    offY = Math.max(0, (h - 56 - STAGE_H * scale) / 2);
    stage.style.transform = 'translate(' + offX + 'px,' + offY + 'px) scale(' + scale + ')';
  }

  // Ponto de partida de cada cartão: a aba (ou barra de contexto) de onde ele "sai".
  function sourceRect(card) {
    var f = card.getAttribute('data-from');
    var el = f === 'ctx' ? ctx : tabs[+f];
    if (!el) return null;
    var r = el.getBoundingClientRect(), v = viewport.getBoundingClientRect();
    if (!r.width) return null;
    return { x: (r.left - v.left - offX) / scale, y: (r.top - v.top - offY) / scale, w: r.width / scale };
  }

  var mode = 'tabs';
  function setMode(m) {
    mode = m;
    app.setAttribute('data-mode', m);
    segBtns.forEach(function (b) { b.setAttribute('aria-pressed', b.getAttribute('data-mode') === m ? 'true' : 'false'); });
  }

  // p = 0 mostra as abas, p = 1 mostra a tela livre.
  var lastP = 0;
  function setProgress(p) {
    lastP = p;
    tabsView.style.opacity = String(1 - clamp(p * 2.2));
    tabsView.style.visibility = p >= 1 ? 'hidden' : 'visible';
    canvas.style.visibility = p <= 0 ? 'hidden' : 'visible';
    canvas.style.opacity = String(clamp(p * 3));
    cards.forEach(function (c, i) {
      var k = easeOut(clamp((p - i * 0.06) / 0.72));
      var src = sourceRect(c);
      var x0 = parseFloat(c.style.left), y0 = parseFloat(c.style.top), w0 = parseFloat(c.style.width);
      if (!src) { c.style.transform = ''; c.style.opacity = String(k); return; }
      var s0 = Math.max(0.18, src.w / w0);
      var dx = (src.x - x0) * (1 - k), dy = (src.y - y0) * (1 - k), s = s0 + (1 - s0) * k;
      c.style.transform = 'translate(' + dx.toFixed(1) + 'px,' + dy.toFixed(1) + 'px) scale(' + s.toFixed(3) + ')';
      c.style.opacity = String(clamp(k * 1.8));
    });
    var lk = String(clamp((p - 0.62) / 0.38));
    late.forEach(function (el) { el.style.opacity = lk; });
  }

  function center(el) {
    var r = el.getBoundingClientRect(), a = app.getBoundingClientRect();
    return { x: r.left - a.left + r.width / 2, y: r.top - a.top + r.height / 2 };
  }
  function lerp(a, b, k) { return { x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k }; }

  function frame(t) {
    var W = app.clientWidth, H = app.clientHeight;
    var rest = { x: W * 0.62, y: H * 0.74 };
    var mid = { x: W * 0.44, y: H * 0.68 };
    var cBtn = center(segBtns[1]), tBtn = center(segBtns[0]);

    // modo e progresso da troca
    var p;
    if (t < 2800) p = 0;
    else if (t < 7850) p = seg(t, 2800, 3800);
    else p = 1 - seg(t, 7850, 8650);
    setMode(t >= 2800 && t < 7850 ? 'canvas' : 'tabs');
    setProgress(p);

    // cursor
    var pos, op = 1, press = 0;
    if (t < 1300) { pos = rest; op = seg(t, 900, 1300); }
    else if (t < 2700) pos = lerp(rest, cBtn, easeInOut(seg(t, 1300, 2700)));
    else if (t < 3000) pos = cBtn;
    else if (t < 4200) pos = lerp(cBtn, mid, easeInOut(seg(t, 3000, 4200)));
    else if (t < 6600) pos = mid;
    else if (t < 7800) pos = lerp(mid, tBtn, easeInOut(seg(t, 6600, 7800)));
    else if (t < 8100) pos = tBtn;
    else if (t < 9500) pos = lerp(tBtn, rest, easeInOut(seg(t, 8100, 9500)));
    else { pos = rest; }
    if (t >= 9200) op = 1 - seg(t, 9200, 9800);
    if (t >= 2720 && t < 2920) press = 1;
    if (t >= 7770 && t < 7970) press = 1;
    cursor.style.opacity = String(op);
    cursor.style.transform = 'translate(' + (pos.x - 3).toFixed(1) + 'px,' + (pos.y - 2).toFixed(1) + 'px) scale(' + (press ? 0.86 : 1) + ')';

    // anel do clique
    var ck = t >= 2760 && t < 3260 ? seg(t, 2760, 3260) : t >= 7810 && t < 8310 ? seg(t, 7810, 8310) : -1;
    if (ck >= 0) {
      var at = t < 5000 ? cBtn : tBtn;
      ring.style.opacity = String(0.9 * (1 - ck));
      ring.style.transform = 'translate(' + at.x.toFixed(1) + 'px,' + at.y.toFixed(1) + 'px) scale(' + (0.4 + ck * 0.9).toFixed(3) + ')';
    } else ring.style.opacity = '0';
  }

  // ---- laço ao vivo ----
  var running = false, visible = true, manual = false, elapsed = 0, last = null;
  function tick(now) {
    if (!running) { last = null; return; }
    if (last !== null) elapsed += Math.min(now - last, 100);
    last = now;
    frame(elapsed % L);
    requestAnimationFrame(tick);
  }
  function update() {
    var go = visible && !manual && !reduce.matches && !document.hidden;
    if (go && !running) { running = true; last = null; requestAnimationFrame(tick); }
    else if (!go) running = false;
  }

  // ---- clique de verdade no seletor ----
  var tween = null;
  function goTo(m) {
    manual = true; update();
    cursor.style.opacity = '0'; ring.style.opacity = '0';
    setMode(m);
    var target = m === 'canvas' ? 1 : 0;
    var from = lastP;
    if (tween) cancelAnimationFrame(tween);
    if (reduce.matches) { setProgress(target); return; }
    var t0 = null;
    function step(now) {
      if (t0 === null) t0 = now;
      var k = clamp((now - t0) / 900);
      setProgress(from + (target - from) * k);
      if (k < 1) tween = requestAnimationFrame(step);
    }
    tween = requestAnimationFrame(step);
  }
  segBtns.forEach(function (b) {
    b.addEventListener('click', function () { goTo(b.getAttribute('data-mode')); });
  });

  layout();
  setProgress(0);
  window.addEventListener('resize', function () { layout(); if (manual || reduce.matches) setProgress(mode === 'canvas' ? 1 : 0); });
  if (document.fonts && document.fonts.ready) document.fonts.ready.then(layout);

  if ('IntersectionObserver' in window) {
    new IntersectionObserver(function (entries) {
      visible = entries[0].isIntersecting; update();
    }, { threshold: 0.15 }).observe(app);
  }
  document.addEventListener('visibilitychange', update);
  if (reduce.addEventListener) reduce.addEventListener('change', update);
  update();

  // Usado só para gerar as imagens de prévia (preview/): desenha o instante t parado.
  window.rayaDemo = {
    length: L,
    seek: function (t) { manual = true; update(); layout(); frame(t); },
    show: function (m) { manual = true; update(); layout(); setMode(m); setProgress(m === 'canvas' ? 1 : 0); cursor.style.opacity = '0'; ring.style.opacity = '0'; }
  };
})();
