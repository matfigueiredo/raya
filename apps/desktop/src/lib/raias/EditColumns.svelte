<script lang="ts">
  // "Editar colunas": a project's lanes, their colors and the rule that brings cards to each.
  import Modal from "../Modal.svelte";
  import type { Column, ColumnRule, Project } from "../api";
  import { t } from "../i18n.svelte";

  interface Props {
    project: Project;
    columns: Column[];
    onClose: () => void;
    onSave: (columns: Column[]) => Promise<void>;
  }
  let { project, columns, onClose, onSave }: Props = $props();

  const COLORS = ["#9aa3b2", "#9ec0f5", "#f2b661", "#7dd3a8", "#6b7380", "#d6c2f8", "#f28b82", "#a3e0e5"];
  const RULES: (ColumnRule | null)[] = ["note", "working", "waiting", "done", null];
  const defaultName = (id: string) => {
    const k = `raias.col.${id}`;
    const v = t(k as never);
    return v === k ? "" : v;
  };

  // Default columns keep an empty stored name (shown translated); a rename stores the text.
  let rows = $state(columns.map((c) => ({ ...c, label: c.name || defaultName(c.id) })));
  let picking = $state<number | null>(null);
  let busy = $state(false);
  let error = $state("");

  let dupRule = $derived.by(() => {
    const seen = new Set<string>();
    for (const r of rows) {
      if (!r.rule) continue;
      if (seen.has(r.rule)) return true;
      seen.add(r.rule);
    }
    return false;
  });
  let emptyName = $derived(rows.some((r) => !r.label.trim()));

  function moveRow(i: number, by: number) {
    const j = i + by;
    if (j < 0 || j >= rows.length) return;
    picking = null;
    [rows[i], rows[j]] = [rows[j], rows[i]];
  }
  function add() {
    rows.push({ id: "", name: "", color: COLORS[(rows.length + 5) % COLORS.length], rule: null, label: t("raias.cols.newName") });
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (busy || dupRule || emptyName || !rows.length) return;
    busy = true;
    error = "";
    try {
      await onSave(
        rows.map((r) => ({
          id: r.id,
          color: r.color,
          rule: r.rule,
          name: r.id && r.label.trim() === defaultName(r.id) ? "" : r.label.trim(),
        })),
      );
      onClose();
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t("raias.cols.title", { name: project.name })} width={680} {onClose}>
  <form onsubmit={save}>
    <p class="lead">{t("raias.cols.lead")}</p>
    <div class="grid head" aria-hidden="true">
      <span></span><span>{t("raias.cols.color")}</span><span>{t("raias.cols.name")}</span><span>{t("raias.cols.when")}</span><span></span>
    </div>
    <ol>
      {#each rows as row, i (row)}
        <li class="grid">
          <span class="order">
            <button type="button" aria-label={t("raias.cols.up")} disabled={i === 0} onclick={() => moveRow(i, -1)}>▲</button>
            <button type="button" aria-label={t("raias.cols.down")} disabled={i === rows.length - 1} onclick={() => moveRow(i, 1)}>▼</button>
          </span>
          <span class="pick">
            <button type="button" class="swatch" style="background:{row.color}" aria-label={t("raias.cols.color")} aria-expanded={picking === i} onclick={() => (picking = picking === i ? null : i)}></button>
            {#if picking === i}
              <span class="palette" role="radiogroup" aria-label={t("raias.cols.color")}>
                {#each COLORS as c (c)}
                  <button type="button" role="radio" aria-checked={row.color === c} aria-label={c} class="swatch" style="background:{c}" onclick={() => ((row.color = c), (picking = null))}></button>
                {/each}
              </span>
            {/if}
          </span>
          <input class="field" aria-label={t("raias.cols.name")} bind:value={row.label} maxlength="40" />
          <select class="field" aria-label={t("raias.cols.when")} bind:value={row.rule}>
            {#each RULES as r (r ?? "manual")}<option value={r}>{t(`raias.rule.${r ?? "manual"}` as never)}</option>{/each}
          </select>
          <button type="button" class="del" aria-label={t("raias.cols.delete")} disabled={rows.length === 1} onclick={() => ((picking = null), rows.splice(i, 1))}>×</button>
        </li>
      {/each}
    </ol>
    <button type="button" class="addcol" disabled={rows.length >= 12} onclick={add}>+ {t("raias.cols.add")}</button>
    <p class="hint">{t("raias.cols.deleteMoves")}</p>
    {#if dupRule}<p class="hint warn">{t("raias.cols.dupRule")}</p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      <button type="button" class="btn ghost" onclick={onClose}>{t("common.cancel")}</button>
      <button type="submit" class="btn primary" disabled={busy || dupRule || emptyName}>{t("raias.cols.save")}</button>
    </div>
  </form>
</Modal>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .lead {
    margin: -4px 0 6px;
    color: var(--muted);
    line-height: 1.5;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .grid {
    display: grid;
    grid-template-columns: 22px 26px minmax(0, 1fr) 230px 30px;
    gap: 10px;
    align-items: center;
  }
  .head {
    padding: 0 8px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--muted);
  }
  li.grid {
    padding: 7px 8px;
    border-radius: 9px;
    background: var(--raised);
  }
  .order {
    display: flex;
    flex-direction: column;
  }
  .order button,
  .del {
    border: 0;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
    font-size: 9px;
    line-height: 1.3;
  }
  .order button:disabled,
  .del:disabled {
    opacity: 0.3;
    cursor: default;
  }
  .del {
    font-size: 17px;
  }
  .pick {
    position: relative;
  }
  .swatch {
    width: 20px;
    height: 20px;
    padding: 0;
    border: 2px solid var(--line-2);
    border-radius: 50%;
    cursor: pointer;
  }
  .swatch[aria-checked="true"] {
    border-color: var(--text);
  }
  .palette {
    position: absolute;
    top: 28px;
    left: -6px;
    z-index: 3;
    display: grid;
    grid-template-columns: repeat(4, 20px);
    gap: 8px;
    padding: 8px;
    border: 1px solid var(--line-2);
    border-radius: 9px;
    background: var(--panel-2);
  }
  .field {
    padding: 6px 8px;
    font-size: 13px;
  }
  .addcol {
    align-self: flex-start;
    padding: 7px 12px;
    border: 1px dashed var(--line-2);
    border-radius: 8px;
    background: transparent;
    color: var(--text-2);
    font: inherit;
    cursor: pointer;
  }
  .hint {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
  }
  .hint.warn {
    color: var(--amber);
  }
  .error {
    margin: 0;
    padding: 10px 12px;
    border-radius: 8px;
    background: #2a1716;
    color: var(--red);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding-top: 6px;
  }
</style>
