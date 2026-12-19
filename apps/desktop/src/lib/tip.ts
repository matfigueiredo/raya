// A small, smooth tooltip: `use:tip={"Text"}`. One shared element; shows after a short pause.
let el: HTMLDivElement | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;

function bubble(): HTMLDivElement {
  if (!el) {
    el = document.createElement("div");
    el.className = "raya-tip";
    el.setAttribute("role", "tooltip");
    document.body.appendChild(el);
  }
  return el;
}

function hide() {
  clearTimeout(timer);
  el?.classList.remove("on");
}

export function tip(node: HTMLElement, text: string) {
  let current = text;
  if (!node.getAttribute("aria-label")) node.setAttribute("aria-label", text);
  const show = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const b = bubble();
      b.textContent = current;
      const r = node.getBoundingClientRect();
      const w = b.offsetWidth;
      let x = r.left + r.width / 2 - w / 2;
      x = Math.max(8, Math.min(innerWidth - w - 8, x));
      const below = r.bottom + 8 + b.offsetHeight < innerHeight;
      b.style.left = `${x}px`;
      b.style.top = below ? `${r.bottom + 8}px` : `${r.top - b.offsetHeight - 8}px`;
      b.classList.add("on");
    }, 450);
  };
  node.addEventListener("pointerenter", show);
  node.addEventListener("pointerleave", hide);
  node.addEventListener("pointerdown", hide);
  return {
    update(next: string) {
      current = next;
    },
    destroy() {
      hide();
      node.removeEventListener("pointerenter", show);
      node.removeEventListener("pointerleave", hide);
      node.removeEventListener("pointerdown", hide);
    },
  };
}
