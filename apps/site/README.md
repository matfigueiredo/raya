# Site do Raya

Landing page do Raya, em inglês e português na mesma página.

São arquivos estáticos puros: `index.html` e a pasta `assets/` (CSS, JS e SVG). Não tem build, não tem framework e não tem dependência de JavaScript externa. As fontes (Inter e JetBrains Mono) vêm do Google Fonts.

## Ver localmente

Dá pra abrir o `index.html` direto no navegador. Se preferir um servidor local (mais parecido com o nginx):

```bash
cd apps/site
python -m http.server 8080
# abra http://localhost:8080
```

Para forçar um idioma: `?lang=pt` ou `?lang=en` no fim do endereço.

## Idiomas

Todos os textos ficam no dicionário `STRINGS` em `assets/site.js` (chaves `en` e `pt`). O HTML traz o inglês como reserva para quem estiver sem JavaScript; cada elemento traduzível tem um `data-i18n="chave"`.

O idioma é escolhido nesta ordem: parâmetro `?lang=`, escolha salva no `localStorage` (botão EN / PT), idioma do navegador (`pt*` vira português, o resto fica em inglês).

## Publicar

Copiar a pasta inteira (menos `preview/` e este README, se quiser) para o diretório servido pelo nginx. Os caminhos são todos relativos.

## Demonstração da janela (hero)

A janela do app no topo da página alterna sozinha entre **Abas** e **Tela livre**, em loop de 10 s, com um cursor desenhado. É tudo HTML/CSS/JS (função `frame(t)` em `assets/site.js`), sem vídeo.

- Clicar em "Abas" / "Tela livre" troca de verdade e para a animação automática.
- Com "reduzir movimento" ligado no sistema, não há animação automática; só o clique.
- A animação pausa quando a janela sai da tela.

## Pendências

- Os botões "Follow the project" / "Acompanhar o projeto" apontam para `#`. Trocar pelo link certo quando houver (procure `TODO: project link` no `index.html`).
- `preview/` guarda capturas de tela e o GIF da demonstração para revisão; não precisa ir para o servidor.
