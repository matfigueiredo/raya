// Sample plans for the browser preview: `?view=plan`, `plan-questions`, `plan-rasante`,
// `plan-answer`, `plan-delivered`, `plan-tasks`, `plan-running`, `plan-found` and `plan-change`. `raias` has one running.
import type { Deal, Deals, Plan, PlanTask } from "./api";

export function samplePlan(view: string, L: (pt: string, en: string) => string): Plan | null {
  if (!view.startsWith("plan") && view !== "raias") return null;
  const ask = L("Quero cupom de desconto no checkout. O time de vendas cria o cupom e o cliente usa na hora de pagar.", "I want discount coupons at checkout. Sales creates the coupon and the customer uses it when paying.");
  const plan: Plan = {
    id: "plan1",
    project_id: "p1",
    title: L("Cupom de desconto", "Discount coupons"),
    ask,
    skill: "mergulho",
    lang: "pt",
    agent: "claude",
    lead: "lead",
    phase: "talking",
    created_at: 0,
    known: [
      { text: L("O total do pedido é calculado no servidor", "The order total is computed on the server"), source: "src/api/orders.ts:88" },
      { text: L("O checkout aceita Pix e cartão", "Checkout takes Pix and cards"), source: "src/checkout/PaymentStep.tsx" },
    ],
    assumed: [{ text: L("Cupom vale só para usuário logado", "Coupons need a signed-in user"), source: "" }],
    open: [{ text: L("Quem cria os cupons", "Who creates the coupons"), source: "" }],
    questions: [],
    change: "",
    proofs: [],
    tests: ["npx vitest run"],
    out: [],
    tasks: [],
    finding: null,
    proposal: null,
    talk: [],
    before: 0,
    context: [
      { id: "n1", text: L("Regras de cupom que o time de vendas usa: https://docs.shop.dev/cupons", "The coupon rules sales works with: https://docs.shop.dev/coupons"), files: [], private: false },
      { id: "n3", text: L("Lembrar de avisar o time de vendas quando for ao ar.", "Remember to tell sales when it goes live."), files: [], private: true },
      { id: "n2", text: L("O campo tem que ficar igual a este print.", "The field has to look like this screenshot."), files: ["/home/dev/.raya/context/checkout.png"], private: false },
    ],
  };
  if (view === "plan") return plan;
  if (view === "plan-answer") {
    const asked = L("Sobre o que é esse projeto? Preciso entender primeiro", "What is this project about? I need to understand it first");
    return {
      ...plan,
      title: asked,
      ask: asked,
      skill: "rasante",
      known: [],
      assumed: [],
      open: [],
      context: [],
      talk: [
        {
          user: false,
          text: L(
            "É a loja virtual da **shop-web**: catálogo, carrinho, checkout e o painel de quem vende.\n\n## As partes principais\n- Loja, em `src/app`\n- API de pedidos, em `src/api/orders.ts`: calcula preço, frete e estoque\n- Painel de vendas, em `src/admin`\n\nO checkout é a parte com mais regras. Eu começaria por ele.",
            "It is the **shop-web** store: catalogue, cart, checkout and the panel for whoever sells.\n\n## The main parts\n- Store, in `src/app`\n- Orders API, in `src/api/orders.ts`: price, shipping and stock\n- Sales panel, in `src/admin`\n\nCheckout has the most rules. I would start there.",
          ),
        },
      ],
    };
  }
  const questions = [
    {
      id: "q1",
      text: L("Dois cupons podem ser usados no mesmo pedido?", "Can two coupons be used on the same order?"),
      options: [
        { text: L("Não, um por pedido", "No, one per order"), note: L("Mais simples de explicar", "Easier to explain") },
        { text: L("Sim, somando os descontos", "Yes, adding up the discounts"), note: "" },
      ],
      recommended: 0,
      answer: null,
    },
    {
      id: "q2",
      text: L("Onde o time de vendas cria o cupom?", "Where does sales create the coupon?"),
      options: [
        { text: L("Em uma tela no painel", "On a screen in the admin panel"), note: "" },
        { text: L("Em uma planilha importada", "In an imported spreadsheet"), note: L("Sem tela nova", "No new screen") },
      ],
      recommended: 0,
      answer: null,
    },
  ];
  if (view === "plan-questions") return { ...plan, questions };
  if (view === "plan-rasante" || view === "plan-delivered") {
    const small: Plan = {
      ...plan,
      title: L("Botão de limpar o carrinho", "Clear cart button"),
      ask: L("Coloca um botão para limpar o carrinho", "Add a button to clear the cart"),
      skill: "rasante",
      phase: "ready",
      known: [{ text: L("O carrinho fica em useCart", "The cart lives in useCart"), source: "src/cart/useCart.ts" }],
      assumed: [],
      open: [],
      change: L("Um botão no fim do carrinho tira todos os itens. Antes de tirar, ele pergunta.", "A button at the end of the cart removes every item. It asks first."),
      proofs: [
        L("Clicar e confirmar deixa o carrinho vazio, também depois de recarregar", "Clicking and confirming leaves the cart empty, also after reloading"),
        L("Cancelar não tira nada", "Cancelling removes nothing"),
      ],
      out: [{ text: L("Desfazer depois de limpar", "Undo after clearing"), source: "" }],
    };
    if (view === "plan-rasante") return small;
    const report = L(
      "O carrinho ganhou o botão **Limpar**, no fim da lista. Ele pergunta antes de tirar os itens.\n\n## O que provei\n- Clicar e confirmar deixa o carrinho vazio, também depois de recarregar: `cart.test.ts`\n- Cancelar não tira nada: `cart.test.ts`\n\n## O que não conferi\n- O botão em telas de celular",
      "The cart has a **Clear** button at the end of the list. It asks before removing anything.\n\n## What I proved\n- Clicking and confirming leaves the cart empty, also after reloading: `cart.test.ts`\n- Cancelling removes nothing: `cart.test.ts`\n\n## What I did not check\n- The button on phone screens",
    );
    return { ...small, phase: "running", talk: [{ user: false, text: report }] };
  }
  const t = (key: string, title: string, what: string, proofs: string[], after: string[] = [], more: Partial<PlanTask> = {}): PlanTask => ({ key, title, what, proofs, after, agent: "claude", task_id: null, base: "", landed: false, ...more });
  const list = [
    t("apply", L("Aplicar cupom no pedido", "Apply a coupon to an order"), L("Guardar o cupom e calcular o desconto no servidor.", "Store the coupon and compute the discount on the server."), [L("Um cupom de 10% em R$ 200 cobra R$ 180", "A 10% coupon on $200 charges $180"), L("Cupom vencido é recusado", "An expired coupon is refused")]),
    t("admin", L("Criar cupom no painel", "Create a coupon in the admin panel"), L("Uma tela para vendas criar, pausar e ver usos.", "A screen for sales to create, pause and see uses."), [L("Um cupom criado aparece na lista", "A created coupon shows in the list")], [], { agent: "codex" }),
    t("checkout", L("Campo de cupom no checkout", "Coupon field at checkout"), L("O cliente digita o código e vê o novo total antes de pagar.", "The customer types the code and sees the new total before paying."), [L("O total muda na tela sem recarregar", "The total changes on screen without reloading")], ["apply"]),
  ];
  const answered = questions.map((q) => ({ ...q, answer: q.options[0].text }));
  if (view === "plan-tasks") return { ...plan, phase: "ready", questions: answered, tasks: list };
  const running = list.map((x, i) => ({ ...x, task_id: `pt${i + 1}`, landed: view !== "plan-found" && i === 0, report: i === 0 ? L("O cupom vale no servidor.\n\n- 10% em R$ 200 cobra R$ 180\n- Cupom vencido é recusado", "The coupon works on the server.\n\n- 10% on $200 charges $180\n- An expired coupon is refused") : "", after: x.after }));
  const live: Plan = { ...plan, phase: "running", questions: answered, tasks: running };
  const question = {
    id: "found",
    text: L("O desconto vale também para o frete?", "Does the discount apply to shipping too?"),
    options: [
      { text: L("Não, só para os produtos", "No, only to the products"), note: "" },
      { text: L("Sim, para o total", "Yes, to the total"), note: "" },
    ],
    recommended: 0,
    answer: null,
  };
  if (view === "plan-found") return { ...live, finding: { by: "pt1", found: L("O frete é somado depois, em outro serviço.", "Shipping is added later, in another service."), question } };
  if (view === "plan-change")
    return {
      ...live,
      proposal: [
        { ...running[0] },
        { ...running[2], what: L("O cliente digita o código e vê produtos, desconto e frete.", "The customer types the code and sees products, discount and shipping.") },
        t("shipping", L("Mostrar o frete separado", "Show shipping separately"), "", [], ["apply"]),
      ],
    };
  return live;
}

/** `?view=deals`: one of each kind. `raias` shows their line on the board. */
export function sampleDeals(view: string, L: (pt: string, en: string) => string): Deals {
  const none: Deals = { list: [], asks: [], checking: [] };
  if (view !== "deals" && view !== "raias") return none;
  const proof = {
    file: "tests/coupon.test.ts",
    test: `it("${L("recusa cupom vencido", "refuses an expired coupon")}", () => {\n  const order = apply("NATAL10", { on: "2027-01-02" });\n  expect(order.total).toBe(100);\n});`,
    red_said: "AssertionError: expected 90 to be 100",
  };
  const deal = (id: string, plan: string, text: string, state: Deal["state"], more: Partial<Deal> = {}): Deal => ({
    id, project_id: "p1", plan_id: plan, plan, text, state, proof, look: null, said: "", broke: null, sent: null, helper: "t5", ...more,
  });
  const [coupon, pix, login] = [L("Cupom de desconto", "Discount coupons"), L("Pagamento via Pix", "Pix payment"), L("Corrigir loop no login", "Fix the login loop")];
  return {
    ...none,
    list: [
      deal("d1", login, L("Sessão vencida volta para o login uma vez só", "An expired session goes back to login only once"), "holds"),
      deal("d2", pix, L("Pix pago libera o pedido sozinho", "A paid Pix releases the order by itself"), "sent", { sent: "t1" }),
      deal("d3", pix, L("Pagamento avisado duas vezes conta uma vez só", "A payment announced twice counts once"), "unproven", { proof: null }),
      deal("d4", pix, L("Recibo sai em PDF", "The receipt comes as a PDF"), "retired"),
      deal("d5", coupon, L("Cupom vencido avisa e não desconta", "An expired coupon warns and gives no discount"), "broken", {
        said: "AssertionError: expected 90 to be 100\n  at tests/coupon.test.ts:14:23",
        broke: { task: L("Frete grátis acima de R$ 200", "Free shipping over $50"), subject: "" },
      }),
      deal("d6", coupon, L("Cupom válido desconta do total dos produtos", "A valid coupon is taken off the products' total"), "holds"),
      deal("d7", coupon, L("O aviso aparece logo abaixo do campo", "The warning shows right below the field"), "look", { proof: null, look: { ok: null } }),
    ],
  };
}
