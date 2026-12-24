# Site da Raya

Página da Raya (useraya.io), em inglês e português no mesmo endereço.

São arquivos estáticos: `index.html` e a pasta `assets/`. Não tem build, framework nem nada carregado de fora; as fontes (Red Hat Display e JetBrains Mono) estão em `assets/fonts`. `inter.woff2` é usada por `privacy.html` e `code-signing.html`.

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

`assets/app/{lanes,tabs,canvas}-{en,pt}.webp`, 1800x1080, tiradas da prévia do app com dados de exemplo. A página só baixa a tela que está à mostra, no idioma escolhido. `assets/og.jpg` é a imagem que aparece ao compartilhar o link.

## Publicar

Suba a mudança na `master`: o workflow `Publish the site` (`.github/workflows/deploy-site.yml`) envia as páginas e a pasta `assets/` para o servidor e confere o useraya.io. Também dá para rodar pela aba Actions. Ele não toca em `/download/` nem em `/updates/` e não apaga nada.

Mudou `site.css` ou `site.js` sem lançar versão nova? Troque o `?v=` deles no `index.html`; o `scripts/release.ps1` faz isso a cada versão.

### Configurar (uma vez)

1. Copie `deploy/receive.sh` para `/usr/local/bin/raya-site-receive` no servidor, com permissão 755. Mudou esse arquivo? Copie de novo: o workflow não o atualiza.
2. Crie uma chave só para isso (`ssh-keygen -t ed25519 -N "" -f raya-site-deploy`) e ponha a parte pública no `authorized_keys` do servidor, presa a esse script:

   ```
   restrict,command="/usr/local/bin/raya-site-receive" ssh-ed25519 AAAA... raya-site-deploy
   ```

3. Cadastre os segredos em Settings > Secrets and variables > Actions:
   - `SITE_SSH_KEY`: a chave privada, inteira. Depois apague o arquivo.
   - `SITE_SSH_HOST`: `usuario@ip` do servidor (o IP, porque o domínio passa pelo Cloudflare).
   - `SITE_SSH_KNOWN_HOSTS`: a linha do servidor, já conferida, do seu `known_hosts`.
   - `SITE_SSH_PORT`: só se a porta não for a 22.
