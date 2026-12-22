/* Raya — site. Todos os textos da página ficam aqui (en / pt).
   O HTML traz o inglês como fallback sem JavaScript; este dicionário é a fonte. */
var STRINGS = {
  "en": {
    "meta.title": "Raya: run coding agents in parallel on Windows, WSL and Linux",
    "nav.skip": "Skip to content",
    "nav.how": "How it works",
    "nav.features": "Features",
    "nav.lanes": "Lanes",
    "lanes.title": "Every agent in its own lane",
    "lanes.p": "In Lanes, each task is a card on the project’s board. When the agent starts, the card moves to In progress. When it asks for permission, to Waiting for you. When it finishes, to Review. One look tells you where every agent is.",
    "lanes.c1": "Backlog",
    "lanes.c2": "In progress",
    "lanes.c3": "Waiting for you",
    "lanes.c4": "Review",
    "lanes.c5": "Done",
    "lanes.notStarted": "not started",
    "lanes.waiting": "waiting for you",
    "lanes.done": "done",
    "lanes.merged": "merged",
    "lanes.p1t": "Jot it down now, start later",
    "lanes.p1p": "An idea goes to Backlog with no agent and no branch. When you’re ready, drag it to In progress: Raya creates the branch and the agent starts from the card’s text.",
    "lanes.p2t": "Columns your way",
    "lanes.p2p": "Each project has its own. Rename them, add a QA column, and pick which one a card moves to by itself. Dragging by hand always wins over the rule.",
    "lanes.p3t": "The terminal comes along",
    "lanes.p3p": "Click a card and the task’s terminal opens next to the board, so you never leave it.",
    "cta.follow": "Follow the project",
    "hero.title": "Run coding agents in parallel on Windows and WSL.",
    "hero.sub": "Each task gets its own git worktree, branch and terminal. Put Claude Code on three tasks, keep working on a fourth, and review every change when it’s ready.",
    "cta.soon": "Coming soon for Windows &amp; Linux",
    "cta.how": "See how it works",
    "hero.meta": "Written in Rust",
    "hero.code": "Open source on GitHub",
    "end.gh": "See the code on GitHub",
    "end.ghp": "Questions and ideas go in the issues. Pull requests are welcome.",
    "foot.by": "Made by <a href=\"https://www.linkedin.com/in/matheus-figueiredo1207\" target=\"_blank\" rel=\"noopener\">Matheus Figueiredo</a>",
    "app.lanes": "Lanes",
    "app.lanesCount": "6 tasks · 2 agents running",
    "app.tabs": "Tabs",
    "app.canvas": "Canvas",
    "app.search": "Search tasks, projects or commands",
    "app.projects": "Projects",
    "app.t1": "Claude Code · editing 3 files",
    "app.waiting": "waiting for you",
    "app.t2": "Claude Code · asked for permission",
    "app.t3": "Claude Code · done",
    "app.newtask": "New task",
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
    "app.s4": "Raya using 96 MB",
    "hero.caption": "The main window switching between Lanes, Tabs and Canvas. Projects and numbers on screen are examples.",
    "problem.title": "The Mac got there first. Now it’s Windows’ turn.",
    "problem.p1": "Orca, Conductor and Maestri made running several agents side by side feel normal on macOS.",
    "problem.p2": "Raya brings that to Windows and WSL, made for them from day one.",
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
    "team.title": "One agent leads, the others do the work",
    "team.p": "Link agents on the canvas by dragging from one to another. You talk to the lead only: it hands out the work and gets back just each agent’s final answer.",
    "team.leadName": "Discount code",
    "team.leadBadge": "lead",
    "team.ask": "Add a discount code to checkout. @api does the endpoint, @web the screen.",
    "team.done": "@api finished: endpoint ready, 4 tests passing.",
    "team.p1t": "Talk to one, get three working",
    "team.p1p": "Give the lead the whole task. It splits it and sends each agent a short request that stands on its own.",
    "team.p2t": "Only the answer comes back",
    "team.p2p": "What the other agents read and run stays in their own context, so the lead’s doesn’t fill up and you spend fewer tokens.",
    "team.p3t": "You stay in charge",
    "team.p3p": "Each link counts its messages and tokens. Permissions are still yours to answer, and one click pauses every link.",
    "team.p4t": "Any agent, any role",
    "team.p4p": "Every agent can lead or help. Want another one in charge? Drag a new link.",
    "feat.title": "Everything a task needs, in one window",
    "feat.canvas.t": "Lanes, tabs or a canvas",
    "feat.canvas.p": "Three views over the same work. Lanes show the project’s board. Tabs keep one agent in front of you. Canvas lets you lay out terminals, notes and a live preview freely, the way you’d spread papers on a desk.",
    "feat.canvas.note": "Note",
    "feat.canvas.notep": "Check the webhook retry before merging",
    "feat.canvas.tabs": "Tabs",
    "feat.canvas.free": "Canvas",
    "feat.status.t": "You hear about it when an agent stops",
    "feat.status.p": "Every task shows whether it’s working, waiting for you or done. When an agent needs an answer, you get a system notification, even with Raya in the background.",
    "st.wait": "waiting for you",
    "feat.env.t": "Tasks don’t step on each other",
    "feat.env.p": "Each task has its own worktree and branch, its own port for the dev server and its own copy of <code>.env</code>. Need separate data too? Give it a database of its own.",
    "feat.env.branch": "Branch",
    "feat.changes.t": "Review before anything touches main",
    "feat.changes.p": "The changes panel lists what the agent touched. See the diff, open the worktree in VS Code, merge, or open a pull request on GitHub or Azure DevOps.",
    "feat.term.t": "Real terminals",
    "feat.term.p": "The agent runs in an interactive terminal you can type into. Open a plain shell next to it whenever you need one.",
    "feat.agents.t": "The agents you already use",
    "feat.agents.p": "Claude Code, Codex, Antigravity, OpenCode or GitHub Copilot: pick one per task and run them side by side.",
    "feat.list.t": "Every project in one list",
    "feat.list.p": "Projects and their tasks sit in the sidebar with a status dot each, so you can tell at a glance who’s waiting on you.",
    "wsl.title": "WSL feels native",
    "wsl.p1": "Open a project that lives in WSL and Raya takes care of the rest. Your agents work at full speed, with nothing to set up.",
    "wsl.p2": "Native Windows projects work too, side by side in the same window.",
    "wsl.linux": "Project in WSL",
    "wsl.mnt": "Project on Windows",
    "light.title": "Light enough to leave open all day",
    "light.kicker": "Written in Rust",
    "light.p1": "The core is Rust. Raya opens fast, stays quiet when idle and leaves the memory to your agents.",
    "light.figCore": "from the core up",
    "light.figMem": "of RAM, idle",
    "light.figSize": "to download",
    "hero.rust": "Written in Rust",
    "hero.rustMore": "around 100 MB idle",
    "light.p2": "Idle, it uses around 100 MB of RAM.",
    "light.core": "Core",
    "light.mem": "Memory",
    "light.memv": "around 100 MB idle",
    "light.plat": "Platforms",
    "light.platv": "Windows, WSL and Linux · Mac later",
    "end.title": "Get Raya for Windows",
    "end.p": "Windows 10 and 11, with WSL or without it. It updates itself when a new version is out.",
    "cta.download": "Download for Windows",
    "dl.direct": "or get it from the <a href=\"https://apps.microsoft.com/detail/9NC7S6DTB6CP\">Microsoft Store</a>",
    "cta.downloadSm": "Download",
    "dl.meta": "Windows 10 and 11 · Free",
    "dl.note": "On first install, Windows may ask you to confirm: click “More info”, then “Run anyway”.",
    "hero.titleLinux": "Run coding agents in parallel on Linux.",
    "cta.downloadLinux": "Download for Linux",
    "dl.linuxMeta": ".deb for Ubuntu and Debian. Also <a href=\"/download/raya.x86_64.rpm\" download>.rpm</a> for Fedora and <a href=\"/download/Raya.AppImage\" download>AppImage</a> · Free",
    "dl.cmd": "Or in the terminal:",
    "dl.copy": "Copy",
    "dl.copied": "Copied",
    "dl.toLinux": "Also for Linux: <a href=\"/download/raya_amd64.deb\" download>.deb</a> · <a href=\"/download/raya.x86_64.rpm\" download>.rpm</a> · <a href=\"/download/Raya.AppImage\" download>AppImage</a> · <a href=\"?os=linux\" data-os-pick=\"linux\">install from the terminal</a>",
    "dl.toWindows": "Also for Windows: <a href=\"/download/Raya-setup.exe\" download>installer</a> · <a href=\"https://apps.microsoft.com/detail/9NC7S6DTB6CP\">Microsoft Store</a>",
    "end.titleLinux": "Get Raya for Linux",
    "end.pLinux": "Ubuntu, Debian, Fedora and other distros, on x86_64. It updates itself when a new version is out.",
    "foot.tag": "Parallel coding agents for Windows, WSL and Linux.",
    "foot.privacy": "Privacy",
    "meta.description": "Raya is a light desktop app for running several coding agents at once on Windows, WSL and Linux. Each task gets its own git worktree, branch and terminal.",
    "nav.label": "Main",
    "lang.label": "Language",
    "app.modeLabel": "View mode",
    "feat.env.aria": "Example task environment",
    "wsl.aria": "Projects in Raya"
  },
  "pt": {
    "meta.title": "Raya: agentes de código em paralelo no Windows, no WSL e no Linux",
    "meta.description": "Raya é um app de desktop leve para rodar vários agentes de código ao mesmo tempo no Windows, no WSL e no Linux. Cada tarefa ganha sua própria worktree, branch e terminal.",
    "nav.skip": "Pular para o conteúdo",
    "nav.label": "Principal",
    "nav.how": "Como funciona",
    "nav.features": "Recursos",
    "nav.lanes": "Raias",
    "lanes.title": "Cada agente na sua raia",
    "lanes.p": "Nas Raias, cada tarefa é um card no quadro do projeto. Quando o agente começa, o card vai para Em progresso. Quando ele pede permissão, para Esperando você. Quando termina, para Review. Você bate o olho e sabe onde está cada agente.",
    "lanes.c1": "Backlog",
    "lanes.c2": "Em progresso",
    "lanes.c3": "Esperando você",
    "lanes.c4": "Review",
    "lanes.c5": "Feito",
    "lanes.notStarted": "não iniciada",
    "lanes.waiting": "esperando você",
    "lanes.done": "pronto",
    "lanes.merged": "juntado na main",
    "lanes.p1t": "Anote agora, comece depois",
    "lanes.p1p": "Uma ideia vai para o Backlog sem agente e sem branch. Quando quiser, arraste para Em progresso: o Raya cria a branch e o agente começa com o texto do card.",
    "lanes.p2t": "Colunas do seu jeito",
    "lanes.p2p": "Cada projeto tem as suas. Renomeie, crie uma coluna de QA e escolha para qual delas o card vai sozinho. Arrastar na mão sempre vale mais que a regra.",
    "lanes.p3t": "O terminal vem junto",
    "lanes.p3p": "Clique num card e o terminal da tarefa abre ao lado do quadro, sem você sair dele.",
    "lang.label": "Idioma",
    "cta.follow": "Acompanhar o projeto",
    "cta.soon": "Em breve para Windows e Linux",
    "cta.how": "Ver como funciona",
    "hero.title": "Rode vários agentes de código ao mesmo tempo no Windows e no WSL.",
    "hero.sub": "Cada tarefa ganha sua própria worktree, branch e terminal. Você põe o Claude Code em três frentes, segue mexendo numa quarta e revisa cada mudança quando ela fica pronta.",
    "hero.meta": "Feito em Rust",
    "hero.code": "Código aberto no GitHub",
    "end.gh": "Ver o código no GitHub",
    "end.ghp": "Dúvidas e ideias ficam nas issues. Pull requests são bem-vindos.",
    "foot.by": "Feito por <a href=\"https://www.linkedin.com/in/matheus-figueiredo1207\" target=\"_blank\" rel=\"noopener\">Matheus Figueiredo</a>",
    "hero.caption": "A janela principal trocando entre Raias, Abas e Tela livre. Os projetos e números na tela são exemplos.",
    "app.lanes": "Raias",
    "app.lanesCount": "6 tarefas · 2 agentes rodando",
    "app.tabs": "Abas",
    "app.canvas": "Tela livre",
    "app.search": "Buscar tarefa, projeto ou comando",
    "app.projects": "Projetos",
    "app.t1": "Claude Code · editando 3 arquivos",
    "app.waiting": "esperando você",
    "app.t2": "Claude Code · pediu permissão",
    "app.t3": "Claude Code · pronto",
    "app.newtask": "Nova tarefa",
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
    "app.wtitle": "login-loop está esperando você",
    "app.wbody": "O Claude quer rodar <code>npm run db:migrate</code>.",
    "app.wopen": "Abrir tarefa",
    "app.wlater": "Depois",
    "app.s1": "WSL Ubuntu-24.04 conectado",
    "app.s2": "2 agentes rodando",
    "app.s3": "1 esperando você",
    "app.s4": "Raya usando 96 MB",
    "problem.title": "O Mac chegou primeiro. Agora é a vez do Windows.",
    "problem.p1": "Orca, Conductor e Maestri deixaram normal rodar vários agentes lado a lado no macOS.",
    "problem.p2": "O Raya traz isso para o Windows e o WSL, feito para eles desde o primeiro dia.",
    "how.title": "Da tarefa ao merge em quatro passos",
    "how.s1t": "Crie uma tarefa",
    "how.s1p": "Dê um nome e escolha o projeto. O Raya cria uma worktree e uma branch só pra ela.",
    "how.s2t": "Um ambiente só dela",
    "how.s2p": "Uma porta para o servidor dev, uma cópia do seu <code>.env</code> e, se você quiser, um banco de dados separado.",
    "how.s3t": "O agente trabalha",
    "how.s3p": "O Claude Code roda num terminal interativo dentro da worktree. Fale com ele quando precisar ou passe para a próxima tarefa.",
    "how.s4t": "Você revisa e junta",
    "how.s4p": "Leia o diff, abra no VS Code e depois junte na main ou abra um pull request.",
    "how.files": "3 arquivos",
    "st.work": "trabalhando",
    "st.wait": "esperando você",
    "st.done": "pronto",
    "team.title": "Um agente lidera, os outros fazem o trabalho",
    "team.p": "Ligue agentes na tela livre arrastando de um para o outro. Você conversa só com o principal: ele distribui o trabalho e recebe de volta só a resposta final de cada um.",
    "team.leadName": "Cupom de desconto",
    "team.leadBadge": "principal",
    "team.ask": "Coloca cupom de desconto no checkout. O @api faz o endpoint e o @web a tela.",
    "team.done": "@api terminou: endpoint pronto, 4 testes passando.",
    "team.p1t": "Você fala com um, três trabalham",
    "team.p1p": "Passe a tarefa inteira para o principal. Ele divide e manda a cada agente um pedido curto, que se entende sozinho.",
    "team.p2t": "Volta só a resposta",
    "team.p2p": "O que os outros agentes leem e rodam fica no contexto deles. O do principal não enche, e você gasta menos tokens.",
    "team.p3t": "Quem manda continua sendo você",
    "team.p3p": "Cada ligação conta mensagens e tokens. As permissões continuam com você, e um clique pausa todas as ligações.",
    "team.p4t": "Qualquer agente, qualquer papel",
    "team.p4p": "Todo agente pode liderar ou ajudar. Quer outro no comando? É só puxar uma ligação nova.",
    "feat.title": "Tudo o que uma tarefa precisa, numa janela só",
    "feat.canvas.t": "Raias, abas ou tela livre",
    "feat.canvas.p": "Três formas de ver o mesmo trabalho. Nas Raias, o quadro do projeto. Nas abas, um agente de cada vez na sua frente. Na tela livre, você arruma terminais, notas e uma prévia ao vivo do jeito que quiser, como papéis espalhados na mesa.",
    "feat.canvas.note": "Nota",
    "feat.canvas.notep": "Conferir o retry do webhook antes do merge",
    "feat.canvas.tabs": "Abas",
    "feat.canvas.free": "Tela livre",
    "feat.status.t": "Agente parado, você fica sabendo",
    "feat.status.p": "Cada tarefa mostra se está trabalhando, esperando você ou pronta. Quando um agente precisa de resposta, o sistema avisa, mesmo com o Raya em segundo plano.",
    "feat.env.t": "Uma tarefa não pisa na outra",
    "feat.env.p": "Cada tarefa tem sua worktree e sua branch, sua porta para o servidor dev e sua cópia do <code>.env</code>. Precisa de dados separados também? Dá pra criar um banco só pra ela.",
    "feat.env.aria": "Exemplo de ambiente de uma tarefa",
    "feat.env.branch": "Branch",
    "feat.changes.t": "Revise antes de qualquer coisa chegar na main",
    "feat.changes.p": "O painel de mudanças lista o que o agente mexeu. Dá pra ver o diff, abrir a worktree no VS Code, juntar na main ou abrir um pull request no GitHub ou no Azure DevOps.",
    "feat.term.t": "Terminais de verdade",
    "feat.term.p": "O agente roda num terminal interativo em que você pode digitar. E quando precisar, abre um shell comum do lado.",
    "feat.agents.t": "Os agentes que você já usa",
    "feat.agents.p": "Claude Code, Codex, Antigravity, OpenCode ou GitHub Copilot: escolha um por tarefa e rode todos lado a lado.",
    "feat.list.t": "Todos os projetos numa lista",
    "feat.list.p": "Projetos e tarefas ficam na barra lateral, cada um com seu indicador de status. Bate o olho e já vê quem está esperando você.",
    "wsl.title": "No WSL, parece nativo",
    "wsl.p1": "Abra um projeto que mora no WSL e o Raya cuida do resto. Os agentes trabalham na velocidade máxima, sem nada pra configurar.",
    "wsl.p2": "Projetos nativos do Windows também funcionam, lado a lado na mesma janela.",
    "wsl.aria": "Projetos no Raya",
    "wsl.linux": "Projeto no WSL",
    "wsl.mnt": "Projeto no Windows",
    "light.title": "Leve pra deixar aberto o dia inteiro",
    "light.kicker": "Feito em Rust",
    "light.p1": "O núcleo é Rust. A Raya abre rápido, fica quieta quando parada e deixa a memória para os seus agentes.",
    "light.figCore": "do núcleo pra cima",
    "light.figMem": "de RAM, parado",
    "light.figSize": "pra baixar",
    "hero.rust": "Feito em Rust",
    "hero.rustMore": "cerca de 100 MB parado",
    "light.p2": "Parado, ele usa cerca de 100 MB de RAM.",
    "light.core": "Núcleo",
    "light.mem": "Memória",
    "light.memv": "cerca de 100 MB parado",
    "light.plat": "Plataformas",
    "light.platv": "Windows, WSL e Linux · Mac depois",
    "foot.tag": "Agentes de código em paralelo para Windows, WSL e Linux.",
    "foot.privacy": "Privacidade",
    "app.modeLabel": "Modo de visualização",
    "end.title": "Baixe a Raya para Windows",
    "end.p": "Windows 10 e 11, com ou sem WSL. Ela se atualiza sozinha quando sai versão nova.",
    "cta.download": "Baixar para Windows",
    "dl.direct": "ou baixe na <a href=\"https://apps.microsoft.com/detail/9NC7S6DTB6CP\">Microsoft Store</a>",
    "cta.downloadSm": "Baixar",
    "dl.meta": "Windows 10 e 11 · Grátis",
    "dl.note": "Na primeira instalação, o Windows pode pedir confirmação: clique em “Mais informações” e depois em “Executar assim mesmo”.",
    "hero.titleLinux": "Rode vários agentes de código ao mesmo tempo no Linux.",
    "cta.downloadLinux": "Baixar para Linux",
    "dl.linuxMeta": ".deb para Ubuntu e Debian. Também tem <a href=\"/download/raya.x86_64.rpm\" download>.rpm</a> para Fedora e <a href=\"/download/Raya.AppImage\" download>AppImage</a> · Grátis",
    "dl.cmd": "Ou no terminal:",
    "dl.copy": "Copiar",
    "dl.copied": "Copiado",
    "dl.toLinux": "Também para Linux: <a href=\"/download/raya_amd64.deb\" download>.deb</a> · <a href=\"/download/raya.x86_64.rpm\" download>.rpm</a> · <a href=\"/download/Raya.AppImage\" download>AppImage</a> · <a href=\"?os=linux\" data-os-pick=\"linux\">instalar pelo terminal</a>",
    "dl.toWindows": "Também para Windows: <a href=\"/download/Raya-setup.exe\" download>instalador</a> · <a href=\"https://apps.microsoft.com/detail/9NC7S6DTB6CP\">Microsoft Store</a>",
    "end.titleLinux": "Baixe a Raya para Linux",
    "end.pLinux": "Ubuntu, Debian, Fedora e outras distros, em x86_64. Ela se atualiza sozinha quando sai versão nova.",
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

  /* Sistema do visitante: Linux vê o download para Linux; os outros, o de Windows. */
  function detectOs() {
    try {
      var q = new URLSearchParams(location.search).get('os');
      if (q === 'linux' || q === 'windows') return q;
    } catch (e) {}
    var p = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || '';
    var ua = navigator.userAgent || '';
    if (/android|cros/i.test(ua)) return 'windows';
    return /linux/i.test(p) || /linux|x11/i.test(ua) ? 'linux' : 'windows';
  }
  var os = detectOs();
  var currentLang = 'en';

  function setOs(next) {
    os = next;
    document.documentElement.setAttribute('data-os', os);
    document.querySelectorAll('[data-linux-href]').forEach(function (a) {
      if (!a.hasAttribute('data-win-href')) a.setAttribute('data-win-href', a.getAttribute('href'));
      var linux = os === 'linux';
      a.setAttribute('href', linux ? a.getAttribute('data-linux-href') : a.getAttribute('data-win-href'));
      if (linux) a.removeAttribute('download'); else a.setAttribute('download', '');
    });
    apply(currentLang);
  }

  function apply(lang) {
    currentLang = lang;
    var dict = STRINGS[lang] || STRINGS.en;
    document.documentElement.lang = lang === 'pt' ? 'pt-BR' : 'en';
    document.querySelectorAll('[data-i18n]').forEach(function (el) {
      var key = (os === 'linux' && el.getAttribute('data-i18n-linux')) || el.getAttribute('data-i18n');
      var v = dict[key];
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
    setOs(os);
    apply(pick());
    // Links that switch the download block between Windows and Linux, in place.
    document.addEventListener('click', function (e) {
      var a = e.target.closest && e.target.closest('[data-os-pick]');
      if (!a) return;
      // The download block changes where it is: no jump to another part of the page.
      e.preventDefault();
      setOs(a.getAttribute('data-os-pick'));
    });
    document.querySelectorAll('.cmd__copy').forEach(function (b) {
      b.addEventListener('click', function () {
        var text = b.getAttribute('data-copy');
        var done = function () {
          var dict = STRINGS[currentLang] || STRINGS.en;
          b.textContent = dict['dl.copied'];
          b.classList.add('is-done');
          setTimeout(function () { b.textContent = dict['dl.copy']; b.classList.remove('is-done'); }, 1600);
        };
        if (navigator.clipboard) navigator.clipboard.writeText(text).then(done, function () {});
      });
    });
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

  var L = 15000;                       // duração de um ciclo (ms)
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
  var lanesView = app.querySelector('.app__lanes');
  var mover = lanesView.querySelector('.hl__mover');
  var moverS1 = mover.querySelector('.lb__s1'), moverS2 = mover.querySelector('.lb__s2');
  var laneCols = lanesView.querySelectorAll('.lb__col');
  var laneSlot = lanesView.querySelector('.lb__slot');
  var upCard = lanesView.querySelector('.lb__up'), downCard = lanesView.querySelector('.lb__down');
  // How far the card travels (In progress → Review) and how far its neighbours shift.
  // Measured on load and on resize, never per frame.
  var laneDx = 0, laneShift = 0;
  function measureLanes() {
    laneDx = laneCols[3].getBoundingClientRect().left - laneCols[1].getBoundingClientRect().left;
    laneShift = laneSlot.offsetHeight + (parseFloat(getComputedStyle(laneCols[1]).rowGap) || 8);
  }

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

  var mode = 'lanes';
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

  // Raias: q = how visible the board is, k = how far the card went (Em progresso → Review),
  // op = the card's own opacity (it fades out in Review and back in at the start of a loop).
  // Cards always stack from the top: the one under the card's old place moves up as it leaves,
  // the one under its new place moves down as it lands. Transforms only: nothing is laid out again.
  var lastQ = 1, lastK = 0;
  function setLanes(q, k, op) {
    if (op === undefined) op = 1;
    lastQ = q; lastK = k;
    lanesView.style.opacity = String(q);
    lanesView.style.visibility = q <= 0 ? 'hidden' : 'visible';
    var e = easeInOut(k), from = (1 - clamp(e * 2)) * op, to = clamp(e * 2 - 1) * op;
    mover.style.transform = 'translateX(' + (laneDx * e).toFixed(1) + 'px)';
    mover.style.opacity = String(op);
    upCard.style.transform = 'translateY(' + (-laneShift * (1 - from)).toFixed(1) + 'px)';
    downCard.style.transform = 'translateY(' + (laneShift * to).toFixed(1) + 'px)';
    var done = k >= 0.98;
    moverS1.style.opacity = done ? '0' : '1';
    moverS2.style.opacity = done ? '1' : '0';
  }
  // A card is never left mid-way when the loop stops (a click, or reduced motion turned on).
  function restK() { return lastK >= 0.5 ? 1 : 0; }

  function center(el) {
    var r = el.getBoundingClientRect(), a = app.getBoundingClientRect();
    return { x: r.left - a.left + r.width / 2, y: r.top - a.top + r.height / 2 };
  }
  function lerp(a, b, k) { return { x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k }; }

  function frame(t) {
    var W = app.clientWidth, H = app.clientHeight;
    var rest = { x: W * 0.62, y: H * 0.74 };
    var mid = { x: W * 0.44, y: H * 0.68 };
    var lBtn = center(segBtns[0]), tBtn = center(segBtns[1]), cBtn = center(segBtns[2]);

    // Raias first (a card finishes and moves to Review), then Abas, then Tela livre, then back.
    var q = t < 3700 ? 1 : t < 4200 ? 1 - seg(t, 3700, 4200) : t < 11400 ? 0 : seg(t, 11400, 11900);
    var p = t < 6900 ? 0 : t < 11900 ? seg(t, 6900, 7900) : 0;
    setMode(t < 3700 ? 'lanes' : t < 6950 ? 'tabs' : t < 11450 ? 'canvas' : 'lanes');
    setProgress(p);
    var cardOp = t < 300 ? seg(t, 0, 300) : t > 14600 ? 1 - seg(t, 14600, 15000) : 1;
    setLanes(q, t < 11000 ? seg(t, 900, 2100) : 1, cardOp);

    // cursor
    var pos, op = 1, press = 0;
    if (t < 2600) { pos = rest; op = seg(t, 2200, 2600); }
    else if (t < 3600) pos = lerp(rest, tBtn, easeInOut(seg(t, 2600, 3600)));
    else if (t < 3800) pos = tBtn;
    else if (t < 4800) pos = lerp(tBtn, mid, easeInOut(seg(t, 3800, 4800)));
    else if (t < 5800) pos = mid;
    else if (t < 6800) pos = lerp(mid, cBtn, easeInOut(seg(t, 5800, 6800)));
    else if (t < 7000) pos = cBtn;
    else if (t < 8200) pos = lerp(cBtn, mid, easeInOut(seg(t, 7000, 8200)));
    else if (t < 10200) pos = mid;
    else if (t < 11300) pos = lerp(mid, lBtn, easeInOut(seg(t, 10200, 11300)));
    else if (t < 11500) pos = lBtn;
    else if (t < 12800) pos = lerp(lBtn, rest, easeInOut(seg(t, 11500, 12800)));
    else pos = rest;
    if (t >= 12800) op = 1 - seg(t, 12800, 13400);
    if ((t >= 3620 && t < 3780) || (t >= 6820 && t < 6980) || (t >= 11320 && t < 11480)) press = 1;
    cursor.style.opacity = String(op);
    cursor.style.transform = 'translate(' + (pos.x - 3).toFixed(1) + 'px,' + (pos.y - 2).toFixed(1) + 'px) scale(' + (press ? 0.86 : 1) + ')';

    // anel do clique
    var clicks = [[3660, tBtn], [6860, cBtn], [11360, lBtn]], shown = false;
    clicks.forEach(function (c) {
      if (t >= c[0] && t < c[0] + 500) {
        var ck = seg(t, c[0], c[0] + 500);
        ring.style.opacity = String(0.9 * (1 - ck));
        ring.style.transform = 'translate(' + c[1].x.toFixed(1) + 'px,' + c[1].y.toFixed(1) + 'px) scale(' + (0.4 + ck * 0.9).toFixed(3) + ')';
        shown = true;
      }
    });
    if (!shown) ring.style.opacity = '0';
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
    var fromP = lastP, fromQ = lastQ, rest = restK();
    var toQ = m === 'lanes' ? 1 : 0;
    var toP = m === 'canvas' ? 1 : m === 'tabs' ? 0 : fromP;
    if (tween) cancelAnimationFrame(tween);
    if (reduce.matches) { setProgress(toP); setLanes(toQ, rest); return; }
    var t0 = null;
    function step(now) {
      if (t0 === null) t0 = now;
      var k = clamp((now - t0) / 900);
      setProgress(fromP + (toP - fromP) * k);
      setLanes(fromQ + (toQ - fromQ) * clamp(k * 1.6), rest);
      if (k < 1) tween = requestAnimationFrame(step);
    }
    tween = requestAnimationFrame(step);
  }
  segBtns.forEach(function (b) {
    b.addEventListener('click', function () { goTo(b.getAttribute('data-mode')); });
  });

  layout();
  measureLanes();
  setProgress(0);
  // With the loop about to run, the card starts hidden and fades in (no flash on load).
  setLanes(1, 0, reduce.matches ? 1 : 0);
  function settle() { setProgress(mode === 'canvas' ? 1 : 0); setLanes(mode === 'lanes' ? 1 : 0, restK()); cursor.style.opacity = '0'; ring.style.opacity = '0'; }
  window.addEventListener('resize', function () { layout(); measureLanes(); if (manual || reduce.matches) settle(); });
  if (document.fonts && document.fonts.ready) document.fonts.ready.then(function () { layout(); measureLanes(); });

  if ('IntersectionObserver' in window) {
    new IntersectionObserver(function (entries) {
      visible = entries[0].isIntersecting; update();
    }, { threshold: 0.15 }).observe(app);
  }
  document.addEventListener('visibilitychange', update);
  if (reduce.addEventListener) reduce.addEventListener('change', function () { if (reduce.matches) settle(); update(); });
  update();

  // Usado só para gerar as imagens de prévia (preview/): desenha o instante t parado.
  window.rayaDemo = {
    length: L,
    seek: function (t) { manual = true; update(); layout(); measureLanes(); frame(t); },
    show: function (m) { manual = true; update(); layout(); measureLanes(); setMode(m); settle(); }
  };
})();

/* Loops that are off-screen are paused, so they cost nothing while you read the rest. */
(function () {
  if (!('IntersectionObserver' in window)) return;
  var board = document.querySelector('.lb--loop');
  var crew = document.querySelector('.crew__lines');
  var io = new IntersectionObserver(function (entries) {
    entries.forEach(function (en) {
      if (en.target === board) board.classList.toggle('is-paused', !en.isIntersecting);
      else if (crew.pauseAnimations) { if (en.isIntersecting) crew.unpauseAnimations(); else crew.pauseAnimations(); }
    });
  });
  if (board) io.observe(board);
  if (crew) io.observe(crew);
})();
