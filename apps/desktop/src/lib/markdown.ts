// A small Markdown reader for the notes beside the terminals. Everything from the file is
// escaped first: a note an agent wrote must never run as part of the app. Only what notes
// use is drawn (headings, lists, tasks, quotes, code, links, emphasis, rules); anything
// else shows as the text it is.

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

/** Inline marks. Code spans and links become finished HTML first and are set aside, so no
 *  later rule ever looks inside them (a URL in an href must never be matched again). */
function inline(raw: string): string {
  const kept: string[] = [];
  const keep = (html: string) => `\u0000${kept.push(html) - 1}\u0000`;
  const link = (url: string, label: string) => keep(`<a href="${esc(url)}" data-url="${esc(url)}">${label}</a>`);
  let s = raw
    .replace(/\u0000/g, "")
    .replace(/`([^`]+)`/g, (_, c: string) => keep(`<code>${esc(c)}</code>`))
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s()]+)\)/g, (_, label: string, url: string) => link(url, esc(label)))
    .replace(/(^|[\s(])(https?:\/\/[^\s<>()"']+[^\s<>()"'.,;:!?])/g, (_, pre: string, url: string) => pre + link(url, esc(url)));
  s = esc(s)
    .replace(/\*\*([^*]+)\*\*|__([^_]+)__/g, (_, a?: string, b?: string) => `<strong>${a ?? b}</strong>`)
    .replace(/(^|[^*\w])\*([^*\s][^*]*?)\*(?!\w)/g, "$1<em>$2</em>")
    .replace(/(^|[^_\w])_([^_\s][^_]*?)_(?!\w)/g, "$1<em>$2</em>")
    .replace(/~~([^~]+)~~/g, "<del>$1</del>");
  // Twice: a link's label may hold a code span.
  for (let i = 0; i < 2; i++) s = s.replace(/\u0000(\d+)\u0000/g, (_, n: string) => kept[+n]);
  return s;
}

/** The note as HTML. A task item carries `data-line`, the line of the source it stands for,
 *  so ticking it in the view can tick it in the file. */
export function renderMarkdown(src: string): string {
  const lines = src.replace(/\r\n?/g, "\n").split("\n");
  const out: string[] = [];
  let para: string[] = [];
  // Open lists, from the outermost: their kind and how far in their items start.
  const lists: { tag: "ul" | "ol"; indent: number }[] = [];
  const flush = () => {
    if (para.length) out.push(`<p>${para.map(inline).join("<br>")}</p>`);
    para = [];
  };
  const closeLists = (to = 0) => {
    while (lists.length > to) out.push(`</li></${lists.pop()!.tag}>`);
  };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const fence = line.match(/^\s*(```|~~~)/);
    if (fence) {
      flush();
      closeLists();
      const body: string[] = [];
      while (++i < lines.length && !lines[i].trimStart().startsWith(fence[1])) body.push(lines[i]);
      out.push(`<pre><code>${esc(body.join("\n"))}</code></pre>`);
      continue;
    }
    if (!line.trim()) {
      flush();
      // A blank line inside a list keeps it open when the list goes on after it.
      if (lists.length && !/^\s*([-*+]|\d+[.)])\s/.test(lines[i + 1] ?? "")) closeLists();
      continue;
    }
    const h = line.match(/^(#{1,6})\s+(.*?)\s*#*\s*$/);
    if (h) {
      flush();
      closeLists();
      out.push(`<h${h[1].length}>${inline(h[2])}</h${h[1].length}>`);
      continue;
    }
    if (/^\s{0,3}([-*_])(\s*\1){2,}\s*$/.test(line)) {
      flush();
      closeLists();
      out.push("<hr>");
      continue;
    }
    const q = line.match(/^\s*>\s?(.*)$/);
    if (q) {
      flush();
      closeLists();
      const body = [q[1]];
      while (i + 1 < lines.length && /^\s*>/.test(lines[i + 1])) body.push(lines[++i].replace(/^\s*>\s?/, ""));
      out.push(`<blockquote>${body.map(inline).join("<br>")}</blockquote>`);
      continue;
    }
    const li = line.match(/^(\s*)([-*+]|\d+[.)])\s+(.*)$/);
    if (li) {
      flush();
      const indent = li[1].replace(/\t/g, "  ").length;
      const tag = /\d/.test(li[2]) ? "ol" : "ul";
      while (lists.length && lists[lists.length - 1].indent > indent) closeLists(lists.length - 1);
      const top = lists[lists.length - 1];
      if (!top || indent > top.indent) {
        lists.push({ tag, indent });
        out.push(`<${tag}>`);
      } else if (top.tag !== tag) {
        closeLists(lists.length - 1);
        lists.push({ tag, indent });
        out.push(`<${tag}>`);
      } else out.push("</li>");
      const task = li[3].match(/^\[([ xX])\]\s*(.*)$/);
      out.push(
        task
          ? `<li class="task"><input type="checkbox" data-line="${i}"${task[1] === " " ? "" : " checked"}><span>${inline(task[2])}</span>`
          : `<li>${inline(li[3])}`,
      );
      continue;
    }
    if (lists.length && /^\s+\S/.test(line)) {
      // A wrapped item: its text goes on in the same item.
      out.push(` ${inline(line.trim())}`);
      continue;
    }
    closeLists();
    para.push(line.trim());
  }
  flush();
  closeLists();
  return out.join("");
}

/** Ticks or unticks the task on `line`. */
export function toggleTask(src: string, line: number): string {
  const lines = src.split("\n");
  lines[line] = lines[line]?.replace(/^(\s*(?:[-*+]|\d+[.)])\s+)\[([ xX])\]/, (_, pre: string, mark: string) => `${pre}[${mark === " " ? "x" : " "}]`) ?? "";
  return lines.join("\n");
}

/** The source drawn with its marks coloured, for the layer behind the text being edited.
 *  Same characters, same lines: only spans are added. */
export function highlightMarkdown(src: string): string {
  // A very long note is drawn plain: colouring it on every key would slow typing down.
  if (src.length > 200_000) return esc(src) + "\n";
  let inFence = false;
  return (
    src
      .split("\n")
      .map((line) => {
        if (/^\s*(```|~~~)/.test(line)) {
          inFence = !inFence;
          return `<span class="m">${esc(line)}</span>`;
        }
        if (inFence) return `<span class="c">${esc(line)}</span>`;
        if (/^#{1,6}\s/.test(line)) return `<span class="h">${esc(line)}</span>`;
        if (/^\s*>/.test(line)) return `<span class="q">${esc(line)}</span>`;
        let s = esc(line).replace(/^(\s*)([-*+]|\d+[.)])(\s+)(\[[ xX]\])?/, (_, a: string, b: string, c: string, d?: string) => `${a}<span class="m">${b}</span>${c}${d ? `<span class="k">${d}</span>` : ""}`);
        s = s.replace(/`[^`]+`/g, (m) => `<span class="c">${m}</span>`).replace(/\*\*[^*]+\*\*/g, (m) => `<span class="b">${m}</span>`);
        return s;
      })
      .join("\n") + "\n"
  );
}
