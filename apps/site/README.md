# Site da Raya

Página da Raya (useraya.io), em inglês e português no mesmo endereço.

São arquivos estáticos: `index.html` e a pasta `assets/`. Não tem build, framework nem nada carregado de fora; as fontes estão em `assets/fonts`: Red Hat Display na página, Inter e JetBrains Mono nas telas do app. `privacy.html` e `code-signing.html` também usam a Inter.

## Ver localmente

```bash
cd apps/site
python -m http.server 8080
# abra http://localhost:8080
```

`?lang=pt` ou `?lang=en` força o idioma; `?os=linux`, `?os=windows` ou `?os=macos` força o sistema. Quem entra de um Mac vê o aviso "Em breve para macOS" no lugar do download.

## Textos e idiomas

Todos os textos ficam em `STRINGS`, em `assets/site.js` (`en` e `pt`). O HTML repete o inglês para quem está sem JavaScript: ao mudar um texto em inglês, mude nos dois. Cada elemento traduzível tem um `data-i18n="chave"`.

O idioma segue esta ordem: `?lang=`, escolha salva no `localStorage` (botão EN / PT), idioma do navegador.

## Botão principal: Store ou instalador

`STORE_FIRST`, em `assets/site.js`, diz para onde vai o botão grande no Windows: `true` para a Microsoft Store, `false` para o instalador direto (quando a versão da Store está atrasada).

## Telas do app

As quatro telas (quadro, perguntas, plano e terminais) são desenhadas em HTML por `SCREENS`, em `assets/site.js`, nos dois idiomas. Não são capturas: quando o app mudar, mude o desenho também. `assets/app/plan-en.webp` só aparece para quem está sem JavaScript. `assets/og.jpg` é a imagem que aparece ao compartilhar o link e no topo do README do repositório.

## Publicar

Suba a mudança na `master`: o Dokploy do servidor monta o site com `deploy/compose.yml` e o coloca no ar. A página fica alguns segundos fora durante a troca.

Mudou `site.css` ou `site.js` sem lançar versão nova? Troque o `?v=` deles no `index.html`; o `scripts/release.ps1` faz isso a cada versão.

`/download/`, `/updates/` e `/models/` não estão no repositório. Eles ficam no servidor, em `/srv/raya-site`, e o container só os lê: cada lançamento continua enviando os pacotes para lá.

### No Dokploy

Serviço do tipo Compose, ligado a este repositório:

- Branch `master`, Compose Path `apps/site/deploy/compose.yml`, Auto Deploy ligado, Watch Paths `apps/site/**`.
- Domains: `useraya.io` e `www.useraya.io`, serviço `site`, porta 80, HTTPS com Let's Encrypt.
