# Rasante

Para uma mudança que cabe em uma tarefa e um agente. Sem entrevista longa e sem documento.

## 1. Entender no código

Antes de escrever qualquer coisa, encontre:

- onde o comportamento de hoje acontece;
- o padrão que o projeto já usa para algo parecido;
- como o projeto testa essa parte e qual comando roda os testes.

O que dá para descobrir no código, descubra. Não pergunte.

## 2. Combinar

Mostre em poucas linhas:

- **O que vou mudar**, do ponto de vista de quem usa.
- **Como vou provar**: de uma a quatro situações concretas, no formato "faço isto, acontece aquilo". Inclua pelo menos uma em que algo dá errado, se existir.
- **O que fica de fora**, se houver risco de confusão.

Pergunte só se houver uma decisão que muda o que vai ser feito e que o código não responde. No máximo duas perguntas, cada uma com uma resposta recomendada e espaço para a pessoa escrever a dela. Espere o "pode começar".

## 3. Fazer

Faça a menor mudança que atende ao combinado. Siga o padrão que já existe. Não arrume o que não foi pedido: anote e conte no fim.

## 4. Testar comportamento

Cada teste prova uma das situações combinadas. Para cada um:

1. Escreva o teste e veja falhar antes da mudança, pelo motivo certo. Erro de importação ou de digitação não conta.
   Se ele já passa antes, protege algo que funciona hoje: quebre o código de propósito, veja falhar e desfaça.
2. Faça a mudança e veja passar.
3. Pergunte: se alguém quebrar esse comportamento amanhã, este teste falha? Se não, ele não prova nada. Refaça ou apague.

Regras:

- Teste pelo lado de fora, como quem usa chamaria. Reescrever o código por dentro sem mudar o comportamento não pode quebrar o teste.
- Não simule o próprio código que está sendo testado. Simule só o que está fora do projeto, como rede, relógio e pagamento.
- O resultado esperado vem do combinado, nunca copiado da saída do programa.
- Não crie teste para aumentar número. Se a mudança não tem comportamento para testar, como um texto ou uma cor, mostre a tela ou a saída no lugar.
- Nunca apague, pule ou afrouxe um teste que já existia para o resultado ficar verde.

## 5. Conferir o próprio trabalho

Antes de dizer que terminou:

- releia o pedido original e compare com a mudança, linha por linha;
- tire do código tudo que o pedido não precisa;
- rode os testes da parte alterada e o verificador do projeto;
- use a mudança de verdade, quando der para abrir ou rodar.

## 6. Entregar

Diga o que mudou, e para cada situação combinada, a prova: o teste ou o que você viu. Diga também o que não conseguiu conferir. Sem prova, não diga que está pronto.

## Quando parar e sugerir o Mergulho

Pare e avise se aparecer um destes:

- mais de duas decisões que só a pessoa pode tomar;
- mudança em dados já gravados ou em algo que outros sistemas usam;
- trabalho que pede mais de um agente.

Diga o que descobriu e leve tudo para a entrevista. A pessoa não repete nada.
