import React, { useEffect, useRef, useState } from "react";
import { DockviewApi, DockviewReact, DockviewReadyEvent, IDockviewPanelProps } from "dockview";
import { invoke } from "@tauri-apps/api/core";

const panelTicks: Record<string, number> = {};

function ConversationPanel(_props: IDockviewPanelProps) {
  return (
    <div style={{ padding: 12, background: "#202027", height: "100%", color: "#e3e2eb" }}>
      <strong>Conversation</strong>
      <div style={{ marginTop: 8, background: "#393b4b", padding: 8, borderRadius: 10 }}>
        Check Visual Review Dockview + Child WebView2 pane
      </div>
    </div>
  );
}

function BackgroundWorkerPanel(props: IDockviewPanelProps) {
  const panelId = props.api.id;
  const [ticks, setTicks] = useState(panelTicks[panelId] ?? 0);
  useEffect(() => {
    const id = setInterval(() => {
      panelTicks[panelId] = (panelTicks[panelId] ?? 0) + 1;
      setTicks(panelTicks[panelId]);
    }, 50);
    return () => clearInterval(id);
  }, [panelId]);
  return (
    <div style={{ padding: 12, background: "#202027", height: "100%", color: "#a5a8b5" }}>
      Hidden/Background Execution Tick ({panelId}):{" "}
      <span data-testid={`bg-tick-${panelId}`}>{ticks}</span>
    </div>
  );
}

function PreviewHostPanel(props: IDockviewPanelProps<{ onAnchorRect?: (r: DOMRect) => void }>) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const emit = () => {
      const r = el.getBoundingClientRect();
      props.params?.onAnchorRect?.(r);
    };
    emit();
    const ro = new ResizeObserver(emit);
    ro.observe(el);
    return () => ro.disconnect();
  }, [props.params]);

  return (
    <div
      ref={ref}
      id="preview-anchor"
      style={{
        width: "100%",
        height: "100%",
        background: "#17171c",
        border: "1px dashed #c5c8ed",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        color: "#c5c8ed",
      }}
    >
      Native Child WebView2 Host Region
    </div>
  );
}

const components = {
  conversation: ConversationPanel,
  worker: BackgroundWorkerPanel,
  preview: PreviewHostPanel,
};

function summarizeLayout(j: any) {
  const panels = Object.entries(j.panels ?? {})
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([id, p]: [string, any]) => ({
      id,
      component: p.contentComponent,
      title: p.title,
    }));
  const extractGroups = (node: any): any => {
    if (!node) return null;
    if (node.type === "leaf") {
      return {
        type: "leaf",
        views: node.data?.views ?? [],
        activeView: node.data?.activeView ?? null,
      };
    }
    return {
      type: node.type,
      children: (node.data ?? []).map((c: any) => extractGroups(c)),
    };
  };
  return {
    panels,
    tree: extractGroups(j.grid?.root),
    activeGroup: j.activeGroup ?? null,
  };
}

export default function App() {
  const apiRef = useRef<DockviewApi | null>(null);
  const anchorRectRef = useRef<DOMRect | null>(null);
  const childAttachedRef = useRef(false);
  const resizeObserverMoveCountRef = useRef(0);
  const [modalOpen, setModalOpen] = useState(false);

  const onReady = async (event: DockviewReadyEvent) => {
    const api = event.api;
    apiRef.current = api;

    const handlePreviewRect = (r: DOMRect) => {
      anchorRectRef.current = r;
      if (childAttachedRef.current && r.width > 10 && r.height > 10) {
        resizeObserverMoveCountRef.current += 1;
        void invoke("move_child_preview", {
          x: Math.round(r.left),
          y: Math.round(r.top),
          width: Math.max(120, Math.round(r.width)),
          height: Math.max(120, Math.round(r.height)),
        }).catch(() => {});
      }
    };

    api.addPanel({ id: "conv", component: "conversation", title: "Conversation" });
    api.addPanel({
      id: "term",
      component: "worker",
      title: "Terminal",
      position: { referencePanel: "conv", direction: "below" },
    });
    api.addPanel({
      id: "hidden-git",
      component: "worker",
      title: "Git Graph",
      position: { referencePanel: "term", direction: "within" },
    });
    api.addPanel({
      id: "preview",
      component: "preview",
      title: "Browser Preview",
      position: { referencePanel: "conv", direction: "right" },
      params: { onAnchorRect: handlePreviewRect },
    });
    api.addPanel({
      id: "inspector",
      component: "worker",
      title: "Inspector",
      position: { referencePanel: "preview", direction: "below" },
    });

    setTimeout(async () => {
      try {
        const panelCountBefore = api.panels.length;
        const savedJson = api.toJSON();
        const savedStr = JSON.stringify(savedJson);
        const savedSummary = summarizeLayout(savedJson);

        // Activate "term" so "hidden-git" becomes genuinely inactive/tabbed in the same group
        api.getPanel("term")?.api.setActive();
        await new Promise((r) => setTimeout(r, 80));
        const hiddenTickBefore = panelTicks["hidden-git"] ?? 0;
        const hiddenIsActiveDuringMeasure = api.getPanel("hidden-git")?.api.isActive ?? true;
        await new Promise((r) => setTimeout(r, 220));
        const hiddenTickAfter = panelTicks["hidden-git"] ?? 0;
        const hiddenGitTickProgressedWhileInactive =
          !hiddenIsActiveDuringMeasure && hiddenTickAfter > hiddenTickBefore;

        // Verify structural layout restore from JSON (panel IDs, components, and grid group tree)
        api.clear();
        api.fromJSON(JSON.parse(savedStr));
        const restoredJson = api.toJSON();
        const panelCountRestored = api.panels.length;
        const restoredSummary = summarizeLayout(restoredJson);
        const roundtripEqual = panelCountBefore === panelCountRestored && panelCountRestored === 5;
        const structuralLayoutRoundtripOk =
          roundtripEqual && JSON.stringify(savedSummary) === JSON.stringify(restoredSummary);

        // Re-bind anchor callback onto restored preview panel so ResizeObserver stays wired post-restore
        api.getPanel("preview")?.api.updateParameters({ onAnchorRect: handlePreviewRect });

        await new Promise((r) => setTimeout(r, 120));
        const rect = document.getElementById("preview-anchor")?.getBoundingClientRect() ??
          anchorRectRef.current ?? { left: 660, top: 40, width: 580, height: 420 };

        let attachOk = false;
        let moveOk = false;
        let hideShowOk = false;
        let fallbackWinVisibleOk = false;
        let fallbackWinCloseOk = false;
        let childError: string | null = null;

        try {
          await invoke("attach_child_preview", {
            x: Math.round(rect.left),
            y: Math.round(rect.top),
            width: Math.max(120, Math.round(rect.width)),
            height: Math.max(120, Math.round(rect.height)),
          });
          attachOk = true;
          childAttachedRef.current = true;
          await new Promise((r) => setTimeout(r, 100));

          // Trigger real panel container resize and confirm ResizeObserver fires move_child_preview
          const previewPanel = api.getPanel("preview");
          previewPanel?.api.setSize({
            width: Math.max(200, Math.round(rect.width) - 48),
          });
          await new Promise((r) => setTimeout(r, 180));
          moveOk = resizeObserverMoveCountRef.current >= 1;

          setModalOpen(true);
          await invoke("set_child_preview_visible", { visible: false });
          await new Promise((r) => setTimeout(r, 80));
          await invoke("set_child_preview_visible", { visible: true });
          setModalOpen(false);
          hideShowOk = true;
        } catch (err) {
          childError = err instanceof Error ? err.message : String(err);
        }

        try {
          const fb: { visibleOk: boolean; closeOk: boolean } = await invoke(
            "open_fallback_preview_window"
          );
          fallbackWinVisibleOk = fb.visibleOk;
          fallbackWinCloseOk = fb.closeOk;
        } catch (err) {
          childError =
            (childError ? childError + "; " : "") +
            (err instanceof Error ? err.message : String(err));
        }

        await invoke("report_sp09_probe", {
          payload: {
            panelCountBefore,
            panelCountRestored,
            layoutJsonBytes: savedStr.length,
            roundtripEqual,
            structuralLayoutRoundtripOk,
            hiddenGitTickBefore: hiddenTickBefore,
            hiddenGitTickAfter: hiddenTickAfter,
            hiddenGitTickProgressedWhileInactive,
            resizeObserverMoveCount: resizeObserverMoveCountRef.current,
            childWebviewAttachOk: attachOk,
            childWebviewMoveOk: moveOk,
            childWebviewHideShowOverlayWorkaroundOk: hideShowOk,
            fallbackWindowVisibleOk: fallbackWinVisibleOk,
            fallbackWindowCloseOk: fallbackWinCloseOk,
            airspaceConstraintNote:
              "Probe verifies Tauri IPC child WebView2 attach/move/hide/show and visible fallback window lifecycle; native HWND Z-order/focus/keyboard pixel routing still requires interactive desktop verification in M4.",
            error: childError,
          },
        });
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        console.error("SP-09 probe failed:", msg);
        try {
          await invoke("report_sp09_probe", {
            payload: {
              panelCountBefore: 0,
              panelCountRestored: 0,
              layoutJsonBytes: 0,
              roundtripEqual: false,
              structuralLayoutRoundtripOk: false,
              hiddenGitTickBefore: 0,
              hiddenGitTickAfter: 0,
              hiddenGitTickProgressedWhileInactive: false,
              resizeObserverMoveCount: 0,
              childWebviewAttachOk: false,
              childWebviewMoveOk: false,
              childWebviewHideShowOverlayWorkaroundOk: false,
              fallbackWindowVisibleOk: false,
              fallbackWindowCloseOk: false,
              airspaceConstraintNote: "Probe threw before completion",
              error: msg,
            },
          });
        } catch {}
      }
    }, 250);
  };

  return (
    <div style={{ width: "100vw", height: "100vh", position: "relative" }}>
      <DockviewReact className="dockview-theme-abyss" components={components} onReady={onReady} />
      {modalOpen && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            background: "rgba(23,23,28,0.85)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            zIndex: 9999,
          }}
        >
          <div style={{ background: "#292a33", padding: 20, borderRadius: 12 }}>
            Modal Overlay Active (Child WebView2 Hidden)
          </div>
        </div>
      )}
    </div>
  );
}
