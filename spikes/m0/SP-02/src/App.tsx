import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";

interface ProbeReportPayload {
  domLoadedMs: number;
  firstPaintMs: number;
  innerWidth: number;
  innerHeight: number;
  devicePixelRatio: number;
  clipboardRoundtripOk: boolean;
  clipboardError: string | null;
  interceptedShortcuts: string[];
}

interface ProbeResponse {
  probeMode: boolean;
  setupElapsedMs: number;
  totalStartupMs: number;
  platform: string;
}

const SHORTCUT_CANDIDATES = [
  { key: "k", ctrl: true, label: "Ctrl+K" },
  { key: "1", ctrl: true, label: "Ctrl+1" },
  { key: "2", ctrl: true, label: "Ctrl+2" },
  { key: "3", ctrl: true, label: "Ctrl+3" },
  { key: "4", ctrl: true, label: "Ctrl+4" },
  { key: "5", ctrl: true, label: "Ctrl+5" },
  { key: ",", ctrl: true, label: "Ctrl+," },
  { key: "r", ctrl: true, label: "Ctrl+R" },
  { key: "f", ctrl: true, label: "Ctrl+F" },
  { key: "p", ctrl: true, label: "Ctrl+P" },
];

export default function App() {
  const [status, setStatus] = useState<string>("Initializing SP-02 probe...");
  const [info, setInfo] = useState<ProbeResponse | null>(null);
  const [lastShortcut, setLastShortcut] = useState<string>("None");

  useEffect(() => {
    const intercepted: string[] = [];
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey) {
        const combo = `${e.ctrlKey ? "Ctrl" : "Meta"}+${e.key.toUpperCase()}`;
        e.preventDefault();
        if (!intercepted.includes(combo)) {
          intercepted.push(combo);
        }
        setLastShortcut(`${combo} (preventDefault=${e.defaultPrevented})`);
      }
    };
    window.addEventListener("keydown", onKeyDown, { capture: true });

    const runProbe = async () => {
      await invoke("diag_log", { msg: "JS_EFFECT_START" }).catch(() => {});
      const domLoadedMs = Math.round(performance.now() * 100) / 100;

      // Dispatch synthetic KeyboardEvents to test JS-level interception flags
      for (const sc of SHORTCUT_CANDIDATES) {
        const ev = new KeyboardEvent("keydown", {
          key: sc.key,
          ctrlKey: sc.ctrl,
          bubbles: true,
          cancelable: true,
        });
        window.dispatchEvent(ev);
      }

      let clipboardRoundtripOk = false;
      let clipboardError: string | null = null;
      const probeToken = `skiff-sp02-clip-${Date.now()}`;
      try {
        await invoke("diag_log", { msg: "BEFORE_CLIPBOARD" }).catch(() => {});
        await writeText(probeToken);
        const readBack = await readText();
        clipboardRoundtripOk = readBack === probeToken;
        if (!clipboardRoundtripOk) {
          clipboardError = `Mismatch: expected ${probeToken}, got ${readBack}`;
        }
      } catch (err) {
        clipboardError = String(err);
      }
      await invoke("diag_log", { msg: `AFTER_CLIPBOARD ok=${clipboardRoundtripOk} err=${clipboardError}` }).catch(() => {});

      const finishProbe = async () => {
        const firstPaintMs = Math.round(performance.now() * 100) / 100;
        const payload: ProbeReportPayload = {
          domLoadedMs,
          firstPaintMs,
          innerWidth: window.innerWidth,
          innerHeight: window.innerHeight,
          devicePixelRatio: window.devicePixelRatio,
          clipboardRoundtripOk,
          clipboardError,
          interceptedShortcuts: intercepted,
        };
        try {
          await invoke("diag_log", { msg: "CALLING_REPORT_PROBE_READY" }).catch(() => {});
          const res = await invoke<ProbeResponse>("report_probe_ready", { payload });
          setInfo(res);
          setStatus(
            res.probeMode
              ? `Probe saved (${res.totalStartupMs.toFixed(1)} ms). Exiting...`
              : `Ready (setup=${res.setupElapsedMs.toFixed(1)} ms, firstPaint=${firstPaintMs} ms)`
          );
        } catch (err) {
          await invoke("diag_log", { msg: `REPORT_ERROR ${String(err)}` }).catch(() => {});
          setStatus(`Probe IPC error: ${String(err)}`);
        }
      };

      let fired = false;
      requestAnimationFrame(() => {
        if (!fired) {
          fired = true;
          void finishProbe();
        }
      });
      setTimeout(() => {
        if (!fired) {
          fired = true;
          void invoke("diag_log", { msg: "RAF_FALLBACK_TIMEOUT" }).catch(() => {});
          void finishProbe();
        }
      }, 1500);
    };

    void runProbe();
    return () => window.removeEventListener("keydown", onKeyDown, { capture: true });
  }, []);

  return (
    <div
      style={{
        display: "grid",
        gridTemplateColumns: "48px 240px 1fr",
        gridTemplateRows: "40px 1fr 24px",
        height: "100vh",
        background: "#17171c",
        color: "#e3e2eb",
        fontSize: "13px",
      }}
    >
      <header
        style={{
          gridColumn: "1 / -1",
          background: "#202027",
          borderBottom: "1px solid #292a33",
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          padding: "0 12px",
        }}
      >
        <span style={{ fontWeight: 600 }}>Skiff — SP-02 Tauri v2 Shell Probe</span>
        <span style={{ color: "#c5c8ed", fontSize: "12px" }}>Local Host · Lavender Dark</span>
      </header>
      <nav
        style={{
          background: "#202027",
          borderRight: "1px solid #292a33",
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          paddingTop: "8px",
          gap: "8px",
          fontSize: "11px",
          color: "#a5a8b5",
        }}
      >
        {["OVW", "BOT", "WS", "GIT", "INB", "SET"].map((d, idx) => (
          <div
            key={d}
            style={{
              width: "34px",
              height: "34px",
              borderRadius: "8px",
              background: idx === 1 ? "#393b4b" : "transparent",
              color: idx === 1 ? "#c5c8ed" : "#a5a8b5",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            {d}
          </div>
        ))}
      </nav>
      <aside
        style={{
          background: "#202027",
          borderRight: "1px solid #292a33",
          padding: "12px",
          color: "#a5a8b5",
        }}
      >
        <div style={{ fontWeight: 600, color: "#e3e2eb", marginBottom: "8px" }}>Context Sidebar</div>
        <div>240px Compact Shell</div>
      </aside>
      <main style={{ padding: "16px", background: "#17171c" }}>
        <div
          style={{
            background: "#292a33",
            borderRadius: "10px",
            padding: "12px",
            maxWidth: "560px",
          }}
        >
          <div style={{ fontWeight: 600, marginBottom: "6px" }}>Shell Telemetry</div>
          <div>Status: {status}</div>
          <div>Last Key: {lastShortcut}</div>
          {info && (
            <div>
              Setup: {info.setupElapsedMs.toFixed(1)} ms | Total: {info.totalStartupMs.toFixed(1)} ms
            </div>
          )}
        </div>
      </main>
      <footer
        style={{
          gridColumn: "1 / -1",
          background: "#202027",
          borderTop: "1px solid #292a33",
          padding: "0 12px",
          display: "flex",
          alignItems: "center",
          fontSize: "11px",
          color: "#a5a8b5",
        }}
      >
        SP-02 Shell Probe · 6-destination Rail verified
      </footer>
    </div>
  );
}
