<script lang="ts">
  import { onMount } from "svelte";
  import { Channel } from "@tauri-apps/api/core";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { WebglAddon } from "@xterm/addon-webgl";
  import "@xterm/xterm/css/xterm.css";
  import { api, errorText } from "./api";
  import { isPreview, previewOutput } from "./preview";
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
  }
  let { termId, visible, focus = false, start }: Props = $props();

  let host: HTMLDivElement;
  let term: Terminal | undefined;
  let fit: FitAddon | undefined;

  function refit() {
    if (!term || !fit || !host || host.offsetParent === null || host.clientWidth < 20) return;
    try {
      fit.fit();
      api.ptyResize(termId, term.cols, term.rows).catch(() => {});
    } catch {
      /* not laid out yet */
    }
  }

  $effect(() => {
    if (visible && term) {
      requestAnimationFrame(() => {
        refit();
        if (focus) term?.focus();
      });
    }
  });

  // Font settings apply live.
  $effect(() => {
    const family = termFontStack(settings.term_font);
    const size = settings.term_font_size;
    if (!term) return;
    term.options.fontFamily = family;
    term.options.fontSize = size;
    requestAnimationFrame(refit);
  });

  onMount(() => {
    term = new Terminal({
      fontFamily: termFontStack(settings.term_font),
      fontSize: settings.term_font_size,
      lineHeight: 1.2,
      cursorBlink: true,
      scrollback: 5000,
      allowProposedApi: true,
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

    const channel = new Channel<unknown>();
    channel.onmessage = (data) => {
      if (data instanceof ArrayBuffer) term?.write(new Uint8Array(data));
      else if (Array.isArray(data)) term?.write(Uint8Array.from(data as number[]));
      else if (typeof data === "string") term?.write(data);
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
            if (text) api.ptyWrite(termId, text);
          })
          .catch(() => {});
        return false;
      }
      if (e.shiftKey && ["n", "t", "w", ","].includes(k)) return false;
      return true;
    });

    term.onData((d) => {
      api.ptyWrite(termId, d).catch(() => {});
    });

    if (isPreview) term.write(previewOutput);
    start(Math.max(term.cols, 20), Math.max(term.rows, 5), channel).catch((e) => {
      term?.write(`\r\n\x1b[31m${t("term.failed", { e: errorText(e) })}\x1b[0m\r\n`);
    });

    let pending = 0;
    const ro = new ResizeObserver(() => {
      cancelAnimationFrame(pending);
      pending = requestAnimationFrame(refit);
    });
    ro.observe(host);

    return () => {
      ro.disconnect();
      api.ptyKill(termId).catch(() => {});
      term?.dispose();
    };
  });
</script>

<div class="term" bind:this={host}></div>

<style>
  .term {
    position: absolute;
    inset: 0;
    padding: 10px 0 6px 14px;
    background: #0b0d10;
  }
  .term :global(.xterm-viewport) {
    background: #0b0d10 !important;
  }
</style>
