use std::sync::OnceLock;

pub fn studio_html() -> &'static str {
    static RENDERED: OnceLock<String> = OnceLock::new();
    RENDERED.get_or_init(|| {
        STUDIO_HTML_TEMPLATE.replace("/*__SEKANS_REDACT_JS__*/", crate::agent::JS_REDACT_TEXT_FN)
    })
}

const STUDIO_HTML_TEMPLATE: &str = r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Sekans</title>
  <style>
    :root {
      color-scheme: dark;
      /* Unified Achromatic Zinc Surface Ramp (Zero Slate/Blue Cast) */
      --bg-canvas: #09090b;
      --bg-chrome: #0e0e10;
      --bg-mat: #101013;
      --bg-surface: #141417;
      --bg-raised: #1c1c20;
      --bg-overlay: #16161a;
      --line-subtle: rgba(255, 255, 255, 0.06);
      --line-default: rgba(255, 255, 255, 0.10);
      --line-strong: rgba(255, 255, 255, 0.18);
      --ink-1: #f4f4f5;
      --ink-2: #a1a1aa;
      --ink-3: #71717a;
      --ink-inv: #09090b;

      /* Strictly 4 Semantic Color Roles */
      --sem-pin: #e11d48;
      --sem-pin-soft: rgba(225, 29, 72, 0.14);
      --sem-pin-ink: #fda4af;
      --sem-ok: #10b981;
      --sem-ok-soft: rgba(16, 185, 129, 0.14);
      --sem-ok-ink: #6ee7b7;
      --sem-warn: #f59e0b;
      --sem-warn-soft: rgba(245, 158, 11, 0.14);
      --sem-warn-ink: #fcd34d;
      --sem-code: #60a5fa;
      --sem-code-soft: rgba(96, 165, 250, 0.13);

      /* Elevation & Radius */
      --shadow-overlay: 0 18px 48px rgba(0, 0, 0, 0.58);
      --shadow-stage: 0 22px 60px rgba(0, 0, 0, 0.52);
      --r-sm: 6px;
      --r-md: 9px;
      --r-lg: 12px;

      /* Motion Tokens */
      --dur-press: 90ms;
      --dur-micro: 140ms;
      --dur-ui: 180ms;
      --dur-panel: 210ms;
      --dur-spring: 360ms;
      --ease-out: cubic-bezier(0.22, 1, 0.36, 1);
      --ease-expo: cubic-bezier(0.16, 1, 0.3, 1);
      --ease-drawer: cubic-bezier(0.32, 0.72, 0, 1);
      --ease-in: cubic-bezier(0.4, 0, 1, 1);
      --ease-spring: cubic-bezier(0.22, 1, 0.36, 1);

      --mono: "SF Mono", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      --sans: "Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
    }

    @supports (transition-timing-function: linear(0, 1)) {
      :root {
        --ease-spring: linear(
          0, 0.045 4.2%, 0.152 8.3%, 0.289 12.5%, 0.434 16.7%,
          0.570 20.8%, 0.691 25.0%, 0.792 29.2%, 0.872 33.3%,
          0.932 37.5%, 0.975 41.7%, 1.004 45.8%, 1.022 50.0%,
          1.031 54.2%, 1.034 58.3%, 1.033 62.5%, 1.030 66.7%,
          1.025 70.8%, 1.020 75.0%, 1.016 79.2%, 1.011 83.3%,
          1.008 87.5%, 1.005 91.7%, 1.003 95.8%, 1
        );
      }
    }

    @media (prefers-reduced-motion: reduce) {
      :root {
        --dur-press: 1ms;
        --dur-micro: 60ms;
        --dur-ui: 80ms;
        --dur-panel: 90ms;
        --dur-spring: 1ms;
      }
      *, *::before, *::after {
        animation-duration: 1ms !important;
        animation-iteration-count: 1 !important;
        scroll-behavior: auto !important;
      }
      button:active { transform: none !important; }
    }

    * { box-sizing: border-box; }
    html, body {
      margin: 0;
      height: 100%;
      background: var(--bg-canvas);
      color: var(--ink-1);
      font-family: var(--sans);
      font-size: 13px;
      line-height: 1.45;
      overflow: hidden;
      -webkit-font-smoothing: antialiased;
      font-feature-settings: "cv02", "cv03", "cv04", "cv11";
    }

    button, input, textarea, select { font: inherit; color: inherit; }
    button {
      cursor: pointer;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      border: 1px solid var(--line-default);
      background: var(--bg-surface);
      color: var(--ink-1);
      border-radius: var(--r-sm);
      height: 26px;
      padding: 0 8px;
      font-size: 12px;
      font-weight: 500;
      transition: transform var(--dur-press) var(--ease-out), background 120ms, border-color 120ms, color 120ms, opacity 120ms;
      white-space: nowrap;
    }
    button:hover:not(:disabled) { background: var(--bg-raised); border-color: var(--line-strong); }
    button:active:not(:disabled) { transform: scale(0.97); }
    button:disabled { opacity: 0.4; cursor: not-allowed; }
    button svg { width: 13.5px; height: 13.5px; flex-shrink: 0; stroke-width: 1.85; }

    button.icon-btn { width: 26px; padding: 0; background: transparent; border-color: transparent; color: var(--ink-2); }
    button.icon-btn:hover:not(:disabled) { background: var(--bg-raised); color: var(--ink-1); border-color: var(--line-subtle); }
    button.icon-btn.on { background: var(--bg-raised); color: var(--ink-1); border-color: var(--line-strong); }

    button.primary-btn { background: var(--ink-1); border-color: var(--ink-1); color: var(--ink-inv); font-weight: 600; }
    button.primary-btn:hover:not(:disabled) { background: #e4e4e7; border-color: #e4e4e7; }

    button.approve-btn {
      background: var(--sem-ok-soft);
      border-color: rgba(16, 185, 129, 0.32);
      color: var(--sem-ok-ink);
      font-weight: 600;
    }
    button.approve-btn:hover:not(:disabled) { background: rgba(16, 185, 129, 0.22); border-color: rgba(16, 185, 129, 0.5); }
    button.approve-btn.flash { background: rgba(16, 185, 129, 0.34); }

    button.grab-on {
      background: var(--sem-pin);
      border-color: var(--sem-pin);
      color: #fff;
      box-shadow: 0 0 0 3px var(--sem-pin-soft);
    }
    button.sm { height: 23px; padding: 0 7px; font-size: 11px; border-radius: 5px; }
    button.ghost { background: transparent; border-color: transparent; color: var(--ink-2); }
    button.ghost:hover:not(:disabled) { background: var(--bg-raised); color: var(--ink-1); }
    button.danger { color: var(--sem-pin-ink); }
    button.danger:hover:not(:disabled) { background: var(--sem-pin-soft); color: #ffe4e6; }

    kbd {
      font-family: var(--mono);
      font-size: 9.5px;
      color: var(--ink-3);
      background: rgba(255, 255, 255, 0.05);
      border: 1px solid var(--line-default);
      border-radius: 4px;
      padding: 0 4px;
      line-height: 1.4;
    }
    .mono { font-family: var(--mono); font-variant-numeric: tabular-nums; }
    .sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; }

    /* ================= ROOT LAYOUT (40px SINGLE BAR + FULL-BLEED CANVAS) ================= */
    .app {
      display: grid;
      grid-template-rows: 40px 1fr;
      height: 100vh;
      position: relative;
    }

    /* ================= 40px CONTEXTUAL TOPBAR ================= */
    .topbar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      padding: 0 10px;
      background: var(--bg-chrome);
      border-bottom: 1px solid var(--line-subtle);
      position: relative;
      z-index: 50;
      min-width: 0;
    }
    .tb-zone { display: flex; align-items: center; gap: 5px; min-width: 0; }
    .tb-center { display: flex; align-items: center; gap: 6px; flex-shrink: 0; }
    .tb-right { display: flex; align-items: center; gap: 5px; flex-shrink: 0; }

    /* Hide Sequence-only controls in Gallery mode and Gallery-only controls in Sequence mode */
    .app[data-mode="gallery"] .seq-only { display: none !important; }
    .app[data-mode="sequence"] .gal-only { display: none !important; }
    .app.focus-hidden .topbar { display: none; }
    .app.focus-hidden { grid-template-rows: 1fr; }

    .brand-btn {
      width: 26px;
      height: 26px;
      padding: 0;
      border-radius: 6px;
      background: transparent;
      border-color: transparent;
      flex-shrink: 0;
    }
    .brand-btn:hover { background: var(--bg-raised); }
    .brand-btn svg { width: 19px; height: 19px; display: block; }

    .screen-pager {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      height: 26px;
      padding: 0 8px;
      border-radius: var(--r-sm);
      background: var(--bg-surface);
      border: 1px solid var(--line-default);
      max-width: 250px;
      min-width: 0;
    }
    .screen-pager:hover { border-color: var(--line-strong); background: var(--bg-raised); }
    .screen-pager-title { font-size: 12px; font-weight: 550; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .screen-pager-idx { font-family: var(--mono); font-variant-numeric: tabular-nums; font-size: 10.5px; color: var(--ink-3); }

    .split-approve {
      display: inline-flex;
      align-items: center;
    }
    .split-approve .approve-main { border-top-right-radius: 0; border-bottom-right-radius: 0; border-right: none; }
    .split-approve .approve-caret {
      border-top-left-radius: 0;
      border-bottom-left-radius: 0;
      width: 22px;
      padding: 0;
    }

    /* Segmented control with spring sliding thumb */
    .seg {
      position: relative;
      display: inline-flex;
      align-items: center;
      background: var(--bg-canvas);
      border: 1px solid var(--line-default);
      border-radius: 7px;
      padding: 2px;
      gap: 1px;
    }
    .seg-thumb {
      position: absolute;
      left: 0;
      top: 2px;
      bottom: 2px;
      z-index: 0;
      width: 0;
      border-radius: 5px;
      background: var(--bg-raised);
      pointer-events: none;
      transform: translate3d(0, 0, 0);
      transition: transform var(--dur-spring) var(--ease-spring), width var(--dur-ui) var(--ease-out);
    }
    .seg:not([data-ready="1"]) .seg-thumb { transition: none; }
    .seg button {
      position: relative;
      z-index: 1;
      border: none;
      background: transparent;
      height: 20px;
      padding: 0 8px;
      border-radius: 5px;
      font-size: 11.5px;
      color: var(--ink-3);
      transition: color 120ms ease;
    }
    .seg button:hover { color: var(--ink-1); background: transparent; border-color: transparent; }
    .seg button.active { color: var(--ink-1); font-weight: 600; background: transparent; }
    .seg button:active { transform: none; }
    .seg .cnt { font-family: var(--mono); font-size: 10px; opacity: 0.65; margin-left: 3px; }

    /* Semantic Dots & Pills */
    .st-dot { width: 6px; height: 6px; border-radius: 999px; background: #52525b; flex-shrink: 0; display: inline-block; transition: background 160ms, transform 180ms var(--ease-out); }
    .st-dot.approved { background: var(--sem-ok); }
    .st-dot.flagged { background: var(--sem-warn); }
    .st-dot.pop { transform: scale(1.4); }

    .mcp-dot {
      width: 7px;
      height: 7px;
      border-radius: 999px;
      background: var(--ink-3);
      flex-shrink: 0;
      display: inline-block;
      transition: background 180ms ease;
    }
    .mcp-dot.live { background: var(--sem-ok); }
    .mcp-dot.live.just-connected { animation: mcpHalo 600ms var(--ease-expo); }
    .mcp-dot.waiting { background: var(--sem-warn); }
    .mcp-dot.working { background: var(--sem-ok); animation: mcpBreathe 1.6s ease-in-out infinite; }
    @keyframes mcpHalo {
      0% { box-shadow: 0 0 0 0 rgba(16, 185, 129, 0.55); }
      100% { box-shadow: 0 0 0 7px rgba(16, 185, 129, 0); }
    }
    @keyframes mcpBreathe {
      0%, 100% { opacity: 0.5; box-shadow: 0 0 0 0 rgba(16, 185, 129, 0.45); }
      50% { opacity: 1; box-shadow: 0 0 0 5px rgba(16, 185, 129, 0); }
    }

    .pin-cnt {
      font-family: var(--mono);
      font-variant-numeric: tabular-nums;
      font-size: 10px;
      padding: 0 5px;
      height: 16px;
      line-height: 16px;
      border-radius: 999px;
      background: var(--sem-pin-soft);
      color: var(--sem-pin-ink);
    }
    .issues-pill {
      display: none;
      background: var(--sem-pin-soft);
      border-color: rgba(225, 29, 72, 0.34);
      color: var(--sem-pin-ink);
      font-weight: 600;
    }
    .issues-pill.show { display: inline-flex; }

    /* Copy -> Check blur-scale swap */
    .copy-ico { position: relative; width: 13px; height: 13px; display: inline-block; flex-shrink: 0; }
    .copy-ico svg {
      position: absolute; inset: 0; width: 13px; height: 13px;
      transition: opacity 150ms var(--ease-out), transform 150ms var(--ease-out), filter 150ms var(--ease-out);
    }
    .copy-ico .ico-chk { opacity: 0; transform: scale(0.82); filter: blur(2px); color: var(--sem-ok); }
    button.copied .ico-cp { opacity: 0; transform: scale(0.82); filter: blur(2px); }
    button.copied .ico-chk { opacity: 1; transform: scale(1); filter: blur(0); }

    /* ================= STACKED MAIN CANVAS (DEPTH-AXIS SEQUENCE <-> GALLERY) ================= */
    .main-stack {
      position: relative;
      display: grid;
      min-height: 0;
      overflow: hidden;
      background: var(--bg-canvas);
    }
    .view-layer {
      grid-area: 1 / 1;
      min-height: 0;
      min-width: 0;
      overflow: hidden;
      transition: opacity 200ms var(--ease-expo), transform 220ms var(--ease-expo), visibility 220ms;
    }

    /* Sequence stage */
    .workspace {
      display: flex;
      flex-direction: column;
      position: relative;
      background: var(--bg-mat);
      opacity: 1;
      transform: scale(1);
      visibility: visible;
    }
    .workspace.stage-mid { --bg-mat: #27272a; }
    .workspace.stage-light { --bg-mat: #eaeae7; }
    .app[data-mode="gallery"] .workspace {
      opacity: 0;
      transform: scale(0.975);
      visibility: hidden;
      pointer-events: none;
    }

    /* Grab inner glow ring (zero layout shift!) */
    .workspace::after {
      content: "";
      position: absolute;
      inset: 0;
      pointer-events: none;
      z-index: 25;
      box-shadow: inset 0 0 0 1.5px rgba(225, 29, 72, 0.58), inset 0 0 18px rgba(225, 29, 72, 0.11);
      opacity: 0;
      transition: opacity 120ms ease;
    }
    .workspace.grab-active::after { opacity: 1; }

    /* Top reload shimmer + progress hairline */
    .reload-shimmer {
      position: absolute;
      top: 0; left: 0; right: 0;
      height: 2px;
      z-index: 38;
      pointer-events: none;
      opacity: 0;
      background: linear-gradient(90deg, transparent 0%, rgba(16, 185, 129, 0.85) 50%, transparent 100%);
      transform: translateX(-100%);
    }
    .reload-shimmer.run { animation: reloadSweep 420ms var(--ease-expo) forwards; }
    @keyframes reloadSweep {
      0% { opacity: 0.9; transform: translateX(-100%); }
      80% { opacity: 0.85; transform: translateX(100%); }
      100% { opacity: 0; transform: translateX(115%); }
    }

    /* Floating Grab Chip (replaces stage-shrinking .pick-strip) */
    .grab-chip {
      position: absolute;
      top: 10px;
      left: 12px;
      z-index: 32;
      display: inline-flex;
      align-items: center;
      gap: 8px;
      padding: 5px 10px;
      border-radius: 999px;
      background: rgba(14, 14, 16, 0.90);
      backdrop-filter: blur(10px);
      border: 1px solid rgba(225, 29, 72, 0.42);
      color: #ffe4e6;
      font-size: 11.5px;
      box-shadow: 0 10px 28px rgba(0, 0, 0, 0.45);
      opacity: 0;
      transform: translate3d(0, -6px, 0) scale(0.96);
      pointer-events: none;
      transition: opacity 130ms var(--ease-out), transform 150ms var(--ease-out);
    }
    .grab-chip.on {
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
      pointer-events: auto;
    }

    /* Subtle Focus-Mode Restore Pill */
    .focus-restore {
      position: fixed;
      top: 10px;
      right: 12px;
      z-index: 70;
      display: none;
      background: rgba(22, 22, 26, 0.88);
      backdrop-filter: blur(8px);
      border: 1px solid var(--line-strong);
      color: var(--ink-2);
    }
    .app.focus-hidden .focus-restore { display: inline-flex; }

    /* Subtle Off-Sequence Route Chip (only when user navigates to an untracked route) */
    .route-chip {
      position: absolute;
      bottom: 12px;
      left: 12px;
      z-index: 30;
      display: none;
      align-items: center;
      gap: 7px;
      padding: 4px 8px 4px 10px;
      border-radius: 999px;
      background: rgba(22, 22, 26, 0.92);
      backdrop-filter: blur(10px);
      border: 1px solid var(--line-strong);
      box-shadow: 0 10px 28px rgba(0, 0, 0, 0.45);
      font-family: var(--mono);
      font-size: 11px;
      color: var(--ink-2);
      max-width: min(460px, 65vw);
    }
    .route-chip.on { display: inline-flex; }
    .route-chip-path { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

    /* Live Web Frame Shell (Zero width-transition layout thrash!) */
    .frame-wrap {
      flex: 1;
      min-height: 0;
      display: flex;
      justify-content: center;
      align-items: stretch;
      overflow: auto;
      background: var(--bg-mat);
      position: relative;
    }
    .frame-wrap.framed { padding: 16px; }
    .vp-shell {
      position: relative;
      width: 100%;
      height: 100%;
      display: flex;
      flex-direction: column;
      background: var(--bg-surface);
      contain: layout style;
      overflow: hidden;
    }
    .frame-wrap.tablet .vp-shell {
      width: 820px;
      border-radius: 10px;
      border: 1px solid var(--line-strong);
      box-shadow: var(--shadow-stage);
    }
    .frame-wrap.mobile .vp-shell {
      width: 390px;
      border-radius: 18px;
      border: 1px solid var(--line-strong);
      box-shadow: var(--shadow-stage);
    }
    iframe#liveFrame {
      border: none;
      background: var(--bg-surface);
      width: 100%;
      height: 100%;
      display: block;
      transition: opacity 110ms ease-out;
    }
    iframe#liveFrame.loading { opacity: 0.88; }

    .frame-veil {
      position: absolute;
      inset: 0;
      z-index: 20;
      background: var(--bg-mat);
      opacity: 0;
      pointer-events: none;
      transition: opacity 130ms var(--ease-out);
    }
    .frame-veil.on { opacity: 0.85; }

    /* ================= NATIVE iOS STAGE + PRECISION MATTE FRAME + FREEZE OVERLAY ================= */
    .ios-stage {
      display: none;
      flex: 1;
      align-items: center;
      justify-content: center;
      padding: 16px;
      position: relative;
      overflow: hidden;
      min-height: 0;
      width: 100%;
    }
    .ios-stage.on { display: flex; }

    .ios-bezel {
      position: relative;
      padding: 6px;
      border-radius: 36px;
      background: #18181b;
      border: 1px solid rgba(255, 255, 255, 0.13);
      box-shadow: var(--shadow-stage);
      display: flex;
      align-items: center;
      justify-content: center;
      max-height: calc(100vh - 76px);
      max-width: 100%;
      transition: border-color 140ms ease, box-shadow 140ms ease;
    }
    .ios-bezel.frozen {
      border-color: rgba(225, 29, 72, 0.65);
      box-shadow: 0 0 0 3px rgba(225, 29, 72, 0.16), var(--shadow-stage);
    }
    .ios-screen-wrap {
      position: relative;
      border-radius: 30px;
      overflow: hidden;
      background: #050507;
      display: flex;
      align-items: center;
      justify-content: center;
      height: calc(100vh - 90px);
      max-height: calc(100vh - 90px);
      max-width: 100%;
      aspect-ratio: 393 / 852;
      user-select: none;
    }
    #iosStream {
      width: 100%;
      height: 100%;
      object-fit: contain;
      display: block;
      -webkit-user-drag: none;
      user-select: none;
      background: #000;
    }
    #iosFrozenCanvas {
      position: absolute;
      inset: 0;
      width: 100%;
      height: 100%;
      object-fit: contain;
      pointer-events: none;
      opacity: 0;
      transition: opacity 140ms var(--ease-out);
      z-index: 2;
    }
    #iosFrozenCanvas.on { opacity: 1; }
    .ios-frozen-glow {
      position: absolute;
      inset: 0;
      pointer-events: none;
      z-index: 3;
      box-shadow: inset 0 0 28px rgba(225, 29, 72, 0.16), inset 0 0 0 1.5px rgba(225, 29, 72, 0.55);
      border-radius: 30px;
      opacity: 0;
      transition: opacity 140ms ease;
    }
    .ios-frozen-glow.on { opacity: 1; }

    #iosOverlay {
      position: absolute;
      left: 0;
      top: 0;
      width: 100%;
      height: 100%;
      cursor: pointer;
      touch-action: none;
      z-index: 4;
    }
    #iosOverlay.grab-mode { cursor: crosshair; }
    #iosHoverGroup {
      transform-box: fill-box;
      transform-origin: 0 0;
      pointer-events: none;
      transition: transform 110ms var(--ease-out), opacity 80ms linear;
    }

    .ios-status-overlay {
      position: absolute;
      inset: 0;
      display: none;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 10px;
      padding: 24px;
      text-align: center;
      background: rgba(9, 9, 11, 0.9);
      color: var(--ink-2);
      z-index: 6;
    }
    .ios-status-overlay.on { display: flex; }
    .ios-status-overlay strong { color: var(--ink-1); font-size: 13px; }
    .ios-status-overlay code {
      font-family: var(--mono);
      font-size: 11px;
      color: var(--sem-code);
      background: var(--bg-raised);
      padding: 2px 6px;
      border-radius: 4px;
    }

    .ios-typing-chip {
      position: absolute;
      bottom: 14px;
      left: 50%;
      transform: translateX(-50%) translateY(4px);
      z-index: 30;
      padding: 4px 10px;
      border-radius: 999px;
      background: rgba(22, 22, 26, 0.94);
      border: 1px solid rgba(96, 165, 250, 0.45);
      color: #bfdbfe;
      font-size: 11px;
      opacity: 0;
      pointer-events: none;
      transition: opacity 120ms ease, transform 140ms var(--ease-out);
    }
    .ios-typing-chip.on { opacity: 1; transform: translateX(-50%) translateY(0); }

    .ios-tooltip {
      position: fixed;
      left: 0;
      top: 0;
      pointer-events: none;
      z-index: 860;
      opacity: 0;
      max-width: 420px;
      background: var(--bg-overlay);
      color: var(--ink-1);
      border: 1px solid var(--line-strong);
      border-radius: 6px;
      padding: 4px 8px;
      font-family: var(--mono);
      font-size: 11px;
      line-height: 1.35;
      box-shadow: var(--shadow-overlay);
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      transition: opacity 85ms ease, transform 100ms var(--ease-out);
    }
    .ios-tooltip.on { opacity: 1; }

    .ios-ripple {
      position: absolute;
      width: 32px;
      height: 32px;
      border-radius: 999px;
      border: 1.5px solid rgba(250, 250, 250, 0.9);
      background: rgba(250, 250, 250, 0.22);
      pointer-events: none;
      transform: translate(-50%, -50%) scale(0.72);
      opacity: 0.9;
      transition: transform 90ms var(--ease-out), opacity 90ms ease;
      z-index: 5;
    }
    .ios-ripple.down { transform: translate(-50%, -50%) scale(1); }
    .ios-ripple.release {
      transform: translate(-50%, -50%) scale(1.48);
      opacity: 0;
      transition: transform 220ms var(--ease-out), opacity 220ms ease-out;
    }
    .ios-drag-dot {
      position: absolute;
      width: 18px;
      height: 18px;
      border-radius: 999px;
      border: 1.5px solid rgba(250, 250, 250, 0.92);
      background: rgba(250, 250, 250, 0.16);
      pointer-events: none;
      transform: translate(-50%, -50%);
      z-index: 5;
      transition: opacity 140ms ease;
    }

    /* ================= FLOATING OVERLAY SURFACES (@starting-style) ================= */
    .pop-surface {
      position: fixed;
      z-index: 820;
      display: none;
      flex-direction: column;
      background: rgba(22, 22, 26, 0.96);
      backdrop-filter: blur(14px);
      -webkit-backdrop-filter: blur(14px);
      border: 1px solid var(--line-strong);
      border-radius: 10px;
      box-shadow: var(--shadow-overlay);
      opacity: 0;
      --enter-transform: translate3d(0, -5px, 0) scale(0.965);
      transform: var(--enter-transform);
      transition:
        opacity var(--dur-micro) var(--ease-out),
        transform var(--dur-ui) var(--ease-out),
        display var(--dur-ui) allow-discrete;
    }
    .pop-surface.open {
      display: flex;
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
    }
    @starting-style {
      .pop-surface.open {
        opacity: 0;
        transform: var(--enter-transform);
      }
    }

    /* Screen Menu Popover (replaces permanent 228px left rail) */
    .screen-menu {
      top: 46px;
      left: 10px;
      width: 286px;
      max-height: calc(100vh - 64px);
      transform-origin: top left;
      overflow: hidden;
    }
    .sm-top {
      padding: 10px;
      border-bottom: 1px solid var(--line-subtle);
      display: flex;
      flex-direction: column;
      gap: 7px;
    }
    .rail-prog { display: flex; align-items: center; justify-content: space-between; font-size: 11px; color: var(--ink-2); }
    .prog-track { height: 3px; background: var(--bg-raised); border-radius: 999px; overflow: hidden; }
    .prog-fill { height: 100%; background: var(--sem-ok); width: 0%; transition: width 220ms var(--ease-out); }
    .rail-list { flex: 1; overflow-y: auto; padding: 6px 6px 10px; }
    .grp-h {
      font-size: 10px;
      font-weight: 600;
      text-transform: uppercase;
      letter-spacing: 0.08em;
      color: var(--ink-3);
      padding: 8px 8px 4px;
    }
    .s-row {
      width: 100%;
      height: 28px;
      padding: 0 8px;
      border-radius: 6px;
      border: 1px solid transparent;
      background: transparent;
      justify-content: flex-start;
      gap: 8px;
      color: var(--ink-2);
      margin-bottom: 1px;
    }
    .s-row:hover { background: var(--bg-raised); color: var(--ink-1); border-color: transparent; }
    .s-row.current { background: var(--bg-raised); color: var(--ink-1); font-weight: 600; border-color: var(--line-default); }
    .s-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; text-align: left; font-size: 12px; }

    /* Web Viewport Popover */
    .vp-popover {
      top: 46px;
      left: 50%;
      width: 274px;
      padding: 10px;
      gap: 9px;
      transform-origin: top center;
    }
    .pop-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      font-size: 11.5px;
      color: var(--ink-2);
    }
    .pop-k { font-size: 11px; color: var(--ink-3); }
    .pop-url {
      font-family: var(--mono);
      font-size: 10.5px;
      color: var(--ink-2);
      background: var(--bg-canvas);
      border: 1px solid var(--line-subtle);
      border-radius: 6px;
      padding: 5px 8px;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    /* Side-Floating iOS Device Palette (never covers phone; stays open while interacting) */
    .ios-palette {
      top: 52px;
      left: 14px;
      width: 274px;
      padding: 11px;
      gap: 9px;
      transform-origin: top left;
      z-index: 60;
    }
    .ios-sel {
      height: 25px;
      background: var(--bg-canvas);
      border: 1px solid var(--line-default);
      border-radius: 6px;
      padding: 0 7px;
      font-size: 11.5px;
      color: var(--ink-1);
      outline: none;
      max-width: 170px;
    }
    .ios-sel:hover, .ios-sel:focus { border-color: var(--line-strong); }
    .ios-type-in {
      width: 100%;
      height: 28px;
      background: var(--bg-canvas);
      border: 1px solid var(--line-default);
      border-radius: 6px;
      padding: 0 8px;
      font-size: 11.5px;
      color: var(--ink-1);
      outline: none;
      transition: border-color 120ms, box-shadow 120ms;
    }
    .ios-type-in:focus {
      border-color: var(--sem-code);
      box-shadow: 0 0 0 2px var(--sem-code-soft);
    }

    /* Status Quick Menu */
    .status-menu {
      top: 46px;
      width: 164px;
      padding: 4px;
      gap: 2px;
      transform-origin: top right;
    }
    .menu-item {
      width: 100%;
      height: 28px;
      padding: 0 8px;
      border: none;
      background: transparent;
      border-radius: 5px;
      justify-content: flex-start;
      color: var(--ink-2);
      font-size: 12px;
    }
    .menu-item:hover { background: var(--bg-raised); color: var(--ink-1); }
    .menu-item.active { color: var(--ink-1); font-weight: 600; }
    .menu-div { height: 1px; background: var(--line-subtle); margin: 3px 4px; }

    /* iOS Inline Pin Composer Popover */
    .ios-popover {
      width: 344px;
      padding: 10px;
      gap: 7px;
      z-index: 880;
    }

    /* ================= FLOATING RIGHT TRAY (368px, NO SCRIM, ZERO CANVAS REFLOW) ================= */
    .tray {
      position: fixed;
      top: 50px;
      right: 10px;
      bottom: 10px;
      width: min(368px, calc(100vw - 20px));
      z-index: 65;
      display: none;
      flex-direction: column;
      overflow: hidden;
      background: rgba(20, 20, 24, 0.96);
      backdrop-filter: blur(16px);
      -webkit-backdrop-filter: blur(16px);
      border: 1px solid var(--line-strong);
      border-radius: 11px;
      box-shadow: var(--shadow-overlay);
      transform-origin: center right;
      opacity: 0;
      transform: translate3d(16px, 0, 0) scale(0.985);
      pointer-events: none;
      transition:
        opacity 150ms var(--ease-out),
        transform var(--dur-panel) var(--ease-drawer),
        display var(--dur-panel) allow-discrete;
    }
    .tray.open {
      display: flex;
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
      pointer-events: auto;
    }
    @starting-style {
      .tray.open {
        opacity: 0;
        transform: translate3d(16px, 0, 0) scale(0.985);
      }
    }
    .tray-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      padding: 8px 10px;
      border-bottom: 1px solid var(--line-subtle);
      flex-shrink: 0;
    }

    .pane { flex: 1; overflow-y: auto; display: none; flex-direction: column; min-height: 0; }
    .pane.active { display: flex; }

    .sec { padding: 11px 13px; border-bottom: 1px solid var(--line-subtle); display: flex; flex-direction: column; gap: 8px; }
    .sec-h {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      font-size: 11px;
      font-weight: 600;
      color: var(--ink-2);
    }
    .sec-sub { font-family: var(--mono); font-size: 10.5px; color: var(--ink-3); }

    .search-box {
      width: 100%;
      height: 26px;
      background: var(--bg-canvas);
      border: 1px solid var(--line-default);
      border-radius: 6px;
      padding: 0 8px;
      font-size: 12px;
      outline: none;
    }
    .search-box:focus { border-color: var(--line-strong); }
    .search-box::placeholder { color: var(--ink-3); }

    .files { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; }
    .f-chip {
      font-family: var(--mono);
      font-size: 10.5px;
      color: var(--ink-2);
      background: var(--bg-surface);
      border: 1px solid var(--line-subtle);
      padding: 2px 6px;
      border-radius: 4px;
      max-width: 100%;
      overflow: hidden;
      text-overflow: ellipsis;
    }

    .chk-row { display: flex; align-items: flex-start; gap: 8px; font-size: 12px; color: var(--ink-2); cursor: pointer; line-height: 1.4; }
    .chk-row input[type="checkbox"] {
      appearance: none;
      -webkit-appearance: none;
      width: 14px;
      height: 14px;
      min-width: 14px;
      margin-top: 2px;
      border-radius: 4px;
      border: 1px solid var(--line-strong);
      background: var(--bg-canvas);
      cursor: pointer;
      display: inline-grid;
      place-items: center;
      transition: background 120ms, border-color 120ms;
    }
    .chk-row input[type="checkbox"]:checked {
      background: var(--sem-ok);
      border-color: var(--sem-ok);
      background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12' fill='none' stroke='%2309090b' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpolyline points='2.5 6.5 5 9 9.5 3.5'/%3E%3C/svg%3E");
      background-size: 10px 10px;
      background-repeat: no-repeat;
      background-position: center;
    }
    .chk-row.done span { text-decoration: line-through; color: var(--ink-3); }

    /* Collapsed Screen-Note Composer inside Tray */
    .composer {
      margin-top: auto;
      padding: 10px 12px;
      border-top: 1px solid var(--line-subtle);
      background: var(--bg-chrome);
      display: flex;
      flex-direction: column;
      gap: 7px;
      flex-shrink: 0;
    }
    .composer-trigger {
      width: 100%;
      justify-content: flex-start;
      height: 30px;
      padding: 0 10px;
      background: var(--bg-canvas);
      border: 1px solid var(--line-default);
      color: var(--ink-3);
      font-weight: 400;
    }
    .composer-trigger:hover { color: var(--ink-2); border-color: var(--line-strong); background: var(--bg-canvas); }
    .composer-expanded { display: none; flex-direction: column; gap: 7px; }
    .composer.open .composer-trigger { display: none; }
    .composer.open .composer-expanded { display: flex; }

    textarea.box {
      width: 100%;
      min-height: 64px;
      resize: vertical;
      background: var(--bg-canvas);
      border: 1px solid var(--line-default);
      border-radius: 7px;
      padding: 8px 9px;
      font-size: 12.5px;
      line-height: 1.45;
      outline: none;
    }
    textarea.box:focus { border-color: var(--line-strong); }
    textarea.box::placeholder { color: var(--ink-3); }

    .sel-tag {
      font-family: var(--mono);
      font-size: 10.5px;
      color: var(--sem-pin-ink);
      background: var(--sem-pin-soft);
      border: 1px solid rgba(225, 29, 72, 0.28);
      padding: 6px 8px;
      border-radius: 6px;
      overflow-wrap: anywhere;
    }

    /* Note-First Pin Cards with Hover Actions & Accordion */
    .pin-wrap {
      display: grid;
      grid-template-rows: 1fr;
      transition: grid-template-rows 220ms var(--ease-out), opacity 180ms ease;
    }
    .pin-wrap.collapsing { grid-template-rows: 0fr; opacity: 0; }
    .pin-wrap > div { overflow: hidden; min-height: 0; }

    .pin-item {
      padding: 10px 11px;
      border-radius: 8px;
      background: var(--bg-canvas);
      border: 1px solid var(--line-default);
      display: flex;
      flex-direction: column;
      gap: 5px;
      position: relative;
      cursor: pointer;
      transition: border-color 140ms, background 180ms, opacity 180ms;
    }
    .pin-item:hover { border-color: var(--line-strong); }
    .pin-item.flash { border-color: var(--sem-pin); box-shadow: 0 0 0 2px var(--sem-pin-soft); }
    .pin-item.resolved-wash { background: rgba(16, 185, 129, 0.10); border-color: rgba(16, 185, 129, 0.42); }
    .pin-item.resolved { opacity: 0.48; }

    .pin-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 6px;
      min-height: 22px;
      position: relative;
    }
    .pin-idx {
      display: inline-grid;
      place-items: center;
      width: 18px;
      height: 18px;
      border-radius: 999px;
      background: var(--sem-pin);
      color: #fff;
      font-family: var(--mono);
      font-size: 10px;
      font-weight: 700;
      flex-shrink: 0;
      transition: background 200ms ease;
    }
    .pin-item.resolved .pin-idx, .pin-item.resolved-wash .pin-idx { background: var(--sem-ok); }

    .pin-actions {
      position: absolute;
      right: 0;
      top: 50%;
      transform: translateY(-50%) translateX(4px);
      display: inline-flex;
      align-items: center;
      gap: 2px;
      padding-left: 14px;
      background: linear-gradient(90deg, transparent, var(--bg-canvas) 14px);
      opacity: 0;
      transition: opacity 120ms var(--ease-out), transform 120ms var(--ease-out);
    }
    .pin-item:hover .pin-actions,
    .pin-item:focus-within .pin-actions {
      opacity: 1;
      transform: translateY(-50%) translateX(0);
    }
    @media (hover: none) {
      .pin-actions { opacity: 1; transform: translateY(-50%); }
    }

    .pin-txt { font-size: 12.5px; color: var(--ink-1); white-space: pre-wrap; line-height: 1.45; }
    .pin-target-line {
      display: flex;
      align-items: center;
      gap: 5px;
      font-family: var(--mono);
      font-size: 10.5px;
      color: var(--ink-3);
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .pin-target-line .comp { color: var(--sem-code); }
    .pin-details {
      display: grid;
      grid-template-rows: 0fr;
      opacity: 0;
      transition: grid-template-rows 180ms var(--ease-out), opacity 140ms ease;
    }
    .pin-details.open { grid-template-rows: 1fr; opacity: 1; }
    .pin-details > div {
      overflow: hidden;
      min-height: 0;
      display: flex;
      flex-direction: column;
      gap: 3px;
      padding-top: 4px;
      font-family: var(--mono);
      font-size: 10px;
      color: var(--ink-3);
      overflow-wrap: anywhere;
    }
    .pin-foot { display: flex; align-items: center; flex-wrap: wrap; gap: 5px; padding-top: 2px; }

    .badge {
      display: inline-flex;
      align-items: center;
      gap: 4px;
      font-size: 10.5px;
      font-weight: 550;
      padding: 1px 6px;
      border-radius: 999px;
      border: 1px solid var(--line-default);
      color: var(--ink-2);
    }
    .badge.ok { color: var(--sem-ok-ink); border-color: rgba(16, 185, 129, 0.35); background: var(--sem-ok-soft); }
    .badge.warn { color: var(--sem-warn-ink); border-color: rgba(245, 158, 11, 0.35); background: var(--sem-warn-soft); }
    .badge.err { color: var(--sem-pin-ink); border-color: rgba(225, 29, 72, 0.35); background: var(--sem-pin-soft); }
    .issue-a { font-family: var(--mono); font-size: 10.5px; color: var(--sem-code); text-decoration: none; }
    .issue-a:hover { text-decoration: underline; }

    /* Agent / Onboarding */
    .onboard-box { display: flex; flex-direction: column; gap: 8px; }
    .onboard-lead { font-size: 11.5px; color: var(--ink-2); line-height: 1.45; }
    .code-snip {
      background: var(--bg-canvas);
      border: 1px solid var(--line-default);
      border-radius: 7px;
      padding: 7px 9px;
      font-family: var(--mono);
      font-size: 10.5px;
      line-height: 1.5;
      color: #d4d4d8;
      white-space: pre-wrap;
      word-break: break-all;
      user-select: all;
      margin: 0;
    }
    .code-snip-bar { display: flex; align-items: center; justify-content: space-between; gap: 6px; font-size: 10.5px; color: var(--ink-3); }
    .status-pill { display: inline-flex; align-items: center; gap: 6px; font-size: 11.5px; color: var(--ink-2); }

    /* Telemetry Cards */
    .err-card {
      padding: 8px 10px;
      border-radius: 7px;
      background: rgba(225, 29, 72, 0.08);
      border: 1px solid rgba(225, 29, 72, 0.26);
      font-family: var(--mono);
      font-size: 11px;
      color: #fecdd3;
      overflow-wrap: anywhere;
      transition: border-color 120ms ease;
    }
    .err-card:hover { border-color: rgba(225, 29, 72, 0.55); }
    .err-k { font-weight: 700; color: #fb7185; margin-right: 6px; text-transform: uppercase; }
    .net-card {
      padding: 7px 9px;
      border-radius: 7px;
      background: var(--bg-canvas);
      border: 1px solid var(--line-default);
      font-family: var(--mono);
      font-size: 10.5px;
      color: var(--ink-2);
      display: flex;
      flex-direction: column;
      gap: 3px;
      overflow-wrap: anywhere;
    }
    .net-card.fail { border-color: rgba(225, 29, 72, 0.35); background: rgba(225, 29, 72, 0.06); }
    .net-top { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
    .crumb-row {
      padding: 6px 8px;
      border-radius: 6px;
      background: var(--bg-canvas);
      border: 1px solid var(--line-subtle);
      font-family: var(--mono);
      font-size: 10.5px;
      color: var(--ink-2);
      overflow-wrap: anywhere;
    }
    .empty { color: var(--ink-3); font-size: 12px; text-align: center; padding: 20px 12px; line-height: 1.5; }

    /* ================= GALLERY OVERVIEW (MATTED EXHIBITION + ADAPTIVE ASPECT GRID) ================= */
    .gallery {
      display: flex;
      flex-direction: column;
      background: var(--bg-canvas);
      opacity: 0;
      transform: scale(1.025);
      visibility: hidden;
      pointer-events: none;
    }
    .app[data-mode="gallery"] .gallery {
      opacity: 1;
      transform: scale(1);
      visibility: visible;
      pointer-events: auto;
    }
    .gal-scroll { flex: 1; overflow-y: auto; padding: 18px 22px 48px; }
    .gal-sec { margin-bottom: 28px; }
    .gal-sec h2 {
      font-size: 10.5px;
      font-weight: 600;
      text-transform: uppercase;
      letter-spacing: 0.08em;
      color: var(--ink-3);
      margin: 0 0 11px;
      display: flex;
      align-items: center;
      gap: 7px;
    }
    .gal-grid {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
      gap: 14px;
    }
    .gal-grid.portrait-grid {
      grid-template-columns: repeat(auto-fill, minmax(196px, 1fr));
    }
    .gal-grid.mixed-grid {
      grid-template-columns: repeat(auto-fill, minmax(185px, 1fr));
      grid-auto-flow: dense;
    }
    .gal-grid.mixed-grid .g-card.is-landscape { grid-column: span 2; }
    @media (max-width: 520px) {
      .gal-grid.mixed-grid .g-card.is-landscape { grid-column: span 1; }
    }

    .g-card {
      background: var(--bg-surface);
      border: 1px solid var(--line-default);
      border-radius: var(--r-md);
      overflow: hidden;
      cursor: pointer;
      display: flex;
      flex-direction: column;
      content-visibility: auto;
      contain-intrinsic-size: 280px 260px;
      transition: border-color 140ms ease;
    }
    .g-card:hover { border-color: var(--line-strong); }
    .g-prev {
      aspect-ratio: 16 / 10;
      padding: 13px;
      background: var(--bg-mat);
      position: relative;
      overflow: hidden;
      border-bottom: 1px solid var(--line-subtle);
      display: grid;
      place-items: center;
    }
    .gal-grid.portrait-grid .g-prev { aspect-ratio: 3 / 4.2; padding: 14px; }
    .gal-grid.mixed-grid .g-prev { aspect-ratio: auto; height: 224px; padding: 13px; }
    .g-prev.live-mode { padding: 0; }
    .g-prev img {
      max-width: 100%;
      max-height: 100%;
      width: auto;
      height: auto;
      object-fit: contain;
      border-radius: 6px;
      border: 1px solid var(--line-default);
      box-shadow: 0 6px 20px rgba(0, 0, 0, 0.36);
      display: block;
    }
    .g-card.is-ios .g-prev img { border-radius: 12px; }
    .g-prev iframe {
      width: 1280px;
      height: 800px;
      transform: scale(0.24);
      transform-origin: top left;
      border: none;
      pointer-events: none;
      position: absolute;
      top: 0;
      left: 0;
      background: #fff;
    }
    .g-meta {
      padding: 9px 11px;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }
    .g-t { font-size: 12.5px; font-weight: 550; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink-1); }
    .g-idx { font-family: var(--mono); font-size: 10.5px; color: var(--ink-3); margin-right: 5px; font-weight: 400; }
    .g-p { font-family: var(--mono); font-size: 10px; color: var(--ink-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin-top: 1px; }
    .g-status-btn {
      height: 22px;
      padding: 0 6px;
      border-radius: 5px;
      background: transparent;
      border-color: transparent;
      font-size: 11px;
      color: var(--ink-2);
    }
    .g-status-btn:hover { background: var(--bg-raised); border-color: var(--line-default); color: var(--ink-1); }
    .ios-gal-placeholder {
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 6px;
      color: var(--ink-3);
      font-family: var(--mono);
      font-size: 10.5px;
      padding: 12px;
      text-align: center;
    }

    /* ================= COMMAND PALETTE (⌘K) & MODALS ================= */
    .cmd-bg {
      position: fixed;
      inset: 0;
      background: rgba(0, 0, 0, 0.58);
      backdrop-filter: blur(4px);
      -webkit-backdrop-filter: blur(4px);
      z-index: 900;
      display: none;
      align-items: flex-start;
      justify-content: center;
      padding-top: 11vh;
      opacity: 0;
      transition: opacity 110ms var(--ease-out), display 110ms allow-discrete;
    }
    .cmd-bg.open { display: flex; opacity: 1; }
    @starting-style { .cmd-bg.open { opacity: 0; } }

    .cmd-box {
      width: min(540px, 92vw);
      background: var(--bg-overlay);
      border: 1px solid var(--line-strong);
      border-radius: 11px;
      box-shadow: var(--shadow-overlay);
      overflow: hidden;
      display: flex;
      flex-direction: column;
      transform-origin: top center;
      transform: translate3d(0, 0, 0) scale(1);
      transition: transform 120ms var(--ease-out), opacity 110ms var(--ease-out);
    }
    @starting-style {
      .cmd-bg.open .cmd-box { opacity: 0; transform: translate3d(0, -6px, 0) scale(0.975); }
    }
    .cmd-in {
      width: 100%;
      height: 44px;
      background: transparent;
      border: none;
      border-bottom: 1px solid var(--line-subtle);
      padding: 0 14px;
      font-size: 13.5px;
      outline: none;
    }
    .cmd-list { max-height: 360px; overflow-y: auto; padding: 6px; }
    .cmd-sec-h {
      font-size: 10px;
      font-weight: 600;
      text-transform: uppercase;
      letter-spacing: 0.08em;
      color: var(--ink-3);
      padding: 7px 9px 3px;
    }
    .cmd-item {
      width: 100%;
      height: 33px;
      padding: 0 10px;
      border: none;
      background: transparent;
      border-radius: 6px;
      justify-content: space-between;
      color: var(--ink-2);
    }
    .cmd-item.sel { background: var(--bg-raised); color: var(--ink-1); }

    /* ================= SONNER-STYLE NON-BLOCKING TOASTS ================= */
    .toasts {
      position: fixed;
      bottom: 16px;
      left: 50%;
      transform: translateX(-50%);
      z-index: 950;
      display: flex;
      flex-direction: column-reverse;
      align-items: center;
      gap: 6px;
      pointer-events: none;
    }
    .toast {
      pointer-events: auto;
      background: var(--bg-raised);
      color: var(--ink-1);
      border: 1px solid var(--line-strong);
      border-radius: 9px;
      padding: 7px 11px;
      font-size: 12px;
      font-weight: 500;
      box-shadow: var(--shadow-overlay);
      display: inline-flex;
      align-items: center;
      gap: 9px;
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
      transition: opacity 180ms var(--ease-out), transform 220ms var(--ease-out);
    }
    @starting-style {
      .toast { opacity: 0; transform: translate3d(0, 10px, 0) scale(0.96); }
    }
    .toast.leaving { opacity: 0; transform: translate3d(0, 6px, 0) scale(0.97); }
    .toast.ok { border-color: rgba(16, 185, 129, 0.42); }
    .toast.err { border-color: rgba(225, 29, 72, 0.48); color: #fecdd3; }

    /* Overflow menu anchored per-pin */
    .pin-overflow-menu {
      width: 176px;
      padding: 4px;
      gap: 2px;
      z-index: 890;
      transform-origin: top right;
    }

    @media (max-width: 960px) {
      .hide-md { display: none !important; }
      .screen-pager { max-width: 155px; }
    }
  </style>
</head>
<body>
<div class="sr-only" id="srStatus" role="status" aria-live="polite"></div>

<div class="app" id="appRoot" data-mode="sequence">
  <!-- SINGLE 40px CONTEXTUAL TOPBAR -->
  <header class="topbar">
    <div class="tb-zone">
      <button class="brand-btn" onclick="openCmd()" title="Sekans · Command Palette (⌘K)">
        <svg viewBox="0 0 36 36" fill="none" aria-hidden="true">
          <rect width="36" height="36" rx="9" fill="#F4F4F5"/>
          <rect x="18" y="8.8" width="13" height="13" rx="1.6" transform="rotate(45 18 8.8)" fill="#09090B"/>
        </svg>
      </button>

      <!-- Sequence Left: Screen Pager + Step -->
      <button class="screen-pager seq-only" id="btnScreenMenu" onclick="toggleScreenMenu()" title="Screens & progress (B) · Jump (⌘K)">
        <span class="st-dot" id="topDot"></span>
        <span class="screen-pager-title" id="topTitle">Loading…</span>
        <span class="screen-pager-idx" id="topIdx">0/0</span>
        <kbd class="hide-md">⌘K</kbd>
      </button>
      <button class="icon-btn seq-only" onclick="step(-1)" title="Previous screen ([)">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><polyline points="15 18 9 12 15 6"/></svg>
      </button>
      <button class="icon-btn seq-only" onclick="step(1)" title="Next screen (])">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><polyline points="9 18 15 12 9 6"/></svg>
      </button>

      <!-- Gallery Left: Mode Switch + Search -->
      <div class="seg gal-only" id="galModeSeg">
        <span class="seg-thumb" aria-hidden="true"></span>
        <button onclick="setMode('sequence')">Sequence</button>
        <button class="active" onclick="setMode('gallery')">Gallery</button>
      </div>
      <input class="search-box gal-only" id="galSearch" placeholder="Search screens…" style="width:180px" oninput="renderGallery()">
    </div>

    <div class="tb-center">
      <!-- Sequence Center: Mode Switch + Single Target/Viewport Pill -->
      <div class="seg seq-only" id="modeSeg">
        <span class="seg-thumb" aria-hidden="true"></span>
        <button id="modeSeq" class="active" onclick="setMode('sequence')">Sequence</button>
        <button id="modeGal" onclick="setMode('gallery')">Gallery</button>
      </div>
      <button class="seq-only" id="btnTargetTrigger" onclick="toggleTargetSurface()" title="Viewport, stage &amp; reload (⌥V cycles)">
        <span class="mcp-dot" id="targetPillDot" style="display:none"></span>
        <span id="targetPillLabel">Desktop</span>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" style="width:11px;height:11px;opacity:.65"><polyline points="6 9 12 15 18 9"/></svg>
      </button>

      <!-- Gallery Center: Status Filter Tabs with Inline Counts -->
      <div class="seg gal-only" id="galFilterSeg">
        <span class="seg-thumb" aria-hidden="true"></span>
        <button id="gfAll" class="active" onclick="setGalFilter('all')">All<span class="cnt" id="gcAll"></span></button>
        <button id="gfPending" onclick="setGalFilter('pending')">Pending<span class="cnt" id="gcPending"></span></button>
        <button id="gfFlagged" onclick="setGalFilter('flagged')">Flagged<span class="cnt" id="gcFlagged"></span></button>
        <button id="gfApproved" onclick="setGalFilter('approved')">Approved<span class="cnt" id="gcApproved"></span></button>
      </div>
      <div class="seg gal-only" id="galTargetSeg" style="display:none">
        <span class="seg-thumb" aria-hidden="true"></span>
        <button id="gtAll" class="active" onclick="setGalTargetFilter('all')">All</button>
        <button id="gtWeb" onclick="setGalTargetFilter('web')">Web</button>
        <button id="gtIos" onclick="setGalTargetFilter('ios')">iOS</button>
      </div>
    </div>

    <div class="tb-right">
      <!-- Sequence Right: Grab, Split Approve, Living Context Pills -->
      <button class="seq-only" id="pickBtn" onclick="togglePick()" title="Grab component &amp; pin (P or Right-Click)">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><circle cx="12" cy="12" r="3"/><path d="M12 2v4m0 12v4M2 12h4m12 0h4"/></svg>
        <span class="hide-md">Grab</span>
        <kbd>P</kbd>
      </button>

      <div class="split-approve seq-only">
        <button class="approve-btn approve-main" id="approveBtn" onclick="approveAndNext()" title="Approve and advance to next screen">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><polyline id="approveChkPath" pathLength="1" points="20 6 9 17 4 12"/></svg>
          <span>Approve</span>
        </button>
        <button class="approve-btn approve-caret" id="approveCaretBtn" onclick="toggleStatusMenu(this)" title="Set status without advancing">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" style="width:11px;height:11px"><polyline points="6 9 12 15 18 9"/></svg>
        </button>
      </div>

      <button class="seq-only" id="btnTrayPins" onclick="toggleTrayTab('test')" title="Review pins &amp; checklist (I)">
        <span>Pins</span>
        <span class="pin-cnt" id="topPinCount" style="display:none">0</span>
      </button>

      <button class="issues-pill seq-only" id="btnTrayIssues" onclick="toggleTrayTab('errors')" title="Runtime errors, network &amp; steps">
        <span id="topIssuesLabel">0 issues</span>
      </button>

      <!-- Gallery Right: Preview/Live Toggle -->
      <div class="seg gal-only" id="galThumbSeg">
        <span class="seg-thumb" aria-hidden="true"></span>
        <button id="gmThumb" class="active" onclick="setGalThumbMode('thumb')">Preview</button>
        <button id="gmLive" onclick="setGalThumbMode('live')">Live</button>
      </div>

      <!-- Living MCP / Agent Pill (Visible in both Sequence & Gallery) -->
      <button id="mcpPill" onclick="toggleTrayTab('agent')" title="MCP coding agent status &amp; setup">
        <span class="mcp-dot" id="mcpDot"></span>
        <span id="mcpPillLabel">Connect Agent</span>
      </button>
    </div>
  </header>

  <button class="focus-restore sm" onclick="toggleFocusMode()" title="Restore toolbar (F)">Restore Chrome <kbd>F</kbd></button>

  <!-- STACKED MAIN VIEWS (DEPTH-AXIS SEQUENCE <-> GALLERY) -->
  <div class="main-stack">
    <!-- SEQUENCE STAGE (FULL-BLEED CANVAS) -->
    <main class="view-layer workspace" id="seqView">
      <div class="reload-shimmer" id="reloadShimmer"></div>
      <div class="grab-chip" id="pickBanner">
        <span id="pickBannerText"><strong>Grab active</strong> — Click an element to pin</span>
        <button class="sm ghost" id="iosUnfreezeBtn" onclick="togglePick(false)" style="color:#fecdd3;height:20px;padding:0 6px">Esc</button>
      </div>

      <div class="frame-wrap" id="frameWrap">
        <div class="vp-shell" id="vpShell">
          <div class="frame-veil" id="frameVeil"></div>
          <iframe id="liveFrame" src="about:blank"></iframe>
        </div>

        <div class="ios-stage" id="iosStage">
          <div class="ios-bezel" id="iosBezel">
            <div class="ios-screen-wrap" id="iosScreenWrap">
              <img id="iosStream" alt="iOS Simulator Live Stream" draggable="false">
              <canvas id="iosFrozenCanvas"></canvas>
              <div class="ios-frozen-glow" id="iosFrozenGlow"></div>
              <svg id="iosOverlay" viewBox="0 0 393 852" preserveAspectRatio="xMidYMid meet">
                <g id="iosPinsGroup"></g>
                <g id="iosFocusGroup"></g>
                <g id="iosHoverGroup" style="opacity:0">
                  <rect x="0" y="0" width="100" height="100" rx="5" fill="rgba(225,29,72,0.12)" stroke="#e11d48" stroke-width="2" vector-effect="non-scaling-stroke"/>
                </g>
              </svg>
              <div class="ios-status-overlay" id="iosStreamStatus">
                <strong id="iosStatusTitle">Waiting for iOS Simulator stream…</strong>
                <div id="iosStatusDesc" style="font-size:11.5px;max-width:260px">Boot an iOS Simulator or pick a device from the device palette.</div>
                <div style="display:flex;gap:6px">
                  <button class="sm" onclick="startIosStream(true)">Reconnect</button>
                  <button class="sm ghost" onclick="refreshIosDevices()">Scan Devices</button>
                </div>
              </div>
            </div>
          </div>
          <div class="ios-typing-chip" id="iosTypingChip">Typing to iPhone · <kbd>Esc</kbd> release keyboard</div>
          <div class="ios-tooltip" id="iosTooltip"></div>
        </div>
      </div>

      <!-- Quiet off-sequence route chip (only appears when navigating to an untracked route) -->
      <div class="route-chip" id="routeChip">
        <span class="route-chip-path" id="routeChipPath">/</span>
        <button class="sm" onclick="openAddScreen()" style="height:20px;font-size:10.5px;padding:0 7px">+ Save route</button>
      </div>
    </main>

    <!-- GALLERY OVERVIEW -->
    <section class="view-layer gallery" id="galView" inert>
      <div class="gal-scroll" id="galScroll"></div>
    </section>
  </div>
</div>

<!-- SCREEN MENU POPOVER (ON-DEMAND LEFT RAIL) -->
<div class="pop-surface screen-menu" id="screenMenu">
  <div class="sm-top">
    <div class="rail-prog">
      <span id="projLabel" style="font-weight:600;color:var(--ink-1);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:170px">Project</span>
      <span class="mono" style="color:var(--sem-ok)" id="progText">0/0</span>
    </div>
    <div class="prog-track"><div class="prog-fill" id="progBar"></div></div>
    <div style="display:flex;gap:5px">
      <input class="search-box" id="railSearch" placeholder="Filter screens…" oninput="renderRail()" style="flex:1;min-width:0">
      <button class="sm" onclick="closeScreenMenu();openAddScreen()" title="Add screen" style="height:26px;padding:0 8px">+ Add</button>
    </div>
    <button class="sm" id="saveCfgBtn" onclick="saveConfigToml()" style="display:none;width:100%;justify-content:center;border-color:rgba(96,165,250,0.35);color:#93c5fd;background:var(--sem-code-soft)">Save sekans.toml</button>
  </div>
  <div class="rail-list" id="railList"></div>
</div>

<!-- WEB VIEWPORT & STAGE POPOVER -->
<div class="pop-surface vp-popover" id="vpPopover">
  <div class="pop-row">
    <span class="pop-k">Viewport <kbd>⌥V</kbd></span>
    <div class="seg" id="vpSeg">
      <span class="seg-thumb" aria-hidden="true"></span>
      <button id="vpDesktop" class="active" onclick="setViewport('desktop')">Desktop</button>
      <button id="vpTablet" onclick="setViewport('tablet')">820</button>
      <button id="vpMobile" onclick="setViewport('mobile')">390</button>
    </div>
  </div>
  <div class="pop-row">
    <span class="pop-k">Stage Mat</span>
    <div class="seg" id="matSeg">
      <span class="seg-thumb" aria-hidden="true"></span>
      <button id="matDark" class="active" onclick="setStageMat('dark')">Dark</button>
      <button id="matMid" onclick="setStageMat('mid')">Mid</button>
      <button id="matLight" onclick="setStageMat('light')">Light</button>
    </div>
  </div>
  <div class="pop-url" id="stageUrl">-</div>
  <div style="display:flex;gap:5px">
    <button class="sm" onclick="reloadFrame();closeVpPopover()" style="flex:1">Reload <kbd>R</kbd></button>
    <button class="sm" onclick="openExternal();closeVpPopover()" style="flex:1">Open Tab ↗</button>
    <button class="sm ghost" onclick="closeVpPopover();openAddScreen()" title="Save route">+ Route</button>
  </div>
</div>

<!-- SIDE-FLOATING iOS DEVICE PALETTE -->
<div class="pop-surface ios-palette" id="iosPalette">
  <div class="pop-row">
    <span style="font-size:11.5px;font-weight:600;color:var(--ink-1)">iOS Simulator</span>
    <div style="display:flex;align-items:center;gap:6px">
      <span class="badge" id="iosKitBadge"><span class="mcp-dot" id="iosKitDot" style="width:6px;height:6px"></span><span id="iosKitLabel">Zero-SDK</span></span>
      <button class="sm ghost" onclick="closeIosPalette()" style="height:20px;padding:0 5px">✕</button>
    </div>
  </div>
  <div class="pop-row">
    <span class="pop-k">Device</span>
    <div style="display:flex;gap:4px;align-items:center">
      <select class="ios-sel" id="iosDeviceSel" onchange="switchIosDevice(this.value)">
        <option value="">Scanning…</option>
      </select>
      <button class="sm ghost" onclick="refreshIosDevices()" title="Rescan devices">↻</button>
    </div>
  </div>
  <div class="pop-row">
    <span class="pop-k">Appearance</span>
    <div class="seg" id="iosThemeSeg">
      <span class="seg-thumb" aria-hidden="true"></span>
      <button id="iosThemeLight" class="active" onclick="setIosAppearance('light')">Light</button>
      <button id="iosThemeDark" onclick="setIosAppearance('dark')">Dark</button>
    </div>
  </div>
  <div class="pop-row">
    <span class="pop-k">Dynamic Type</span>
    <select class="ios-sel" id="iosTextSizeSel" onchange="setIosTextSize(this.value)" style="width:128px">
      <option value="large">Large (Default)</option>
      <option value="extra-large">XL</option>
      <option value="extra-extra-large">XXL</option>
      <option value="extra-extra-extra-large">XXXL</option>
      <option value="accessibility-extra-large">AX-XL</option>
    </select>
  </div>
  <div class="pop-row">
    <span class="pop-k">Tools</span>
    <div style="display:flex;gap:4px">
      <button class="sm" id="iosStatusBarBtn" onclick="toggleIosStatusBar()" title="Clean status bar (9:41)">9:41</button>
      <button class="sm" onclick="captureIosThumbnail()" title="Capture gallery thumbnail">Shot</button>
      <button class="sm" onclick="fetchIosTree(true)" title="Refresh accessibility tree">AX</button>
    </div>
  </div>
  <input class="ios-type-in" id="iosTypeInput" placeholder="Type text to iPhone + Enter…" onkeydown="iosTypeKey(event)" onfocus="setIosTypingState(true)" onblur="setIosTypingState(false)">
  <div style="display:flex;gap:5px">
    <button class="sm" onclick="sendIosButton('home')" style="flex:1">Home</button>
    <button class="sm" onclick="relaunchIosApp()" style="flex:1">Relaunch <kbd>R</kbd></button>
    <button class="sm ghost" onclick="openExternal()" title="Inspect raw AX JSON">JSON</button>
  </div>
  <div class="pop-url" id="iosStageUrl">/</div>
</div>

<!-- STATUS QUICK-TRIAGE MENU -->
<div class="pop-surface status-menu" id="statusMenu">
  <button class="menu-item" id="smPending" onclick="pickStatusMenu('pending')"><span class="st-dot"></span><span>Pending</span></button>
  <button class="menu-item" id="smFlagged" onclick="pickStatusMenu('flagged')"><span class="st-dot flagged"></span><span>Flagged</span></button>
  <button class="menu-item" id="smApproved" onclick="pickStatusMenu('approved')"><span class="st-dot approved"></span><span>Approved</span></button>
</div>

<!-- PER-PIN OVERFLOW MENU -->
<div class="pop-surface pin-overflow-menu" id="pinOverflowMenu">
  <button class="menu-item" onclick="runOverflowPinAction('edit')">Edit note</button>
  <button class="menu-item" onclick="runOverflowPinAction('copy-grab')">Copy Grab context</button>
  <button class="menu-item" id="pinOverflowForgejo" onclick="runOverflowPinAction('forgejo')">Export to Forgejo</button>
  <div class="menu-div"></div>
  <button class="menu-item danger" onclick="runOverflowPinAction('delete')">Delete pin</button>
</div>

<!-- iOS INLINE PIN POPOVER -->
<div class="pop-surface ios-popover" id="iosInlinePopover">
  <div style="display:flex;align-items:center;justify-content:space-between;gap:6px">
    <div id="iosPopTitle" style="font-family:var(--mono);font-size:11px;color:var(--sem-code);font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap"></div>
    <button class="sm ghost" onclick="closeIosPopover()" style="height:20px;padding:0 5px">✕</button>
  </div>
  <div id="iosPopMeta" style="font-family:var(--mono);font-size:10px;color:var(--ink-3);overflow-wrap:anywhere"></div>
  <textarea class="box" id="iosPopNote" spellcheck="false" style="min-height:64px" placeholder="Write a note… (Enter: Pin · ⌘Enter: Save &amp; Copy)"></textarea>
  <div style="display:flex;gap:5px">
    <button class="sm" onclick="submitIosPopover('pin')" style="flex:1;height:26px">Save Pin</button>
    <button class="sm primary-btn" id="iosPopAgentBtn" onclick="submitIosPopover('agent')" style="flex:1;height:26px">Save &amp; Copy</button>
    <button class="sm ghost" onclick="copyIosPopoverContext()" style="height:26px">Copy</button>
  </div>
</div>

<!-- FLOATING RIGHT OVERLAY TRAY (ZERO CANVAS REFLOW) -->
<aside class="tray" id="rightTray" aria-label="Sekans Inspector Tray">
  <div class="tray-head">
    <div class="seg" id="trayTabSeg">
      <span class="seg-thumb" aria-hidden="true"></span>
      <button id="tabBtnTest" class="active" onclick="setTab('test')">Review</button>
      <button id="tabBtnAgent" onclick="setTab('agent')">Agent</button>
      <button id="tabBtnErr" onclick="setTab('errors')">Issues<span class="cnt" id="errCount"></span></button>
    </div>
    <button class="icon-btn" onclick="closeTray()" title="Close Tray (Esc)">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>
    </button>
  </div>

  <!-- TAB 1: REVIEW & PINS -->
  <div class="pane active" id="paneTest">
    <div class="sec" id="reviewMetaSec" style="gap:6px">
      <div class="sec-h">
        <div style="display:flex;align-items:center;gap:6px;min-width:0">
          <span class="st-dot" id="trayStatusDot"></span>
          <span id="trayScreenName" style="color:var(--ink-1);overflow:hidden;text-overflow:ellipsis;white-space:nowrap">Screen</span>
          <span class="sec-sub" id="screenTargetBadge"></span>
        </div>
        <button class="sm primary-btn" id="trayQuickHandoffBtn" onclick="sendOpenPinsToAgent()" style="display:none">Copy Open Pins</button>
      </div>
      <details id="filesDisclosure" style="display:none">
        <summary style="font-size:11px;color:var(--ink-3);cursor:pointer;user-select:none" id="filesSummary">Files (0)</summary>
        <div class="files" id="fileChips"></div>
      </details>
    </div>

    <div class="sec" id="checklistSec" style="display:none">
      <details id="checklistDetails" open>
        <summary class="sec-h" style="cursor:pointer;user-select:none;list-style:none">
          <span>Checklist</span>
          <span class="sec-sub" id="checkCount">0/0</span>
        </summary>
        <div id="checklistBox" style="display:flex;flex-direction:column;gap:6px;margin-top:8px"></div>
      </details>
    </div>

    <div class="sec" style="border-bottom:none;flex:1">
      <div class="sec-h">
        <span>Pins <span class="sec-sub" id="pinCountLabel">0 open</span></span>
        <div class="seg" id="pinFilterSeg">
          <span class="seg-thumb" aria-hidden="true"></span>
          <button id="pfOpen" class="active" onclick="setPinFilter('open')" style="height:18px;font-size:10.5px;padding:0 7px">Open</button>
          <button id="pfAll" onclick="setPinFilter('all')" style="height:18px;font-size:10.5px;padding:0 7px">All</button>
        </div>
      </div>
      <div id="pinList" style="display:flex;flex-direction:column;gap:7px"></div>
    </div>

    <div class="composer" id="trayComposer">
      <button class="composer-trigger" onclick="openTrayComposer()">+ Add general screen note…</button>
      <div class="composer-expanded">
        <div id="pickedInfo" style="display:none"></div>
        <textarea class="box" id="pinInput" spellcheck="false" placeholder="Write a screen note… (Enter to save · ⌘Enter to save &amp; copy)"></textarea>
        <div style="display:flex;gap:6px">
          <button class="sm ghost" onclick="closeTrayComposer()">Cancel</button>
          <button class="sm" onclick="savePin()" style="flex:1">Save Pin</button>
          <button class="sm primary-btn" id="composerAgentBtn" onclick="savePinAndAgent()" style="flex:1">Save &amp; Copy</button>
        </div>
      </div>
    </div>
  </div>

  <!-- TAB 2: AGENT & MCP ONBOARDING -->
  <div class="pane" id="paneAgent">
    <div class="sec" id="onboardSec">
      <div class="sec-h">
        <span>MCP Connection</span>
        <button class="sm ghost" id="onboardToggleBtn" onclick="toggleOnboarding()" style="height:20px;font-size:10.5px;padding:0 6px">Hide</button>
      </div>
      <div class="status-pill">
        <span class="mcp-dot waiting" id="agentConnDot"></span>
        <span id="agentConnText">Waiting for MCP client…</span>
      </div>
      <div class="onboard-box" id="onboardBody">
        <div class="onboard-lead">Point any MCP coding agent at this loopback endpoint, then reload MCP in your agent.</div>
        <div style="display:flex;gap:6px;align-items:center">
          <pre class="code-snip" id="mcpEndpointDisplay" style="flex:1;padding:5px 8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis"></pre>
          <button class="sm primary-btn" id="copyMcpBtn" onclick="copyMcpUrl(this)" style="height:27px;padding:0 9px;flex-shrink:0">
            <span class="copy-ico">
              <svg class="ico-cp" viewBox="0 0 24 24" fill="none" stroke="currentColor"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>
              <svg class="ico-chk" viewBox="0 0 24 24" fill="none" stroke="currentColor"><polyline points="20 6 9 17 4 12"/></svg>
            </span>
            <span>Copy URL</span>
          </button>
        </div>
        <details id="clientRecipesDetails">
          <summary style="font-size:11px;color:var(--ink-3);cursor:pointer;user-select:none">Client setup recipes (Codex, Cursor, Windsurf, JSON)</summary>
          <div style="display:flex;flex-direction:column;gap:6px;margin-top:7px">
            <div class="seg" id="onboardClientSeg" style="width:100%">
              <span class="seg-thumb" aria-hidden="true"></span>
              <button style="flex:1" id="obCodex" class="active" onclick="setOnboardClient('codex')">Codex</button>
              <button style="flex:1" id="obCursor" onclick="setOnboardClient('cursor')">Cursor</button>
              <button style="flex:1" id="obWindsurf" onclick="setOnboardClient('windsurf')">Windsurf</button>
              <button style="flex:1" id="obJson" onclick="setOnboardClient('json')">JSON</button>
            </div>
            <div class="code-snip-bar">
              <span id="onboardHint">Run in your terminal:</span>
              <button class="sm" id="copyRecipeBtn" onclick="copyOnboardSnippet(this)" style="height:20px;font-size:10.5px;padding:0 7px">Copy</button>
            </div>
            <pre class="code-snip" id="onboardCode"></pre>
          </div>
        </details>
      </div>
    </div>

    <div class="sec" id="trustApprovalSec" style="display:none;gap:8px">
      <div class="sec-h">
        <span style="color:var(--sem-warn-ink)">Local Project Trust</span>
        <span class="sec-sub">Approval required</span>
      </div>
      <div id="trustApprovalList" style="display:flex;flex-direction:column;gap:6px"></div>
    </div>

    <div class="sec">
      <div class="sec-h">
        <span>Screen Handoff</span>
        <span class="sec-sub" id="agentDispatchMode">MCP</span>
      </div>
      <div style="display:flex;gap:6px">
        <button class="primary-btn" id="openPinsAgentBtn" onclick="sendOpenPinsToAgent()" style="flex:1">Copy Open Pins Prompt</button>
        <button class="sm" onclick="copyStarterPrompt(this)" title="Copy concise MCP starter prompt">Starter</button>
      </div>
      <details id="customTaskDetails" style="margin-top:4px">
        <summary style="font-size:11px;color:var(--ink-3);cursor:pointer;user-select:none">Custom instructions &amp; context</summary>
        <div style="display:flex;flex-direction:column;gap:8px;margin-top:8px">
          <textarea class="box" id="agentPrompt" spellcheck="false" placeholder="Describe a custom fix for this screen…"></textarea>
          <label class="chk-row">
            <input type="checkbox" id="includeContext" checked>
            <span>Include open pins and screen errors</span>
          </label>
          <div style="display:flex;gap:6px">
            <button class="primary-btn" id="runAgentBtn" onclick="runScreenAgentAction()" style="flex:1">Copy Prompt</button>
            <button class="sm" id="copyCustomFallbackBtn" onclick="runScreenAgentAction({ forceCopy: true })" style="display:none">Copy</button>
          </div>
        </div>
      </details>
    </div>

    <div class="sec" id="dispatchHistorySec" style="display:none;border-bottom:none;flex:1">
      <div class="sec-h"><span>Dispatched Tasks</span></div>
      <div id="agentHistory" style="display:flex;flex-direction:column;gap:7px"></div>
    </div>
  </div>

  <!-- TAB 3: RUNTIME ERRORS, NETWORK & BREADCRUMBS -->
  <div class="pane" id="paneErrors">
    <div class="sec" style="gap:8px">
      <div class="seg" id="telTabSeg" style="width:100%">
        <span class="seg-thumb" aria-hidden="true"></span>
        <button style="flex:1" id="telErr" class="active" onclick="setTelTab('errors')">Errors</button>
        <button style="flex:1" id="telNet" onclick="setTelTab('network')">Network<span class="cnt" id="netCount"></span></button>
        <button style="flex:1" id="telCrumbs" onclick="setTelTab('breadcrumbs')">Steps</button>
      </div>
      <div style="display:flex;justify-content:space-between;align-items:center;gap:6px">
        <button class="sm" onclick="clearErrors()">Clear</button>
        <button class="sm primary-btn" id="fixErrorsBtn" onclick="sendErrorsToAgent()">Copy Errors Prompt</button>
      </div>
    </div>
    <div class="sec" style="border-bottom:none;flex:1">
      <div id="errorList" style="display:flex;flex-direction:column;gap:6px"></div>
    </div>
  </div>
</aside>

<!-- COMMAND PALETTE (⌘K — SCREENS + ACTIONS) -->
<div class="cmd-bg" id="cmdBg" onclick="if(event.target===this)closeCmd()">
  <div class="cmd-box" role="dialog" aria-modal="true" aria-label="Command Palette">
    <input class="cmd-in" id="cmdInput" placeholder="Jump to screen or run command…" oninput="renderCmd()" onkeydown="cmdKey(event)">
    <div class="cmd-list" id="cmdList"></div>
  </div>
</div>

<!-- ADD SCREEN MODAL -->
<div class="cmd-bg" id="addScreenBg" onclick="if(event.target===this)closeAddScreen()">
  <div class="cmd-box" style="width:min(430px,92vw);padding:14px;gap:10px" role="dialog" aria-modal="true" aria-label="Add Screen">
    <div style="display:flex;align-items:center;justify-content:space-between">
      <strong style="font-size:13px">Add Screen to Sequence</strong>
      <button class="sm ghost" onclick="closeAddScreen()">✕</button>
    </div>
    <div style="display:flex;flex-direction:column;gap:8px">
      <input class="search-box" id="addScPath" placeholder="Route (e.g. /dashboard/users?tab=active)">
      <input class="search-box" id="addScTitle" placeholder="Title (auto-generated from route if empty)">
      <div style="display:flex;gap:6px">
        <input class="search-box" id="addScGroup" placeholder="Group (e.g. Settings)" style="flex:1">
        <select class="search-box" id="addScTarget" style="width:130px"></select>
      </div>
      <label class="chk-row">
        <input type="checkbox" id="addScPersist" checked>
        <span>Persist to sekans.toml</span>
      </label>
    </div>
    <div style="display:flex;justify-content:flex-end;gap:6px;margin-top:2px">
      <button class="sm" onclick="closeAddScreen()">Cancel</button>
      <button class="sm primary-btn" onclick="submitAddScreen()">Add Screen</button>
    </div>
  </div>
</div>

<!-- MANUAL COPY FALLBACK MODAL -->
<div class="cmd-bg" id="copyFallbackBg" onclick="if(event.target===this)closeCopyFallback()">
  <div class="cmd-box" style="width:min(520px,92vw);padding:14px;gap:10px" role="dialog" aria-modal="true" aria-label="Manual Copy">
    <div style="display:flex;align-items:center;justify-content:space-between">
      <strong style="font-size:13px" id="copyFallbackTitle">Copy Text Manually</strong>
      <button class="sm ghost" onclick="closeCopyFallback()">✕</button>
    </div>
    <div style="font-size:11.5px;color:var(--ink-3)">Press <kbd>⌘C</kbd> / <kbd>Ctrl+C</kbd> — closes automatically once copied.</div>
    <textarea class="box" id="copyFallbackTa" readonly spellcheck="false" style="min-height:144px;font-family:var(--mono);font-size:11px"></textarea>
    <div style="display:flex;justify-content:space-between;align-items:center;gap:6px">
      <span id="copyFallbackAck" style="font-size:11.5px;color:var(--sem-ok-ink);opacity:0;transition:opacity 120ms">Copied ✓</span>
      <div style="display:flex;gap:6px">
        <button class="sm" onclick="selectCopyFallback()">Select All</button>
        <button class="sm primary-btn" onclick="closeCopyFallback()">Done</button>
      </div>
    </div>
  </div>
</div>

<!-- SONNER-STYLE NON-BLOCKING TOASTS -->
<div class="toasts" id="toasts"></div>

<script>
const ALLOWED_ONBOARD_CLIENTS = ["codex", "cursor", "windsurf", "json"];
const MCP_STALE_MS = 5 * 60 * 1000;
const prefersReducedMotion = () => window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

function safeStorageGet(key) {
  try { return window.localStorage ? window.localStorage.getItem(key) : null; } catch (_) { return null; }
}
function safeStorageSet(key, val) {
  try { if (window.localStorage) window.localStorage.setItem(key, val); } catch (_) {}
}
function loadOnboardClient() {
  const saved = safeStorageGet("sekans_onboard_client");
  return ALLOWED_ONBOARD_CLIENTS.includes(saved) ? saved : "codex";
}

let DATA = null;
let currentIdx = 0;
let mode = "sequence";
let viewport = "desktop";
let stageMat = safeStorageGet("sekans_stage_mat") || "dark";
let pickActive = false;
let pickedEl = null;
let galFilter = "all";
let galTargetFilter = "all";
let galThumbMode = "thumb";
let pinFilter = "open";
let telTab = "errors";
let activeTrayTab = "test";
let trayOpen = false;
let editingPinId = null;
let overflowPinId = null;
let statusMenuTargetScreenId = null;
let liveFramePath = "";
let runtimeErrors = [];
let networkLog = [];
let breadcrumbs = [];
let bootstrapSeq = 0;
let lastAppliedBootstrapSeq = 0;
let telemetryEpoch = 0;
let telemetryClearDepth = 0;
let telemetryFetchSeq = 0;
let lastAppliedTelemetrySeq = 0;
let telemetrySyncInFlight = false;
let telemetrySyncQueued = false;
let agentBusy = false;
let onboardClient = loadOnboardClient();
let onboardExplicit = safeStorageGet("sekans_onboard_collapsed") !== null;
let onboardCollapsed = safeStorageGet("sekans_onboard_collapsed") === "1";
let sseConnected = false;
let sseEverConnected = false;
let lastStepAt = 0;
let lastApproveAt = 0;
let stepCoalesceTimer = null;
let approveAdvanceTimer = null;
let iosStopTimer = null;
let focusMode = false;
let prevFocusEl = null;
let cmdItems = [];
let cmdSel = 0;
let lastCmdMouse = { x: 0, y: 0 };
let mcpWasLive = false;
let mcpWorkingUntil = 0;
let mcpWorkingTimer = null;
let screenRatios = new Map();
let pinDetailsOpen = new Set();
let lastUndoAction = null;
let focusPinSeq = 0;

// Native iOS Studio state
let iosDevices = [];
let iosDevicesLoaded = false;
let iosDisplay = { width: 393, height: 852 };
let iosAxNodes = [];
let iosHoveredNode = null;
let iosSelectedNode = null;
let iosPopoverContext = null;
let iosDraftByKey = new Map();
let iosActiveStreamTarget = null;
let iosActiveStreamUdid = null;
let iosAppearance = "light";
let iosStatusBarClean = false;
let iosThumbVer = 1;
let iosPointerDown = null;
let iosFocusedPinId = null;
let iosTreeFetchPromise = null;
let iosFrozen = false;
let iosPendingUnfreeze = false;
let iosActiveRipple = null;
let iosDragDot = null;
let iosTypingFocused = false;
let iosWasTypingBeforeGrab = false;

function getTarget(name) {
  return (DATA?.targets || []).find(t => t.name === name) || null;
}
function isIosTarget(name) {
  return getTarget(name)?.kind === "ios";
}
function isIosScreen(sc = curScreen()) {
  return !!sc && (sc.target_kind === "ios" || isIosTarget(sc.target));
}

function announceSr(msg) {
  const el = document.getElementById("srStatus");
  if (!el) return;
  el.textContent = "";
  requestAnimationFrame(() => { el.textContent = msg; });
}

/* ================= SEGMENTED CONTROL SLIDING THUMB ================= */
function syncSeg(segOrId) {
  const seg = typeof segOrId === "string" ? document.getElementById(segOrId) : segOrId;
  if (!seg) return;
  const thumb = seg.querySelector(".seg-thumb");
  const btn = seg.querySelector("button.active");
  if (!thumb || !btn || btn.offsetWidth === 0) return;
  thumb.style.width = btn.offsetWidth + "px";
  thumb.style.transform = `translate3d(${btn.offsetLeft}px, 0, 0)`;
  if (seg.dataset.ready !== "1") {
    requestAnimationFrame(() => { seg.dataset.ready = "1"; });
  }
}
function syncAllSegs() {
  document.querySelectorAll(".seg").forEach(syncSeg);
}
window.addEventListener("resize", () => requestAnimationFrame(syncAllSegs));

/* ================= SONNER-STYLE NON-BLOCKING TOASTS ================= */
function toast(msg, kind = "", opts = {}) {
  const box = document.getElementById("toasts");
  while (box.children.length >= 3) box.firstElementChild?.remove();
  const el = document.createElement("div");
  el.className = "toast " + kind;
  const span = document.createElement("span");
  span.textContent = msg;
  el.appendChild(span);
  if (opts.actionLabel && typeof opts.onAction === "function") {
    const btn = document.createElement("button");
    btn.className = "sm";
    btn.textContent = opts.actionLabel;
    btn.onclick = () => {
      dismiss();
      opts.onAction();
    };
    el.appendChild(btn);
  }
  const life = opts.duration || (opts.actionLabel ? 4500 : 2200);
  let timer = null;
  const dismiss = () => {
    clearTimeout(timer);
    el.classList.add("leaving");
    setTimeout(() => el.remove(), 180);
  };
  const arm = () => {
    clearTimeout(timer);
    timer = setTimeout(dismiss, life);
  };
  el.addEventListener("mouseenter", () => clearTimeout(timer));
  el.addEventListener("mouseleave", arm);
  box.appendChild(el);
  arm();
}

/* ================= 3-TIER SILENT COPY + BLUR-SCALE CHECK ================= */
function flashCopyBtn(btn) {
  if (!btn) return;
  btn.classList.add("copied");
  clearTimeout(btn.__copyTimer);
  btn.__copyTimer = setTimeout(() => btn.classList.remove("copied"), 1600);
}

function openCopyFallback(text, title = "Copy Text Manually") {
  prevFocusEl = document.activeElement;
  const bg = document.getElementById("copyFallbackBg");
  const ta = document.getElementById("copyFallbackTa");
  const ttl = document.getElementById("copyFallbackTitle");
  const ack = document.getElementById("copyFallbackAck");
  if (!bg || !ta) return;
  if (ttl) ttl.textContent = title;
  if (ack) ack.style.opacity = "0";
  ta.value = String(text ?? "");
  bg.classList.add("open");
  requestAnimationFrame(() => { ta.focus(); ta.select(); });
}
function closeCopyFallback() {
  const bg = document.getElementById("copyFallbackBg");
  if (bg) bg.classList.remove("open");
  restoreFocus();
}
function selectCopyFallback() {
  const ta = document.getElementById("copyFallbackTa");
  if (ta) { ta.focus(); ta.select(); }
}

async function copyText(text, successMsg = "Copied", fallbackTitle = "Copy Text Manually", triggerBtn = null) {
  const payload = String(text ?? "");
  if (!payload) return false;
  try {
    if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
      await navigator.clipboard.writeText(payload);
      if (triggerBtn) flashCopyBtn(triggerBtn);
      else toast(successMsg, "ok");
      announceSr("Copied to clipboard");
      return true;
    }
  } catch (_) {}
  try {
    const tmp = document.createElement("textarea");
    tmp.value = payload;
    tmp.setAttribute("readonly", "");
    tmp.style.cssText = "position:fixed;opacity:0;top:-9999px;left:-9999px";
    document.body.appendChild(tmp);
    tmp.select();
    const ok = document.execCommand && document.execCommand("copy");
    tmp.remove();
    if (ok) {
      if (triggerBtn) flashCopyBtn(triggerBtn);
      else toast(successMsg, "ok");
      announceSr("Copied to clipboard");
      return true;
    }
  } catch (_) {}
  openCopyFallback(payload, fallbackTitle);
  return false;
}

function restoreFocus() {
  if (prevFocusEl && document.contains(prevFocusEl) && typeof prevFocusEl.focus === "function") {
    try { prevFocusEl.focus({ preventScroll: true }); } catch (_) {}
  }
  prevFocusEl = null;
}

/* ================= MCP / AGENT STATE ================= */
function getMcpUrl() {
  return DATA?.agent?.mcp_url || (location.origin + "/mcp");
}
function hasAgentDispatch() {
  return !!DATA?.agent?.dispatch?.available;
}
function getAgentDispatchLabel() {
  return DATA?.agent?.dispatch?.label || "Agent";
}
function getBridgeDispatchLabel() {
  return "Save & Copy";
}
function hasPendingTrust() {
  const d = DATA?.agent?.dispatch;
  const fg = DATA?.forgejo;
  return Boolean((d?.configured && !d?.trusted) || (fg && !fg.trusted));
}

function getOnboardSpec(client) {
  const url = getMcpUrl();
  if (client === "codex") return { hint: "Run in your terminal:", code: `codex mcp add sekans --url ${url}` };
  if (client === "cursor") return { hint: "Add to .cursor/mcp.json:", code: JSON.stringify({ mcpServers: { sekans: { url } } }, null, 2) };
  if (client === "windsurf") return { hint: "Add to ~/.codeium/windsurf/mcp_config.json:", code: JSON.stringify({ mcpServers: { sekans: { serverUrl: url } } }, null, 2) };
  if (client === "json") return { hint: "Example JSON for compatible MCP clients:", code: JSON.stringify({ mcpServers: { sekans: { type: "http", url } } }, null, 2) };
  return { hint: "Universal Streamable HTTP MCP endpoint:", code: url };
}

function getMcpActivityState() {
  const client = DATA?.agent?.mcp_client || null;
  if (!sseConnected) return { kind: "offline", client, ageMs: Infinity };
  if (!client || !client.last_seen_at) return { kind: "waiting", client: null, ageMs: Infinity };
  const ts = Date.parse(client.last_seen_at);
  const ageMs = Number.isFinite(ts) ? Math.max(0, Date.now() - ts) : Infinity;
  if (ageMs > MCP_STALE_MS) return { kind: "stale", client, ageMs };
  return { kind: "active", client, ageMs };
}

function pulseMcpWorking(ms = 1400) {
  mcpWorkingUntil = Date.now() + ms;
  clearTimeout(mcpWorkingTimer);
  renderOnboarding();
  mcpWorkingTimer = setTimeout(() => {
    mcpWorkingUntil = 0;
    renderOnboarding();
  }, ms + 40);
}

function formatAgeLabel(ageMs) {
  if (!Number.isFinite(ageMs)) return "";
  const secs = Math.floor(ageMs / 1000);
  if (secs < 60) return "just now";
  const mins = Math.floor(secs / 60);
  if (mins < 60) return `${mins}m ago`;
  return `${Math.floor(mins / 60)}h ago`;
}

function renderTrustApprovals() {
  const sec = document.getElementById("trustApprovalSec");
  const list = document.getElementById("trustApprovalList");
  if (!sec || !list) return;
  const items = [];
  const d = DATA?.agent?.dispatch;
  if (d?.configured && !d?.trusted) {
    items.push({ scope: "agent_command", fingerprint: d.fingerprint || "", title: `Outbound command (${d.label || "Agent CLI"})`, detail: d.command_preview || "" });
  }
  const fg = DATA?.forgejo;
  if (fg && !fg.trusted) {
    items.push({ scope: "forgejo", fingerprint: fg.fingerprint || "", title: `Forgejo export (${fg.repo})`, detail: `${fg.base_url} · token env: ${fg.token_env}` });
  }
  if (!items.length) {
    sec.style.display = "none";
    list.innerHTML = "";
    return;
  }
  sec.style.display = "flex";
  list.innerHTML = items.map(it => `
    <div class="pin-item" style="cursor:default;gap:5px">
      <div style="font-size:11.5px;font-weight:600;color:var(--ink-1)">${esc(it.title)}</div>
      <div class="pin-target-line" style="white-space:normal;word-break:break-all">${esc(it.detail)}</div>
      <div style="display:flex;gap:6px;margin-top:2px">
        <button class="sm primary-btn" data-trust-scope="${esc(it.scope)}" data-trust-fingerprint="${esc(it.fingerprint)}">Trust Locally</button>
      </div>
    </div>`).join("");
}

async function updateProjectTrust(scope, approve, fingerprint = null) {
  try {
    const r = await fetch("/api/trust", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ scope, approve, fingerprint }),
    });
    const j = await r.json();
    if (!r.ok) {
      toast("Trust update failed: " + (j.error || r.status), "err");
      if (r.status === 409) await refreshBootstrap();
      return;
    }
    await refreshBootstrap();
    toast(approve ? "Project integration trusted locally" : "Trust revoked", "ok");
  } catch (err) {
    toast("Trust update failed: " + String(err), "err");
  }
}

function renderOnboarding() {
  const dispatch = DATA?.agent?.dispatch || { available: false, mode: "mcp_only", label: "MCP" };
  const activity = getMcpActivityState();
  const client = activity.client;
  const working = Date.now() < mcpWorkingUntil || agentBusy;
  const trustPending = hasPendingTrust();

  const mcpDot = document.getElementById("mcpDot");
  const connDot = document.getElementById("agentConnDot");
  const connText = document.getElementById("agentConnText");
  const pillLabel = document.getElementById("mcpPillLabel");

  if (activity.kind === "offline") {
    mcpDot.className = "mcp-dot";
    connDot.className = "mcp-dot";
    connText.textContent = "Studio disconnected — reconnecting…";
    pillLabel.textContent = "Offline";
    mcpWasLive = false;
  } else if (activity.kind === "active") {
    const justConnected = !mcpWasLive;
    mcpWasLive = true;
    const ver = client.version ? ` v${client.version}` : "";
    const age = formatAgeLabel(activity.ageMs);
    const dotCls = working ? "mcp-dot working" : (trustPending ? "mcp-dot waiting" : ("mcp-dot live" + (justConnected ? " just-connected" : "")));
    mcpDot.className = dotCls;
    connDot.className = working ? "mcp-dot working" : "mcp-dot live";
    connText.textContent = working ? `${client.name}${ver} · working…` : `${client.name}${ver} · active ${age}`;
    pillLabel.textContent = working ? `${client.name}…` : (trustPending ? `${client.name} · Trust` : client.name);
  } else if (activity.kind === "stale") {
    const age = formatAgeLabel(activity.ageMs);
    mcpDot.className = "mcp-dot waiting";
    connDot.className = "mcp-dot waiting";
    connText.textContent = `${client.name} · last seen ${age}`;
    pillLabel.textContent = `${client.name} (idle)`;
  } else {
    mcpDot.className = "mcp-dot waiting";
    connDot.className = "mcp-dot waiting";
    connText.textContent = "Waiting for first MCP call";
    pillLabel.textContent = trustPending ? "Trust Required" : "Connect Agent";
    mcpWasLive = false;
  }

  const endpointEl = document.getElementById("mcpEndpointDisplay");
  if (endpointEl) endpointEl.textContent = getMcpUrl();

  const effectiveCollapsed = onboardExplicit ? onboardCollapsed : (activity.kind === "active");
  document.getElementById("onboardBody").style.display = effectiveCollapsed ? "none" : "flex";
  document.getElementById("onboardToggleBtn").textContent = effectiveCollapsed ? "Setup" : "Hide";

  [["codex", "obCodex"], ["cursor", "obCursor"], ["windsurf", "obWindsurf"], ["json", "obJson"]]
    .forEach(([k, id]) => document.getElementById(id)?.classList.toggle("active", k === onboardClient));
  syncSeg("onboardClientSeg");

  const spec = getOnboardSpec(onboardClient);
  document.getElementById("onboardHint").textContent = spec.hint;
  document.getElementById("onboardCode").textContent = spec.code;

  renderTrustApprovals();

  const actionLabel = hasAgentDispatch() ? `Send to ${dispatch.label}` : "Save & Copy";
  document.getElementById("iosPopAgentBtn").textContent = actionLabel;
  document.getElementById("iosPopNote").placeholder = `Write a note… (Enter: Pin · ⌘Enter: ${actionLabel})`;
  document.getElementById("composerAgentBtn").textContent = actionLabel;
  document.getElementById("agentDispatchMode").textContent = dispatch.available ? dispatch.label : "MCP";
  document.getElementById("runAgentBtn").textContent = dispatch.available ? `Send to ${dispatch.label}` : "Copy Prompt";
  document.getElementById("openPinsAgentBtn").textContent = dispatch.available ? `Send Open Pins (${dispatch.label})` : "Copy Open Pins Prompt";
  document.getElementById("trayQuickHandoffBtn").textContent = dispatch.available ? `Send (${dispatch.label})` : "Copy Open Pins";
  const fallbackBtn = document.getElementById("copyCustomFallbackBtn");
  if (fallbackBtn) fallbackBtn.style.display = dispatch.available ? "inline-flex" : "none";
  document.getElementById("fixErrorsBtn").textContent = dispatch.available ? `Send to ${dispatch.label}` : "Copy Errors Prompt";

  const s = curScreen();
  const screenDispatches = s ? (DATA?.state?.agent_dispatches || []).filter(r => r.screen_id === s.id) : [];
  document.getElementById("dispatchHistorySec").style.display = screenDispatches.length > 0 ? "flex" : "none";

  postToFrame({ type: "sekans:bridge-config", dispatchActionLabel: getBridgeDispatchLabel() });
}

function setOnboardClient(c) {
  if (!ALLOWED_ONBOARD_CLIENTS.includes(c)) return;
  onboardClient = c;
  safeStorageSet("sekans_onboard_client", c);
  renderOnboarding();
}

function toggleOnboarding(forceOpen) {
  const isHidden = document.getElementById("onboardBody").style.display === "none";
  const nextOpen = typeof forceOpen === "boolean" ? forceOpen : isHidden;
  onboardExplicit = true;
  onboardCollapsed = !nextOpen;
  safeStorageSet("sekans_onboard_collapsed", onboardCollapsed ? "1" : "0");
  renderOnboarding();
}

async function copyMcpUrl(btn = null) {
  return await copyText(getMcpUrl(), "MCP endpoint copied", "Copy MCP Endpoint", btn);
}
async function copyOnboardSnippet(btn = null) {
  const spec = getOnboardSpec(onboardClient);
  return await copyText(spec.code, "MCP setup copied", "Copy MCP Setup", btn);
}
async function copyStarterPrompt(btn = null) {
  const s = curScreen();
  const screenClause = s
    ? `call sekans_list_pins(screen_id="${s.id}", only_open=true)`
    : `call sekans_list_pins(only_open=true)`;
  const navClause = s
    ? `sekans_navigate(screen_id="${s.id}", reload=true)`
    : `sekans_navigate(reload=true)`;
  const text = `Using the Sekans MCP server (${getMcpUrl()}), ${screenClause}, implement each fix, mark them resolved with sekans_resolve_pin, and verify via ${navClause}.`;
  return await copyText(text, "Starter prompt copied", "Copy Starter Prompt", btn);
}

/* ================= BOOTSTRAP & SSE ================= */
function fireReloadShimmer() {
  const el = document.getElementById("reloadShimmer");
  if (!el || prefersReducedMotion()) return;
  el.classList.remove("run");
  void el.offsetWidth;
  el.classList.add("run");
}

async function refreshBootstrap({ notifyNewClient = false, detectAgentResolves = false } = {}) {
  const myBootSeq = ++bootstrapSeq;
  const epochAtStart = telemetryEpoch;
  const mySeq = ++telemetryFetchSeq;
  const prevOpenPins = new Map(
    (DATA?.state?.pins || []).filter(p => !p.resolved).map(p => [p.id, p])
  );
  const r = await fetch("/api/bootstrap");
  if (!r.ok) return;
  const fresh = await r.json();
  applyTelemetryIfFresh(fresh.telemetry, epochAtStart, mySeq, false);
  drainTelemetrySync();
  if (myBootSeq < lastAppliedBootstrapSeq) return;
  lastAppliedBootstrapSeq = myBootSeq;
  const prevClient = DATA?.agent?.mcp_client?.name || null;
  if (!DATA) {
    DATA = fresh;
  } else {
    DATA.state = fresh.state;
    DATA.screens = fresh.screens;
    DATA.targets = fresh.targets;
    DATA.project = fresh.project;
    DATA.agent = fresh.agent;
    DATA.forgejo = fresh.forgejo;
    DATA.ios = fresh.ios;
  }
  document.getElementById("projLabel").textContent = DATA.project.name;
  document.getElementById("saveCfgBtn").style.display = DATA.project?.is_ephemeral ? "inline-flex" : "none";
  document.getElementById("galSearch").placeholder = `Search ${DATA.screens.length} screens…`;
  if (currentIdx >= DATA.screens.length) currentIdx = Math.max(0, DATA.screens.length - 1);

  if (detectAgentResolves && prevOpenPins.size > 0) {
    const newlyResolved = (DATA.state.pins || []).filter(p => p.resolved && prevOpenPins.has(p.id));
    if (newlyResolved.length > 0) {
      pulseMcpWorking(900);
      const label = newlyResolved.length === 1
        ? `Agent resolved a pin`
        : `Agent resolved ${newlyResolved.length} pins`;
      toast(label, "ok", {
        actionLabel: "Reopen",
        onAction: async () => {
          for (const p of newlyResolved) await togglePinResolved(p.id, false);
        },
      });
      announceSr(label);
    }
  }

  renderOnboarding();
  updateIosKitPill();
  renderAll();
  if (isIosScreen()) renderIosOverlay();
  const nextClient = DATA.agent?.mcp_client?.name || null;
  if (notifyNewClient && nextClient && nextClient !== prevClient) {
    toast(`MCP client active: ${nextClient}`, "ok");
    announceSr(`MCP client connected: ${nextClient}`);
  }
}

let delegatedListenersBound = false;
function bindDelegatedEvents() {
  if (delegatedListenersBound) return;
  delegatedListenersBound = true;

  const pList = document.getElementById("pinList");
  if (pList) {
    pList.addEventListener("click", (ev) => {
      const actionBtn = ev.target?.closest?.("button[data-pin-action]");
      if (actionBtn) {
        ev.stopPropagation();
        const action = actionBtn.dataset.pinAction;
        const pid = actionBtn.dataset.pinId || "";
        if (action === "toggle-resolved") togglePinResolved(pid, actionBtn.dataset.nextResolved === "1");
        else if (action === "dispatch") runAgentAction({ pinIds: [pid], prompt: "" });
        else if (action === "copy-prompt") copyPinAgentPrompt(pid, actionBtn);
        else if (action === "overflow") openPinOverflowMenu(pid, actionBtn);
        else if (action === "toggle-details") togglePinDetails(pid);
        else if (action === "cancel-edit") cancelEditPin();
        else if (action === "save-edit") saveEditPin(pid);
        return;
      }
      if (ev.target?.closest?.("button,a,textarea")) return;
      const card = ev.target?.closest?.("[data-pin-card]");
      if (card && card.dataset.pinId) focusPin(card.dataset.pinId);
    });
  }

  const trustList = document.getElementById("trustApprovalList");
  if (trustList) {
    trustList.addEventListener("click", (ev) => {
      const btn = ev.target?.closest?.("button[data-trust-scope]");
      if (!btn) return;
      updateProjectTrust(btn.dataset.trustScope, true, btn.dataset.trustFingerprint || "");
    });
  }

  const copyTa = document.getElementById("copyFallbackTa");
  if (copyTa) {
    copyTa.addEventListener("copy", () => {
      const ack = document.getElementById("copyFallbackAck");
      if (ack) ack.style.opacity = "1";
      setTimeout(() => closeCopyFallback(), 350);
    });
  }

  const pinInp = document.getElementById("pinInput");
  if (pinInp) {
    pinInp.addEventListener("keydown", (e) => {
      if (e.isComposing) return;
      if (e.key === "Escape") { e.preventDefault(); closeTrayComposer(); }
      else if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); savePinAndAgent(); }
      else if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); savePin(); }
    });
  }

  // Dismiss floating popovers on outside click (Tray & iOS Palette stay open intentionally)
  document.addEventListener("pointerdown", (ev) => {
    const t = ev.target;
    if (!t.closest?.("#screenMenu,#btnScreenMenu")) closeScreenMenu();
    if (!t.closest?.("#vpPopover,#btnTargetTrigger")) closeVpPopover();
    if (!t.closest?.("#statusMenu,#approveCaretBtn,.g-status-btn")) closeStatusMenu();
    if (!t.closest?.("#pinOverflowMenu,[data-pin-action='overflow']")) closePinOverflowMenu();
  });
}

async function init() {
  bindDelegatedEvents();
  setStageMat(stageMat, false);
  await refreshBootstrap();
  bindIosStageEvents();
  connectStudioEvents();
  if (DATA.screens.length > 0) selectScreen(0);
  requestAnimationFrame(syncAllSegs);
  setInterval(() => { if (DATA) renderOnboarding(); }, 30000);
}

function connectStudioEvents() {
  try {
    const es = new EventSource("/api/events");
    es.onopen = async () => {
      const wasReconnect = sseEverConnected && !sseConnected;
      sseConnected = true;
      sseEverConnected = true;
      if (wasReconnect) {
        try { await refreshBootstrap(); } catch (_) {}
      } else {
        renderOnboarding();
      }
    };
    es.onerror = () => { sseConnected = false; renderOnboarding(); };
    es.onmessage = async (ev) => {
      const msg = JSON.parse(ev.data || "{}");
      if (msg.type === "sync_state") {
        await refreshBootstrap({ notifyNewClient: true, detectAgentResolves: true });
      } else if (msg.type === "telemetry_updated") {
        await scheduleTelemetrySync();
      } else if (msg.type === "ios_route_changed") {
        if (!isIosScreen()) return;
        const path = msg.path || "/";
        document.getElementById("iosStageUrl").textContent = path;
        let idx = -1;
        if (msg.screen_id) idx = DATA.screens.findIndex(s => s.target === msg.target && s.id === msg.screen_id);
        if (idx < 0) idx = DATA.screens.findIndex(s => s.target === msg.target && sanitizeDisplayPath(s.path) === sanitizeDisplayPath(path));
        if (idx >= 0 && idx !== currentIdx) {
          currentIdx = idx;
          pickedEl = null;
          renderAll();
          renderIosOverlay();
        }
      } else if (msg.type === "navigate") {
        pulseMcpWorking(900);
        const skipIos = !!msg.skip_ios_action;
        if (msg.screen_id) {
          const idx = DATA.screens.findIndex(s => s.id === msg.screen_id);
          if (idx >= 0) {
            setMode("sequence");
            selectScreen(idx, { skipIosNav: skipIos });
          }
        }
        if (msg.viewport && !isIosScreen()) setViewport(msg.viewport);
        if (msg.reload) {
          if (isIosScreen() && skipIos) {
            if (msg.screen_id) startIosStream(false);
          } else {
            reloadFrame({ silent: true });
          }
          fireReloadShimmer();
        }
      }
    };
  } catch (_) {}
}

function curScreen() { return DATA?.screens?.[currentIdx] || null; }
function getReview(id) { return DATA?.state?.reviews?.[id] || { status: "pending", checks: {} }; }
function getPins(id) { return (DATA?.state?.pins || []).filter(p => p.screen_id === id); }

/* ================= OVERLAY & PANEL MANAGEMENT ================= */
function toggleScreenMenu(force) {
  const el = document.getElementById("screenMenu");
  const next = typeof force === "boolean" ? force : !el.classList.contains("open");
  if (next) {
    closeVpPopover();
    closeStatusMenu();
    closePinOverflowMenu();
    el.classList.add("open");
    renderRail();
    requestAnimationFrame(() => document.getElementById("railSearch")?.focus({ preventScroll: true }));
  } else {
    el.classList.remove("open");
  }
}
function closeScreenMenu() { document.getElementById("screenMenu")?.classList.remove("open"); }

function toggleTargetSurface() {
  if (isIosScreen()) {
    toggleIosPalette();
  } else {
    toggleVpPopover();
  }
}

function toggleVpPopover(force) {
  const el = document.getElementById("vpPopover");
  const next = typeof force === "boolean" ? force : !el.classList.contains("open");
  if (next) {
    closeScreenMenu();
    closeStatusMenu();
    const trig = document.getElementById("btnTargetTrigger").getBoundingClientRect();
    el.style.left = Math.max(10, Math.min(window.innerWidth - 284, trig.left + trig.width / 2 - 137)) + "px";
    el.classList.add("open");
    requestAnimationFrame(() => { syncSeg("vpSeg"); syncSeg("matSeg"); });
  } else {
    el.classList.remove("open");
  }
}
function closeVpPopover() { document.getElementById("vpPopover")?.classList.remove("open"); }

function toggleIosPalette(force) {
  const el = document.getElementById("iosPalette");
  const next = typeof force === "boolean" ? force : !el.classList.contains("open");
  if (next) {
    closeScreenMenu();
    closeVpPopover();
    el.classList.add("open");
    requestAnimationFrame(() => syncSeg("iosThemeSeg"));
  } else {
    el.classList.remove("open");
  }
}
function closeIosPalette() { document.getElementById("iosPalette")?.classList.remove("open"); }

function toggleStatusMenu(anchorEl, screenId = null) {
  const menu = document.getElementById("statusMenu");
  const targetId = screenId || curScreen()?.id || null;
  if (menu.classList.contains("open") && statusMenuTargetScreenId === targetId) {
    closeStatusMenu();
    return;
  }
  closeScreenMenu();
  closeVpPopover();
  closePinOverflowMenu();
  statusMenuTargetScreenId = targetId;
  const rev = targetId ? getReview(targetId) : { status: "pending" };
  [["pending", "smPending"], ["flagged", "smFlagged"], ["approved", "smApproved"]].forEach(([k, id]) => {
    document.getElementById(id)?.classList.toggle("active", rev.status === k);
  });
  const r = anchorEl.getBoundingClientRect();
  menu.style.left = Math.max(10, Math.min(window.innerWidth - 174, r.right - 164)) + "px";
  menu.style.top = Math.min(window.innerHeight - 110, r.bottom + 6) + "px";
  menu.classList.add("open");
}
function closeStatusMenu() {
  document.getElementById("statusMenu")?.classList.remove("open");
  statusMenuTargetScreenId = null;
}
async function pickStatusMenu(status) {
  const id = statusMenuTargetScreenId || curScreen()?.id;
  closeStatusMenu();
  if (id) await changeStatus(status, id);
}

function openPinOverflowMenu(pinId, anchorEl) {
  const menu = document.getElementById("pinOverflowMenu");
  if (menu.classList.contains("open") && overflowPinId === pinId) {
    closePinOverflowMenu();
    return;
  }
  overflowPinId = pinId;
  const p = (DATA?.state?.pins || []).find(x => x.id === pinId);
  const fgBtn = document.getElementById("pinOverflowForgejo");
  const fg = DATA?.forgejo;
  if (fgBtn) {
    if (!fg || (p && p.forgejo_issue_url)) {
      fgBtn.style.display = "none";
    } else {
      fgBtn.style.display = "flex";
      fgBtn.disabled = !fg.trusted || !fg.has_token;
      fgBtn.textContent = !fg.trusted ? "Forgejo (Untrusted)" : (!fg.has_token ? "Forgejo (No Token)" : "Export to Forgejo");
    }
  }
  const r = anchorEl.getBoundingClientRect();
  menu.style.left = Math.max(10, Math.min(window.innerWidth - 186, r.right - 176)) + "px";
  menu.style.top = Math.min(window.innerHeight - 140, r.bottom + 4) + "px";
  menu.classList.add("open");
}
function closePinOverflowMenu() {
  document.getElementById("pinOverflowMenu")?.classList.remove("open");
  overflowPinId = null;
}
function runOverflowPinAction(action) {
  const pid = overflowPinId;
  closePinOverflowMenu();
  if (!pid) return;
  if (action === "edit") startEditPin(pid);
  else if (action === "copy-grab") copyGrabPin(pid);
  else if (action === "forgejo") exportPinForgejo(pid);
  else if (action === "delete") deletePin(pid);
}

function openTray(tab = null) {
  trayOpen = true;
  document.getElementById("rightTray").classList.add("open");
  if (tab) setTab(tab);
  else requestAnimationFrame(() => { syncSeg("trayTabSeg"); syncSeg("pinFilterSeg"); syncSeg("telTabSeg"); });
  updateTrayTriggers();
}
function closeTray() {
  trayOpen = false;
  document.getElementById("rightTray").classList.remove("open");
  closePinOverflowMenu();
  updateTrayTriggers();
}
function toggleTrayTab(tab) {
  if (trayOpen && activeTrayTab === tab) {
    closeTray();
  } else {
    openTray(tab);
  }
}
function updateTrayTriggers() {
  document.getElementById("btnTrayPins")?.classList.toggle("on", trayOpen && activeTrayTab === "test");
  document.getElementById("mcpPill")?.classList.toggle("on", trayOpen && activeTrayTab === "agent");
  document.getElementById("btnTrayIssues")?.classList.toggle("on", trayOpen && activeTrayTab === "errors");
}

function setTab(tab) {
  activeTrayTab = tab;
  [["test", "tabBtnTest", "paneTest"], ["agent", "tabBtnAgent", "paneAgent"], ["errors", "tabBtnErr", "paneErrors"]]
    .forEach(([k, b, p]) => {
      document.getElementById(b).classList.toggle("active", k === tab);
      document.getElementById(p).classList.toggle("active", k === tab);
    });
  requestAnimationFrame(() => {
    syncSeg("trayTabSeg");
    if (tab === "test") syncSeg("pinFilterSeg");
    if (tab === "agent") syncSeg("onboardClientSeg");
    if (tab === "errors") syncSeg("telTabSeg");
  });
  updateTrayTriggers();
}

function openTrayComposer() {
  const c = document.getElementById("trayComposer");
  c.classList.add("open");
  requestAnimationFrame(() => document.getElementById("pinInput")?.focus({ preventScroll: true }));
}
function closeTrayComposer() {
  document.getElementById("trayComposer")?.classList.remove("open");
}

function toggleFocusMode() {
  focusMode = !focusMode;
  document.getElementById("appRoot").classList.toggle("focus-hidden", focusMode);
  if (focusMode) {
    closeTray();
    closeScreenMenu();
    closeVpPopover();
    closeIosPalette();
  }
  toast(focusMode ? "Focus mode on (press F to restore)" : "Chrome restored");
}

function setStageMat(val, persist = true) {
  if (!["dark", "mid", "light"].includes(val)) val = "dark";
  stageMat = val;
  if (persist) safeStorageSet("sekans_stage_mat", val);
  const ws = document.getElementById("seqView");
  ws.classList.toggle("stage-mid", val === "mid");
  ws.classList.toggle("stage-light", val === "light");
  [["dark", "matDark"], ["mid", "matMid"], ["light", "matLight"]].forEach(([k, id]) => {
    document.getElementById(id)?.classList.toggle("active", k === val);
  });
  syncSeg("matSeg");
}

/* ================= HEADER, RAIL & NAVIGATION ================= */
function updateHeader() {
  const total = DATA.screens.length;
  const approved = DATA.screens.filter(s => getReview(s.id).status === "approved").length;
  document.getElementById("progText").textContent = `${approved}/${total}`;
  document.getElementById("progBar").style.width = total ? `${Math.round((approved / total) * 100)}%` : "0%";

  const s = curScreen();
  if (s) {
    const rev = getReview(s.id);
    document.getElementById("topTitle").textContent = s.title;
    document.getElementById("topIdx").textContent = `${currentIdx + 1}/${total}`;
    document.getElementById("topDot").className = "st-dot " + rev.status;
    document.getElementById("trayStatusDot").className = "st-dot " + rev.status;
    document.getElementById("trayScreenName").textContent = s.title;

    const openPins = getPins(s.id).filter(p => !p.resolved).length;
    const cntEl = document.getElementById("topPinCount");
    cntEl.textContent = String(openPins);
    cntEl.style.display = openPins > 0 ? "inline-block" : "none";
  }

  updateTargetPill();
  updateRouteChip();
}

function updateTargetPill() {
  const s = curScreen();
  const dot = document.getElementById("targetPillDot");
  const lbl = document.getElementById("targetPillLabel");
  if (!s) return;
  if (isIosScreen(s)) {
    const t = getTarget(s.target);
    const dev = iosDevices.find(d => d.udid === t?.udid);
    const name = dev ? dev.name : "iOS Simulator";
    dot.style.display = "inline-block";
    dot.className = "mcp-dot " + (t?.sekans_kit_connected ? "live" : "");
    lbl.textContent = name;
  } else {
    dot.style.display = "none";
    lbl.textContent = viewport === "desktop" ? "Desktop" : (viewport === "tablet" ? "Tablet · 820" : "Mobile · 390");
  }
}

function updateRouteChip() {
  const chip = document.getElementById("routeChip");
  const s = curScreen();
  if (!s || isIosScreen(s) || !liveFramePath) {
    chip.classList.remove("on");
    return;
  }
  const curClean = sanitizeDisplayPath(liveFramePath);
  const known = DATA.screens.some(sc => sc.target === s.target && sanitizeDisplayPath(sc.path) === curClean);
  if (!known && curClean && curClean !== "about:blank") {
    document.getElementById("routeChipPath").textContent = curClean;
    chip.classList.add("on");
  } else {
    chip.classList.remove("on");
  }
}

function renderAll() {
  updateHeader();
  renderRail();
  if (mode === "gallery") renderGallery();
  renderInspector();
}

function renderRail() {
  const q = document.getElementById("railSearch").value.trim().toLowerCase();
  const box = document.getElementById("railList");
  box.innerHTML = "";
  const groups = new Map();
  DATA.screens.forEach((s, i) => {
    if (q && !(s.title + " " + s.group + " " + s.path).toLowerCase().includes(q)) return;
    if (!groups.has(s.group)) groups.set(s.group, []);
    groups.get(s.group).push({ s, i });
  });
  for (const [grp, items] of groups.entries()) {
    const h = document.createElement("div");
    h.className = "grp-h";
    h.textContent = grp;
    box.appendChild(h);
    for (const { s, i } of items) {
      const rev = getReview(s.id);
      const openPins = getPins(s.id).filter(p => !p.resolved).length;
      const btn = document.createElement("button");
      btn.className = "s-row" + (i === currentIdx ? " current" : "");
      btn.onclick = () => { closeScreenMenu(); selectScreen(i); };
      btn.innerHTML = `<span class="st-dot ${rev.status}"></span><span class="s-name">${esc(s.title)}</span>` +
        (openPins ? `<span class="pin-cnt">${openPins}</span>` : "");
      box.appendChild(btn);
    }
  }
}

function updateStageChromeForCurrent() {
  const s = curScreen();
  const isIos = isIosScreen(s);
  document.getElementById("vpShell").style.display = isIos ? "none" : "flex";
  document.getElementById("iosStage").classList.toggle("on", isIos);
  if (isIos) {
    closeVpPopover();
    document.getElementById("frameWrap").className = "frame-wrap";
    updateIosKitPill();
  } else {
    closeIosPalette();
  }
  updateTargetPill();
}

function animateStageNudge(dir) {
  if (!dir || prefersReducedMotion()) return;
  const dt = performance.now() - lastStepAt;
  lastStepAt = performance.now();
  if (dt < 180) return; // Rapid-fire keyboard rule: 0ms nudge skip
  const target = isIosScreen() ? document.getElementById("iosBezel") : document.getElementById("vpShell");
  if (!target) return;
  target.getAnimations().forEach(a => a.cancel());
  target.animate(
    [
      { transform: `translate3d(${dir > 0 ? 12 : -12}px, 0, 0)`, opacity: 0.92 },
      { transform: "translate3d(0, 0, 0)", opacity: 1 },
    ],
    { duration: 130, easing: "cubic-bezier(0.22, 1, 0.36, 1)" }
  );
}

function selectScreen(idx, opts = {}) {
  if (!DATA.screens.length) return;
  clearTimeout(approveAdvanceTimer);
  const prevIdx = currentIdx;
  currentIdx = (idx + DATA.screens.length) % DATA.screens.length;
  const dir = opts.dir || (currentIdx === prevIdx ? 0 : (currentIdx > prevIdx ? 1 : -1));

  liveFramePath = "";
  pickedEl = null;
  iosHoveredNode = null;
  iosSelectedNode = null;
  closeIosPopover(true);
  if (pickActive) togglePick(false);
  const s = curScreen();
  const isIos = isIosScreen(s);
  updateStageChromeForCurrent();
  renderAll();
  animateStageNudge(dir);

  const commitNavigation = () => {
    const cur = curScreen();
    if (!cur || cur.id !== s.id) return;
    if (isIosScreen(cur)) {
      document.getElementById("liveFrame").src = "about:blank";
      document.getElementById("iosStageUrl").textContent = cur.path;
      document.getElementById("stageUrl").textContent = cur.path;
      viewport = "mobile";
      syncIosDisplay(cur.target);
      if (!iosDevicesLoaded) refreshIosDevices();
      if (mode === "sequence") startIosStream(false);
      if (!opts.skipIosNav) {
        fetch(`/api/ios/${encodeURIComponent(cur.target)}/navigate`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ screen_id: cur.id, path: cur.path }),
        }).catch(() => {});
      }
    } else {
      stopIosStream();
      document.getElementById("stageUrl").textContent = cur.live_url;
      setViewport(cur.viewport || viewport, { animate: false });
      const frame = document.getElementById("liveFrame");
      frame.classList.add("loading");
      frame.onload = () => frame.classList.remove("loading");
      setTimeout(() => frame.classList.remove("loading"), 360);
      frame.src = cur.live_url;
    }
  };

  clearTimeout(stepCoalesceTimer);
  const rapid = performance.now() - lastStepAt < 180 && opts.coalesce;
  if (rapid) {
    stepCoalesceTimer = setTimeout(commitNavigation, 50);
  } else {
    commitNavigation();
  }
}

function step(delta) {
  selectScreen(currentIdx + delta, { dir: delta >= 0 ? 1 : -1, coalesce: true });
}

function setMode(next, originPoint = null) {
  if (mode === next) return;
  mode = next;
  const app = document.getElementById("appRoot");
  const gal = document.getElementById("galView");
  const seq = document.getElementById("seqView");

  if (originPoint && gal) {
    gal.style.transformOrigin = `${originPoint.x}px ${originPoint.y}px`;
  } else if (gal) {
    gal.style.transformOrigin = "center center";
  }

  app.dataset.mode = mode;
  document.getElementById("modeSeq").classList.toggle("active", mode === "sequence");
  document.getElementById("modeGal").classList.toggle("active", mode === "gallery");

  if (mode === "gallery") {
    closeScreenMenu();
    closeVpPopover();
    closeIosPalette();
    closeStatusMenu();
    closeIosPopover(true);
    if (pickActive) togglePick(false);
    seq.setAttribute("inert", "");
    gal.removeAttribute("inert");
    renderGallery();
    clearTimeout(iosStopTimer);
    iosStopTimer = setTimeout(() => { if (mode === "gallery") stopIosStream(); }, 230);
  } else {
    clearTimeout(iosStopTimer);
    gal.setAttribute("inert", "");
    seq.removeAttribute("inert");
    updateStageChromeForCurrent();
    if (isIosScreen()) startIosStream(false);
  }
  requestAnimationFrame(syncAllSegs);
}

function setViewport(vp, opts = { animate: true }) {
  const prevVp = viewport;
  viewport = vp;
  if (isIosScreen()) return;
  const wrap = document.getElementById("frameWrap");
  const shell = document.getElementById("vpShell");
  const prevW = shell ? shell.getBoundingClientRect().width : 0;

  wrap.className = "frame-wrap" + (vp === "desktop" ? "" : " framed " + vp);
  ["desktop", "tablet", "mobile"].forEach(k => {
    const id = "vp" + k[0].toUpperCase() + k.slice(1);
    document.getElementById(id)?.classList.toggle("active", k === vp);
  });
  syncSeg("vpSeg");
  updateTargetPill();

  if (opts.animate !== false && prevVp !== vp && shell && !prefersReducedMotion()) {
    const nextW = shell.getBoundingClientRect().width;
    shell.getAnimations().forEach(a => a.cancel());
    if (nextW > prevW + 4) {
      const dx = Math.max(0, (nextW - prevW) / 2);
      const r0 = prevVp === "mobile" ? 18 : 10;
      const r1 = vp === "desktop" ? 0 : (vp === "tablet" ? 10 : 18);
      shell.animate(
        [
          { clipPath: `inset(0 ${dx}px 0 ${dx}px round ${r0}px)` },
          { clipPath: `inset(0 0 0 0 round ${r1}px)` },
        ],
        { duration: 200, easing: "cubic-bezier(0.16, 1, 0.3, 1)" }
      );
    } else if (prevW > nextW + 4) {
      shell.animate(
        [
          { transform: "scale(1.016)", opacity: 0.88 },
          { transform: "scale(1)", opacity: 1 },
        ],
        { duration: 160, easing: "cubic-bezier(0.22, 1, 0.36, 1)" }
      );
    }
  }
}

function cycleViewport() {
  if (isIosScreen()) {
    toggleIosPalette();
    return;
  }
  const order = ["desktop", "tablet", "mobile"];
  const next = order[(order.indexOf(viewport) + 1) % order.length];
  setViewport(next);
  toast(`Viewport: ${next}`, "");
}

function togglePick(force) {
  pickActive = typeof force === "boolean" ? force : !pickActive;
  document.getElementById("pickBtn").classList.toggle("grab-on", pickActive);
  document.getElementById("pickBanner").classList.toggle("on", pickActive);
  document.getElementById("seqView").classList.toggle("grab-active", pickActive);

  if (isIosScreen()) {
    const overlay = document.getElementById("iosOverlay");
    overlay.classList.toggle("grab-mode", pickActive);
    if (pickActive) {
      iosWasTypingBeforeGrab = iosTypingFocused;
      if (iosTypingFocused) document.getElementById("iosTypeInput")?.blur();
      freezeIosStreamForGrab();
      document.getElementById("pickBannerText").innerHTML = "<strong>Frozen for Grab</strong> — Reading AX tree…";
      fetchIosTree(false).then(() => {
        if (pickActive && isIosScreen()) {
          document.getElementById("pickBannerText").innerHTML = "<strong>Frozen for Grab</strong> — Click an element to pin · Esc to resume";
        }
      });
    } else {
      iosHoveredNode = null;
      hideIosTooltip();
      renderIosHoverRect(null);
      if (!document.getElementById("iosInlinePopover").classList.contains("open")) {
        unfreezeIosStream();
      }
      if (iosWasTypingBeforeGrab) {
        iosWasTypingBeforeGrab = false;
        document.getElementById("iosTypeInput")?.focus();
      }
    }
  } else {
    document.getElementById("pickBannerText").innerHTML = "<strong>Grab active</strong> — Click any component to pin (or Right-Click)";
    postToFrame({ type: "sekans:pick-mode", active: pickActive });
  }
}

function reloadFrame(opts = {}) {
  const s = curScreen();
  if (!s) return;
  if (isIosScreen(s)) {
    relaunchIosApp();
    return;
  }
  const veil = document.getElementById("frameVeil");
  veil.classList.add("on");
  setTimeout(() => veil.classList.remove("on"), 1200);
  postToFrame({ type: "sekans:reload" });
  const frame = document.getElementById("liveFrame");
  setTimeout(() => { if (frame.src === "about:blank") frame.src = s.live_url; }, 200);
  if (!opts.silent) fireReloadShimmer();
}

function openExternal() {
  const s = curScreen();
  if (!s) return;
  if (isIosScreen(s)) {
    window.open(`/api/ios/${encodeURIComponent(s.target)}/tree`, "_blank");
    return;
  }
  window.open(s.live_url, "_blank");
}

function getExpectedProxyOrigin() {
  const s = curScreen();
  if (!s || isIosScreen(s)) return null;
  const target = getTarget(s.target);
  const raw = target?.proxy_url || s.live_url || "";
  try { return new URL(raw, location.origin).origin; } catch (_) { return null; }
}

function postToFrame(msg) {
  const frame = document.getElementById("liveFrame");
  const targetOrigin = getExpectedProxyOrigin();
  if (!frame || !frame.contentWindow || !targetOrigin) return;
  try { frame.contentWindow.postMessage(msg, targetOrigin); } catch (_) {}
}

function syncFramePins() {
  const s = curScreen();
  if (!s) return;
  if (isIosScreen(s)) {
    renderIosOverlay();
  } else {
    const minimalPins = getPins(s.id).map(p => ({
      id: p.id,
      resolved: !!p.resolved,
      page_url: p.page_url || null,
      selector: p.selector || null,
      x: typeof p.x === "number" ? p.x : null,
      y: typeof p.y === "number" ? p.y : null,
    }));
    postToFrame({ type: "sekans:render-pins", pins: minimalPins });
  }
}

/* ================= NATIVE iOS STREAM, FREEZE-ON-GRAB, INPUT & AX OVERLAY ================= */
const BLANK_GIF_DATA_URI = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

function freezeIosStreamForGrab() {
  const img = document.getElementById("iosStream");
  const canvas = document.getElementById("iosFrozenCanvas");
  const bezel = document.getElementById("iosBezel");
  const glow = document.getElementById("iosFrozenGlow");
  if (!img || !canvas) return;
  iosPendingUnfreeze = false;
  if (img.naturalWidth > 0 && img.naturalHeight > 0) {
    canvas.width = img.naturalWidth;
    canvas.height = img.naturalHeight;
    const ctx = canvas.getContext("2d");
    if (ctx) {
      try { ctx.drawImage(img, 0, 0, canvas.width, canvas.height); } catch (_) {}
    }
    canvas.classList.add("on");
  }
  iosFrozen = true;
  bezel.classList.add("frozen");
  glow.classList.add("on");
}

function unfreezeIosStream() {
  if (!iosFrozen) return;
  iosFrozen = false;
  const canvas = document.getElementById("iosFrozenCanvas");
  const bezel = document.getElementById("iosBezel");
  const glow = document.getElementById("iosFrozenGlow");
  bezel.classList.remove("frozen");
  glow.classList.remove("on");
  // Wait briefly for next live frame or crossfade cleanly after 160ms
  const img = document.getElementById("iosStream");
  if (img && img.getAttribute("src") && img.complete && img.naturalWidth > 0) {
    canvas.classList.remove("on");
  } else {
    iosPendingUnfreeze = true;
    startIosStream(false);
    setTimeout(() => {
      if (iosPendingUnfreeze) {
        iosPendingUnfreeze = false;
        canvas.classList.remove("on");
      }
    }, 350);
  }
}

function setIosTypingState(focused) {
  iosTypingFocused = focused;
  document.getElementById("iosTypingChip")?.classList.toggle("on", focused && isIosScreen());
}

function stopIosStream() {
  const img = document.getElementById("iosStream");
  if (img) {
    img.onload = null;
    img.onerror = null;
    if (img.getAttribute("src")) {
      img.src = BLANK_GIF_DATA_URI;
      img.removeAttribute("src");
    }
  }
  iosActiveStreamTarget = null;
  iosActiveStreamUdid = null;
}

window.addEventListener("beforeunload", stopIosStream);
window.addEventListener("pagehide", stopIosStream);
document.addEventListener("visibilitychange", () => {
  if (document.hidden) stopIosStream();
  else startIosStream(true);
});

function startIosStream(forceReconnect = false) {
  const s = curScreen();
  if (!s || !isIosScreen(s) || mode !== "sequence" || document.hidden) return;
  const target = s.target;
  const targetObj = getTarget(target);
  const udid = targetObj?.udid || "";
  if (!forceReconnect && iosActiveStreamTarget === target && iosActiveStreamUdid === udid && document.getElementById("iosStream").getAttribute("src")) {
    return;
  }
  stopIosStream();
  iosActiveStreamTarget = target;
  iosActiveStreamUdid = udid;
  const statusEl = document.getElementById("iosStreamStatus");
  const img = document.getElementById("iosStream");
  statusEl.classList.remove("on");
  const qs = new URLSearchParams({ fps: "10", quality: "75", scale: "0.5", t: String(Date.now()) });
  if (udid) qs.set("udid", udid);
  img.onload = () => {
    statusEl.classList.remove("on");
    if (iosPendingUnfreeze) {
      iosPendingUnfreeze = false;
      document.getElementById("iosFrozenCanvas")?.classList.remove("on");
    }
    alignIosOverlay();
    renderIosOverlay();
  };
  img.onerror = () => {
    if (!img.getAttribute("src")) return;
    document.getElementById("iosStatusTitle").textContent = "Unable to connect to iOS Simulator stream";
    document.getElementById("iosStatusDesc").innerHTML = DATA?.ios?.axe_available
      ? "Boot an iOS Simulator and click <strong>Reconnect</strong>."
      : "Make sure AXe is installed: <code>brew install cameroncooke/axe/axe</code>.";
    statusEl.classList.add("on");
  };
  img.src = `/api/ios/${encodeURIComponent(target)}/stream?${qs.toString()}`;
}

function updateIosKitPill() {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return;
  const t = getTarget(s.target);
  const connected = !!t?.sekans_kit_connected;
  document.getElementById("iosKitBadge")?.classList.toggle("ok", connected);
  const dot = document.getElementById("iosKitDot");
  if (dot) dot.className = "mcp-dot " + (connected ? "live" : "");
  const lbl = document.getElementById("iosKitLabel");
  if (lbl) lbl.textContent = connected ? "SekansKit" : "Zero-SDK";
  updateTargetPill();
}

async function syncIosDisplay(target) {
  try {
    const r = await fetch(`/api/ios/${encodeURIComponent(target)}/display`);
    if (!r.ok) return;
    const info = await r.json();
    if (info.width > 0 && info.height > 0) {
      iosDisplay = { width: info.width, height: info.height };
      const wrap = document.getElementById("iosScreenWrap");
      wrap.style.aspectRatio = `${info.width} / ${info.height}`;
      const svg = document.getElementById("iosOverlay");
      svg.setAttribute("viewBox", `0 0 ${info.width} ${info.height}`);
    }
    const t = getTarget(target);
    if (t) {
      t.sekans_kit_connected = !!info.sekans_kit_connected;
      if (info.udid) t.udid = info.udid;
    }
    updateIosKitPill();
    syncIosDeviceSelectValue();
    alignIosOverlay();
    renderIosOverlay();
    hydrateIosSettings(target);
  } catch (_) {}
}

async function hydrateIosSettings(target) {
  try {
    const r = await fetch(`/api/ios/${encodeURIComponent(target)}/settings`);
    if (!r.ok) return;
    const j = await r.json();
    const st = j.settings || {};
    const app = String(st.appearance || "").toLowerCase();
    if (app === "dark" || app === "light") {
      iosAppearance = app;
      document.getElementById("iosThemeLight")?.classList.toggle("active", app === "light");
      document.getElementById("iosThemeDark")?.classList.toggle("active", app === "dark");
      syncSeg("iosThemeSeg");
    }
    const ts = st.textSize || st.text_size || "";
    const sel = document.getElementById("iosTextSizeSel");
    if (ts && sel && Array.from(sel.options).some(o => o.value === ts)) sel.value = ts;
  } catch (_) {}
}

async function refreshIosDevices() {
  try {
    const r = await fetch("/api/ios/devices");
    if (!r.ok) return;
    const j = await r.json();
    iosDevices = j.devices || [];
    iosDevicesLoaded = true;
    const sel = document.getElementById("iosDeviceSel");
    if (!iosDevices.length) {
      sel.innerHTML = `<option value="">No booted devices</option>`;
      updateTargetPill();
      return;
    }
    sel.innerHTML = iosDevices.map(d => {
      const booted = ["booted", "connected", "available", "ready"].includes((d.state || "").toLowerCase());
      const badge = booted ? "● " : "○ ";
      const suffix = d.is_physical ? " (Physical)" : (d.runtime ? ` · ${d.runtime}` : "");
      return `<option value="${esc(d.udid)}">${badge}${esc(d.name)}${esc(suffix)}</option>`;
    }).join("");
    syncIosDeviceSelectValue();
    updateTargetPill();
  } catch (_) {}
}

function syncIosDeviceSelectValue() {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return;
  const udid = getTarget(s.target)?.udid;
  const sel = document.getElementById("iosDeviceSel");
  if (udid && sel && Array.from(sel.options).some(o => o.value === udid)) sel.value = udid;
}

async function switchIosDevice(udid) {
  const s = curScreen();
  if (!s || !isIosScreen(s) || !udid) return;
  const r = await fetch(`/api/ios/${encodeURIComponent(s.target)}/device`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ udid }),
  });
  const j = await r.json();
  if (!r.ok) { toast("Failed to switch device: " + (j.error || r.status), "err"); return; }
  const t = getTarget(s.target);
  if (t) t.udid = udid;
  await syncIosDisplay(s.target);
  startIosStream(true);
  toast("iOS device switched", "ok");
}

async function setIosAppearance(next) {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return;
  const r = await fetch(`/api/ios/${encodeURIComponent(s.target)}/settings`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ appearance: next }),
  });
  const j = await r.json();
  if (!r.ok) { toast("Failed to set appearance: " + (j.error || r.status), "err"); return; }
  iosAppearance = next;
  document.getElementById("iosThemeLight")?.classList.toggle("active", next === "light");
  document.getElementById("iosThemeDark")?.classList.toggle("active", next === "dark");
  syncSeg("iosThemeSeg");
  toast(`Appearance: ${next === "dark" ? "Dark" : "Light"}`, "ok");
}

async function setIosTextSize(val) {
  const s = curScreen();
  if (!s || !isIosScreen(s) || !val) return;
  const r = await fetch(`/api/ios/${encodeURIComponent(s.target)}/settings`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ text_size: val }),
  });
  const j = await r.json();
  if (!r.ok) { toast("Failed to set Dynamic Type: " + (j.error || r.status), "err"); return; }
  toast(`Dynamic Type: ${val}`, "ok");
}

async function toggleIosStatusBar() {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return;
  const preset = iosStatusBarClean ? "clear" : "screenshot";
  const r = await fetch(`/api/ios/${encodeURIComponent(s.target)}/settings`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ status_bar_preset: preset }),
  });
  const j = await r.json();
  if (!r.ok) { toast("Failed to update status bar: " + (j.error || r.status), "err"); return; }
  iosStatusBarClean = !iosStatusBarClean;
  document.getElementById("iosStatusBarBtn").classList.toggle("on", iosStatusBarClean);
  toast(iosStatusBarClean ? "Status bar cleaned (9:41)" : "Status bar reset", "ok");
}

async function captureIosThumbnail() {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return;
  const r = await fetch(`/api/ios/${encodeURIComponent(s.target)}/screenshot`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ screen_id: s.id }),
  });
  const j = await r.json();
  if (!r.ok) { toast("Screenshot failed: " + (j.error || r.status), "err"); return; }
  s.has_thumbnail = true;
  iosThumbVer += 1;
  toast(j.warning || "Screenshot saved to gallery ✓", j.warning ? "err" : "ok");
}

async function fetchIosTree(showToast = false) {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return [];
  const p = (async () => {
    try {
      const r = await fetch(`/api/ios/${encodeURIComponent(s.target)}/tree`);
      const j = await r.json();
      if (!r.ok) {
        if (showToast) toast("Failed to read AX tree: " + (j.error || r.status), "err");
        return [];
      }
      iosAxNodes = j.nodes || [];
      if (showToast) toast(`AX tree refreshed (${iosAxNodes.length} nodes)`, "ok");
      renderIosOverlay();
      return iosAxNodes;
    } catch (err) {
      if (showToast) toast("AX tree error: " + String(err), "err");
      return [];
    } finally {
      if (iosTreeFetchPromise === p) iosTreeFetchPromise = null;
    }
  })();
  iosTreeFetchPromise = p;
  return p;
}

function getIosRenderedRect() {
  const img = document.getElementById("iosStream");
  const rect = img.getBoundingClientRect();
  const natW = img.naturalWidth || iosDisplay.width;
  const natH = img.naturalHeight || iosDisplay.height;
  if (!rect.width || !rect.height || !natW || !natH) return rect;
  const scale = Math.min(rect.width / natW, rect.height / natH);
  const drawW = natW * scale;
  const drawH = natH * scale;
  const left = rect.left + (rect.width - drawW) / 2;
  const top = rect.top + (rect.height - drawH) / 2;
  return { left, top, width: drawW, height: drawH, right: left + drawW, bottom: top + drawH };
}

function alignIosOverlay() {
  const wrap = document.getElementById("iosScreenWrap");
  const svg = document.getElementById("iosOverlay");
  if (!wrap || !svg || !isIosScreen()) return;
  const wr = wrap.getBoundingClientRect();
  const ir = getIosRenderedRect();
  if (!wr.width || !wr.height || !ir.width || !ir.height) return;
  svg.style.left = (ir.left - wr.left) + "px";
  svg.style.top = (ir.top - wr.top) + "px";
  svg.style.width = ir.width + "px";
  svg.style.height = ir.height + "px";
}

function clientToIosPoint(clientX, clientY) {
  const r = getIosRenderedRect();
  const nx = Math.max(0, Math.min(1, (clientX - r.left) / Math.max(1, r.width)));
  const ny = Math.max(0, Math.min(1, (clientY - r.top) / Math.max(1, r.height)));
  return { x: nx * iosDisplay.width, y: ny * iosDisplay.height, nx, ny };
}

function hitTestIos(nodes, x, y) {
  let best = null;
  let bestArea = Infinity;
  for (const n of nodes || []) {
    const f = n.frame;
    if (!f || f.width <= 0 || f.height <= 0) continue;
    if (x >= f.x && x <= f.x + f.width && y >= f.y && y <= f.y + f.height) {
      const area = f.width * f.height;
      if (area + 1e-6 < bestArea || (Math.abs(area - bestArea) <= 1e-6 && n.depth > (best?.depth || 0))) {
        best = n;
        bestArea = area;
      }
    }
  }
  return best;
}

function spawnIosDownRipple(clientX, clientY) {
  clearIosDownRipple();
  const wrap = document.getElementById("iosScreenWrap");
  const wr = wrap.getBoundingClientRect();
  const ir = getIosRenderedRect();
  const cx = Math.max(ir.left, Math.min(ir.right, clientX));
  const cy = Math.max(ir.top, Math.min(ir.bottom, clientY));
  const dot = document.createElement("div");
  dot.className = "ios-ripple";
  dot.style.left = (cx - wr.left) + "px";
  dot.style.top = (cy - wr.top) + "px";
  wrap.appendChild(dot);
  iosActiveRipple = dot;
  requestAnimationFrame(() => dot.classList.add("down"));
}
function releaseIosRipple(cancelled = false) {
  const dot = iosActiveRipple;
  iosActiveRipple = null;
  if (!dot) return;
  if (cancelled) {
    dot.style.opacity = "0";
    setTimeout(() => dot.remove(), 110);
  } else {
    dot.classList.add("release");
    setTimeout(() => dot.remove(), 240);
  }
}
function clearIosDownRipple() {
  if (iosActiveRipple) { iosActiveRipple.remove(); iosActiveRipple = null; }
}
function updateIosDragDot(clientX, clientY) {
  const wrap = document.getElementById("iosScreenWrap");
  const wr = wrap.getBoundingClientRect();
  if (!iosDragDot) {
    iosDragDot = document.createElement("div");
    iosDragDot.className = "ios-drag-dot";
    wrap.appendChild(iosDragDot);
  }
  iosDragDot.style.left = (clientX - wr.left) + "px";
  iosDragDot.style.top = (clientY - wr.top) + "px";
}
function clearIosDragDot() {
  if (!iosDragDot) return;
  const d = iosDragDot;
  iosDragDot = null;
  d.style.opacity = "0";
  setTimeout(() => d.remove(), 150);
}

async function sendIosInput(payload) {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return;
  try {
    const r = await fetch(`/api/ios/${encodeURIComponent(s.target)}/input?screen_id=${encodeURIComponent(s.id)}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    if (!r.ok) {
      const j = await r.json().catch(() => ({}));
      toast("Failed to send input: " + (j.error || r.status), "err");
    }
  } catch (err) {
    toast("Input error: " + String(err), "err");
  }
}

function sendIosButton(name) { sendIosInput({ action: "button", name }); }

async function iosTypeKey(ev) {
  if (ev.key === "Escape") {
    ev.preventDefault();
    ev.stopPropagation();
    ev.target.blur();
    return;
  }
  if (ev.key !== "Enter") return;
  ev.preventDefault();
  const inp = document.getElementById("iosTypeInput");
  const text = inp.value;
  if (!text) return;
  inp.value = "";
  await sendIosInput({ action: "type", text });
  inp.focus();
}

async function relaunchIosApp() {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return;
  toast("Relaunching iOS app…");
  const r = await fetch(`/api/ios/${encodeURIComponent(s.target)}/navigate`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ screen_id: s.id, relaunch: true }),
  });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) toast("Failed to relaunch: " + (j.error || r.status), "err");
  else fireReloadShimmer();
  startIosStream(true);
}

function buildIosPickedPayload(node, pt) {
  const s = curScreen();
  const selector = node?.id ? `#${node.id}` : (node?.path || `point(${Math.round(pt.x)}, ${Math.round(pt.y)})`);
  const compStack = node?.component_stack || (node ? `<${node.role}>` : "");
  const nx = node && node.frame.width > 0 ? (node.frame.x + node.frame.width / 2) / Math.max(1, iosDisplay.width) : pt.nx;
  const ny = node && node.frame.height > 0 ? (node.frame.y + node.frame.height / 2) / Math.max(1, iosDisplay.height) : pt.ny;
  return {
    x: Math.max(0, Math.min(1, nx)),
    y: Math.max(0, Math.min(1, ny)),
    selector,
    tag: node?.role || "UIElement",
    text: node?.label || node?.value || "",
    componentStack: compStack,
    componentProps: node?.component_props || "",
    sourceLocation: node?.source_location || "",
    htmlSnippet: node ? JSON.stringify({ role: node.role, id: node.id, label: node.label, frame: node.frame }) : "",
    url: document.getElementById("iosStageUrl").textContent || s?.path || "/",
  };
}

function getIosDraftKey(ctx) {
  return `${curScreen()?.id || ""}|${ctx?.selector || ""}`;
}

function openIosPopover(node, pt, clientX, clientY) {
  iosSelectedNode = node;
  iosPopoverContext = buildIosPickedPayload(node, pt);
  pickedEl = iosPopoverContext;
  renderInspector();
  renderIosHoverRect(node, true);

  const pop = document.getElementById("iosInlinePopover");
  const bezelRect = document.getElementById("iosBezel").getBoundingClientRect();
  const popW = 344;
  let left = bezelRect.right + 14;
  let originX = "0%";
  if (left + popW > window.innerWidth - 12) {
    left = Math.max(12, bezelRect.left - popW - 14);
    originX = "100%";
  }
  const top = Math.max(50, Math.min(window.innerHeight - 230, clientY - 40));
  pop.style.left = left + "px";
  pop.style.top = top + "px";
  pop.style.transformOrigin = `${originX} 24px`;

  document.getElementById("iosPopTitle").textContent = iosPopoverContext.componentStack || `<${iosPopoverContext.tag}>`;
  const metaParts = [
    iosPopoverContext.selector,
    iosPopoverContext.sourceLocation,
    iosPopoverContext.text ? `"${iosPopoverContext.text.slice(0, 48)}"` : "",
  ].filter(Boolean);
  document.getElementById("iosPopMeta").textContent = metaParts.join(" · ");

  const ta = document.getElementById("iosPopNote");
  ta.value = iosDraftByKey.get(getIosDraftKey(iosPopoverContext)) || "";
  pop.classList.add("open");
  requestAnimationFrame(() => ta.focus({ preventScroll: true }));
}

function closeIosPopover(forceDiscard = false) {
  const pop = document.getElementById("iosInlinePopover");
  if (!pop || !pop.classList.contains("open")) {
    if (forceDiscard && !pickActive) unfreezeIosStream();
    return;
  }
  const ta = document.getElementById("iosPopNote");
  if (!forceDiscard && iosPopoverContext && ta && ta.value.trim()) {
    iosDraftByKey.set(getIosDraftKey(iosPopoverContext), ta.value);
    toast("Draft saved for this element", "");
  } else if (forceDiscard && iosPopoverContext) {
    iosDraftByKey.delete(getIosDraftKey(iosPopoverContext));
  }
  pop.classList.remove("open");
  iosSelectedNode = null;
  iosPopoverContext = null;
  renderIosHoverRect(null);
  if (!pickActive) unfreezeIosStream();
}

async function submitIosPopover(action) {
  const ta = document.getElementById("iosPopNote");
  const note = (ta.value || "").trim();
  if (!note) { ta.focus(); return; }
  const ctx = iosPopoverContext;
  const agentBtn = document.getElementById("iosPopAgentBtn");
  if (agentBtn) agentBtn.disabled = true;
  try {
    const pin = await savePin(note, ctx);
    if (!pin) return;
    iosDraftByKey.delete(getIosDraftKey(ctx));
    closeIosPopover(true);
    if (action === "agent") {
      await runAgentAction({ pinIds: [pin.id], prompt: pin.note });
    }
  } finally {
    if (agentBtn) agentBtn.disabled = false;
  }
}

async function copyIosPopoverContext() {
  if (!iosPopoverContext) return;
  const c = iosPopoverContext;
  const text = [
    `Component: ${c.componentStack || c.tag}`,
    c.componentProps ? `Props: ${c.componentProps}` : null,
    c.sourceLocation ? `Source: ${c.sourceLocation}` : null,
    `Selector: ${c.selector}`,
    c.text ? `Text: "${c.text}"` : null,
  ].filter(Boolean).join("\n");
  await copyText(text, "iOS Grab context copied", "Copy iOS Grab Context");
}

function renderIosHoverRect(node, selected = false) {
  const g = document.getElementById("iosHoverGroup");
  if (!g) return;
  if (!node || !node.frame || node.frame.width <= 0 || node.frame.height <= 0) {
    g.style.opacity = "0";
    return;
  }
  const f = node.frame;
  const sx = Math.max(0.01, f.width / 100);
  const sy = Math.max(0.01, f.height / 100);
  const rect = g.querySelector("rect");
  if (rect) {
    rect.setAttribute("stroke", selected ? "#60a5fa" : "#e11d48");
    rect.setAttribute("fill", selected ? "rgba(96,165,250,0.14)" : "rgba(225,29,72,0.12)");
  }
  g.style.opacity = "1";
  g.style.transform = `translate3d(${f.x}px, ${f.y}px, 0) scale(${sx}, ${sy})`;
}

function hideIosTooltip() {
  document.getElementById("iosTooltip")?.classList.remove("on");
}

function renderIosOverlay() {
  const svg = document.getElementById("iosOverlay");
  const pinsG = document.getElementById("iosPinsGroup");
  const focusG = document.getElementById("iosFocusGroup");
  const s = curScreen();
  if (!svg || !pinsG || !focusG || !s || !isIosScreen(s)) return;
  alignIosOverlay();
  const w = iosDisplay.width || 393;
  const h = iosDisplay.height || 852;
  svg.setAttribute("viewBox", `0 0 ${w} ${h}`);

  renderIosHoverRect(iosSelectedNode || (pickActive ? iosHoveredNode : null), !!iosSelectedNode);

  let pinsMarkup = "";
  let focusMarkup = "";
  const pins = getPins(s.id);
  pins.forEach((p, idx) => {
    if (typeof p.x !== "number" || typeof p.y !== "number") return;
    const px = p.x * w;
    const py = p.y * h;
    const isFocused = iosFocusedPinId === p.id;
    const dimmed = iosFocusedPinId && !isFocused;
    const color = p.resolved ? "#10b981" : "#e11d48";
    if (isFocused) {
      focusMarkup += `<circle cx="${px}" cy="${py}" r="18" fill="rgba(225,29,72,0.18)" stroke="#e11d48" stroke-width="2" pointer-events="none" />`;
    }
    pinsMarkup += `<g data-pin-id="${esc(p.id)}" style="cursor:pointer;opacity:${dimmed ? 0.38 : 1}">
      <circle cx="${px}" cy="${py}" r="${isFocused ? 12.5 : 11}" fill="${color}" stroke="#ffffff" stroke-width="1.8" />
      <text x="${px}" y="${py + 3.5}" text-anchor="middle" fill="#fff" font-size="10" font-weight="700" font-family="ui-monospace,monospace" pointer-events="none">${p.resolved ? "✓" : idx + 1}</text>
    </g>`;
  });
  pinsG.innerHTML = pinsMarkup;
  focusG.innerHTML = focusMarkup;
}

async function fetchIosPointHit(target, pt) {
  try {
    const r = await fetch(`/api/ios/${encodeURIComponent(target)}/tree?x=${pt.x.toFixed(1)}&y=${pt.y.toFixed(1)}`);
    if (r.ok) {
      const j = await r.json();
      return j.hit || hitTestIos(j.nodes || [], pt.x, pt.y) || (j.nodes?.length ? j.nodes[j.nodes.length - 1] : null);
    }
  } catch (_) {}
  return hitTestIos(iosAxNodes, pt.x, pt.y);
}

function bindIosStageEvents() {
  const wrap = document.getElementById("iosScreenWrap");
  const overlay = document.getElementById("iosOverlay");
  const tooltip = document.getElementById("iosTooltip");
  const popNote = document.getElementById("iosPopNote");

  if (typeof ResizeObserver !== "undefined" && wrap) {
    new ResizeObserver(() => alignIosOverlay()).observe(wrap);
  }
  window.addEventListener("resize", alignIosOverlay);

  popNote.addEventListener("keydown", (e) => {
    if (e.isComposing) return;
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeIosPopover(false); }
    else if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); submitIosPopover("agent"); }
    else if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); submitIosPopover("pin"); }
  });

  let hoverRaf = 0;
  overlay.addEventListener("pointermove", (ev) => {
    if (!isIosScreen()) return;
    if (iosPointerDown && !pickActive) {
      if (Math.hypot(ev.clientX - iosPointerDown.clientX, ev.clientY - iosPointerDown.clientY) >= 8) {
        clearIosDownRipple();
        updateIosDragDot(ev.clientX, ev.clientY);
      }
      return;
    }
    if (!pickActive) return;
    const cx = ev.clientX, cy = ev.clientY;
    if (hoverRaf) return;
    hoverRaf = requestAnimationFrame(() => {
      hoverRaf = 0;
      const pt = clientToIosPoint(cx, cy);
      const hit = hitTestIos(iosAxNodes, pt.x, pt.y);
      if (hit !== iosHoveredNode) {
        iosHoveredNode = hit;
        renderIosHoverRect(hit, false);
      }
      if (hit) {
        const parts = [
          hit.component_stack || hit.role,
          hit.id ? `#${hit.id}` : "",
          hit.label ? `"${hit.label.slice(0, 32)}"` : "",
          hit.source_location ? `· ${hit.source_location}` : "",
        ].filter(Boolean);
        tooltip.textContent = parts.join(" ");
        tooltip.style.transform = `translate3d(${Math.min(window.innerWidth - 360, cx + 14)}px, ${Math.max(46, cy - 32)}px, 0)`;
        tooltip.classList.add("on");
      } else {
        hideIosTooltip();
      }
    });
  });

  overlay.addEventListener("pointerleave", () => {
    if (pickActive) {
      iosHoveredNode = null;
      hideIosTooltip();
      renderIosHoverRect(null);
    }
  });

  overlay.addEventListener("pointerdown", async (ev) => {
    if (!isIosScreen()) return;
    const pinGroup = ev.target.closest?.("g[data-pin-id]");
    if (pinGroup && ev.button === 0) {
      ev.stopPropagation();
      selectPinCardInInspector(pinGroup.getAttribute("data-pin-id"));
      return;
    }
    if (ev.button !== 0) return;
    const pt = clientToIosPoint(ev.clientX, ev.clientY);
    if (pickActive) {
      ev.preventDefault();
      const s = curScreen();
      if (!s) return;
      if (iosTreeFetchPromise) {
        await iosTreeFetchPromise;
        if (curScreen()?.id !== s.id || mode !== "sequence") return;
      }
      let hit = hitTestIos(iosAxNodes, pt.x, pt.y);
      if (!hit) {
        hit = await fetchIosPointHit(s.target, pt);
        if (curScreen()?.id !== s.id || mode !== "sequence") return;
      }
      pickActive = false;
      document.getElementById("pickBtn").classList.remove("grab-on");
      document.getElementById("pickBanner").classList.remove("on");
      document.getElementById("seqView").classList.remove("grab-active");
      overlay.classList.remove("grab-mode");
      hideIosTooltip();
      openIosPopover(hit, pt, ev.clientX, ev.clientY);
      return;
    }
    if (iosFrozen) return;
    closeIosPopover(false);
    spawnIosDownRipple(ev.clientX, ev.clientY);
    iosPointerDown = { pointerId: ev.pointerId, clientX: ev.clientX, clientY: ev.clientY, pt, time: Date.now() };
    try { overlay.setPointerCapture(ev.pointerId); } catch (_) {}
  });

  overlay.addEventListener("pointerup", (ev) => {
    if (!isIosScreen() || !iosPointerDown || ev.button !== 0) return;
    const start = iosPointerDown;
    iosPointerDown = null;
    try { if (overlay.hasPointerCapture?.(ev.pointerId)) overlay.releasePointerCapture(ev.pointerId); } catch (_) {}
    const endPt = clientToIosPoint(ev.clientX, ev.clientY);
    const dist = Math.hypot(ev.clientX - start.clientX, ev.clientY - start.clientY);
    clearIosDragDot();
    if (dist < 8) {
      releaseIosRipple(false);
      sendIosInput({ action: "tap", x: endPt.x, y: endPt.y });
    } else {
      releaseIosRipple(true);
      const duration = Math.max(0.15, Math.min(1.5, (Date.now() - start.time) / 1000));
      sendIosInput({
        action: "swipe",
        start_x: start.pt.x,
        start_y: start.pt.y,
        end_x: endPt.x,
        end_y: endPt.y,
        duration,
      });
    }
  });

  overlay.addEventListener("pointercancel", (ev) => {
    iosPointerDown = null;
    releaseIosRipple(true);
    clearIosDragDot();
    try { if (overlay.hasPointerCapture?.(ev.pointerId)) overlay.releasePointerCapture(ev.pointerId); } catch (_) {}
  });

  overlay.addEventListener("contextmenu", async (ev) => {
    if (!isIosScreen()) return;
    ev.preventDefault();
    const s = curScreen();
    if (!s) return;
    freezeIosStreamForGrab();
    const pt = clientToIosPoint(ev.clientX, ev.clientY);
    const hit = await fetchIosPointHit(s.target, pt);
    if (curScreen()?.id !== s.id || mode !== "sequence") return;
    openIosPopover(hit, pt, ev.clientX, ev.clientY);
  });
}

function selectPinCardInInspector(pinId) {
  openTray("test");
  if (pinFilter === "open") {
    const targetPin = (DATA?.state?.pins || []).find(p => p.id === pinId);
    if (targetPin?.resolved) setPinFilter("all");
  }
  setTimeout(() => {
    const card = document.getElementById("pinCard-" + pinId);
    if (card) {
      card.scrollIntoView({ behavior: prefersReducedMotion() ? "auto" : "smooth", block: "center" });
      card.classList.add("flash");
      setTimeout(() => card.classList.remove("flash"), 1200);
    }
  }, 50);
}

/* ================= REVIEW STATUS, APPROVE & PINS ================= */
async function changeStatus(status, targetScreenId = null) {
  const s = targetScreenId ? DATA.screens.find(x => x.id === targetScreenId) : curScreen();
  if (!s) return;
  const prev = getReview(s.id).status;
  DATA.state.reviews[s.id] = { ...(DATA.state.reviews[s.id] || { checks: {} }), status };
  renderAll();
  try {
    const r = await fetch(`/api/screens/${encodeURIComponent(s.id)}/review`, {
      method: "PATCH",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ status }),
    });
    const j = await r.json();
    if (r.ok && j.review) DATA.state.reviews[s.id] = j.review;
    else {
      DATA.state.reviews[s.id] = { ...(DATA.state.reviews[s.id] || { checks: {} }), status: prev };
      toast("Failed to update status", "err");
    }
  } catch (_) {
    DATA.state.reviews[s.id] = { ...(DATA.state.reviews[s.id] || { checks: {} }), status: prev };
    toast("Failed to update status", "err");
  }
  renderAll();
}

function approveAndNext() {
  const s = curScreen();
  if (!s) return;
  const prevStatus = getReview(s.id).status;
  const prevIdx = currentIdx;
  const now = performance.now();
  const rapid = (now - lastApproveAt) < 400;
  lastApproveAt = now;

  // Optimistic feedback + checkmark draw
  const btn = document.getElementById("approveBtn");
  const chk = document.getElementById("approveChkPath");
  const dot = document.getElementById("topDot");
  btn.classList.add("flash");
  dot.classList.add("pop");
  if (!prefersReducedMotion() && chk) {
    chk.animate(
      [{ strokeDasharray: 1, strokeDashoffset: 1 }, { strokeDasharray: 1, strokeDashoffset: 0 }],
      { duration: 180, easing: "cubic-bezier(0.16, 1, 0.3, 1)" }
    );
  }
  setTimeout(() => { btn.classList.remove("flash"); dot.classList.remove("pop"); }, 180);

  changeStatus("approved", s.id);

  const remaining = DATA.screens.filter(sc => sc.id !== s.id && getReview(sc.id).status !== "approved").length;
  lastUndoAction = async () => {
    await changeStatus(prevStatus, s.id);
    if (currentIdx !== prevIdx) selectScreen(prevIdx, { dir: -1 });
  };
  toast(remaining === 0 ? `All ${DATA.screens.length} screens approved` : `Approved ${s.title}`, "ok", {
    actionLabel: "Undo",
    onAction: () => lastUndoAction?.(),
  });
  announceSr(`Approved ${s.title}`);

  if (remaining > 0) {
    clearTimeout(approveAdvanceTimer);
    const delay = (rapid || prefersReducedMotion()) ? 0 : 120;
    approveAdvanceTimer = setTimeout(() => step(1), delay);
  }
}

async function toggleCheck(idx, checked) {
  const s = curScreen();
  if (!s) return;
  const r = await fetch(`/api/screens/${encodeURIComponent(s.id)}/review`, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ check_index: idx, checked }),
  });
  const j = await r.json();
  if (j.review) DATA.state.reviews[s.id] = j.review;
  renderInspector();
}

function setPinFilter(f) {
  pinFilter = f;
  document.getElementById("pfOpen").classList.toggle("active", f === "open");
  document.getElementById("pfAll").classList.toggle("active", f === "all");
  syncSeg("pinFilterSeg");
  renderInspector();
}

function togglePinDetails(pinId) {
  if (pinDetailsOpen.has(pinId)) pinDetailsOpen.delete(pinId);
  else pinDetailsOpen.add(pinId);
  document.getElementById("pinDet-" + pinId)?.classList.toggle("open", pinDetailsOpen.has(pinId));
}

function focusPin(pinId) {
  const p = (DATA?.state?.pins || []).find(x => x.id === pinId);
  if (!p) return;
  if (isIosScreen()) {
    iosFocusedPinId = pinId;
    const wasFrozen = iosFrozen;
    if (!wasFrozen) freezeIosStreamForGrab();
    renderIosOverlay();
    setTimeout(() => {
      if (iosFocusedPinId === pinId) {
        iosFocusedPinId = null;
        renderIosOverlay();
        if (!wasFrozen && !pickActive && !document.getElementById("iosInlinePopover").classList.contains("open")) {
          unfreezeIosStream();
        }
      }
    }, 1150);
  } else {
    postToFrame({
      type: "sekans:focus-pin",
      seq: ++focusPinSeq,
      pin: {
        id: p.id,
        selector: p.selector || null,
        x: typeof p.x === "number" ? p.x : null,
        y: typeof p.y === "number" ? p.y : null,
      },
    });
  }
}

function startEditPin(pinId) {
  editingPinId = pinId;
  renderInspector();
  setTimeout(() => document.getElementById("editPinTa")?.focus(), 10);
}
function cancelEditPin() { editingPinId = null; renderInspector(); }

async function saveEditPin(pinId) {
  const ta = document.getElementById("editPinTa");
  const note = (ta?.value || "").trim();
  if (!note) return;
  const r = await fetch(`/api/pins/${pinId}`, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ note }),
  });
  const j = await r.json();
  if (j.pin) {
    const idx = DATA.state.pins.findIndex(p => p.id === pinId);
    if (idx >= 0) DATA.state.pins[idx] = j.pin;
    editingPinId = null;
    renderAll();
    toast("Pin updated", "ok");
  }
}

function openAddScreen() {
  prevFocusEl = document.activeElement;
  const s = curScreen();
  const sel = document.getElementById("addScTarget");
  sel.innerHTML = (DATA?.targets || []).map(t => `<option value="${esc(t.name)}">${esc(t.name)}</option>`).join("");
  if (s?.target) sel.value = s.target;
  const ios = isIosScreen(s);
  document.getElementById("addScPath").value = ios
    ? (document.getElementById("iosStageUrl").textContent || s?.path || "/")
    : (liveFramePath || s?.path || "/");
  document.getElementById("addScPath").placeholder = ios
    ? "Route or Deep Link (e.g. /checkout or myapp://cart)"
    : "Route (e.g. /dashboard/users?tab=active)";
  document.getElementById("addScTitle").value = "";
  document.getElementById("addScGroup").value = s?.group || "";
  document.getElementById("addScPersist").checked = true;
  document.getElementById("addScreenBg").classList.add("open");
  requestAnimationFrame(() => document.getElementById("addScTitle").focus({ preventScroll: true }));
}
function closeAddScreen() {
  document.getElementById("addScreenBg").classList.remove("open");
  restoreFocus();
}

async function submitAddScreen() {
  const path = document.getElementById("addScPath").value.trim();
  const title = document.getElementById("addScTitle").value.trim();
  const group = document.getElementById("addScGroup").value.trim();
  const target = document.getElementById("addScTarget").value;
  const persist = document.getElementById("addScPersist").checked;
  if (!path) { toast("Route path is required", "err"); return; }
  const r = await fetch("/api/screens", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ path, title, group, target, persist }),
  });
  const j = await r.json();
  if (!r.ok) { toast("Failed to add screen: " + (j.error || r.status), "err"); return; }
  const existingIdx = DATA.screens.findIndex(sc => sc.id === j.screen.id);
  const nextIdx = existingIdx >= 0 ? existingIdx : (DATA.screens.push(j.screen) - 1);
  DATA.project.is_ephemeral = !!j.is_ephemeral;
  document.getElementById("saveCfgBtn").style.display = DATA.project.is_ephemeral ? "inline-flex" : "none";
  document.getElementById("galSearch").placeholder = `Search ${DATA.screens.length} screens…`;
  closeAddScreen();
  selectScreen(nextIdx);
  toast(`Added "${j.screen.title}"`, "ok");
}

function isSafeHttpUrl(raw) {
  try {
    const u = new URL(String(raw || ""));
    return u.protocol === "http:" || u.protocol === "https:";
  } catch (_) { return false; }
}

async function saveConfigToml() {
  const r = await fetch("/api/config/save", { method: "POST" });
  const j = await r.json();
  if (!r.ok) { toast("Failed to save: " + (j.error || r.status), "err"); return; }
  DATA.project.is_ephemeral = false;
  document.getElementById("saveCfgBtn").style.display = "none";
  toast("Saved sekans.toml ✓", "ok");
}

function renderInspector() {
  const s = curScreen();
  if (!s) return;
  const rev = getReview(s.id);
  document.getElementById("screenTargetBadge").textContent = s.target;

  const fDisc = document.getElementById("filesDisclosure");
  if (s.files.length) {
    fDisc.style.display = "block";
    document.getElementById("filesSummary").textContent = `Source files (${s.files.length})`;
    document.getElementById("fileChips").innerHTML = s.files
      .map(f => `<span class="f-chip" title="${esc(f)}">${esc(f.split("/").slice(-2).join("/"))}</span>`)
      .join("");
  } else {
    fDisc.style.display = "none";
  }

  const cSec = document.getElementById("checklistSec");
  const cBox = document.getElementById("checklistBox");
  if (!s.checklist.length) {
    cSec.style.display = "none";
  } else {
    cSec.style.display = "flex";
    const doneCnt = s.checklist.filter((_, idx) => rev.checks?.[idx]).length;
    document.getElementById("checkCount").textContent = doneCnt === s.checklist.length ? `✓ ${doneCnt}/${s.checklist.length}` : `${doneCnt}/${s.checklist.length}`;
    cBox.innerHTML = s.checklist.map((item, idx) => {
      const done = !!rev.checks?.[idx];
      return `<label class="chk-row ${done ? "done" : ""}">
        <input type="checkbox" ${done ? "checked" : ""} onchange="toggleCheck(${idx}, this.checked)">
        <span>${esc(item)}</span>
      </label>`;
    }).join("");
  }

  const pInfo = document.getElementById("pickedInfo");
  if (pickedEl) {
    pInfo.style.display = "block";
    pInfo.innerHTML = `<div class="sel-tag">${pickedEl.componentStack ? `<div style="color:var(--sem-code);font-weight:600;margin-bottom:2px">${esc(pickedEl.componentStack)}</div>` : ""}${esc(pickedEl.selector || pickedEl.tag || "")}</div>`;
  } else {
    pInfo.style.display = "none";
    pInfo.innerHTML = "";
  }

  const allPins = getPins(s.id);
  const openCount = allPins.filter(p => !p.resolved).length;
  const visiblePins = pinFilter === "open" ? allPins.filter(p => !p.resolved) : allPins;
  document.getElementById("pinCountLabel").textContent = `${openCount} open`;
  const quickBtn = document.getElementById("trayQuickHandoffBtn");
  if (quickBtn) quickBtn.style.display = openCount > 0 ? "inline-flex" : "none";

  const pList = document.getElementById("pinList");
  if (!visiblePins.length) {
    pList.innerHTML = allPins.length
      ? `<div class="empty">All caught up. Switch to <strong>All</strong> to view ${allPins.length} resolved pin${allPins.length === 1 ? "" : "s"}.</div>`
      : `<div class="empty">No pins yet.<br>Press <kbd>P</kbd> or <strong>Right-Click</strong> any element on the stage.</div>`;
  } else {
    pList.innerHTML = visiblePins.map((p) => {
      const idx = allPins.indexOf(p);
      const isEditing = editingPinId === p.id;
      const detailsOpen = pinDetailsOpen.has(p.id);
      const shortSrc = p.source_location ? p.source_location.split("/").slice(-2).join("/") : "";
      const primaryMeta = p.component_stack || p.selector || "";
      const hasExtra = Boolean(p.selector || p.component_props || p.source_location);
      const forgejoLink = (p.forgejo_issue_url && isSafeHttpUrl(p.forgejo_issue_url))
        ? `<a class="issue-a" href="${esc(p.forgejo_issue_url)}" target="_blank" rel="noopener noreferrer">#${Number(p.forgejo_issue_number) || ""} ↗</a>`
        : "";
      return `
      <div class="pin-wrap" id="pinWrap-${esc(p.id)}"><div>
        <div class="pin-item ${p.resolved ? "resolved" : ""}" id="pinCard-${esc(p.id)}" data-pin-card="1" data-pin-id="${esc(p.id)}">
          <div class="pin-head">
            <div style="display:flex;align-items:center;gap:6px;min-width:0">
              <span class="pin-idx">${p.resolved ? "✓" : idx + 1}</span>
              <span style="font-size:10.5px;color:var(--ink-3)">${esc(p.viewport || "desktop")}</span>
              ${forgejoLink}
            </div>
            <div class="pin-actions">
              <button class="sm ghost" data-pin-action="toggle-resolved" data-pin-id="${esc(p.id)}" data-next-resolved="${p.resolved ? "0" : "1"}" title="${p.resolved ? "Reopen pin" : "Resolve pin"}">${p.resolved ? "↺" : "✓"}</button>
              ${hasAgentDispatch()
                ? (p.agent_task_id
                    ? `<span class="badge ok">Sent</span>`
                    : `<button class="sm ghost" data-pin-action="dispatch" data-pin-id="${esc(p.id)}" title="Send to ${esc(getAgentDispatchLabel())}">Send</button>`)
                : `<button class="sm ghost" data-pin-action="copy-prompt" data-pin-id="${esc(p.id)}" title="Copy agent prompt">Copy</button>`}
              <button class="sm ghost" data-pin-action="overflow" data-pin-id="${esc(p.id)}" title="More actions">⋯</button>
            </div>
          </div>
          ${isEditing
            ? `<textarea class="box" id="editPinTa" style="min-height:54px">${esc(p.note)}</textarea>
               <div style="display:flex;gap:5px;justify-content:flex-end">
                 <button class="sm ghost" data-pin-action="cancel-edit" data-pin-id="${esc(p.id)}">Cancel</button>
                 <button class="sm primary-btn" data-pin-action="save-edit" data-pin-id="${esc(p.id)}">Save</button>
               </div>`
            : `<div class="pin-txt">${esc(p.note)}</div>`}
          ${primaryMeta ? `
            <div class="pin-target-line">
              <span class="comp">${esc(p.component_stack || p.selector)}</span>
              ${shortSrc ? `<span>· ${esc(shortSrc)}</span>` : ""}
              ${hasExtra ? `<button class="sm ghost" data-pin-action="toggle-details" data-pin-id="${esc(p.id)}" style="height:17px;padding:0 4px;font-size:9.5px;margin-left:auto">Details</button>` : ""}
            </div>` : ""}
          ${hasExtra ? `
            <div class="pin-details ${detailsOpen ? "open" : ""}" id="pinDet-${esc(p.id)}"><div>
              ${p.source_location ? `<div>src: ${esc(p.source_location)}</div>` : ""}
              ${p.component_props ? `<div>props: ${esc(p.component_props)}</div>` : ""}
              ${p.selector ? `<div>sel: ${esc(p.selector)}</div>` : ""}
            </div></div>` : ""}
          ${(p.failed_requests?.length || p.breadcrumbs?.length) ? `
            <div class="pin-foot">
              ${p.failed_requests?.length ? `<span class="badge err" title="${esc(p.failed_requests.join('\n'))}">${p.failed_requests.length} HTTP err</span>` : ""}
              ${p.breadcrumbs?.length ? `<span class="badge" title="${esc(p.breadcrumbs.join('\n'))}">${p.breadcrumbs.length} steps</span>` : ""}
            </div>` : ""}
        </div>
      </div></div>`;
    }).join("");
  }

  const dispatches = (DATA.state.agent_dispatches || []).filter(r => r.screen_id === s.id).slice().reverse();
  const hSec = document.getElementById("dispatchHistorySec");
  if (hSec) hSec.style.display = dispatches.length > 0 ? "flex" : "none";
  const hBox = document.getElementById("agentHistory");
  if (hBox) {
    hBox.innerHTML = dispatches.map(r => {
      const linkHtml = (r.link && isSafeHttpUrl(r.link))
        ? `<a class="issue-a" href="${esc(r.link)}" target="_blank" rel="noopener noreferrer">Open ↗</a>`
        : `<span class="badge ok">${esc(r.adapter || "Sent")}</span>`;
      return `
      <div class="pin-item" style="cursor:default">
        <div class="pin-head">
          <span style="font-size:11.5px;font-weight:600;color:var(--ink-1);overflow:hidden;text-overflow:ellipsis">${esc(r.title)}</span>
          ${linkHtml}
        </div>
        <div class="pin-txt" style="color:var(--ink-2)">${esc(r.prompt)}</div>
        <div class="pin-target-line">${Number(r.pin_count) || 0} pin · ${esc(r.task_id)}</div>
      </div>`;
    }).join("");
  }

  const openPinsBtn = document.getElementById("openPinsAgentBtn");
  if (openPinsBtn) openPinsBtn.disabled = openCount === 0;

  renderErrors();
  syncFramePins();
}

async function savePin(overrideNote = null, overridePicked = null) {
  const s = curScreen();
  const input = document.getElementById("pinInput");
  const note = (overrideNote ?? input.value).trim();
  const el = overridePicked ?? pickedEl;
  if (!s || !note) return null;
  try {
    const r = await fetch("/api/pins", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        screen_id: s.id,
        note,
        x: el?.x ?? null,
        y: el?.y ?? null,
        selector: el?.selector ?? null,
        element_tag: el?.tag ?? null,
        element_text: el?.text ?? null,
        component_stack: el?.componentStack ?? null,
        component_props: el?.componentProps ?? null,
        source_location: el?.sourceLocation ?? null,
        html_snippet: el?.htmlSnippet ?? null,
        page_url: el?.url || (!isIosScreen(s) ? liveFramePath : "") || sanitizeDisplayPath(s.path),
        viewport,
        breadcrumbs: el?.breadcrumbs ?? getScreenItems(breadcrumbs, s.id, true).slice(-8).map(b => `[${b.kind}] ${b.label}`),
        failed_requests: el?.failedRequests ?? getScreenItems(networkLog, s.id, true).filter(n => !n.ok).slice(-5).map(n => `HTTP ${Number.isFinite(Number(n.status)) ? n.status : "ERR"} ${n.method} ${n.url}`),
      }),
    });
    const j = await r.json();
    if (!r.ok || !j.pin) {
      toast("Failed to save pin: " + (j.error || r.status), "err");
      return null;
    }
    DATA.state.pins.push(j.pin);
    if (!DATA.state.reviews[s.id] || DATA.state.reviews[s.id].status === "pending") {
      DATA.state.reviews[s.id] = { ...(DATA.state.reviews[s.id] || { checks: {} }), status: "flagged" };
    }
    if (!overrideNote) {
      input.value = "";
      closeTrayComposer();
    }
    pickedEl = null;
    renderAll();
    toast("Pin saved", "ok");
    return j.pin;
  } catch (err) {
    toast("Failed to save pin: " + String(err), "err");
    return null;
  }
}

function getScreenItems(list, screenId, strict = false) {
  if (!screenId) return list;
  return strict ? list.filter(x => x.screen_id === screenId) : list.filter(x => !x.screen_id || x.screen_id === screenId);
}
function getScreenErrors(screenId) { return getScreenItems(runtimeErrors, screenId, false); }

async function savePinAndAgent() {
  const pin = await savePin();
  if (!pin) return;
  await runAgentAction({ pinIds: [pin.id], prompt: pin.note });
}

async function copyFormattedPrompt({ pinIds = [], includeOpenPins = false, prompt = "", consoleErrors = [], triggerBtn = null } = {}) {
  const s = curScreen();
  if (!s) return false;
  const r = await fetch("/api/agent/prompt", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ screen_id: s.id, prompt, pin_ids: pinIds, include_open_pins: includeOpenPins, console_errors: consoleErrors }),
  });
  const j = await r.json();
  if (!r.ok || !j.prompt) {
    toast("Failed to format prompt: " + (j.error || r.status), "err");
    return false;
  }
  return await copyText(j.prompt, "Agent prompt copied", "Copy Agent Prompt", triggerBtn);
}

async function runAgentAction({
  pinIds = [],
  includeOpenPins = false,
  prompt = "",
  includeErrors = false,
  forceCopy = false,
  clearDraftOnSuccess = false,
} = {}) {
  if (agentBusy) return false;
  const s = curScreen();
  if (!s) return false;
  const errors = includeErrors ? getScreenErrors(s.id).slice(-10).map(e => `[${e.kind}] ${e.message}`) : [];

  if (forceCopy || !hasAgentDispatch()) {
    return await copyFormattedPrompt({ pinIds, includeOpenPins, prompt, consoleErrors: errors });
  }

  agentBusy = true;
  renderOnboarding();
  const runBtn = document.getElementById("runAgentBtn");
  const openBtn = document.getElementById("openPinsAgentBtn");
  if (runBtn) runBtn.disabled = true;
  if (openBtn) openBtn.disabled = true;
  toast(`Dispatching to ${getAgentDispatchLabel()}…`);
  try {
    const r = await fetch("/api/agent/dispatch", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ screen_id: s.id, prompt, pin_ids: pinIds, include_open_pins: includeOpenPins, console_errors: errors }),
    });
    const j = await r.json();
    if (!r.ok) {
      toast("Agent dispatch failed: " + (j.error || r.status), "err");
      if (j.prompt) openCopyFallback(j.prompt, "Dispatch failed — copy prompt manually");
      return false;
    }
    if (clearDraftOnSuccess) {
      const ta = document.getElementById("agentPrompt");
      if (ta) ta.value = "";
    }
    toast(j.warning || `Dispatched to ${getAgentDispatchLabel()} ✓`, j.warning ? "err" : "ok");
    return true;
  } catch (err) {
    toast("Agent dispatch error: " + String(err), "err");
    return false;
  } finally {
    agentBusy = false;
    renderOnboarding();
    if (runBtn) runBtn.disabled = false;
    if (openBtn) openBtn.disabled = getPins(s.id).filter(p => !p.resolved).length === 0;
  }
}

async function copyPinAgentPrompt(id, btn = null) {
  const p = DATA.state.pins.find(x => x.id === id);
  if (!p) return;
  await copyFormattedPrompt({ pinIds: [p.id], prompt: p.note, triggerBtn: btn });
}

/*__SEKANS_REDACT_JS__*/

function sanitizeDisplayPath(raw) { return sekansSanitizeUrl(raw); }

async function copyGrabPin(pinId) {
  const p = DATA.state.pins.find(x => x.id === pinId);
  const s = DATA.screens.find(x => x.id === p?.screen_id);
  if (!p) return;
  const text = sekansRedactText([
    s ? `Screen: ${s.title} (${sanitizeDisplayPath(s.path)})` : null,
    p.component_stack ? `Component: ${p.component_stack}` : null,
    p.component_props ? `Props: ${p.component_props}` : null,
    p.source_location ? `Source: ${p.source_location}` : null,
    p.selector ? `Selector: ${p.selector}` : null,
    p.element_text ? `Text: "${p.element_text}"` : null,
    p.html_snippet ? `HTML: ${p.html_snippet}` : null,
    p.failed_requests?.length ? `Failed HTTP: ${p.failed_requests.join(" | ")}` : null,
    p.breadcrumbs?.length ? `Breadcrumbs: ${p.breadcrumbs.join(" → ")}` : null,
    `Note: ${p.note}`,
  ].filter(Boolean).join("\n"));
  await copyText(text, "Grab context copied", "Copy Grab Context");
}

async function togglePinResolved(id, resolved) {
  try {
    const r = await fetch(`/api/pins/${id}`, {
      method: "PATCH",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ resolved }),
    });
    const j = await r.json().catch(() => null);
    if (!r.ok || !j || typeof j.pin !== "object" || !j.pin || j.pin.id !== id || typeof j.pin.resolved !== "boolean") {
      toast("Failed to update pin: " + (j?.error || r.status), "err");
      return;
    }
    const idx = DATA.state.pins.findIndex(p => p.id === id);
    if (idx >= 0) {
      DATA.state.pins[idx] = {
        ...DATA.state.pins[idx],
        resolved: j.pin.resolved,
        ...(typeof j.pin.updated_at === "string" ? { updated_at: j.pin.updated_at } : {}),
      };
    }

    // Smooth emerald wash + grid collapse when resolving in Open view
    const card = document.getElementById("pinCard-" + id);
    const wrap = document.getElementById("pinWrap-" + id);
    if (resolved && pinFilter === "open" && card && wrap && !prefersReducedMotion()) {
      card.classList.add("resolved-wash");
      const badge = card.querySelector(".pin-idx");
      if (badge) badge.textContent = "✓";
      syncFramePins();
      setTimeout(() => wrap.classList.add("collapsing"), 180);
      setTimeout(() => renderAll(), 390);
    } else {
      renderAll();
    }

    if (resolved) {
      toast("Pin resolved", "ok", { actionLabel: "Undo", onAction: () => togglePinResolved(id, false) });
    }
  } catch (err) {
    toast("Failed to update pin: " + (err?.message || "network error"), "err");
  }
}

async function deletePin(id) {
  try {
    const r = await fetch(`/api/pins/${id}`, { method: "DELETE" });
    if (!r.ok) { toast("Failed to delete pin", "err"); return; }
    DATA.state.pins = DATA.state.pins.filter(p => p.id !== id);
    renderAll();
    toast("Pin deleted");
  } catch (err) {
    toast("Failed to delete pin: " + (err?.message || "network error"), "err");
  }
}

async function sendOpenPinsToAgent() {
  const s = curScreen();
  if (!s) return;
  const openPins = getPins(s.id).filter(p => !p.resolved);
  if (!openPins.length) { toast("No open pins on this screen"); return; }
  await runAgentAction({
    includeOpenPins: true,
    includeErrors: false,
    prompt: `Implement all ${openPins.length} open pins on this screen, verify the build, and resolve them via Sekans MCP.`,
  });
}

async function runScreenAgentAction({ forceCopy = false } = {}) {
  const s = curScreen();
  if (!s) return;
  const prompt = document.getElementById("agentPrompt").value.trim();
  const includeCtx = document.getElementById("includeContext").checked;
  if (!forceCopy && hasAgentDispatch() && !prompt) {
    toast("Enter custom instructions first", "err");
    document.getElementById("agentPrompt").focus();
    return;
  }
  const effectivePrompt = prompt || "Inspect open pins on this screen, implement the fixes, and resolve them via Sekans MCP.";
  await runAgentAction({
    includeOpenPins: includeCtx,
    includeErrors: includeCtx,
    prompt: effectivePrompt,
    forceCopy,
    clearDraftOnSuccess: !forceCopy && hasAgentDispatch(),
  });
}

async function exportPinForgejo(id) {
  try {
    const r = await fetch(`/api/pins/${id}/forgejo`, { method: "POST" });
    const j = await r.json().catch(() => null);
    if (!r.ok || !j || !Number.isInteger(j.number) || j.number <= 0) {
      toast("Forgejo error: " + (j?.error || r.status), "err");
      return;
    }
    const pin = DATA.state.pins.find(p => p.id === id);
    if (pin) { pin.forgejo_issue_number = j.number; pin.forgejo_issue_url = j.url; }
    renderInspector();
    toast(j.warning || `Created Forgejo #${j.number}`, j.warning ? "err" : "ok");
  } catch (err) {
    toast("Forgejo error: " + (err?.message || "network error"), "err");
  }
}

/* ================= TELEMETRY (QUIET UNTIL NON-ZERO + DEDUPLICATED) ================= */
function setTelTab(t) {
  telTab = t;
  [["errors", "telErr"], ["network", "telNet"], ["breadcrumbs", "telCrumbs"]].forEach(([k, id]) => {
    document.getElementById(id).classList.toggle("active", k === t);
  });
  syncSeg("telTabSeg");
  renderErrors();
}

function renderErrors() {
  const s = curScreen();
  const screenErrs = s ? getScreenErrors(s.id) : runtimeErrors;
  const screenNet = s ? getScreenItems(networkLog, s.id) : networkLog;
  const screenCrumbs = s ? getScreenItems(breadcrumbs, s.id) : breadcrumbs;

  document.getElementById("errCount").textContent = screenErrs.length ? ` ${screenErrs.length}` : "";
  document.getElementById("netCount").textContent = screenNet.length ? ` ${screenNet.length}` : "";

  const topPill = document.getElementById("btnTrayIssues");
  const topLbl = document.getElementById("topIssuesLabel");
  if (topPill && topLbl) {
    topPill.classList.toggle("show", screenErrs.length > 0);
    topLbl.textContent = `${screenErrs.length} ${screenErrs.length === 1 ? "issue" : "issues"}`;
  }

  const fixBtn = document.getElementById("fixErrorsBtn");
  if (fixBtn) fixBtn.disabled = screenErrs.length === 0;
  const box = document.getElementById("errorList");

  if (telTab === "errors") {
    if (!screenErrs.length) {
      box.innerHTML = `<div class="empty">No JS, asset, or HTTP errors on this screen.</div>`;
      return;
    }
    // Deduplicate identical errors with ×N counter
    const dedup = [];
    const seen = new Map();
    for (let i = screenErrs.length - 1; i >= 0; i--) {
      const e = screenErrs[i];
      const key = `${e.kind}|${e.message}|${e.source || ""}`;
      if (seen.has(key)) {
        seen.get(key).count += 1;
      } else {
        const entry = { e, count: 1 };
        seen.set(key, entry);
        dedup.push(entry);
      }
    }
    box.innerHTML = dedup.map(({ e, count }) => `
      <div class="err-card">
        <div style="display:flex;justify-content:space-between;gap:6px">
          <span><span class="err-k">${esc(e.kind)}</span>${esc(e.message)}</span>
          ${count > 1 ? `<span class="badge err" style="flex-shrink:0">×${count}</span>` : ""}
        </div>
        ${e.source ? `<div style="color:var(--sem-pin-ink);opacity:0.7;margin-top:2px;font-size:10px">${esc(e.source)}</div>` : ""}
      </div>`).join("");
  } else if (telTab === "network") {
    if (!screenNet.length) {
      box.innerHTML = `<div class="empty">No fetch/XHR or URLSession requests captured yet.</div>`;
      return;
    }
    box.innerHTML = screenNet.slice().reverse().map(n => {
      const safeStatus = Number.isFinite(Number(n.status)) && Number(n.status) > 0 ? String(Math.trunc(Number(n.status))) : "ERR";
      const safeDuration = Number.isFinite(Number(n.duration_ms)) ? String(Math.max(0, Math.round(Number(n.duration_ms)))) : "0";
      return `
      <div class="net-card ${n.ok ? "" : "fail"}">
        <div class="net-top">
          <span><strong style="color:${n.ok ? "#6ee7b7" : "#fb7185"}">${esc(safeStatus)}</strong> ${esc(n.method)} <span style="color:var(--ink-3)">${esc(n.kind)}</span></span>
          <span style="color:var(--ink-3)">${esc(safeDuration)} ms</span>
        </div>
        <div style="color:var(--ink-1)">${esc(n.url)}</div>
        ${n.error_body ? `<div style="color:var(--sem-pin-ink);font-size:10px">${esc(n.error_body)}</div>` : ""}
      </div>`;
    }).join("");
  } else {
    if (!screenCrumbs.length) {
      box.innerHTML = `<div class="empty">No user actions captured yet.</div>`;
      return;
    }
    box.innerHTML = screenCrumbs.slice().reverse().map(b => `
      <div class="crumb-row">
        <span style="color:var(--sem-code);font-weight:600;margin-right:6px">${esc(b.kind)}</span>${esc(b.label)}
      </div>`).join("");
  }
}

function applyTelemetryIfFresh(tel, epochAtStart, mySeq, render = false) {
  if (epochAtStart !== telemetryEpoch || telemetryClearDepth > 0) {
    telemetrySyncQueued = true;
    return false;
  }
  if (mySeq <= lastAppliedTelemetrySeq) return false;
  lastAppliedTelemetrySeq = mySeq;
  runtimeErrors = tel?.errors || [];
  networkLog = tel?.network || [];
  breadcrumbs = tel?.breadcrumbs || [];
  if (render) renderErrors();
  return true;
}

function drainTelemetrySync() {
  if (telemetryClearDepth === 0 && !telemetrySyncInFlight && telemetrySyncQueued) {
    telemetrySyncQueued = false;
    scheduleTelemetrySync();
  }
}

function scheduleTelemetrySync() {
  if (telemetryClearDepth > 0 || telemetrySyncInFlight) {
    telemetrySyncQueued = true;
    return Promise.resolve();
  }
  telemetrySyncInFlight = true;
  const epochAtStart = telemetryEpoch;
  const mySeq = ++telemetryFetchSeq;
  return fetch("/api/bootstrap")
    .then(async (r) => {
      if (!r.ok) return;
      const fresh = await r.json();
      applyTelemetryIfFresh(fresh.telemetry, epochAtStart, mySeq, true);
    })
    .catch(() => {})
    .finally(() => {
      telemetrySyncInFlight = false;
      drainTelemetrySync();
    });
}

function deleteServerTelemetry(screenId = null, opts = {}) {
  const silent = Boolean(opts.silent);
  telemetryEpoch += 1;
  telemetryClearDepth += 1;
  const url = screenId ? `/api/telemetry?screen_id=${encodeURIComponent(screenId)}` : "/api/telemetry";
  let failed = false;
  return fetch(url, { method: "DELETE" })
    .then((r) => { if (!r.ok) failed = true; })
    .catch(() => { failed = true; })
    .finally(() => {
      telemetryClearDepth = Math.max(0, telemetryClearDepth - 1);
      telemetryEpoch += 1;
      if (failed) {
        telemetrySyncQueued = true;
        if (!silent) toast("Failed to clear server telemetry — resyncing", "err");
      }
      drainTelemetrySync();
    });
}

function clearErrors() {
  if (pickedEl) { pickedEl.breadcrumbs = []; pickedEl.failedRequests = []; }
  const s = curScreen();
  if (s) {
    runtimeErrors = runtimeErrors.filter(e => e.screen_id !== s.id);
    networkLog = networkLog.filter(n => n.screen_id !== s.id);
    breadcrumbs = breadcrumbs.filter(b => b.screen_id !== s.id);
    renderErrors();
    postToFrame({ type: "sekans:clear-telemetry" });
    deleteServerTelemetry(s.id);
  } else {
    runtimeErrors = [];
    networkLog = [];
    breadcrumbs = [];
    renderErrors();
    postToFrame({ type: "sekans:clear-telemetry" });
    deleteServerTelemetry(null);
  }
}

async function sendErrorsToAgent() {
  const s = curScreen();
  if (!s) return;
  if (!getScreenErrors(s.id).length) return;
  await runAgentAction({
    includeOpenPins: false,
    includeErrors: true,
    prompt: "Find the root cause of the captured browser/HTTP errors on this screen and fix them.",
  });
}

/* ================= GALLERY (ORIENTATION-AWARE MATTED EXHIBITION) ================= */
function setGalFilter(f) {
  galFilter = f;
  [["all", "gfAll"], ["pending", "gfPending"], ["flagged", "gfFlagged"], ["approved", "gfApproved"]]
    .forEach(([k, id]) => document.getElementById(id).classList.toggle("active", k === f));
  syncSeg("galFilterSeg");
  renderGallery();
}

function setGalTargetFilter(t) {
  galTargetFilter = t;
  [["all", "gtAll"], ["web", "gtWeb"], ["ios", "gtIos"]]
    .forEach(([k, id]) => document.getElementById(id).classList.toggle("active", k === t));
  syncSeg("galTargetSeg");
  renderGallery();
}

function setGalThumbMode(m) {
  galThumbMode = m;
  document.getElementById("gmThumb").classList.toggle("active", m === "thumb");
  document.getElementById("gmLive").classList.toggle("active", m === "live");
  syncSeg("galThumbSeg");
  renderGallery();
}

function classifyCardOrientation(s) {
  if (screenRatios.has(s.id)) return screenRatios.get(s.id) < 0.9 ? "portrait" : "landscape";
  return isIosScreen(s) ? "portrait" : "landscape";
}

function renderGallery() {
  const q = document.getElementById("galSearch").value.trim().toLowerCase();
  const total = DATA.screens.length;
  const approved = DATA.screens.filter(s => getReview(s.id).status === "approved").length;
  const flagged = DATA.screens.filter(s => getReview(s.id).status === "flagged").length;
  const pending = total - approved - flagged;

  document.getElementById("gcAll").textContent = total ? ` ${total}` : "";
  document.getElementById("gcPending").textContent = pending ? ` ${pending}` : "";
  document.getElementById("gcFlagged").textContent = flagged ? ` ${flagged}` : "";
  document.getElementById("gcApproved").textContent = approved ? ` ${approved}` : "";

  const hasWeb = DATA.screens.some(s => !isIosScreen(s));
  const hasIos = DATA.screens.some(s => isIosScreen(s));
  const tSeg = document.getElementById("galTargetSeg");
  if (tSeg) tSeg.style.display = (hasWeb && hasIos) ? "inline-flex" : "none";

  const scroll = document.getElementById("galScroll");
  scroll.innerHTML = "";
  const groups = new Map();
  DATA.screens.forEach((s, i) => {
    const rev = getReview(s.id);
    if (galFilter !== "all" && rev.status !== galFilter) return;
    if (galTargetFilter === "web" && isIosScreen(s)) return;
    if (galTargetFilter === "ios" && !isIosScreen(s)) return;
    if (q && !(s.title + " " + s.group + " " + s.path).toLowerCase().includes(q)) return;
    if (!groups.has(s.group)) groups.set(s.group, []);
    groups.get(s.group).push({ s, i, rev });
  });

  if (!groups.size) {
    scroll.innerHTML = `<div class="empty" style="padding:48px 16px">No screens match this filter.</div>`;
    requestAnimationFrame(syncAllSegs);
    return;
  }

  for (const [grp, items] of groups.entries()) {
    const sec = document.createElement("div");
    sec.className = "gal-sec";
    sec.innerHTML = `<h2>${esc(grp)} <span class="mono" style="opacity:.6">${items.length}</span></h2>`;
    const grid = document.createElement("div");

    const orientations = items.map(({ s }) => classifyCardOrientation(s));
    const allPortrait = orientations.every(o => o === "portrait");
    const allLandscape = orientations.every(o => o === "landscape");
    grid.className = "gal-grid" + (allPortrait ? " portrait-grid" : (!allLandscape ? " mixed-grid" : ""));

    for (const { s, i, rev } of items) {
      const openCnt = getPins(s.id).filter(p => !p.resolved).length;
      const iosScreen = isIosScreen(s);
      const orient = classifyCardOrientation(s);
      const card = document.createElement("div");
      card.className = `g-card ${iosScreen ? "is-ios" : "is-web"} is-${orient}`;
      card.onclick = (ev) => {
        if (ev.target.closest?.(".g-status-btn,.g-pin-jump")) return;
        const r = card.getBoundingClientRect();
        setMode("sequence", { x: r.left + r.width / 2, y: r.top + r.height / 2 });
        selectScreen(i);
      };

      let preview = "";
      let liveClass = "";
      if (iosScreen) {
        if (s.has_thumbnail) {
          preview = `<img loading="lazy" data-screen-id="${esc(s.id)}" src="/api/thumb/${encodeURIComponent(s.id)}?v=${iosThumbVer}" alt="${esc(s.title)}">`;
        } else {
          preview = `<div class="ios-gal-placeholder">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="6" y="2" width="12" height="20" rx="2"/><line x1="12" y1="18" x2="12.01" y2="18"/></svg>
            <div>iOS · ${esc(s.path)}</div>
            <div style="font-size:10px;opacity:.65">Use Shot in iOS palette</div>
          </div>`;
        }
      } else if (galThumbMode === "live") {
        liveClass = " live-mode";
        preview = `<iframe loading="lazy" src="${esc(s.live_url)}"></iframe>`;
      } else if (s.has_thumbnail) {
        preview = `<img loading="lazy" data-screen-id="${esc(s.id)}" src="/api/thumb/${encodeURIComponent(s.id)}" alt="${esc(s.title)}">`;
      } else {
        preview = `<div style="font-family:var(--mono);font-size:11px;color:var(--ink-3)">${esc(s.path)}</div>`;
      }

      const stLabel = rev.status === "approved" ? "Approved" : rev.status === "flagged" ? "Flagged" : "Pending";
      const idxStr = String(i + 1).padStart(2, "0");
      card.innerHTML = `
        <div class="g-prev${liveClass}">${preview}</div>
        <div class="g-meta">
          <div style="min-width:0">
            <div class="g-t"><span class="g-idx">${idxStr}</span>${esc(s.title)}</div>
            <div class="g-p">${esc(s.target)} · ${esc(s.path)}</div>
          </div>
          <div style="display:flex;align-items:center;gap:4px;flex-shrink:0">
            ${openCnt ? `<button class="sm ghost g-pin-jump" title="Open pins" style="height:20px;padding:0 5px"><span class="pin-cnt">${openCnt}</span></button>` : ""}
            <button class="g-status-btn" title="Change status"><span class="st-dot ${rev.status}"></span><span>${stLabel}</span></button>
          </div>
        </div>`;

      const img = card.querySelector("img[data-screen-id]");
      if (img) {
        img.addEventListener("load", () => {
          if (img.naturalWidth > 0 && img.naturalHeight > 0) {
            const ratio = img.naturalWidth / img.naturalHeight;
            const prevOrient = classifyCardOrientation(s);
            screenRatios.set(s.id, ratio);
            const nextOrient = ratio < 0.9 ? "portrait" : "landscape";
            if (nextOrient !== prevOrient) {
              card.classList.remove("is-portrait", "is-landscape");
              card.classList.add("is-" + nextOrient);
              // Re-evaluate section grid class if orientation changed (e.g. landscape iOS game)
              const cards = Array.from(grid.children);
              const allP = cards.every(c => c.classList.contains("is-portrait"));
              const allL = cards.every(c => c.classList.contains("is-landscape"));
              grid.className = "gal-grid" + (allP ? " portrait-grid" : (!allL ? " mixed-grid" : ""));
            }
          }
        });
      }

      const stBtn = card.querySelector(".g-status-btn");
      if (stBtn) {
        stBtn.onclick = (ev) => {
          ev.stopPropagation();
          toggleStatusMenu(stBtn, s.id);
        };
      }
      const pinBtn = card.querySelector(".g-pin-jump");
      if (pinBtn) {
        pinBtn.onclick = (ev) => {
          ev.stopPropagation();
          setMode("sequence");
          selectScreen(i);
          openTray("test");
        };
      }
      grid.appendChild(card);
    }
    sec.appendChild(grid);
    scroll.appendChild(sec);
  }
  requestAnimationFrame(syncAllSegs);
}

/* ================= COMMAND PALETTE (⌘K — SCREENS + ACTIONS, 0ms FOCUS & O(1) STEPPING) ================= */
function buildCmdActions() {
  const actions = [
    { kind: "action", label: mode === "sequence" ? "Switch to Gallery view" : "Switch to Sequence view", shortcut: "G", run: () => setMode(mode === "sequence" ? "gallery" : "sequence") },
    { kind: "action", label: pickActive ? "Exit Grab mode" : "Grab component & drop pin", shortcut: "P", run: () => { setMode("sequence"); togglePick(); } },
    { kind: "action", label: "Approve screen & advance", shortcut: "", run: () => { setMode("sequence"); approveAndNext(); } },
    { kind: "action", label: trayOpen ? "Close Inspector Tray" : "Open Review Pins Tray", shortcut: "I", run: () => toggleTrayTab("test") },
    { kind: "action", label: "Open Agent / MCP Setup", shortcut: "", run: () => openTray("agent") },
    { kind: "action", label: "Open Runtime Issues & Network", shortcut: "", run: () => openTray("errors") },
    { kind: "action", label: "Copy MCP endpoint URL", shortcut: "", run: () => copyMcpUrl() },
    { kind: "action", label: "Copy open pins prompt", shortcut: "", run: () => sendOpenPinsToAgent() },
    { kind: "action", label: "Add screen / current route", shortcut: "", run: () => openAddScreen() },
    { kind: "action", label: "Reload live preview", shortcut: "R", run: () => reloadFrame() },
    { kind: "action", label: "Toggle Focus Mode (hide chrome)", shortcut: "F", run: () => toggleFocusMode() },
  ];
  if (isIosScreen()) {
    actions.push(
      { kind: "action", label: "iOS: Open Device Palette", shortcut: "⌥V", run: () => toggleIosPalette(true) },
      { kind: "action", label: `iOS: Switch to ${iosAppearance === "dark" ? "Light" : "Dark"} mode`, shortcut: "", run: () => setIosAppearance(iosAppearance === "dark" ? "light" : "dark") },
      { kind: "action", label: "iOS: Capture Gallery screenshot", shortcut: "", run: () => captureIosThumbnail() },
      { kind: "action", label: "iOS: Refresh Accessibility tree", shortcut: "", run: () => fetchIosTree(true) },
      { kind: "action", label: "iOS: Press Home button", shortcut: "", run: () => sendIosButton("home") }
    );
  } else {
    actions.push(
      { kind: "action", label: "Cycle Web Viewport (Desktop / 820 / 390)", shortcut: "⌥V", run: () => cycleViewport() },
      { kind: "action", label: "Stage Mat: Dark / Mid / Light", shortcut: "", run: () => setStageMat(stageMat === "dark" ? "mid" : (stageMat === "mid" ? "light" : "dark")) },
      { kind: "action", label: "Open live app in new tab", shortcut: "", run: () => openExternal() }
    );
  }
  return actions;
}

function openCmd() {
  prevFocusEl = document.activeElement;
  closeScreenMenu();
  closeVpPopover();
  closeStatusMenu();
  const bg = document.getElementById("cmdBg");
  const inp = document.getElementById("cmdInput");
  bg.classList.add("open");
  inp.value = "";
  cmdSel = 0;
  renderCmd();
  inp.focus({ preventScroll: true });
}
function closeCmd(restore = true) {
  document.getElementById("cmdBg").classList.remove("open");
  if (restore) restoreFocus();
}
function renderCmd() {
  const q = document.getElementById("cmdInput").value.trim().toLowerCase();
  const screens = (DATA?.screens || [])
    .map((s, i) => ({ kind: "screen", s, i }))
    .filter(({ s }) => !q || (s.title + " " + s.group + " " + s.path).toLowerCase().includes(q));
  const actions = buildCmdActions()
    .filter(a => !q || a.label.toLowerCase().includes(q));

  cmdItems = [...screens, ...actions];
  if (cmdSel >= cmdItems.length) cmdSel = 0;

  const list = document.getElementById("cmdList");
  if (!cmdItems.length) {
    list.innerHTML = `<div class="empty">No matching screens or commands</div>`;
    return;
  }

  let html = "";
  let idx = 0;
  if (screens.length) {
    html += `<div class="cmd-sec-h">Screens (${screens.length})</div>`;
    for (const item of screens) {
      const rev = getReview(item.s.id);
      const openPins = getPins(item.s.id).filter(p => !p.resolved).length;
      html += `<button class="cmd-item ${idx === cmdSel ? "sel" : ""}" data-cmd-idx="${idx}">
        <span style="display:inline-flex;align-items:center;gap:8px;min-width:0">
          <span class="st-dot ${rev.status}"></span>
          <span style="font-size:12.5px;overflow:hidden;text-overflow:ellipsis">${esc(item.s.title)}</span>
        </span>
        <span style="display:inline-flex;align-items:center;gap:6px;flex-shrink:0">
          ${openPins ? `<span class="pin-cnt">${openPins}</span>` : ""}
          <span class="mono" style="font-size:10.5px;color:var(--ink-3)">${esc(item.s.group)}</span>
        </span>
      </button>`;
      idx++;
    }
  }
  if (actions.length) {
    html += `<div class="cmd-sec-h">Actions</div>`;
    for (const item of actions) {
      html += `<button class="cmd-item ${idx === cmdSel ? "sel" : ""}" data-cmd-idx="${idx}">
        <span style="font-size:12.5px">${esc(item.label)}</span>
        ${item.shortcut ? `<kbd>${esc(item.shortcut)}</kbd>` : ""}
      </button>`;
      idx++;
    }
  }
  list.innerHTML = html;
}

document.getElementById("cmdList").addEventListener("click", (ev) => {
  const btn = ev.target.closest?.("[data-cmd-idx]");
  if (!btn) return;
  executeCmd(Number(btn.dataset.cmdIdx));
});
document.getElementById("cmdList").addEventListener("pointermove", (ev) => {
  if (Math.hypot(ev.clientX - lastCmdMouse.x, ev.clientY - lastCmdMouse.y) < 3) return;
  lastCmdMouse = { x: ev.clientX, y: ev.clientY };
  const btn = ev.target.closest?.("[data-cmd-idx]");
  if (!btn) return;
  setCmdSelection(Number(btn.dataset.cmdIdx), false);
});

function setCmdSelection(nextIdx, scroll = true) {
  if (!cmdItems.length) return;
  const bounded = (nextIdx + cmdItems.length) % cmdItems.length;
  if (bounded === cmdSel) return;
  const list = document.getElementById("cmdList");
  list.querySelector(`[data-cmd-idx="${cmdSel}"]`)?.classList.remove("sel");
  cmdSel = bounded;
  const nextEl = list.querySelector(`[data-cmd-idx="${cmdSel}"]`);
  if (nextEl) {
    nextEl.classList.add("sel");
    if (scroll) nextEl.scrollIntoView({ block: "nearest" });
  }
}

function executeCmd(idx) {
  const item = cmdItems[idx];
  if (!item) return;
  closeCmd(false);
  if (item.kind === "screen") {
    setMode("sequence");
    selectScreen(item.i);
  } else if (typeof item.run === "function") {
    item.run();
  }
}

function cmdKey(ev) {
  if (ev.key === "Escape") { ev.preventDefault(); ev.stopPropagation(); closeCmd(true); }
  else if (ev.key === "ArrowDown") { ev.preventDefault(); setCmdSelection(cmdSel + 1, true); }
  else if (ev.key === "ArrowUp") { ev.preventDefault(); setCmdSelection(cmdSel - 1, true); }
  else if (ev.key === "Enter" && cmdItems[cmdSel]) { ev.preventDefault(); executeCmd(cmdSel); }
}

/* ================= SPA AUTO-FOLLOW URL MATCHER ================= */
function matchScreenForUrl(rawUrl, frameOrigin) {
  if (!DATA?.screens?.length || !rawUrl) return -1;
  let u;
  try { u = new URL(rawUrl, "http://127.0.0.1"); } catch (_) { return -1; }
  const curPath = u.pathname.replace(/\/+$/, "") || "/";
  const curParams = u.searchParams;
  const hasIncomingQuery = u.search.length > 0;
  const curTarget = curScreen()?.target;
  const originTargets = new Set((DATA.targets || []).filter(t => frameOrigin && t.proxy_url === frameOrigin).map(t => t.name));

  const targetMatches = (sc) => {
    if (originTargets.size ? originTargets.has(sc.target) : sc.target === curTarget) return true;
    const a = (DATA.targets || []).find(t => t.name === sc.target);
    const b = (DATA.targets || []).find(t => t.name === curTarget);
    return !!(a && b && a.upstream_url === b.upstream_url);
  };

  if (!hasIncomingQuery) {
    const samePathIndices = [];
    DATA.screens.forEach((sc, idx) => {
      if (!targetMatches(sc)) return;
      let su;
      try { su = new URL(sc.path, "http://127.0.0.1"); } catch (_) { return; }
      const scPath = su.pathname.replace(/\/+$/, "") || "/";
      if (scPath === curPath) samePathIndices.push(idx);
    });
    if (samePathIndices.includes(currentIdx)) return currentIdx;
    if (samePathIndices.length === 1) return samePathIndices[0];
    if (samePathIndices.length > 1) return -1;
  }

  let bestIdx = -1, bestScore = 0;
  DATA.screens.forEach((sc, idx) => {
    if (!targetMatches(sc)) return;
    let su;
    try { su = new URL(sc.path, "http://127.0.0.1"); } catch (_) { return; }
    const scPath = su.pathname.replace(/\/+$/, "") || "/";
    const scParams = su.searchParams;
    let score = 0;
    if (curPath === scPath) {
      const scKeys = Array.from(new Set(Array.from(scParams.keys())));
      const curKeys = Array.from(new Set(Array.from(curParams.keys())));
      let allMatch = scKeys.length === curKeys.length;
      if (allMatch) {
        for (const k of scKeys) {
          if (!curParams.has(k)) { allMatch = false; break; }
          const sv = scParams.get(k), cv = curParams.get(k);
          if (sv === cv || (/^\d+$/.test(sv || "") && /^\d+$/.test(cv || ""))) continue;
          allMatch = false; break;
        }
      }
      if (allMatch) score = sc.path === rawUrl ? 100 : 90;
      else if (scKeys.length > 0 && scKeys.every(k => curParams.has(k) && (scParams.get(k) === curParams.get(k) || (/^\d+$/.test(scParams.get(k) || "") && /^\d+$/.test(curParams.get(k) || ""))))) {
        score = 70 + scKeys.length;
      }
    } else if (scPath !== "/" && curPath.startsWith(scPath + "/")) {
      score = 50 + scPath.length;
    }
    if (score > bestScore) { bestScore = score; bestIdx = idx; }
  });
  return bestIdx;
}

function syncSelectionWithoutReload(idx, liveUrl) {
  currentIdx = idx;
  pickedEl = null;
  const s = curScreen();
  if (!s) return;
  document.getElementById("stageUrl").textContent = liveUrl || s.live_url;
  renderAll();
}

/* ================= CROSS-ORIGIN BRIDGE MESSAGES ================= */
window.addEventListener("message", (ev) => {
  const frame = document.getElementById("liveFrame");
  const expectedOrigin = getExpectedProxyOrigin();
  if (!frame || ev.source !== frame.contentWindow || !expectedOrigin || ev.origin !== expectedOrigin) return;
  const m = ev.data;
  if (!m || typeof m !== "object" || typeof m.type !== "string") return;

  if (m.type === "sekans:ready") {
    document.getElementById("frameVeil")?.classList.remove("on");
    frame.classList.remove("loading");
    if (typeof m.url === "string") liveFramePath = m.url.slice(0, 512);
    postToFrame({ type: "sekans:bridge-config", dispatchActionLabel: getBridgeDispatchLabel() });
    syncFramePins();
    updateRouteChip();
  } else if (m.type === "sekans:url") {
    const cleanUrl = typeof m.url === "string" ? m.url.slice(0, 512) : "";
    const pathChanged = Boolean(liveFramePath) && cleanUrl !== liveFramePath;
    liveFramePath = cleanUrl;
    if (curScreen()) document.getElementById("stageUrl").textContent = cleanUrl;
    const matched = matchScreenForUrl(cleanUrl, ev.origin);
    if (matched >= 0 && matched !== currentIdx) {
      syncSelectionWithoutReload(matched, cleanUrl);
    } else if (pathChanged && pickedEl) {
      pickedEl = null;
      renderInspector();
    }
    updateRouteChip();
  } else if (m.type === "sekans:route-reset") {
    if (pickedEl) { pickedEl.breadcrumbs = []; pickedEl.failedRequests = []; }
    const s = curScreen();
    if (s) {
      runtimeErrors = runtimeErrors.filter(e => e.screen_id !== s.id);
      networkLog = networkLog.filter(n => n.screen_id !== s.id);
      breadcrumbs = breadcrumbs.filter(b => b.screen_id !== s.id);
      renderErrors();
      deleteServerTelemetry(s.id);
    }
  } else if (m.type === "sekans:shortcut") {
    if (m.key === "p") togglePick();
    else if (m.key === "cmd+k") openCmd();
    else if (m.key === "prev") step(-1);
    else if (m.key === "next") step(1);
  } else if (m.type === "sekans:select-pin") {
    if (typeof m.pinId !== "string") return;
    selectPinCardInInspector(m.pinId);
  } else if (m.type === "sekans:picked") {
    pickActive = false;
    document.getElementById("pickBtn").classList.remove("grab-on");
    document.getElementById("pickBanner").classList.remove("on");
    document.getElementById("seqView").classList.remove("grab-active");
    pickedEl = m;
    renderInspector();
  } else if (m.type === "sekans:inline-submit") {
    if (typeof m.note !== "string" || !m.note.trim()) return;
    (async () => {
      // Never auto-execute an outbound CLI command from an untrusted proxied iframe message;
      // save the pin and copy the structured prompt instead.
      const pin = await savePin(m.note, m);
      if (pin && m.action === "agent") {
        await copyFormattedPrompt({ pinIds: [pin.id], prompt: pin.note });
      }
    })();
  } else if (m.type === "sekans:copy-request") {
    if (typeof m.text === "string" && m.text.trim()) {
      copyText(sekansSafeSlice(sekansRedactText(m.text), 8000), "Grab context copied", "Copy Grab Context");
    }
  } else if (m.type === "sekans:pick-cancelled") {
    togglePick(false);
  } else if (m.type === "sekans:error") {
    const entry = {
      kind: typeof m.kind === "string" ? sekansSafeSlice(m.kind, 32) : "error",
      message: typeof m.message === "string" ? sekansSafeSlice(sekansRedactText(m.message), 600) : "Unknown error",
      source: typeof m.source === "string" ? sekansSafeSlice(sanitizeDisplayPath(m.source), 260) : null,
      screen_id: curScreen()?.id || null,
    };
    runtimeErrors.push(entry);
    if (runtimeErrors.length > 60) runtimeErrors.shift();
    renderErrors();
    fetch("/api/errors", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(entry) }).catch(() => {});
  } else if (m.type === "sekans:network") {
    const rawStatus = Number(m.status);
    const rawDur = Number(m.duration_ms);
    const entry = {
      kind: typeof m.kind === "string" ? sekansSafeSlice(m.kind, 16) : "fetch",
      method: typeof m.method === "string" ? sekansSafeSlice(m.method, 16) : "GET",
      url: typeof m.url === "string" ? sekansSafeSlice(sanitizeDisplayPath(m.url), 400) : "",
      status: Number.isFinite(rawStatus) && rawStatus >= 0 && rawStatus <= 999 ? Math.trunc(rawStatus) : 0,
      ok: Boolean(m.ok),
      duration_ms: Number.isFinite(rawDur) && rawDur >= 0 ? Math.min(600000, Math.round(rawDur)) : 0,
      error_body: typeof m.error_body === "string" && m.error_body ? sekansSafeSlice(sekansRedactText(m.error_body), 400) : null,
      page_url: typeof m.page_url === "string" ? sekansSafeSlice(sanitizeDisplayPath(m.page_url), 260) : null,
      screen_id: curScreen()?.id || null,
    };
    networkLog.push(entry);
    if (networkLog.length > 100) networkLog.shift();
    renderErrors();
    fetch("/api/network", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(entry) }).catch(() => {});
  } else if (m.type === "sekans:breadcrumb") {
    const entry = {
      kind: typeof m.kind === "string" ? sekansSafeSlice(m.kind, 32) : "action",
      label: typeof m.label === "string" ? sekansSafeSlice(sekansRedactText(m.label), 240) : "",
      url: typeof m.url === "string" ? sekansSafeSlice(sanitizeDisplayPath(m.url), 260) : null,
      screen_id: curScreen()?.id || null,
    };
    breadcrumbs.push(entry);
    if (breadcrumbs.length > 50) breadcrumbs.shift();
    if (telTab === "breadcrumbs") renderErrors();
    fetch("/api/breadcrumbs", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(entry) }).catch(() => {});
  }
});

/* ================= STRICT SINGLE-LAYER ESCAPE STACK & SHORTCUTS ================= */
function handleEscape() {
  if (document.getElementById("copyFallbackBg")?.classList.contains("open")) { closeCopyFallback(); return; }
  if (document.getElementById("addScreenBg")?.classList.contains("open")) { closeAddScreen(); return; }
  if (document.getElementById("cmdBg")?.classList.contains("open")) { closeCmd(true); return; }
  if (document.getElementById("iosInlinePopover")?.classList.contains("open")) { closeIosPopover(false); return; }
  if (iosTypingFocused) { document.getElementById("iosTypeInput")?.blur(); return; }
  if (document.getElementById("pinOverflowMenu")?.classList.contains("open")) { closePinOverflowMenu(); return; }
  if (document.getElementById("statusMenu")?.classList.contains("open")) { closeStatusMenu(); return; }
  if (document.getElementById("screenMenu")?.classList.contains("open")) { closeScreenMenu(); return; }
  if (document.getElementById("vpPopover")?.classList.contains("open")) { closeVpPopover(); return; }
  if (document.getElementById("iosPalette")?.classList.contains("open")) { closeIosPalette(); return; }
  if (pickActive) { togglePick(false); return; }
  if (trayOpen) { closeTray(); return; }
}

document.addEventListener("keydown", (ev) => {
  if ((ev.metaKey || ev.ctrlKey) && (ev.key.toLowerCase() === "k" || ev.code === "KeyK")) {
    ev.preventDefault();
    if (document.getElementById("cmdBg")?.classList.contains("open")) closeCmd(true);
    else openCmd();
    return;
  }
  if (ev.key === "Escape") {
    ev.preventDefault();
    handleEscape();
    return;
  }
  const activeEl = document.activeElement;
  const tag = activeEl?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || activeEl?.isContentEditable) return;

  if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "z" && lastUndoAction) {
    ev.preventDefault();
    const fn = lastUndoAction;
    lastUndoAction = null;
    fn();
    return;
  }
  if (ev.altKey && !ev.metaKey && !ev.ctrlKey && ev.key === "ArrowLeft") { ev.preventDefault(); step(-1); return; }
  if (ev.altKey && !ev.metaKey && !ev.ctrlKey && ev.key === "ArrowRight") { ev.preventDefault(); step(1); return; }
  if (ev.altKey && !ev.metaKey && !ev.ctrlKey && (ev.key.toLowerCase() === "v" || ev.code === "KeyV")) { ev.preventDefault(); cycleViewport(); return; }
  if (ev.metaKey || ev.ctrlKey || ev.altKey) return;

  if (ev.key === "[") { ev.preventDefault(); step(-1); }
  else if (ev.key === "]") { ev.preventDefault(); step(1); }
  else if (ev.key === "p" || ev.key === "P" || ev.code === "KeyP") { ev.preventDefault(); togglePick(); }
  else if (ev.key === "g" || ev.key === "G") { ev.preventDefault(); setMode(mode === "sequence" ? "gallery" : "sequence"); }
  else if (ev.key === "r" || ev.key === "R") { ev.preventDefault(); reloadFrame(); }
  else if (ev.key === "b" || ev.key === "B") { ev.preventDefault(); toggleScreenMenu(); }
  else if (ev.key === "i" || ev.key === "I") { ev.preventDefault(); toggleTrayTab(activeTrayTab); }
  else if (ev.key === "f" || ev.key === "F") { ev.preventDefault(); toggleFocusMode(); }
});

function esc(s) {
  return String(s ?? "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

init();
</script>
</body>
</html>
"##;
