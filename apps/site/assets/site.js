/* Raya, the landing page. Every text of the page is here, in English and Portuguese;
   the HTML carries the English one for visitors without JavaScript. */
var STRINGS = {
  "en": {
    "nav.skip": "Skip to content",
    "lang.label": "Language",
    "nav.gh": "Raya’s code on GitHub",
    "cta.download": "Download for Windows",
    "cta.download.store": "Get it from Microsoft Store",
    "cta.downloadLinux": "Download for Linux",
    "cta.mac": "Coming soon to macOS",
    "dl.note": "If Windows asks you to confirm the direct installer, click “More info”, then “Run anyway”.",
    "dl.cmd": "Or in the terminal:",
    "dl.copy": "Copy",
    "dl.copied": "Copied",
    "dl.direct": "Also on the <a href=\"https://apps.microsoft.com/detail/9NC7S6DTB6CP\">Microsoft Store</a> and for <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>. macOS is coming soon.",
    "dl.direct.store": "Also as a <a href=\"/download/Raya-setup.exe\" download>direct installer</a> and for <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>. macOS is coming soon.",
    "dl.linuxMeta": "This is the .deb; there is also an <a href=\"/download/raya.x86_64.rpm\" download>.rpm</a>, an <a href=\"/download/Raya.AppImage\" download>AppImage</a> and the <a href=\"?os=windows\" data-os-pick=\"windows\">Windows version</a>. macOS is coming soon.",
    "dl.macMeta": "Already out for <a href=\"?os=windows\" data-os-pick=\"windows\">Windows</a> and <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>.",
    "ray.n0": "Pix at checkout",
    "ray.n1": "Fix the login",
    "ray.n2": "API types",
    "ray.n3": "Free shipping",
    "ray.work": "working",
    "ray.wait": "waiting for you",
    "ray.done": "done",
    "app.example": "Example project.",
    "end.p": "Raya updates itself when a new version is out.",
    "foot.privacy": "Privacy",
    "foot.by": "Made by <a href=\"https://www.linkedin.com/in/matheus-figueiredo1207\" target=\"_blank\" rel=\"noopener\">Matheus Figueiredo</a>",
    "meta.title": "Raya: run several coding agents in one light, fast app",
    "meta.description": "Raya is a light, fast and free desktop app, built in Rust, that splits what you ask for into tasks and gives each one to a coding agent. For Windows, WSL and Linux. macOS is coming soon.",
    "hero.title": "Run several coding agents in one light, fast app.",
    "hero.sub": "Say what you need. Raya splits it into tasks, gives each one to an agent and calls you when one has a question.",
    "light.title": "Built in Rust, with no Electron.",
    "light.p": "<b>Under 5 MB</b> to download on Windows, and <b>under 1%</b> of one processor core when idle.",
    "s0.t": "Lanes: every agent at a glance",
    "s0.p": "Cards move by themselves when an agent starts, asks you something or finishes. Click one and its terminal opens beside the board.",
    "s1.t": "Tabs: one terminal per task",
    "s1.p": "Every agent has a real terminal, with its changes beside it. Split the view to follow two at once.",
    "s2.t": "Canvas: everything where you want it",
    "s2.p": "Put terminals, notes and previews of your app side by side. Drag a line between two agents and one can ask the other for work.",
    "d1.t": "Just a terminal",
    "d1.p": "One click opens it in the project’s folder. No task, no agent, no questions.",
    "d2.t": "A small change",
    "d2.p": "The Rasante skill agrees with you on what changes and how to prove it. One agent does the work and tests that behavior.",
    "d3.t": "A big feature",
    "d3.p": "The Mergulho skill interviews you, writes down the decisions and splits the work between agents. Nobody starts before you say so.",
    "kit.title": "What every task gets",
    "k.own.t": "A branch and folder of its own",
    "k.own.p": "No agent touches another’s files. Your <code>.env</code> is copied over.",
    "k.port.t": "A port of its own",
    "k.port.p": "Two dev servers never fight over 3000.",
    "k.voice.t": "Your voice stays with you",
    "k.voice.p": "Speech becomes text on your computer. The audio never leaves it.",
    "k.ship.t": "From diff to pull request",
    "k.ship.p": "See what changed, open it in VS Code, merge into main or open the PR on GitHub or Azure DevOps.",
    "k.back.t": "Picks up where it stopped",
    "k.back.p": "Close Raya and open it again: each agent resumes its session.",
    "k.agents.t": "The agents you already use",
    "k.agents.p": "Claude Code, Codex, Antigravity, OpenCode and GitHub Copilot, with your own logins.",
    "k.sys.t": "Windows, WSL and Linux",
    "k.sys.p": "The same app on all of them. Projects inside WSL run at full speed, in the same window. macOS is coming soon.",
    "k.priv.t": "No account, no telemetry",
    "k.priv.p": "On its own, Raya only goes online to look for a new version.",
    "end.title": "Raya is free and open source."
  },
  "pt": {
    "nav.skip": "Pular para o conteúdo",
    "lang.label": "Idioma",
    "nav.gh": "Código da Raya no GitHub",
    "cta.download": "Baixar para Windows",
    "cta.download.store": "Baixar na Microsoft Store",
    "cta.downloadLinux": "Baixar para Linux",
    "cta.mac": "Em breve para macOS",
    "dl.note": "Se o Windows pedir confirmação no instalador direto, clique em “Mais informações” e depois em “Executar assim mesmo”.",
    "dl.cmd": "Ou pelo terminal:",
    "dl.copy": "Copiar",
    "dl.copied": "Copiado",
    "dl.direct": "Também na <a href=\"https://apps.microsoft.com/detail/9NC7S6DTB6CP\">Microsoft Store</a> e para <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>. Em breve para macOS.",
    "dl.direct.store": "Também com <a href=\"/download/Raya-setup.exe\" download>instalador direto</a> e para <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>. Em breve para macOS.",
    "dl.linuxMeta": "Este é o .deb; também tem <a href=\"/download/raya.x86_64.rpm\" download>.rpm</a>, <a href=\"/download/Raya.AppImage\" download>AppImage</a> e a <a href=\"?os=windows\" data-os-pick=\"windows\">versão para Windows</a>. Em breve para macOS.",
    "dl.macMeta": "Já disponível para <a href=\"?os=windows\" data-os-pick=\"windows\">Windows</a> e <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>.",
    "ray.n0": "Pix no checkout",
    "ray.n1": "Corrigir o login",
    "ray.n2": "Tipos da API",
    "ray.n3": "Frete grátis",
    "ray.work": "trabalhando",
    "ray.wait": "esperando você",
    "ray.done": "pronto",
    "app.example": "Projeto de exemplo.",
    "end.p": "A Raya se atualiza sozinha quando sai versão nova.",
    "foot.privacy": "Privacidade",
    "foot.by": "Feito por <a href=\"https://www.linkedin.com/in/matheus-figueiredo1207\" target=\"_blank\" rel=\"noopener\">Matheus Figueiredo</a>",
    "meta.title": "Raya: vários agentes de código em um app leve e rápido",
    "meta.description": "Raya é um app leve, rápido e grátis, feito em Rust, que divide o seu pedido em tarefas e dá cada uma para um agente de código. Para Windows, WSL e Linux. Em breve para macOS.",
    "hero.title": "Rode vários agentes de código em um app leve e rápido.",
    "hero.sub": "Diga o que precisa. A Raya divide em tarefas, dá cada uma para um agente e te chama quando algum tem uma pergunta.",
    "light.title": "Feita em Rust, sem Electron.",
    "light.p": "<b>Menos de 5 MB</b> para baixar no Windows e <b>menos de 1%</b> de um núcleo do processador com o app parado.",
    "s0.t": "Raias: todos os agentes de uma vez",
    "s0.p": "Os cards andam sozinhos quando um agente começa, te pergunta algo ou termina. Clique em um e o terminal dele abre ao lado do quadro.",
    "s1.t": "Abas: um terminal por tarefa",
    "s1.p": "Todo agente tem um terminal de verdade, com as mudanças dele ao lado. Divida a tela para acompanhar dois.",
    "s2.t": "Tela livre: tudo onde você quiser",
    "s2.p": "Ponha terminais, notas e prévias do seu app lado a lado. Puxe uma linha entre dois agentes e um pode pedir trabalho ao outro.",
    "d1.t": "Só um terminal",
    "d1.p": "Um clique abre na pasta do projeto. Sem tarefa, sem agente, sem perguntas.",
    "d2.t": "Uma mudança pequena",
    "d2.p": "A skill Rasante combina com você o que muda e como provar. Um agente só faz o trabalho e testa esse comportamento.",
    "d3.t": "Uma feature grande",
    "d3.p": "A skill Mergulho te entrevista, anota as decisões e divide o trabalho entre os agentes. Ninguém começa antes de você mandar.",
    "kit.title": "O que toda tarefa ganha",
    "k.own.t": "Branch e pasta próprias",
    "k.own.p": "Um agente não mexe nos arquivos do outro. O seu <code>.env</code> já vai junto.",
    "k.port.t": "Porta própria",
    "k.port.p": "Dois servidores de desenvolvimento não brigam pela 3000.",
    "k.voice.t": "Sua voz fica com você",
    "k.voice.p": "A fala vira texto no seu computador. O áudio nunca sai dele.",
    "k.ship.t": "Do diff ao pull request",
    "k.ship.p": "Veja o que mudou, abra no VS Code, junte na main ou abra o PR no GitHub ou no Azure DevOps.",
    "k.back.t": "Volta de onde parou",
    "k.back.p": "Feche a Raya e abra de novo: cada agente retoma a sessão dele.",
    "k.agents.t": "Os agentes que você já usa",
    "k.agents.p": "Claude Code, Codex, Antigravity, OpenCode e GitHub Copilot, com os seus próprios logins.",
    "k.sys.t": "Windows, WSL e Linux",
    "k.sys.p": "O mesmo app em todos eles. Projetos no WSL rodam na velocidade máxima, na mesma janela. Em breve, macOS.",
    "k.priv.t": "Sem conta e sem telemetria",
    "k.priv.p": "Sozinha, a Raya só vai à internet para procurar versão nova.",
    "end.title": "A Raya é grátis e de código aberto."
  }
};

/* true: the main Windows button goes to the Microsoft Store and the direct installer comes second.
   false: the other way around, for when the version in the Store is behind. */
var STORE_FIRST = false;

/* The app's three views, drawn in HTML so that they are sharp at any size, follow the language and
   cost no image download. d(en, pt) picks the text. */
var SCREENS = [
  function board(d) {
    function card(title, sub, cls) { return '<div class="a-card ' + (cls || '') + '"><b>' + title + '</b><span>' + sub + '</span></div>'; }
    function lane(name, cards) { return '<div class="a-lane"><h4>' + name + ' <span>' + cards.length + '</span></h4>' + cards.join('') + '</div>'; }
    return '<div class="a-deck"><div class="a-head"><b>shop-web</b><i class="a-btn a-btn--2">' + d('Plan', 'Planejar') + '</i><i class="a-btn">+ ' + d('New task', 'Nova tarefa') + '</i></div>' +
      '<div class="a-lanes">' +
      lane('Backlog', [card(d('Export orders to CSV', 'Exportar pedidos em CSV'), 'Codex'), card(d('Pricing page', 'Página de preços'), 'Claude Code')]) +
      lane(d('In progress', 'Em progresso'), [card(d('Coupons at checkout', 'Cupons no checkout'), 'Claude Code', 'now'), card(d('Gateway webhook', 'Webhook do gateway'), 'Codex'), card(d('API types', 'Tipos da API'), 'OpenCode')]) +
      lane(d('Waiting for you', 'Esperando você'), [card(d('Fix the login loop', 'Corrigir o loop do login'), d('Does the token last 1h or 24h?', 'O token expira em 1h ou 24h?'), 'wait')]) +
      lane('Review', [card(d('Free shipping over $50', 'Frete grátis acima de R$ 50'), 'Claude Code')]) + '</div></div>' +
      '<div class="a-drawer"><h4>' + d('Coupons at checkout', 'Cupons no checkout') + '</h4><pre>' + d('Reading ', 'Lendo ') + 'PaymentStep.tsx\n' + d('Editing ', 'Editando ') + 'PaymentStep.tsx\n  <em>+41</em> <q>-6</q>\n' + d('Running ', 'Rodando ') + 'npm test\n<span>' + d('9 tests passed', '9 testes passaram') + '</span>\n<s></s></pre></div>';
  },
  function terminals(d) {
    function pane(title, agent, lines, cls) { return '<div class="a-pane ' + (cls || '') + '"><h4>' + title + '<span>' + agent + '</span></h4><pre>' + lines.join('\n') + '\n<s></s></pre></div>'; }
    function ed(a, b) { return ' <em>+' + a + '</em> <q>-' + b + '</q>'; }
    var read = d('Reading ', 'Lendo '), edit = d('Editing ', 'Editando '), run = d('Running ', 'Rodando ');
    return '<div class="a-panes">' +
      pane(d('Refuse coupon', 'Recusar cupom'), 'Claude Code', [read + 'PaymentStep.tsx', edit + 'PaymentStep.tsx' + ed(41, 6), run + 'npm test -- coupons', '<span>' + d('9 tests passed', '9 testes passaram') + '</span>', read + 'src/api/gateway.ts', '', d('The gateway locks the amount when the charge is created. Can I create it only when the customer confirms?', 'O gateway trava o valor quando a cobrança é criada. Posso criar só quando o cliente confirmar?')], 'now') +
      pane(d('Order email', 'E-mail do pedido'), 'OpenCode', [read + 'emails/order.tsx', edit + 'emails/order.tsx' + ed(18, 2), run + 'npm test -- emails']) + '</div>';
  },
  function canvas(d) {
    function box(cls, title, body) { return '<div class="a-box ' + cls + '"><h4>' + title + '</h4>' + body + '</div>'; }
    return '<svg class="a-link" viewBox="0 0 100 100" preserveAspectRatio="none"><path d="M46 24C50 24 50 34 54 34"/></svg>' +
      box('b1', d('Coupons at checkout', 'Cupons no checkout') + '<span>Claude Code</span>', '<pre>raya ask @api\n<span>' + d('Which field has the total?', 'Qual campo tem o total?') + '</span>\n<s></s></pre>') +
      box('b2', d('API types', 'Tipos da API') + '<span>Codex</span>', '<pre>' + d('Reading ', 'Lendo ') + 'order.ts\n<em>' + d('It is order.total', 'É order.total') + '</em></pre>') +
      box('b3', d('Note', 'Nota'), '<p>' + d('Coupons apply to products only', 'Cupom vale só para os produtos') + '</p>') +
      box('b4', 'localhost:3101', '<p>Total <b>' + d('$45.00', 'R$ 45,00') + '</b></p><p class="off">' + d('Coupon', 'Cupom') + ' <b>' + d('-$5.00', '-R$ 5,00') + '</b></p>');
  }
];
var VIEWS = ['lanes', 'tabs', 'canvas'];

/* The window around a screen: the same top bar on all of them, and the sidebar except in Lanes. */
function appWindow(i, lang) {
  function d(en, pt) { return lang === 'pt' ? pt : en; }
  function item(t, cls) { return '<p class="' + (cls || '') + '">' + t + '</p>'; }
  function mode(id, name) { return '<i class="' + (VIEWS[i] === id ? 'on ' + id : '') + '">' + name + '</i>'; }
  return '<div class="a-bar"><svg class="ray" viewBox="0 0 64 64"><use href="#ray"/></svg><div class="a-modes">' + mode('tabs', d('Tabs', 'Abas')) + mode('lanes', d('Lanes', 'Raias')) + mode('canvas', d('Canvas', 'Tela livre')) + '</div>' +
    (i ? '<p>shop-web <span>/</span> <b>' + d('Coupons at checkout', 'Cupons no checkout') + '</b></p>' : '') + '</div>' +
    (VIEWS[i] === 'lanes' ? '' : '<div class="a-side"><h4>shop-web</h4>' + item(d('Coupons at checkout', 'Cupons no checkout'), 'on') + item(d('Fix the login loop', 'Corrigir o loop do login'), 'wait') + item(d('Gateway webhook', 'Webhook do gateway')) +
    '<h4>docs-site</h4>' + item(d('Install guide', 'Guia de instalação')) + item('Terminal') + '<h4>mobile-api</h4>' + item(d('Rate limit', 'Limite de requisições')) + '</div>') +
    '<div class="a-main a-' + SCREENS[i].name + (VIEWS[i] === 'lanes' ? ' a-wide' : '') + '">' + SCREENS[i](d) + '</div>';
}

(function () {
  var KEY = 'raya-lang';
  var root = document.documentElement;
  var all = function (s, el) { return Array.prototype.slice.call((el || document).querySelectorAll(s)); };
  var lang = 'en';
  var os = 'windows';
  var view = 0;

  function param(name, allowed) {
    var v = new URLSearchParams(location.search).get(name);
    return allowed.indexOf(v) >= 0 ? v : null;
  }

  function pickLang() {
    var saved = null;
    try { saved = localStorage.getItem(KEY); } catch (e) {}
    var langs = navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || 'en'];
    return param('lang', ['en', 'pt']) || (saved === 'en' || saved === 'pt' ? saved : null) ||
      (langs.some(function (l) { return /^pt\b/i.test(l); }) ? 'pt' : 'en');
  }

  /* Linux visitors get the Linux download, Mac ones the "coming soon" notice; everyone else,
     phones included, the Windows download. An iPad says it is a Mac, but a Mac has no touch screen. */
  function pickOs() {
    var p = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || '';
    var ua = navigator.userAgent || '';
    if (/mac/i.test(p) && !(navigator.maxTouchPoints > 1)) p = 'macos';
    return param('os', ['linux', 'windows', 'macos']) || (p === 'macos' ? p : null) ||
      (!/android|cros/i.test(ua) && (/linux/i.test(p) || /linux|x11/i.test(ua)) ? 'linux' : 'windows');
  }

  function text(key) {
    var d = STRINGS[lang];
    return STORE_FIRST && d[key + '.store'] != null ? d[key + '.store'] : d[key];
  }

  function apply() {
    root.lang = lang === 'pt' ? 'pt-BR' : 'en';
    root.setAttribute('data-os', os);
    all('[data-i18n]').forEach(function (el) {
      var v = text(el.getAttribute('data-i18n'));
      if (v == null) return;
      if (el.tagName === 'TITLE') document.title = v;
      else el.innerHTML = v;
    });
    all('[data-i18n-aria]').forEach(function (el) { el.setAttribute('aria-label', text(el.getAttribute('data-i18n-aria'))); });
    all('[data-i18n-content]').forEach(function (el) { el.setAttribute('content', text(el.getAttribute('data-i18n-content'))); });
    all('[data-lang]').forEach(function (b) { b.setAttribute('aria-pressed', String(b.getAttribute('data-lang') === lang)); });
    screen(0);
  }

  /* Draws the current screen. Going forward moves closer; going back moves away. */
  function screen(dir) {
    var win = document.querySelector('.win');
    win.innerHTML = appWindow(view, lang);
    win.setAttribute('aria-label', text('s' + view + '.t'));
    if (dir) win.querySelector('.a-main').classList.add(dir > 0 ? 'closer' : 'away');
  }

  /* The step in the middle of the reading area decides the screen, and the ray swims to it. */
  function tour() {
    var steps = all('.step');
    var guide = document.querySelector('.guide');
    var narrow = matchMedia('(max-width: 900px)');
    var seen;
    function go(i) {
      guide.style.transform = 'translateY(' + steps[i].querySelector('h2').offsetTop + 'px)';
      if (i === view) return;
      var dir = i - view;
      view = i;
      screen(dir);
    }
    function watch() {
      if (seen) seen.disconnect();
      // On a phone the window covers the top half of the screen.
      seen = new IntersectionObserver(function (entries) {
        entries.forEach(function (e) { if (e.isIntersecting) go(steps.indexOf(e.target)); });
      }, { rootMargin: narrow.matches ? '-74% 0px -25% 0px' : '-50% 0px -49% 0px' });
      steps.forEach(function (s) { seen.observe(s); });
      go(view);
    }
    if (!('IntersectionObserver' in window)) return;
    watch();
    if (narrow.addEventListener) narrow.addEventListener('change', watch);
    window.addEventListener('resize', function () { go(view); });
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(function () { go(view); });
    // The water only moves while it is on the screen.
    var hero = document.querySelector('.hero');
    new IntersectionObserver(function (e) { hero.classList.toggle('still', !e[e.length - 1].isIntersecting); }).observe(hero);
  }

  function init() {
    lang = pickLang();
    os = pickOs();
    if (STORE_FIRST) all('[data-store-href]').forEach(function (a) { a.href = a.getAttribute('data-store-href'); a.removeAttribute('download'); });
    apply();
    tour();
    document.addEventListener('click', function (e) {
      var pick = e.target.closest('[data-os-pick]');
      if (pick) {
        // The download block changes where it is: no jump, no reload.
        e.preventDefault();
        var block = pick.closest('.get');
        os = pick.getAttribute('data-os-pick');
        apply();
        block.querySelector('.dl--' + (os === 'linux' ? 'linux' : 'win') + ' .btn').focus({ preventScroll: true });
        return;
      }
      // What Windows may ask about the installer matters once it is downloading.
      if (e.target.closest('a[href="/download/Raya-setup.exe"]')) all('.intro .note').forEach(function (n) { n.hidden = false; });
    });
    all('.cmd__copy').forEach(function (b) {
      b.addEventListener('click', function () {
        if (!navigator.clipboard) return;
        navigator.clipboard.writeText(b.getAttribute('data-copy')).then(function () {
          b.textContent = text('dl.copied');
          setTimeout(function () { b.textContent = text('dl.copy'); }, 1600);
        }, function () {});
      });
    });
    all('[data-lang]').forEach(function (b) {
      b.addEventListener('click', function () {
        lang = b.getAttribute('data-lang');
        try { localStorage.setItem(KEY, lang); } catch (e) {}
        apply();
      });
    });
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
