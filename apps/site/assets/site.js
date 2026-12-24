/* Raya, the landing page. Every text of the page is here, in English and Portuguese;
   the HTML carries the English one for visitors without JavaScript. */
var STRINGS = {
  "en": {
    "meta.title": "Raya: run several coding agents at once on Windows, WSL and Linux",
    "meta.description": "Raya is a light, free desktop app for running several coding agents at once on Windows, WSL and Linux. Each task gets its own git worktree, branch and terminal.",
    "nav.skip": "Skip to content",
    "nav.label": "Main",
    "lang.label": "Language",
    "nav.how": "How it works",
    "nav.gh": "Raya’s code on GitHub",
    "cta.download": "Download for Windows",
    "cta.download.store": "Get it from Microsoft Store",
    "cta.downloadLinux": "Download for Linux",
    "cta.mac": "Coming soon to macOS",
    "dl.note": "If Windows asks you to confirm the direct installer, click “More info”, then “Run anyway”.",
    "dl.cmd": "Or in the terminal:",
    "dl.copy": "Copy",
    "dl.copied": "Copied",
    "app.modeLabel": "App views",
    "app.lanes": "Lanes",
    "app.tabs": "Tabs",
    "app.canvas": "Canvas",
    "app.example": "Example project.",
    "st.t1": "Working",
    "st.p1": "Each agent has its own branch, terminal and port. None of them touches another’s files.",
    "st.t2": "Waiting for you",
    "st.p2": "Raya tells you, even from the background.",
    "st.t3": "Done",
    "st.p3": "Read the diff, merge, or open the PR on GitHub or Azure DevOps.",
    "why.title": "Made for people who don’t use a Mac.",
    "why.titleMac": "Windows and WSL first. The Mac is next.",
    "why.p1": "On macOS, running several agents side by side is already normal. Raya brings that to Windows and WSL, and was made for them from day one.",
    "why.p2": "Projects inside WSL run at full speed, next to the ones on Windows, in the same window.",
    "why.p3": "Works with Claude Code, Codex, Antigravity, OpenCode and GitHub Copilot. There is no account to create, and your logins stay in each program.",
    "how.title": "From task to merge.",
    "how.t1": "Create the task",
    "how.p1": "Raya opens a branch and a folder just for it, with your <code>.env</code> copied over.",
    "how.t2": "Let the agent go",
    "how.p2": "It gets a real terminal and a port of its own. Type to it, or talk: your voice becomes text on your computer.",
    "how.t3": "Start another one",
    "how.p3": "While one works, start the next. Ideas for later wait in the Backlog.",
    "how.t4": "Review and merge",
    "how.p4": "See what changed, open it in VS Code, then merge into main or open the PR.",
    "how.d1": "raya/pix-payment",
    "how.d3": "raya/fix-login",
    "how.d4": "+121 −18, 3 files",
    "light.title": "Light enough to stay open all day.",
    "light.a": "to download on Windows",
    "light.b": "of memory when idle, because the core is written in Rust",
    "light.c0": "Free",
    "light.c": "and open source: the code is <a href=\"https://github.com/matfigueiredo/raya\" target=\"_blank\" rel=\"noopener\">on GitHub</a>",
    "end.p": "Raya updates itself when a new version is out.",
    "foot.privacy": "Privacy",
    "foot.by": "Made by <a href=\"https://www.linkedin.com/in/matheus-figueiredo1207\" target=\"_blank\" rel=\"noopener\">Matheus Figueiredo</a>",
    "nav.app": "The app",
    "hero.title": "While one agent works, send out three more.",
    "hero.sub": "Raya runs Claude Code, Codex and others side by side on Windows and WSL, and calls you when one of them needs you.",
    "hero.subLinux": "Raya runs Claude Code, Codex and others side by side on Linux, and calls you when one of them needs you.",
    "hero.subMac": "Raya runs Claude Code, Codex and others side by side, and calls you when one of them needs you. The macOS version is on its way.",
    "dl.direct": "Free and open source. Also on the <a href=\"https://apps.microsoft.com/detail/9NC7S6DTB6CP\">Microsoft Store</a> and for <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>. macOS is coming soon.",
    "dl.direct.store": "Free and open source. Also as a <a href=\"/download/Raya-setup.exe\" download>direct installer</a> and for <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>. macOS is coming soon.",
    "dl.linuxMeta": "Free and open source. This is the .deb; there is also an <a href=\"/download/raya.x86_64.rpm\" download>.rpm</a>, an <a href=\"/download/Raya.AppImage\" download>AppImage</a> and the <a href=\"?os=windows\" data-os-pick=\"windows\">Windows version</a>. macOS is coming soon.",
    "dl.macMeta": "Free and open source. Already out for <a href=\"?os=windows\" data-os-pick=\"windows\">Windows</a> and <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>.",
    "ray.n0": "Pix at checkout",
    "ray.n1": "Fix the login",
    "ray.n2": "API types",
    "ray.n3": "Free shipping",
    "ray.work": "working",
    "ray.wait": "waiting for you",
    "ray.done": "done",
    "view.t0": "One agent leads. The others swim along.",
    "view.p0": "On the canvas, drag a line from one agent to another. You talk to the lead, it splits the work and gets back only the final answers.",
    "view.t1": "The cards move by themselves.",
    "view.p1": "In lanes, each project is a board. A card changes column when its agent starts working, asks you something or finishes.",
    "view.t2": "The real terminal, and what changed.",
    "view.p2": "In tabs, you see each agent’s terminal with the files it changed right beside it.",
    "st.title": "You only come up to the surface when you need to.",
    "end.title": "Send out the first one."
  },
  "pt": {
    "meta.title": "Raya: vários agentes de código ao mesmo tempo no Windows, WSL e Linux",
    "meta.description": "Raya é um app leve e grátis para rodar vários agentes de código ao mesmo tempo no Windows, WSL e Linux. Cada tarefa tem sua própria worktree, branch e terminal.",
    "nav.skip": "Pular para o conteúdo",
    "nav.label": "Principal",
    "lang.label": "Idioma",
    "nav.how": "Como funciona",
    "nav.gh": "Código da Raya no GitHub",
    "cta.download": "Baixar para Windows",
    "cta.download.store": "Baixar na Microsoft Store",
    "cta.downloadLinux": "Baixar para Linux",
    "cta.mac": "Em breve para macOS",
    "dl.note": "Se o Windows pedir confirmação no instalador direto, clique em “Mais informações” e depois em “Executar assim mesmo”.",
    "dl.cmd": "Ou pelo terminal:",
    "dl.copy": "Copiar",
    "dl.copied": "Copiado",
    "app.modeLabel": "Telas do app",
    "app.lanes": "Raias",
    "app.tabs": "Abas",
    "app.canvas": "Tela livre",
    "app.example": "Projeto de exemplo.",
    "st.t1": "Trabalhando",
    "st.p1": "Cada agente tem branch, terminal e porta próprios. Um não mexe no arquivo do outro.",
    "st.t2": "Esperando você",
    "st.p2": "A Raya avisa, mesmo em segundo plano.",
    "st.t3": "Pronto",
    "st.p3": "Leia o diff, faça o merge ou abra o PR no GitHub ou no Azure DevOps.",
    "why.title": "Feita para quem não usa Mac.",
    "why.titleMac": "Primeiro Windows e WSL. O Mac é o próximo.",
    "why.p1": "No macOS, rodar vários agentes lado a lado já é normal. A Raya traz isso para o Windows e o WSL, e foi feita para eles desde o primeiro dia.",
    "why.p2": "Projetos dentro do WSL rodam na velocidade máxima, ao lado dos que estão no Windows, na mesma janela.",
    "why.p3": "Funciona com Claude Code, Codex, Antigravity, OpenCode e GitHub Copilot. Sem conta para criar, e seus logins continuam em cada programa.",
    "how.title": "Da tarefa ao merge.",
    "how.t1": "Crie a tarefa",
    "how.p1": "A Raya abre uma branch e uma pasta só para ela, já com o seu <code>.env</code>.",
    "how.t2": "Solte o agente",
    "how.p2": "Ele ganha um terminal de verdade e uma porta própria. Escreva para ele ou fale: a voz vira texto no seu computador.",
    "how.t3": "Comece outra",
    "how.p3": "Enquanto um trabalha, comece a próxima. As ideias para depois esperam no Backlog.",
    "how.t4": "Revise e junte",
    "how.p4": "Veja o que mudou, abra no VS Code e então junte na main ou abra o PR.",
    "how.d1": "raya/pagamento-pix",
    "how.d3": "raya/corrigir-login",
    "how.d4": "+121 −18, 3 arquivos",
    "light.title": "Leve o bastante para ficar aberta o dia todo.",
    "light.a": "para baixar no Windows",
    "light.b": "de memória parada, porque o núcleo é em Rust",
    "light.c0": "Grátis",
    "light.c": "e de código aberto: está tudo <a href=\"https://github.com/matfigueiredo/raya\" target=\"_blank\" rel=\"noopener\">no GitHub</a>",
    "end.p": "A Raya se atualiza sozinha quando sai versão nova.",
    "foot.privacy": "Privacidade",
    "foot.by": "Feito por <a href=\"https://www.linkedin.com/in/matheus-figueiredo1207\" target=\"_blank\" rel=\"noopener\">Matheus Figueiredo</a>",
    "nav.app": "O app",
    "hero.title": "Enquanto um agente trabalha, solte mais três.",
    "hero.sub": "A Raya roda Claude Code, Codex e outros lado a lado no Windows e no WSL, e te chama quando algum precisa de você.",
    "hero.subLinux": "A Raya roda Claude Code, Codex e outros lado a lado no Linux, e te chama quando algum precisa de você.",
    "hero.subMac": "A Raya roda Claude Code, Codex e outros lado a lado, e te chama quando algum precisa de você. A versão para macOS está vindo.",
    "dl.direct": "Grátis e de código aberto. Também na <a href=\"https://apps.microsoft.com/detail/9NC7S6DTB6CP\">Microsoft Store</a> e para <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>. Em breve para macOS.",
    "dl.direct.store": "Grátis e de código aberto. Também com <a href=\"/download/Raya-setup.exe\" download>instalador direto</a> e para <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>. Em breve para macOS.",
    "dl.linuxMeta": "Grátis e de código aberto. Este é o .deb; também tem <a href=\"/download/raya.x86_64.rpm\" download>.rpm</a>, <a href=\"/download/Raya.AppImage\" download>AppImage</a> e a <a href=\"?os=windows\" data-os-pick=\"windows\">versão para Windows</a>. Em breve para macOS.",
    "dl.macMeta": "Grátis e de código aberto. Já disponível para <a href=\"?os=windows\" data-os-pick=\"windows\">Windows</a> e <a href=\"?os=linux\" data-os-pick=\"linux\">Linux</a>.",
    "ray.n0": "Pix no checkout",
    "ray.n1": "Corrigir o login",
    "ray.n2": "Tipos da API",
    "ray.n3": "Frete grátis",
    "ray.work": "trabalhando",
    "ray.wait": "esperando você",
    "ray.done": "pronto",
    "view.t0": "Um agente lidera. Os outros nadam junto.",
    "view.p0": "Na tela livre, puxe uma linha de um agente para outro. Você conversa com o líder, ele divide o trabalho e recebe só as respostas finais.",
    "view.t1": "Os cards andam sozinhos.",
    "view.p1": "Nas raias, cada projeto é um quadro. O card muda de coluna quando o agente começa a trabalhar, pergunta algo ou termina.",
    "view.t2": "O terminal de verdade, e o que mudou.",
    "view.p2": "Nas abas, você vê o terminal de cada agente com os arquivos que ele mudou logo ao lado.",
    "st.title": "Você só volta à superfície quando precisa.",
    "end.title": "Solte o primeiro."
  }
};

/* true: the main Windows button goes to the Microsoft Store and the direct installer comes second.
   false: the other way around, for when the version in the Store is behind. */
var STORE_FIRST = false;

(function () {
  var KEY = 'raya-lang';
  var root = document.documentElement;
  var all = function (s) { return Array.prototype.slice.call(document.querySelectorAll(s)); };
  var reduce = matchMedia('(prefers-reduced-motion: reduce)');
  var lang = 'en';
  var os = 'windows';
  var view = 0;
  var retag = function () {};
  var VIEWS = ['view.t0', 'view.t1', 'view.t2'];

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
      var v = text(el.getAttribute('data-i18n-' + os) || el.getAttribute('data-i18n'));
      if (v == null) return;
      if (el.tagName === 'TITLE') document.title = v;
      else el.innerHTML = v;
    });
    all('[data-i18n-aria]').forEach(function (el) { el.setAttribute('aria-label', text(el.getAttribute('data-i18n-aria'))); });
    all('[data-i18n-content]').forEach(function (el) { el.setAttribute('content', text(el.getAttribute('data-i18n-content'))); });
    all('[data-lang]').forEach(function (b) { b.setAttribute('aria-pressed', String(b.getAttribute('data-lang') === lang)); });
    shots();
    retag();
  }

  /* The app's screens: each one is downloaded when it is first shown. */
  var imgs = all('.frame img[data-shot]');
  var tabs = all('.tabs button');
  var views = all('.views > div');

  function shots() {
    imgs.forEach(function (img, i) {
      var src = 'assets/app/' + img.getAttribute('data-shot') + '-' + lang + '.webp';
      if ((i === view || img.hasAttribute('src')) && img.getAttribute('src') !== src) img.src = src;
      img.alt = text(VIEWS[i]);
    });
  }

  function show(i) {
    if (i === view) return;
    var from = view;
    view = i;
    shots();
    views.forEach(function (v, j) { v.className = j === i ? 'on' : ''; });
    tabs.forEach(function (b, j) { b.setAttribute('aria-selected', String(j === i)); b.tabIndex = j === i ? 0 : -1; });
    document.getElementById('shots').setAttribute('aria-labelledby', 't' + i);
    var ready = imgs[i].decode ? imgs[i].decode().catch(function () {}) : Promise.resolve();
    ready.then(function () {
      if (view !== i) return;
      imgs.forEach(function (img, j) { img.className = j === i ? 'on' : j === from ? 'was' : ''; });
    });
  }

  function init() {
    lang = pickLang();
    os = pickOs();
    if (STORE_FIRST) all('[data-store-href]').forEach(function (a) { a.href = a.getAttribute('data-store-href'); a.removeAttribute('download'); });
    apply();
    tabs.forEach(function (b, i) {
      b.addEventListener('click', function () { show(i); });
      b.addEventListener('keydown', function (e) {
        var d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
        if (!d) return;
        var n = (i + d + tabs.length) % tabs.length;
        show(n);
        tabs[n].focus();
      });
    });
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
    sea();
  }

  /* The rays: four agents crossing the sea above the title, each with its task and a trail of light.
     Aqua is working, amber waits for you, white is done. */
  function sea() {
    var canvas = document.querySelector('.sea');
    var g = canvas.getContext && canvas.getContext('2d');
    if (!g || !window.Path2D) return;
    var hero = document.querySelector('.hero');
    var intro = document.querySelector('.intro');
    var W = 0, H = 0, deep = 0, k = 1;
    var rays = [
      { s: 'work', c: '95,240,224', y: .62, z: 1.25, o: .59 },
      { s: 'wait', c: '255,196,107', y: .9, z: 1, o: .34 },
      { s: 'done', c: '235,255,252', y: .12, z: .8, o: .09 },
      { s: 'work', c: '95,240,224', y: .3, z: .95, o: .84 }
    ];
    // One pace for all, a quarter of the way apart, so that no name ever crosses another ray;
    // each one only drifts a little ahead and back.
    var PACE = .012;
    var box = document.querySelector('.tags');
    box.innerHTML = rays.map(function () { return '<div><b></b><span></span></div>'; }).join('');
    var tags = all('.tags > div');
    retag = function () {
      tags.forEach(function (el, i) {
        el.firstChild.textContent = text('ray.n' + i);
        el.lastChild.textContent = text('ray.' + rays[i].s);
      });
    };
    retag();
    var body = new Path2D('M32 12C42 17 53 24 59 33C50 35 41 39 32 47C23 39 14 35 5 33C11 24 22 17 32 12Z');
    function dot(x, y, r) { g.beginPath(); g.arc(x, y, r, 0, 6.2832); g.fill(); }
    function at(r, t) {
      var u = ((r.o + t * PACE + Math.sin(t * .3 + r.o * 40) * .01) % 1 + 1) % 1;
      return [(u * 1.3 - .15) * W, 110 + r.y * Math.max(60, deep - 230) + Math.sin(u * 9 + r.o * 20) * Math.min(34, deep * .06)];
    }

    function draw(t) {
      g.clearRect(0, 0, W, H);
      rays.forEach(function (r, i) {
        var n = W < 760 ? 70 : 150, step = 5.6 / (1.3 * W * PACE);
        for (var j = n; j > 0; j--) {
          var p = at(r, t - j * step);
          if (at(r, t)[0] < p[0]) continue; // it came round again: no trail across the screen
          var f = 1 - j / n, wide = (1 - f) * 46 * r.z * k;
          for (var m = -1; m <= 1; m++) {
            var w = Math.sin(j * 1.7 + m * 2 + i) * wide * .5 + m * wide * .6;
            g.fillStyle = 'rgba(' + r.c + ',' + f * f * (m ? .42 : .8) * (.6 + .4 * Math.sin(j * 2.3 + t * 2)) + ')';
            dot(p[0], p[1] + w, (.7 + f * 2.6) * r.z * k);
          }
        }
        var q = at(r, t), next = at(r, t + .1), s = 1.7 * r.z * k;
        g.save();
        g.translate(q[0], q[1]);
        g.rotate(Math.atan2(next[1] - q[1], Math.max(next[0] - q[0], .01)) + Math.PI / 2);
        g.scale(s * (1 + Math.sin(t * 2.4 + i * 2) * .1), s);
        g.translate(-32, -30);
        g.strokeStyle = g.fillStyle = 'rgb(' + r.c + ')';
        g.lineWidth = 2.4;
        g.lineCap = 'round';
        g.beginPath();
        g.moveTo(32, 45);
        g.quadraticCurveTo(32 + Math.sin(t * 2 + i) * 5, 56, 32 + Math.sin(t * 2 + i - 1) * 9, 70);
        g.stroke();
        g.fill(body);
        // The eyes, as in the logo.
        g.strokeStyle = '#041a2b';
        g.lineWidth = 4;
        g.beginPath();
        g.moveTo(28, 23); g.lineTo(28, 28);
        g.moveTo(36, 23); g.lineTo(36, 28);
        g.stroke();
        g.restore();
        tags[i].style.transform = 'translate(' + (q[0] - 30) + 'px,' + (q[1] + 62 * r.z * k) + 'px)';
      });
    }

    var clock = 8, last = 0, frame = 0, seen = true;
    function loop(now) {
      frame = requestAnimationFrame(loop);
      if (now - last < 30) return; // about 30 frames a second is enough for this pace
      clock += Math.min(.1, (now - last) / 1000);
      last = now;
      draw(clock);
    }
    function run() {
      cancelAnimationFrame(frame);
      if (seen && !document.hidden && !reduce.matches) frame = requestAnimationFrame(loop);
      else draw(clock);
    }
    function size() {
      var d = Math.min(window.devicePixelRatio || 1, 2);
      W = hero.clientWidth;
      H = hero.clientHeight;
      deep = intro.offsetTop + intro.querySelector('h1').offsetTop;
      k = W < 760 ? .62 : 1;
      canvas.width = W * d;
      canvas.height = H * d;
      g.setTransform(d, 0, 0, d, 0, 0);
      draw(clock);
    }
    size();
    window.addEventListener('resize', size);
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(size);
    if ('ResizeObserver' in window) new ResizeObserver(size).observe(intro);
    if ('IntersectionObserver' in window) new IntersectionObserver(function (e) { seen = e[e.length - 1].isIntersecting; run(); }).observe(canvas);
    document.addEventListener('visibilitychange', run);
    if (reduce.addEventListener) reduce.addEventListener('change', run);
    run();
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
