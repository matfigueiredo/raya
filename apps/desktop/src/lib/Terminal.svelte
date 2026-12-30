<script lang="ts">
  import { onMount } from "svelte";
  import { Channel } from "@tauri-apps/api/core";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { WebglAddon } from "@xterm/addon-webgl";
  import { WebLinksAddon } from "@xterm/addon-web-links";
  import "@xterm/xterm/css/xterm.css";
  import { api, errorText } from "./api";
  import { isPreview } from "./env";
  import { feed } from "./feed";
  import { settings, termFontStack } from "./settings.svelte";
  import { t } from "./i18n.svelte";

  interface Props {
    termId: string;
    /** Visible and sized (in tabs mode: the active tab; in canvas mode: always). */
    visible: boolean;
    /** Takes keyboard focus when it becomes visible. */
    focus?: boolean;
    /** Starts the process once the terminal knows its size. */
    start: (cols: number, rows: number, channel: Channel<unknown>) => Promise<void>;
    /** Canvas zoom: the font grows and shrinks with the pane, so text stays sharp and selectable. */
    scale?: number;
    /** Enter was typed here (a command was run). */
    onSubmit?: () => void;
    /** The process could not start. */
    onFailed?: () => void;
    /** Changes when the keyboard should come back here (a dialog or the palette closed). */
    refocus?: number;
    /** Saves a pasted image where the terminal's programs can read it; answers its path there
     *  ("" when it could not). Without it, images are not pasted. */
    saveImage?: (bytes: Uint8Array, ext: string) => Promise<string>;
  }
  let { termId, visible, focus = false, start, scale = 1, onSubmit, onFailed, refocus = 0, saveImage }: Props = $props();

  /** An image from the clipboard: agents take an image by its path, so it is saved and the
   *  path is what gets pasted. */
  async function pasteImage(blob: Blob) {
    if (!saveImage) return;
    const ext = (blob.type.split("/")[1] ?? "png").replace("jpeg", "jpg").replace(/[^a-z0-9]/g, "") || "png";
    const path = await saveImage(new Uint8Array(await blob.arrayBuffer()), ext);
    if (path) term?.paste(path + " ");
  }
  /** The clipboard holds no text: an image, maybe (a screenshot). */
  async function pasteClipboardImage() {
    if (!saveImage || !navigator.clipboard.read) return;
    for (const item of await navigator.clipboard.read()) {
      const type = item.types.find((ty) => ty.startsWith("image/"));
      if (type) return pasteImage(await item.getType(type));
    }
  }
  const fontSize = (base: number, z: number) => Math.max(4, Math.round(base * z * 4) / 4);

  let host: HTMLDivElement;

  function openLink(uri: string) {
    if (/^https?:\/\//i.test(uri)) api.openUrl(uri).catch(() => {});
  }
  let term: Terminal | undefined;
  let fit: FitAddon | undefined;

  /** Fits the grid to the pane, so no line or column is ever cut off; tells the program only if
   *  its size changed. Keeps the view at the bottom (where the agent's input box is) when it was there. */
  function refit() {
    if (!term || !fit || !host || host.offsetParent === null || host.clientWidth < 20) return;
    try {
      const buf = term.buffer.active;
      const atBottom = buf.viewportY >= buf.baseY;
      const before = `${term.cols}x${term.rows}`;
      fit.fit();
      if (`${term.cols}x${term.rows}` !== before) api.ptyResize(termId, term.cols, term.rows).catch(() => {});
      if (atBottom) term.scrollToBottom();
      term.refresh(0, term.rows - 1);
    } catch {
      /* not laid out yet */
    }
  }

  /** Size or zoom changes come in bursts (dragging, Ctrl+wheel): fit once they settle. */
  let settleTimer: ReturnType<typeof setTimeout> | undefined;
  function refitSoon(ms = 140) {
    clearTimeout(settleTimer);
    settleTimer = setTimeout(refit, ms);
  }

  $effect(() => {
    if (visible && term) {
      requestAnimationFrame(() => {
        refit();
        if (focus) term?.focus();
      });
    }
  });

  // The keyboard can move between terminals that stay on screen (a split view, the canvas):
  // only focus then, without fitting the grid again.
  $effect(() => {
    void refocus;
    if (focus && visible && term) {
      requestAnimationFrame(() => {
        if (focus && !host.contains(document.activeElement)) term?.focus();
      });
    }
  });

  // Font settings and canvas zoom apply live: the font follows the zoom right away, and the
  // grid is fitted to the pane once the zoom settles (at most one resize per zoom gesture).
  $effect(() => {
    const family = termFontStack(settings.term_font);
    const size = fontSize(settings.term_font_size, scale);
    if (!term) return;
    if (term.options.fontFamily !== family) term.options.fontFamily = family;
    if (term.options.fontSize !== size) term.options.fontSize = size;
    refitSoon();
  });

  onMount(() => {
    term = new Terminal({
      fontFamily: termFontStack(settings.term_font),
      fontSize: fontSize(settings.term_font_size, scale),
      lineHeight: 1.2,
      cursorBlink: true,
      scrollback: 5000,
      allowProposedApi: true,
      // Links an agent prints as hyperlinks (OSC 8) open in the browser on click, with no
      // confirmation (the default asks, then the webview refuses to open a window).
      linkHandler: { activate: (_e, uri) => openLink(uri), allowNonHttpProtocols: false },
      theme: {
        background: "#0B0D10",
        foreground: "#C9CED6",
        cursor: "#7DD3A8",
        cursorAccent: "#0B0D10",
        selectionBackground: "#2E4A3C",
        black: "#1A1D23",
        red: "#F28B82",
        green: "#7DD3A8",
        yellow: "#F2B661",
        blue: "#79A8F2",
        magenta: "#C3A6F5",
        cyan: "#7ACFD6",
        white: "#C9CED6",
        brightBlack: "#5B6472",
        brightRed: "#F6A59E",
        brightGreen: "#A6E6C4",
        brightYellow: "#F7CB8A",
        brightBlue: "#9EC0F5",
        brightMagenta: "#D6C2F8",
        brightCyan: "#A3E0E5",
        brightWhite: "#E6E8EB",
      },
    });
    fit = new FitAddon();
    term.loadAddon(fit);
    // Plain http(s) addresses in the output open on click too.
    term.loadAddon(new WebLinksAddon((_e, uri) => openLink(uri)));
    term.open(host);
    if (!isPreview) {
      try {
        const webgl = new WebglAddon();
        webgl.onContextLoss(() => webgl.dispose());
        term.loadAddon(webgl);
      } catch {
        /* falls back to the DOM renderer */
      }
    }
    try {
      fit.fit();
    } catch {
      /* hidden at mount */
    }

    const output = feed(term, (bytes) => api.ptyShown(termId, bytes).catch(() => {}));
    const channel = new Channel<unknown>();
    channel.onmessage = (data) => {
      if (data instanceof ArrayBuffer) output.push(new Uint8Array(data));
      else if (Array.isArray(data)) output.push(Uint8Array.from(data as number[]));
      else if (typeof data === "string") output.push(new TextEncoder().encode(data));
    };

    // Ctrl+C copies when text is selected (like Windows Terminal); Ctrl+V pastes.
    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== "keydown" || !e.ctrlKey) return true;
      const k = e.key.toLowerCase();
      if (k === "c" && term?.hasSelection()) {
        navigator.clipboard.writeText(term.getSelection()).catch(() => {});
        term.clearSelection();
        return false;
      }
      if (k === "v") {
        e.preventDefault();
        navigator.clipboard
          .readText()
          .then((text) => {
            // term.paste: bracketed paste and line-break handling, so several lines arrive as one paste.
            if (text) term?.paste(text);
            else return pasteClipboardImage();
          })
          .catch(() => pasteClipboardImage().catch(() => {}));
        return false;
      }
      if (e.shiftKey && ["n", "t", "w", "d", ",", " "].includes(k)) return false;
      return true;
    });

    term.onData((d) => {
      api.ptyWrite(termId, d).catch(() => {});
      if (d.includes("\r")) onSubmit?.();
    });

    // Pasted from the right-click menu, or an image file copied in the file manager: the
    // browser hands the image over with the paste itself.
    const onPaste = (e: ClipboardEvent) => {
      const file = Array.from(e.clipboardData?.files ?? []).find((f) => f.type.startsWith("image/"));
      if (!file || !saveImage) return;
      e.preventDefault();
      e.stopPropagation();
      pasteImage(file).catch(() => {});
    };
    host.addEventListener("paste", onPaste, true);
    // Text the window sends to this terminal (the paths of files dropped on it).
    const onSent = (e: Event) => {
      const d = (e as CustomEvent<{ id: string; text: string }>).detail;
      if (d.id !== termId || !term) return;
      term.paste(d.text);
      term.focus();
    };
    window.addEventListener("raya:paste", onSent);

    if (import.meta.env.DEV && isPreview) {
      import("./preview").then((m) => term?.write(m.previewOutput));
      ((window as unknown as { __terms?: unknown[] }).__terms ??= []).push({ term, fit, host, refit });
    }
    start(Math.max(term.cols, 20), Math.max(term.rows, 5), channel).catch((e) => {
      term?.write(`\r\n\x1b[31m${t("term.failed", { e: errorText(e) })}\x1b[0m\r\n`);
      onFailed?.();
    });
    // A terminal that opens in front takes the keyboard right away.
    if (visible && focus) requestAnimationFrame(() => term?.focus());

    const ro = new ResizeObserver(() => refitSoon());
    ro.observe(host);

    return () => {
      ro.disconnect();
      host.removeEventListener("paste", onPaste, true);
      window.removeEventListener("raya:paste", onSent);
      clearTimeout(settleTimer);
      output.stop();
      api.ptyKill(termId).catch(() => {});
      // The WebGL renderer does not stop its cursor timer when it is disposed, and the timer
      // holds the whole terminal in memory. Chromium stops it by sending a blur when the focused
      // element goes away; WebKit (Linux) does not.
      if (term) term.options.cursorBlink = false;
      term?.dispose();
    };
  });
</script>

<!-- The margin is made by placing the inner box, not with padding: the fit addon measures the
     parent's height including padding, which used to leave the last line half hidden. -->
<div class="term"><div class="term-in" bind:this={host}></div></div>

<style>
  .term {
    position: absolute;
    inset: 0;
    background: #0b0d10;
  }
  .term-in {
    position: absolute;
    top: calc(10px * var(--z, 1));
    left: calc(14px * var(--z, 1));
    right: 0;
    bottom: calc(6px * var(--z, 1));
  }
  .term :global(.xterm-viewport) {
    background: #0b0d10 !important;
  }
</style>
