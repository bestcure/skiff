import "@xterm/xterm/css/xterm.css";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebglAddon } from "@xterm/addon-webgl";

const container = document.getElementById("term-box")!;
const term = new Terminal({
  fontFamily: "JetBrains Mono, Consolas, monospace",
  fontSize: 13,
  theme: {
    background: "#17171c",
    foreground: "#e3e2eb",
    cursor: "#c5c8ed",
  },
  scrollback: 5000,
});

const fitAddon = new FitAddon();
term.loadAddon(fitAddon);
term.open(container);

let webglActive = false;
let webglError: string | null = null;
try {
  const webgl = new WebglAddon();
  webgl.onContextLoss(() => {
    webgl.dispose();
    webglActive = false;
  });
  term.loadAddon(webgl);
  webglActive = true;
} catch (err) {
  webglError = err instanceof Error ? err.message : String(err);
}

fitAddon.fit();
const initialSize = { cols: term.cols, rows: term.rows };

term.write("\x1b[38;2;197;200;237mSkiff SP-04 Lavender Terminal\x1b[0m\r\n");
term.write("한글 UTF-8 IME/폭 테스트: 가나다라마바사 [COMPLETE]\r\n");

// Expose synchronous probe helpers for Playwright browser test
(window as any).__SP04_XTERM__ = {
  getMetrics: () => ({
    cols: term.cols,
    rows: term.rows,
    initialCols: initialSize.cols,
    initialRows: initialSize.rows,
    webglActive,
    webglError,
    bufferLines: term.buffer.active.length,
  }),
  resizeBox: (w: number, h: number) => {
    container.style.width = `${w}px`;
    container.style.height = `${h}px`;
    fitAddon.fit();
    return { cols: term.cols, rows: term.rows };
  },
  readLineText: (row: number) => term.buffer.active.getLine(row)?.translateToString(true) ?? "",
};
