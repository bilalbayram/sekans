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
      --bg: #09090b;
      --surface: #111113;
      --surface-2: #18181b;
      --surface-3: #222226;
      --border: rgba(255, 255, 255, 0.08);
      --border-strong: rgba(255, 255, 255, 0.16);
      --text: #fafafa;
      --text-2: #a1a1aa;
      --text-3: #71717a;
      --accent: #f43f5e;
      --accent-soft: rgba(244, 63, 94, 0.14);
      --blue: #3b82f6;
      --blue-soft: rgba(59, 130, 246, 0.14);
      --green: #10b981;
      --green-soft: rgba(16, 185, 129, 0.14);
      --amber: #f59e0b;
      --amber-soft: rgba(245, 158, 11, 0.14);
      --radius: 8px;
      --mono: ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, monospace;
      --sans: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", sans-serif;
    }

    * { box-sizing: border-box; }
    html, body {
      margin: 0;
      height: 100%;
      background: var(--bg);
      color: var(--text);
      font-family: var(--sans);
      font-size: 13px;
      line-height: 1.45;
      overflow: hidden;
      -webkit-font-smoothing: antialiased;
    }

    button, input, textarea, select { font: inherit; color: inherit; }
    button {
      cursor: pointer;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      border: 1px solid var(--border);
      background: var(--surface-2);
      color: var(--text);
      border-radius: 6px;
      height: 28px;
      padding: 0 9px;
      font-size: 12px;
      font-weight: 500;
      transition: background 120ms, border-color 120ms, color 120ms, opacity 120ms;
      white-space: nowrap;
    }
    button:hover:not(:disabled) { background: var(--surface-3); border-color: var(--border-strong); }
    button:disabled { opacity: 0.4; cursor: not-allowed; }
    button svg { width: 14px; height: 14px; flex-shrink: 0; stroke-width: 1.8; }

    button.icon-btn { width: 28px; padding: 0; background: transparent; border-color: transparent; color: var(--text-2); }
    button.icon-btn:hover:not(:disabled) { background: var(--surface-2); color: var(--text); border-color: var(--border); }
    button.icon-btn.on { background: var(--surface-3); color: var(--text); border-color: var(--border-strong); }

    button.primary-btn { background: #fafafa; border-color: #fafafa; color: #09090b; font-weight: 600; }
    button.primary-btn:hover:not(:disabled) { background: #e4e4e7; border-color: #e4e4e7; }

    button.approve-btn { background: var(--green-soft); border-color: rgba(16, 185, 129, 0.35); color: #6ee7b7; font-weight: 600; }
    button.approve-btn:hover:not(:disabled) { background: rgba(16, 185, 129, 0.22); border-color: rgba(16, 185, 129, 0.55); }

    button.grab-on { background: var(--accent); border-color: var(--accent); color: #fff; box-shadow: 0 0 0 3px var(--accent-soft); }
    button.sm { height: 24px; padding: 0 7px; font-size: 11px; border-radius: 5px; }
    button.ghost { background: transparent; border-color: transparent; color: var(--text-2); }
    button.ghost:hover:not(:disabled) { background: var(--surface-2); color: var(--text); }

    kbd {
      font-family: var(--mono);
      font-size: 10px;
      color: var(--text-3);
      background: rgba(255, 255, 255, 0.05);
      border: 1px solid var(--border);
      border-radius: 4px;
      padding: 1px 4px;
      line-height: 1.2;
    }

    .app { display: grid; grid-template-rows: 44px 1fr; height: 100vh; }

    /* ================= TOP CHROME (SINGLE 44px VERCEL/LINEAR BAR) ================= */
    .topbar {
      display: grid;
      grid-template-columns: 1fr auto 1fr;
      align-items: center;
      gap: 10px;
      padding: 0 10px;
      background: var(--surface);
      border-bottom: 1px solid var(--border);
    }
    .tb-left { display: flex; align-items: center; gap: 6px; min-width: 0; }
    .tb-center { display: flex; align-items: center; gap: 6px; }
    .tb-right { display: flex; align-items: center; justify-content: flex-end; gap: 6px; }

    .brand {
      display: inline-flex;
      align-items: center;
      gap: 7px;
      padding: 0 6px;
      font-weight: 700;
      font-size: 12px;
      letter-spacing: 0.06em;
      color: var(--text);
      user-select: none;
    }
    .brand-mark {
      width: 14px;
      height: 14px;
      border-radius: 3px;
      background: linear-gradient(135deg, #fafafa 0%, #a1a1aa 100%);
      display: grid;
      place-items: center;
    }
    .brand-mark::after {
      content: "";
      width: 5px;
      height: 5px;
      background: #09090b;
      transform: rotate(45deg);
    }
    .sep { color: var(--text-3); opacity: 0.5; user-select: none; }

    .screen-jump {
      display: inline-flex;
      align-items: center;
      gap: 7px;
      height: 28px;
      padding: 0 8px;
      border-radius: 6px;
      background: var(--bg);
      border: 1px solid var(--border);
      max-width: 300px;
      min-width: 0;
    }
    .screen-jump:hover { border-color: var(--border-strong); background: var(--surface-2); }
    .screen-jump-title { font-size: 12px; font-weight: 550; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .screen-jump-idx { font-family: var(--mono); font-size: 10.5px; color: var(--text-3); }

    .seg {
      display: inline-flex;
      align-items: center;
      background: var(--bg);
      border: 1px solid var(--border);
      border-radius: 7px;
      padding: 2px;
      gap: 1px;
    }
    .seg button {
      border: none;
      background: transparent;
      height: 22px;
      padding: 0 8px;
      border-radius: 5px;
      font-size: 11.5px;
      color: var(--text-2);
    }
    .seg button:hover { color: var(--text); background: transparent; }
    .seg button.active { background: var(--surface-3); color: var(--text); font-weight: 600; }
    .seg button.icon-seg { padding: 0 6px; }

    .mcp-dot {
      width: 7px;
      height: 7px;
      border-radius: 999px;
      background: var(--text-3);
      flex-shrink: 0;
    }
    .mcp-dot.live { background: var(--green); box-shadow: 0 0 8px rgba(16, 185, 129, 0.7); }
    .mcp-dot.waiting { background: var(--amber); }

    .mcp-pill {
      display: inline-flex;
      align-items: center;
      gap: 5px;
      height: 22px;
      padding: 0 7px;
      border-radius: 999px;
      font-size: 11px;
      color: var(--text-2);
      background: transparent;
      border: 1px solid var(--border);
    }
    .mcp-pill:hover { background: var(--surface-2); color: var(--text); border-color: var(--border-strong); }

    .onboard-box {
      display: flex;
      flex-direction: column;
      gap: 9px;
    }
    .onboard-lead {
      font-size: 11.5px;
      color: var(--text-2);
      line-height: 1.45;
    }
    .code-snip {
      position: relative;
      background: #09090b;
      border: 1px solid var(--border);
      border-radius: 7px;
      padding: 8px 10px;
      font-family: var(--mono);
      font-size: 10.5px;
      line-height: 1.5;
      color: #d4d4d8;
      white-space: pre-wrap;
      word-break: break-all;
      user-select: all;
    }
    .code-snip-bar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 6px;
      font-size: 10.5px;
      color: var(--text-3);
    }
    .status-pill {
      display: inline-flex;
      align-items: center;
      gap: 6px;
      font-size: 11px;
      color: var(--text-2);
    }

    /* ================= WORKSPACE ================= */
    .workspace {
      display: flex;
      height: 100%;
      overflow: hidden;
      min-height: 0;
    }
    .workspace.hidden { display: none; }

    /* Left Rail */
    .rail {
      width: 228px;
      flex-shrink: 0;
      background: var(--surface);
      border-right: 1px solid var(--border);
      display: flex;
      flex-direction: column;
      overflow: hidden;
      transition: width 160ms ease, opacity 140ms ease;
    }
    .rail.collapsed { width: 0; border-right-width: 0; opacity: 0; pointer-events: none; }
    .rail-top { padding: 8px; border-bottom: 1px solid var(--border); display: flex; flex-direction: column; gap: 6px; }
    .rail-prog { display: flex; align-items: center; justify-content: space-between; font-size: 11px; color: var(--text-2); padding: 0 2px; }
    .prog-track { height: 3px; background: var(--surface-3); border-radius: 999px; overflow: hidden; }
    .prog-fill { height: 100%; background: var(--green); width: 0%; transition: width 220ms ease; }
    .search-box {
      width: 100%;
      height: 28px;
      background: var(--bg);
      border: 1px solid var(--border);
      border-radius: 6px;
      padding: 0 8px;
      font-size: 12px;
      outline: none;
    }
    .search-box:focus { border-color: var(--border-strong); }
    .search-box::placeholder { color: var(--text-3); }

    .rail-list { flex: 1; overflow-y: auto; padding: 6px 6px 24px; }
    .grp-h {
      font-size: 10px;
      font-weight: 650;
      text-transform: uppercase;
      letter-spacing: 0.07em;
      color: var(--text-3);
      padding: 10px 8px 4px;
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
      color: var(--text-2);
      margin-bottom: 1px;
    }
    .s-row:hover { background: var(--surface-2); color: var(--text); border-color: transparent; }
    .s-row.current { background: var(--surface-3); color: var(--text); font-weight: 600; border-color: var(--border); }
    .st-dot { width: 6px; height: 6px; border-radius: 999px; background: #3f3f46; flex-shrink: 0; }
    .st-dot.approved { background: var(--green); }
    .st-dot.flagged { background: var(--amber); }
    .s-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; text-align: left; font-size: 12px; }
    .pin-cnt {
      font-family: var(--mono);
      font-size: 10px;
      padding: 0 5px;
      height: 16px;
      line-height: 16px;
      border-radius: 999px;
      background: var(--accent-soft);
      color: #fda4af;
    }

    /* Center Live Stage */
    .stage {
      flex: 1;
      min-width: 0;
      display: flex;
      flex-direction: column;
      background: #050507;
      position: relative;
      overflow: hidden;
    }
    .pick-strip {
      display: none;
      align-items: center;
      justify-content: space-between;
      padding: 6px 12px;
      background: rgba(244, 63, 94, 0.12);
      border-bottom: 1px solid rgba(244, 63, 94, 0.35);
      color: #ffe4e6;
      font-size: 12px;
    }
    .pick-strip.on { display: flex; }
    .frame-wrap {
      flex: 1;
      display: flex;
      justify-content: center;
      align-items: stretch;
      overflow: auto;
      background: radial-gradient(circle at 50% 0%, #141418 0%, #070709 70%);
    }
    .frame-wrap.framed { padding: 18px; }
    iframe#liveFrame {
      border: none;
      background: #fff;
      width: 100%;
      height: 100%;
      transition: width 180ms cubic-bezier(0.2, 0.8, 0.2, 1);
    }
    .frame-wrap.tablet iframe#liveFrame {
      width: 820px;
      border-radius: 10px;
      box-shadow: 0 24px 64px rgba(0, 0, 0, 0.7);
      border: 1px solid var(--border-strong);
    }
    .frame-wrap.mobile iframe#liveFrame {
      width: 390px;
      border-radius: 18px;
      box-shadow: 0 24px 64px rgba(0, 0, 0, 0.7);
      border: 1px solid var(--border-strong);
    }
    .stage-foot {
      height: 26px;
      padding: 0 10px;
      background: var(--surface);
      border-top: 1px solid var(--border);
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      font-size: 11px;
      color: var(--text-3);
    }
    .foot-url { font-family: var(--mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .foot-hints { display: flex; align-items: center; gap: 10px; flex-shrink: 0; }

    /* Right Inspector (Hairline sections, zero nested card clutter) */
    .inspector {
      width: 332px;
      flex-shrink: 0;
      background: var(--surface);
      border-left: 1px solid var(--border);
      display: flex;
      flex-direction: column;
      overflow: hidden;
      transition: width 160ms ease, opacity 140ms ease;
    }
    .inspector.collapsed { width: 0; border-left-width: 0; opacity: 0; pointer-events: none; }
    .ins-tabs {
      display: grid;
      grid-template-columns: repeat(3, 1fr);
      border-bottom: 1px solid var(--border);
      padding: 0 6px;
      gap: 2px;
    }
    .ins-tab {
      border: none;
      border-radius: 0;
      background: transparent;
      height: 36px;
      font-size: 12px;
      font-weight: 550;
      color: var(--text-2);
      border-bottom: 2px solid transparent;
    }
    .ins-tab:hover { color: var(--text); background: transparent; }
    .ins-tab.active { color: var(--text); border-bottom-color: var(--text); }

    .pane { flex: 1; overflow-y: auto; display: none; flex-direction: column; }
    .pane.active { display: flex; }

    .sec { padding: 12px 14px; border-bottom: 1px solid var(--border); display: flex; flex-direction: column; gap: 8px; }
    .sec-h {
      display: flex;
      align-items: center;
      justify-content: space-between;
      font-size: 11px;
      font-weight: 600;
      color: var(--text-2);
      letter-spacing: 0.02em;
    }
    .sec-sub { font-family: var(--mono); font-size: 10.5px; color: var(--text-3); }

    .files { display: flex; flex-wrap: wrap; gap: 4px; }
    .f-chip {
      font-family: var(--mono);
      font-size: 10.5px;
      color: var(--text-2);
      background: var(--surface-2);
      border: 1px solid var(--border);
      padding: 2px 6px;
      border-radius: 4px;
      max-width: 100%;
      overflow: hidden;
      text-overflow: ellipsis;
    }

    .chk-row { display: flex; align-items: flex-start; gap: 8px; font-size: 12px; color: var(--text-2); cursor: pointer; line-height: 1.4; }
    .chk-row input[type="checkbox"] {
      appearance: none;
      -webkit-appearance: none;
      width: 15px;
      height: 15px;
      min-width: 15px;
      margin-top: 1px;
      border-radius: 4px;
      border: 1px solid var(--border-strong);
      background: var(--bg);
      cursor: pointer;
      display: inline-grid;
      place-items: center;
      transition: background .12s, border-color .12s;
    }
    .chk-row input[type="checkbox"]:hover { border-color: var(--text-3); }
    .chk-row input[type="checkbox"]:checked {
      background: var(--green);
      border-color: var(--green);
      background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12' fill='none' stroke='%2309090b' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpolyline points='2.5 6.5 5 9 9.5 3.5'/%3E%3C/svg%3E");
      background-size: 11px 11px;
      background-repeat: no-repeat;
      background-position: center;
    }
    .chk-row.done span { text-decoration: line-through; color: var(--text-3); }

    .composer {
      margin-top: auto;
      padding: 12px 14px;
      border-top: 1px solid var(--border);
      background: var(--surface);
      display: flex;
      flex-direction: column;
      gap: 8px;
    }
    textarea.box {
      width: 100%;
      min-height: 68px;
      resize: vertical;
      background: var(--bg);
      border: 1px solid var(--border);
      border-radius: 7px;
      padding: 8px 10px;
      font-size: 12.5px;
      line-height: 1.45;
      outline: none;
    }
    textarea.box:focus { border-color: var(--border-strong); }
    textarea.box::placeholder { color: var(--text-3); }

    .sel-tag {
      font-family: var(--mono);
      font-size: 10.5px;
      color: #fda4af;
      background: var(--accent-soft);
      border: 1px solid rgba(244, 63, 94, 0.28);
      padding: 6px 8px;
      border-radius: 6px;
      overflow-wrap: anywhere;
    }

    .pin-item {
      padding: 10px 11px;
      border-radius: 7px;
      background: var(--bg);
      border: 1px solid var(--border);
      display: flex;
      flex-direction: column;
      gap: 6px;
      transition: border-color 140ms, background 140ms;
      cursor: pointer;
    }
    .pin-item:hover { border-color: var(--border-strong); }
    .pin-item.flash { border-color: var(--accent); box-shadow: 0 0 0 2px var(--accent-soft); }
    .pin-item.resolved { opacity: 0.45; }
    .pin-head { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
    .pin-idx {
      display: inline-grid;
      place-items: center;
      width: 18px;
      height: 18px;
      border-radius: 999px;
      background: var(--accent);
      color: #fff;
      font-size: 10px;
      font-weight: 700;
    }
    .pin-comp { font-family: var(--mono); font-size: 10.5px; color: #93c5fd; overflow-wrap: anywhere; }
    .pin-props { font-family: var(--mono); font-size: 10px; color: var(--text-2); overflow-wrap: anywhere; }
    .pin-txt { font-size: 12.5px; color: var(--text); white-space: pre-wrap; line-height: 1.45; }
    .pin-sel { font-family: var(--mono); font-size: 10px; color: var(--text-3); overflow-wrap: anywhere; }
    .pin-foot { display: flex; align-items: center; flex-wrap: wrap; gap: 5px; padding-top: 2px; }

    .badge {
      display: inline-flex;
      align-items: center;
      gap: 4px;
      font-size: 10.5px;
      font-weight: 600;
      padding: 2px 7px;
      border-radius: 999px;
      border: 1px solid var(--border);
      color: var(--text-2);
    }
    .badge.ok { color: #6ee7b7; border-color: rgba(16, 185, 129, 0.35); background: var(--green-soft); }
    .badge.warn { color: #fcd34d; border-color: rgba(245, 158, 11, 0.35); background: var(--amber-soft); }
    .badge.err { color: #fda4af; border-color: rgba(244, 63, 94, 0.35); background: var(--accent-soft); }
    .issue-a { font-family: var(--mono); font-size: 10.5px; color: #93c5fd; text-decoration: none; }
    .issue-a:hover { text-decoration: underline; }

    .err-card {
      padding: 8px 10px;
      border-radius: 6px;
      background: rgba(244, 63, 94, 0.08);
      border: 1px solid rgba(244, 63, 94, 0.25);
      font-family: var(--mono);
      font-size: 11px;
      color: #fecdd3;
      overflow-wrap: anywhere;
    }
    .net-card {
      padding: 7px 9px;
      border-radius: 6px;
      background: var(--bg);
      border: 1px solid var(--border);
      font-family: var(--mono);
      font-size: 10.5px;
      color: var(--text-2);
      display: flex;
      flex-direction: column;
      gap: 3px;
      overflow-wrap: anywhere;
    }
    .net-card.fail { border-color: rgba(244, 63, 94, 0.35); background: rgba(244, 63, 94, 0.06); }
    .net-top { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
    .crumb-row {
      padding: 5px 8px;
      border-radius: 5px;
      background: var(--bg);
      border: 1px solid var(--border);
      font-family: var(--mono);
      font-size: 10.5px;
      color: var(--text-2);
      overflow-wrap: anywhere;
    }
    .err-k { font-weight: 700; color: #fb7185; margin-right: 6px; text-transform: uppercase; }
    .empty { color: var(--text-3); font-size: 12px; text-align: center; padding: 18px 10px; }

    /* ================= GALLERY OVERVIEW ================= */
    .gallery { display: none; flex-direction: column; height: 100%; overflow: hidden; background: var(--bg); }
    .gallery.active { display: flex; }
    .gal-bar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      padding: 10px 18px;
      background: var(--surface);
      border-bottom: 1px solid var(--border);
      flex-wrap: wrap;
    }
    .gal-stats { display: flex; align-items: center; gap: 14px; font-size: 12px; color: var(--text-2); }
    .gal-stats strong { color: var(--text); font-family: var(--mono); }
    .gal-scroll { flex: 1; overflow-y: auto; padding: 18px 22px 48px; }
    .gal-sec { margin-bottom: 26px; }
    .gal-sec h2 {
      font-size: 11px;
      font-weight: 700;
      text-transform: uppercase;
      letter-spacing: 0.08em;
      color: var(--text-3);
      margin: 0 0 10px;
      display: flex;
      align-items: center;
      gap: 6px;
    }
    .gal-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 12px; }
    .g-card {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 9px;
      overflow: hidden;
      cursor: pointer;
      transition: transform 120ms, border-color 120ms;
      display: flex;
      flex-direction: column;
    }
    .g-card:hover { transform: translateY(-2px); border-color: var(--border-strong); }
    .g-prev {
      aspect-ratio: 16 / 10;
      background: #050507;
      position: relative;
      overflow: hidden;
      border-bottom: 1px solid var(--border);
      display: grid;
      place-items: center;
    }
    .g-prev img { width: 100%; height: 100%; object-fit: cover; object-position: top left; }
    .g-prev iframe {
      width: 1280px;
      height: 800px;
      transform: scale(0.23);
      transform-origin: top left;
      border: none;
      pointer-events: none;
      position: absolute;
      top: 0;
      left: 0;
      background: #fff;
    }
    .g-meta { padding: 9px 11px; display: flex; align-items: center; justify-content: space-between; gap: 8px; }
    .g-t { font-size: 12.5px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .g-p { font-family: var(--mono); font-size: 10px; color: var(--text-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

    /* ================= COMMAND PALETTE (⌘K) ================= */
    .cmd-bg {
      position: fixed;
      inset: 0;
      background: rgba(0, 0, 0, 0.65);
      backdrop-filter: blur(4px);
      z-index: 900;
      display: none;
      align-items: flex-start;
      justify-content: center;
      padding-top: 12vh;
    }
    .cmd-bg.open { display: flex; }
    .cmd-box {
      width: min(520px, 92vw);
      background: var(--surface);
      border: 1px solid var(--border-strong);
      border-radius: 11px;
      box-shadow: 0 24px 72px rgba(0, 0, 0, 0.7);
      overflow: hidden;
      display: flex;
      flex-direction: column;
    }
    .cmd-in {
      width: 100%;
      height: 44px;
      background: transparent;
      border: none;
      border-bottom: 1px solid var(--border);
      padding: 0 14px;
      font-size: 13.5px;
      outline: none;
    }
    .cmd-list { max-height: 340px; overflow-y: auto; padding: 6px; }
    .cmd-item {
      width: 100%;
      height: 34px;
      padding: 0 10px;
      border: none;
      background: transparent;
      border-radius: 6px;
      justify-content: space-between;
      color: var(--text-2);
    }
    .cmd-item.sel, .cmd-item:hover { background: var(--surface-3); color: var(--text); }

    /* ================= TOASTS ================= */
    .toasts {
      position: fixed;
      bottom: 36px;
      left: 50%;
      transform: translateX(-50%);
      z-index: 950;
      display: flex;
      flex-direction: column;
      gap: 6px;
      pointer-events: none;
    }
    .toast {
      background: var(--surface-2);
      color: var(--text);
      border: 1px solid var(--border-strong);
      border-radius: 8px;
      padding: 7px 12px;
      font-size: 12px;
      font-weight: 500;
      box-shadow: 0 12px 32px rgba(0, 0, 0, 0.55);
      display: inline-flex;
      align-items: center;
      gap: 8px;
    }
    .toast.ok { border-color: rgba(16, 185, 129, 0.45); }
    .toast.err { border-color: rgba(244, 63, 94, 0.5); color: #fecdd3; }

    /* ================= NATIVE iOS STAGE & TOOLBAR ================= */
    .ios-toolbar {
      display: none;
      align-items: center;
      gap: 5px;
    }
    .ios-toolbar.on { display: inline-flex; }
    .ios-sel {
      height: 26px;
      background: var(--bg);
      border: 1px solid var(--border);
      border-radius: 6px;
      padding: 0 7px;
      font-size: 11.5px;
      color: var(--text);
      outline: none;
      max-width: 175px;
    }
    .ios-sel:hover, .ios-sel:focus { border-color: var(--border-strong); }
    .kit-pill {
      display: inline-flex;
      align-items: center;
      gap: 5px;
      height: 24px;
      padding: 0 8px;
      border-radius: 999px;
      font-size: 10.5px;
      font-weight: 600;
      border: 1px solid var(--border);
      background: var(--bg);
      color: var(--text-3);
      user-select: none;
    }
    .kit-pill.connected {
      color: #6ee7b7;
      border-color: rgba(16, 185, 129, 0.35);
      background: var(--green-soft);
    }
    .kit-pill .dot {
      width: 6px;
      height: 6px;
      border-radius: 999px;
      background: var(--text-3);
    }
    .kit-pill.connected .dot {
      background: var(--green);
      box-shadow: 0 0 8px rgba(16, 185, 129, 0.7);
    }

    .ios-stage {
      display: none;
      flex: 1;
      align-items: center;
      justify-content: center;
      padding: 18px;
      position: relative;
      overflow: hidden;
      min-height: 0;
    }
    .ios-stage.on { display: flex; }
    .ios-bezel {
      position: relative;
      padding: 10px;
      border-radius: 44px;
      background: linear-gradient(160deg, #27272a 0%, #141417 50%, #1f1f23 100%);
      border: 1px solid rgba(255, 255, 255, 0.14);
      box-shadow:
        0 28px 80px rgba(0, 0, 0, 0.78),
        inset 0 1px 0 rgba(255, 255, 255, 0.12);
      display: flex;
      align-items: center;
      justify-content: center;
      max-height: calc(100vh - 116px);
      max-width: 100%;
    }
    .ios-screen-wrap {
      position: relative;
      border-radius: 34px;
      overflow: hidden;
      background: #000;
      display: flex;
      align-items: center;
      justify-content: center;
      height: calc(100vh - 136px);
      max-height: calc(100vh - 136px);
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
    #iosOverlay {
      position: absolute;
      left: 0;
      top: 0;
      width: 100%;
      height: 100%;
      cursor: pointer;
      touch-action: none;
    }
    #iosOverlay.grab-mode { cursor: crosshair; }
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
      background: rgba(9, 9, 11, 0.88);
      color: var(--text-2);
      z-index: 4;
    }
    .ios-status-overlay.on { display: flex; }
    .ios-status-overlay strong { color: var(--text); font-size: 13px; }
    .ios-status-overlay code {
      font-family: var(--mono);
      font-size: 11px;
      color: #93c5fd;
      background: var(--surface-2);
      padding: 2px 6px;
      border-radius: 4px;
    }

    .ios-tooltip {
      position: fixed;
      pointer-events: none;
      z-index: 860;
      display: none;
      max-width: 420px;
      background: #0f172a;
      color: #f8fafc;
      border: 1px solid #334155;
      border-radius: 6px;
      padding: 5px 8px;
      font-family: var(--mono);
      font-size: 11px;
      line-height: 1.35;
      box-shadow: 0 10px 28px rgba(0, 0, 0, 0.55);
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .ios-popover {
      position: fixed;
      z-index: 880;
      display: none;
      width: 348px;
      background: var(--surface);
      color: var(--text);
      border: 1px solid var(--border-strong);
      border-radius: 10px;
      padding: 10px;
      box-shadow: 0 22px 60px rgba(0, 0, 0, 0.72);
      flex-direction: column;
      gap: 7px;
    }
    .ios-popover.open { display: flex; }
    .ios-ripple {
      position: absolute;
      width: 28px;
      height: 28px;
      border-radius: 999px;
      border: 2px solid rgba(250, 250, 250, 0.9);
      background: rgba(250, 250, 250, 0.24);
      pointer-events: none;
      transform: translate(-50%, -50%) scale(0.4);
      opacity: 1;
      transition: transform 280ms ease-out, opacity 280ms ease-out;
      z-index: 5;
    }
    .ios-foot-controls {
      display: none;
      align-items: center;
      gap: 5px;
      flex: 1;
      min-width: 0;
    }
    .ios-foot-controls.on { display: flex; }
    .ios-type-in {
      height: 20px;
      width: 190px;
      max-width: 38%;
      background: var(--bg);
      border: 1px solid var(--border);
      border-radius: 5px;
      padding: 0 7px;
      font-size: 11px;
      color: var(--text);
      outline: none;
    }
    .ios-type-in:focus { border-color: var(--border-strong); }
    .ios-gal-placeholder {
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 6px;
      color: var(--text-3);
      font-family: var(--mono);
      font-size: 11px;
      padding: 12px;
      text-align: center;
    }
  </style>
</head>
<body>
<div class="app">
  <!-- UNIFIED 44px TOPBAR -->
  <header class="topbar">
    <div class="tb-left">
      <button class="icon-btn on" id="btnRail" onclick="toggleRail()" title="Toggle left sidebar (B)">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><rect x="3" y="3" width="18" height="18" rx="2"/><line x1="9" y1="3" x2="9" y2="21"/></svg>
      </button>
      <div class="brand"><span class="brand-mark"></span>SEKANS</div>
      <span class="sep">/</span>
      <button class="screen-jump" onclick="openCmd()" title="Switch screen (⌘K)">
        <span class="st-dot" id="topDot"></span>
        <span class="screen-jump-title" id="topTitle">Loading…</span>
        <span class="screen-jump-idx" id="topIdx">0/0</span>
        <kbd>⌘K</kbd>
      </button>
      <button class="icon-btn" onclick="step(-1)" title="Previous ([)">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><polyline points="15 18 9 12 15 6"/></svg>
      </button>
      <button class="icon-btn" onclick="step(1)" title="Next (])">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><polyline points="9 18 15 12 9 6"/></svg>
      </button>
    </div>

    <div class="tb-center">
      <div class="seg">
        <button id="modeSeq" class="active" onclick="setMode('sequence')">Sequence</button>
        <button id="modeGal" onclick="setMode('gallery')">Gallery</button>
      </div>
      <div class="seg" id="vpSeg">
        <button id="vpDesktop" class="icon-seg active" onclick="setViewport('desktop')" title="Desktop">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><rect x="2" y="3" width="20" height="14" rx="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/></svg>
        </button>
        <button id="vpTablet" class="icon-seg" onclick="setViewport('tablet')" title="Tablet (820px)">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><rect x="4" y="2" width="16" height="20" rx="2"/><line x1="12" y1="18" x2="12.01" y2="18"/></svg>
        </button>
        <button id="vpMobile" class="icon-seg" onclick="setViewport('mobile')" title="Mobile (390px)">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><rect x="6" y="2" width="12" height="20" rx="2"/><line x1="12" y1="18" x2="12.01" y2="18"/></svg>
        </button>
      </div>
      <div class="ios-toolbar" id="iosToolbar">
        <select class="ios-sel" id="iosDeviceSel" onchange="switchIosDevice(this.value)" title="Select iOS Simulator / Device">
          <option value="">Scanning simulators…</option>
        </select>
        <button class="sm" id="iosAppearanceBtn" onclick="toggleIosAppearance()" title="Toggle Light / Dark appearance">Theme</button>
        <select class="ios-sel" id="iosTextSizeSel" onchange="setIosTextSize(this.value)" title="Dynamic Type text size" style="width:94px">
          <option value="large">Type: L</option>
          <option value="extra-large">Type: XL</option>
          <option value="extra-extra-large">Type: XXL</option>
          <option value="extra-extra-extra-large">Type: XXXL</option>
          <option value="accessibility-extra-large">AX-XL</option>
        </select>
        <button class="sm" id="iosStatusBarBtn" onclick="toggleIosStatusBar()" title="Clean status bar (9:41)">9:41</button>
        <button class="sm" onclick="captureIosThumbnail()" title="Capture screenshot for gallery">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/><circle cx="12" cy="13" r="4"/></svg>
          <span>Shot</span>
        </button>
        <span class="kit-pill" id="iosKitPill" title="SekansKit Swift 6 live bridge status"><span class="dot"></span><span id="iosKitLabel">Zero-SDK</span></span>
      </div>
    </div>

    <div class="tb-right">
      <button id="pickBtn" onclick="togglePick()" title="Pick component (P or Right-Click)">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><circle cx="12" cy="12" r="3"/><path d="M12 2v4m0 12v4M2 12h4m12 0h4"/></svg>
        <span>Grab</span>
        <kbd>P</kbd>
      </button>
      <button class="icon-btn" onclick="reloadFrame()" title="Reload (R)">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><path d="M21 12a9 9 0 1 1-2.64-6.36L21 8"/><polyline points="21 3 21 8 16 8"/></svg>
      </button>
      <button class="icon-btn" onclick="openExternal()" title="Open in new tab">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/></svg>
      </button>
      <button class="approve-btn" onclick="approveAndNext()" title="Approve and advance to next screen">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><polyline points="20 6 9 17 4 12"/></svg>
        <span>Approve</span>
      </button>
      <button class="icon-btn on" id="btnIns" onclick="toggleInspector()" title="Toggle right inspector (I)">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><rect x="3" y="3" width="18" height="18" rx="2"/><line x1="15" y1="3" x2="15" y2="21"/></svg>
      </button>
    </div>
  </header>

  <!-- SEQUENCE WORKSPACE -->
  <main class="workspace" id="seqView">
    <aside class="rail" id="leftRail">
      <div class="rail-top">
        <div class="rail-prog">
          <span id="projLabel" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:140px">Project</span>
          <span style="font-family:var(--mono);color:var(--green)" id="progText">0/0</span>
        </div>
        <div class="prog-track"><div class="prog-fill" id="progBar"></div></div>
        <div style="display:flex;gap:4px">
          <input class="search-box" id="railSearch" placeholder="Filter screens…" oninput="renderRail()" style="flex:1;min-width:0">
          <button class="sm" onclick="openAddScreen()" title="Add current route to sequence" style="height:28px;padding:0 8px">+</button>
        </div>
        <button class="sm" id="saveCfgBtn" onclick="saveConfigToml()" style="display:none;width:100%;justify-content:center;border-color:rgba(59,130,246,0.35);color:#93c5fd;background:var(--blue-soft)">Save sekans.toml</button>
      </div>
      <div class="rail-list" id="railList"></div>
    </aside>

    <section class="stage">
      <div class="pick-strip" id="pickBanner">
        <span><strong>Component Grab active</strong> — Click any component to leave a note (or <strong>Right-Click</strong> anywhere).</span>
        <button class="sm" onclick="togglePick(false)">Esc</button>
      </div>
      <div class="frame-wrap" id="frameWrap">
        <iframe id="liveFrame" src="about:blank"></iframe>
        <div class="ios-stage" id="iosStage">
          <div class="ios-bezel">
            <div class="ios-screen-wrap" id="iosScreenWrap">
              <img id="iosStream" alt="iOS Simulator Live Stream" draggable="false">
              <svg id="iosOverlay" viewBox="0 0 393 852" preserveAspectRatio="xMidYMid meet"></svg>
              <div class="ios-status-overlay" id="iosStreamStatus">
                <strong id="iosStatusTitle">Waiting for iOS Simulator stream…</strong>
                <div id="iosStatusDesc" style="font-size:11.5px;max-width:260px">Boot an iOS Simulator or pick a device from the toolbar above.</div>
                <div style="display:flex;gap:6px">
                  <button class="sm" onclick="startIosStream(true)">Reconnect</button>
                  <button class="sm ghost" onclick="refreshIosDevices()">Scan Devices</button>
                </div>
              </div>
            </div>
          </div>
          <div class="ios-tooltip" id="iosTooltip"></div>
          <div class="ios-popover" id="iosInlinePopover">
            <div style="display:flex;align-items:center;justify-content:space-between;gap:6px">
              <div id="iosPopTitle" style="font-family:var(--mono);font-size:11px;color:#93c5fd;font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap"></div>
              <button class="sm ghost" onclick="closeIosPopover()" style="height:20px;padding:0 5px">✕</button>
            </div>
            <div id="iosPopMeta" style="font-family:var(--mono);font-size:10px;color:var(--text-3);overflow-wrap:anywhere"></div>
            <textarea class="box" id="iosPopNote" spellcheck="false" style="min-height:64px" placeholder="Your note… (Enter: Pin · ⌘Enter: Save &amp; Copy)"></textarea>
            <div style="display:flex;gap:6px">
              <button class="sm" onclick="submitIosPopover('pin')" style="flex:1;height:26px">Save Pin</button>
              <button class="sm primary-btn" id="iosPopAgentBtn" onclick="submitIosPopover('agent')" style="flex:1;height:26px">Save &amp; Copy</button>
              <button class="sm ghost" onclick="copyIosPopoverContext()" style="height:26px">Copy</button>
            </div>
          </div>
        </div>
      </div>
      <footer class="stage-foot">
        <div id="webFootLeft" style="display:flex;align-items:center;gap:8px;min-width:0">
          <span class="foot-url" id="stageUrl">-</span>
          <button class="sm ghost" id="addRouteBtn" onclick="openAddScreen()" title="Add this route to the screen list" style="height:20px;font-size:10.5px;padding:0 6px">+ Add Screen</button>
        </div>
        <div class="ios-foot-controls" id="iosFootControls">
          <span class="foot-url" id="iosStageUrl" style="max-width:180px">-</span>
          <input class="ios-type-in" id="iosTypeInput" placeholder="Type text + Enter…" onkeydown="iosTypeKey(event)">
          <button class="sm ghost" onclick="sendIosButton('home')" title="Home button" style="height:20px;font-size:10.5px;padding:0 6px">Home</button>
          <button class="sm ghost" onclick="relaunchIosApp()" title="Relaunch iOS app" style="height:20px;font-size:10.5px;padding:0 6px">Relaunch</button>
          <button class="sm ghost" onclick="fetchIosTree(true)" title="Refresh accessibility tree" style="height:20px;font-size:10.5px;padding:0 6px">Refresh AX</button>
        </div>
        <div class="foot-hints">
          <span><kbd>Right-Click</kbd> Pin</span>
          <span><kbd>P</kbd> Grab</span>
          <span><kbd>F</kbd> Focus</span>
          <span><kbd>G</kbd> Gallery</span>
          <button class="mcp-pill" id="mcpPill" onclick="openAgentOnboarding()" title="Connect your coding agent over MCP"><span class="mcp-dot" id="mcpDot"></span><span id="mcpPillLabel">Connect Agent</span></button>
        </div>
      </footer>
    </section>

    <aside class="inspector" id="rightIns">
      <div class="ins-tabs">
        <button class="ins-tab active" id="tabBtnTest" onclick="setTab('test')">Review</button>
        <button class="ins-tab" id="tabBtnAgent" onclick="setTab('agent')">Agent <span class="mcp-dot" id="tabAgentDot" style="display:inline-block;margin-left:4px;vertical-align:middle"></span></button>
        <button class="ins-tab" id="tabBtnErr" onclick="setTab('errors')">Network &amp; Errors <span id="errCount"></span></button>
      </div>

      <!-- TAB 1: REVIEW & PINS -->
      <div class="pane active" id="paneTest">
        <div class="sec">
          <div class="sec-h"><span>Screen Status</span><span class="sec-sub" id="screenTargetBadge"></span></div>
          <div class="seg" style="width:100%">
            <button style="flex:1" id="stPending" onclick="changeStatus('pending')">Pending</button>
            <button style="flex:1" id="stFlagged" onclick="changeStatus('flagged')">Flagged</button>
            <button style="flex:1" id="stApproved" onclick="changeStatus('approved')">Approved</button>
          </div>
          <div class="files" id="fileChips"></div>
        </div>

        <div class="sec" id="checklistSec">
          <div class="sec-h"><span>Checklist</span><span class="sec-sub" id="checkCount">0/0</span></div>
          <div id="checklistBox" style="display:flex;flex-direction:column;gap:6px"></div>
        </div>

        <div class="sec" style="border-bottom:none;flex:1">
          <div class="sec-h">
            <span>Pins &amp; Notes <span class="sec-sub" id="pinCountLabel">0</span></span>
            <div class="seg">
              <button id="pfOpen" class="active" onclick="setPinFilter('open')" style="height:19px;font-size:10px;padding:0 6px">Open</button>
              <button id="pfAll" onclick="setPinFilter('all')" style="height:19px;font-size:10px;padding:0 6px">All</button>
            </div>
          </div>
          <div id="pinList" style="display:flex;flex-direction:column;gap:8px"></div>
        </div>

        <div class="composer">
          <div id="pickedInfo" style="display:none"></div>
          <textarea class="box" id="pinInput" spellcheck="false" placeholder="Write a note… (or Right-Click / Grab an element on screen)"></textarea>
          <div style="display:flex;gap:6px">
            <button onclick="savePin()" style="flex:1">Save Pin</button>
            <button class="primary-btn" id="composerAgentBtn" onclick="savePinAndAgent()" style="flex:1">Save &amp; Copy</button>
          </div>
        </div>
      </div>

      <!-- TAB 2: AGENT & MCP ONBOARDING -->
      <div class="pane" id="paneAgent">
        <div class="sec" id="onboardSec">
          <div class="sec-h">
            <span>Connect Agent</span>
            <button class="sm ghost" id="onboardToggleBtn" onclick="toggleOnboarding()" style="height:20px;font-size:10.5px;padding:0 6px">Hide</button>
          </div>
          <div class="status-pill">
            <span class="mcp-dot waiting" id="agentConnDot"></span>
            <span id="agentConnText">Waiting for MCP client…</span>
          </div>
          <div class="onboard-box" id="onboardBody">
            <div class="onboard-lead">Connect any MCP-compatible coding agent to Sekans via Streamable HTTP. Restart or reload MCP in your agent after adding the URL.</div>
            <div style="display:flex;gap:6px;align-items:center">
              <pre class="code-snip" id="mcpEndpointDisplay" style="flex:1;margin:0;padding:6px 8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis"></pre>
              <button class="sm primary-btn" onclick="copyMcpUrl()" style="height:28px;padding:0 10px;flex-shrink:0">Copy MCP URL</button>
            </div>
            <details id="clientRecipesDetails" style="margin-top:2px">
              <summary style="font-size:11px;color:var(--text-3);cursor:pointer;user-select:none">Client setup recipes (Codex, Cursor, Windsurf, JSON)</summary>
              <div style="display:flex;flex-direction:column;gap:6px;margin-top:7px">
                <div class="seg" style="width:100%">
                  <button style="flex:1" id="obCodex" class="active" onclick="setOnboardClient('codex')">Codex</button>
                  <button style="flex:1" id="obCursor" onclick="setOnboardClient('cursor')">Cursor</button>
                  <button style="flex:1" id="obWindsurf" onclick="setOnboardClient('windsurf')">Windsurf</button>
                  <button style="flex:1" id="obJson" onclick="setOnboardClient('json')">JSON</button>
                </div>
                <div class="code-snip-bar">
                  <span id="onboardHint">Run in your terminal:</span>
                  <button class="sm" onclick="copyOnboardSnippet()" style="height:20px;font-size:10.5px;padding:0 7px">Copy</button>
                </div>
                <pre class="code-snip" id="onboardCode"></pre>
              </div>
            </details>
          </div>
        </div>

        <div class="sec" id="trustApprovalSec" style="display:none;gap:8px">
          <div class="sec-h">
            <span>Local Project Trust</span>
            <span class="sec-sub">Approval required</span>
          </div>
          <div id="trustApprovalList" style="display:flex;flex-direction:column;gap:6px"></div>
        </div>

        <div class="sec">
          <div class="sec-h">
            <span>Screen Actions</span>
            <span class="sec-sub" id="agentDispatchMode">MCP</span>
          </div>
          <div style="display:flex;gap:6px">
            <button class="primary-btn" id="openPinsAgentBtn" onclick="sendOpenPinsToAgent()" style="flex:1" title="Prepare or dispatch all open pins on this screen">Copy Open Pins Prompt</button>
            <button class="sm" onclick="copyStarterPrompt()" title="Copy a concise MCP starter instruction for this screen">Starter</button>
          </div>
          <details id="customTaskDetails" style="margin-top:4px">
            <summary style="font-size:11px;color:var(--text-3);cursor:pointer;user-select:none">Custom instructions &amp; context</summary>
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
          <div id="agentHistory" style="display:flex;flex-direction:column;gap:8px"></div>
        </div>
      </div>

      <!-- TAB 3: RUNTIME ERRORS, NETWORK & BREADCRUMBS -->
      <div class="pane" id="paneErrors">
        <div class="sec" style="gap:8px">
          <div style="display:flex;justify-content:space-between;align-items:center;gap:6px">
            <div class="seg" style="flex:1">
              <button style="flex:1" id="telErr" class="active" onclick="setTelTab('errors')">Errors</button>
              <button style="flex:1" id="telNet" onclick="setTelTab('network')">Network <span id="netCount"></span></button>
              <button style="flex:1" id="telCrumbs" onclick="setTelTab('breadcrumbs')">Steps</button>
            </div>
          </div>
          <div style="display:flex;justify-content:space-between;align-items:center;gap:6px">
            <button class="sm" onclick="clearErrors()">Clear</button>
            <button class="sm primary-btn" id="fixErrorsBtn" onclick="sendErrorsToAgent()">Fix with Agent</button>
          </div>
        </div>
        <div class="sec" style="border-bottom:none;flex:1">
          <div id="errorList" style="display:flex;flex-direction:column;gap:6px"></div>
        </div>
      </div>
    </aside>
  </main>

  <!-- GALLERY OVERVIEW -->
  <section class="gallery" id="galView">
    <div class="gal-bar">
      <div style="display:flex;align-items:center;gap:10px;flex-wrap:wrap">
        <input class="search-box" id="galSearch" placeholder="Search screens…" style="width:210px" oninput="renderGallery()">
        <div class="seg">
          <button id="gfAll" class="active" onclick="setGalFilter('all')">All</button>
          <button id="gfPending" onclick="setGalFilter('pending')">Pending</button>
          <button id="gfFlagged" onclick="setGalFilter('flagged')">Flagged</button>
          <button id="gfApproved" onclick="setGalFilter('approved')">Approved</button>
        </div>
      </div>
      <div class="gal-stats" id="galStats"></div>
      <div class="seg">
        <button id="gmThumb" class="active" onclick="setGalThumbMode('thumb')">Preview</button>
        <button id="gmLive" onclick="setGalThumbMode('live')">Live Iframe</button>
      </div>
    </div>
    <div class="gal-scroll" id="galScroll"></div>
  </section>
</div>

<!-- COMMAND PALETTE (⌘K) -->
<div class="cmd-bg" id="cmdBg" onclick="if(event.target===this)closeCmd()">
  <div class="cmd-box">
    <input class="cmd-in" id="cmdInput" placeholder="Jump to screen… (title, group, or route)" oninput="renderCmd()" onkeydown="cmdKey(event)">
    <div class="cmd-list" id="cmdList"></div>
  </div>
</div>

<!-- ADD SCREEN MODAL -->
<div class="cmd-bg" id="addScreenBg" onclick="if(event.target===this)closeAddScreen()">
  <div class="cmd-box" style="width:min(440px,92vw);padding:14px;gap:10px">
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
    <div style="display:flex;justify-content:flex-end;gap:6px;margin-top:4px">
      <button class="sm" onclick="closeAddScreen()">Cancel</button>
      <button class="sm primary-btn" onclick="submitAddScreen()">Add Screen</button>
    </div>
  </div>
</div>

<!-- MANUAL COPY FALLBACK MODAL -->
<div class="cmd-bg" id="copyFallbackBg" onclick="if(event.target===this)closeCopyFallback()">
  <div class="cmd-box" style="width:min(520px,92vw);padding:14px;gap:10px">
    <div style="display:flex;align-items:center;justify-content:space-between">
      <strong style="font-size:13px" id="copyFallbackTitle">Copy Text Manually</strong>
      <button class="sm ghost" onclick="closeCopyFallback()">✕</button>
    </div>
    <div style="font-size:11.5px;color:var(--text-3)">Clipboard write was unavailable. Select all and press <kbd>⌘C</kbd> / <kbd>Ctrl+C</kbd>.</div>
    <textarea class="box" id="copyFallbackTa" readonly spellcheck="false" style="min-height:150px;font-family:var(--mono);font-size:11px"></textarea>
    <div style="display:flex;justify-content:flex-end;gap:6px">
      <button class="sm" onclick="selectCopyFallback()">Select All</button>
      <button class="sm primary-btn" onclick="closeCopyFallback()">Done</button>
    </div>
  </div>
</div>

<!-- TOASTS -->
<div class="toasts" id="toasts"></div>

<script>
const ALLOWED_ONBOARD_CLIENTS = ["codex", "cursor", "windsurf", "json"];
const MCP_STALE_MS = 5 * 60 * 1000;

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
let pickActive = false;
let pickedEl = null;
let galFilter = "all";
let galThumbMode = "thumb";
let pinFilter = "open";
let telTab = "errors";
let editingPinId = null;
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
let railOpen = true;
let insOpen = true;
let cmdMatches = [];
let cmdSel = 0;

// Native iOS Studio state
let iosDevices = [];
let iosDevicesLoaded = false;
let iosDisplay = { width: 393, height: 852 };
let iosAxNodes = [];
let iosHoveredNode = null;
let iosSelectedNode = null;
let iosPopoverContext = null;
let iosActiveStreamTarget = null;
let iosActiveStreamUdid = null;
let iosAppearance = "light";
let iosStatusBarClean = false;
let iosThumbVer = 1;
let iosPointerDown = null;
let iosFocusedPinId = null;
let iosTreeFetchPromise = null;

function getTarget(name) {
  return (DATA?.targets || []).find(t => t.name === name) || null;
}
function isIosTarget(name) {
  return getTarget(name)?.kind === "ios";
}
function isIosScreen(sc = curScreen()) {
  return !!sc && (sc.target_kind === "ios" || isIosTarget(sc.target));
}

function toast(msg, kind = "") {
  const box = document.getElementById("toasts");
  const el = document.createElement("div");
  el.className = "toast " + kind;
  el.textContent = msg;
  box.appendChild(el);
  setTimeout(() => { el.style.opacity = "0"; el.style.transition = "opacity 220ms"; }, 2200);
  setTimeout(() => el.remove(), 2500);
}

function openCopyFallback(text, title = "Copy Text Manually") {
  const bg = document.getElementById("copyFallbackBg");
  const ta = document.getElementById("copyFallbackTa");
  const ttl = document.getElementById("copyFallbackTitle");
  if (!bg || !ta) return;
  if (ttl) ttl.textContent = title;
  ta.value = String(text ?? "");
  bg.classList.add("open");
  setTimeout(() => { ta.focus(); ta.select(); }, 15);
}
function closeCopyFallback() {
  const bg = document.getElementById("copyFallbackBg");
  if (bg) bg.classList.remove("open");
}
function selectCopyFallback() {
  const ta = document.getElementById("copyFallbackTa");
  if (ta) { ta.focus(); ta.select(); }
}

async function copyText(text, successMsg = "Copied", fallbackTitle = "Copy Text Manually") {
  const payload = String(text ?? "");
  if (!payload) return false;
  try {
    if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
      await navigator.clipboard.writeText(payload);
      toast(successMsg, "ok");
      return true;
    }
  } catch (_) {}
  openCopyFallback(payload, fallbackTitle);
  toast("Clipboard unavailable — copy manually", "err");
  return false;
}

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

function getOnboardSpec(client) {
  const url = getMcpUrl();
  if (client === "codex") {
    return {
      hint: "Run in your terminal:",
      code: `codex mcp add sekans --url ${url}`,
    };
  }
  if (client === "cursor") {
    return {
      hint: "Add to .cursor/mcp.json:",
      code: JSON.stringify({ mcpServers: { sekans: { url } } }, null, 2),
    };
  }
  if (client === "windsurf") {
    return {
      hint: "Add to ~/.codeium/windsurf/mcp_config.json:",
      code: JSON.stringify({ mcpServers: { sekans: { serverUrl: url } } }, null, 2),
    };
  }
  if (client === "json") {
    return {
      hint: "Example JSON for compatible MCP clients:",
      code: JSON.stringify({ mcpServers: { sekans: { type: "http", url } } }, null, 2),
    };
  }
  return {
    hint: "Universal Streamable HTTP MCP endpoint:",
    code: url,
  };
}

function getMcpActivityState() {
  const client = DATA?.agent?.mcp_client || null;
  if (!sseConnected) {
    return { kind: "offline", client, ageMs: Infinity };
  }
  if (!client || !client.last_seen_at) {
    return { kind: "waiting", client: null, ageMs: Infinity };
  }
  const ts = Date.parse(client.last_seen_at);
  const ageMs = Number.isFinite(ts) ? Math.max(0, Date.now() - ts) : Infinity;
  if (ageMs > MCP_STALE_MS) {
    return { kind: "stale", client, ageMs };
  }
  return { kind: "active", client, ageMs };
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
    items.push({
      scope: "agent_command",
      fingerprint: d.fingerprint || "",
      title: `Outbound command (${d.label || "Agent CLI"})`,
      detail: d.command_preview || "",
    });
  }
  const fg = DATA?.forgejo;
  if (fg && !fg.trusted) {
    items.push({
      scope: "forgejo",
      fingerprint: fg.fingerprint || "",
      title: `Forgejo export (${fg.repo})`,
      detail: `${fg.base_url} · token env: ${fg.token_env}`,
    });
  }
  if (!items.length) {
    sec.style.display = "none";
    list.innerHTML = "";
    return;
  }
  sec.style.display = "flex";
  list.innerHTML = items.map(it => `
    <div class="pin-item" style="cursor:default;gap:5px">
      <div style="font-size:11.5px;font-weight:600;color:var(--text)">${esc(it.title)}</div>
      <div class="pin-sel" style="word-break:break-all">${esc(it.detail)}</div>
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

  const mcpDot = document.getElementById("mcpDot");
  const tabDot = document.getElementById("tabAgentDot");
  const connDot = document.getElementById("agentConnDot");
  const connText = document.getElementById("agentConnText");
  const pillLabel = document.getElementById("mcpPillLabel");

  if (activity.kind === "offline") {
    mcpDot.className = "mcp-dot";
    tabDot.className = "mcp-dot";
    connDot.className = "mcp-dot";
    connText.textContent = "Studio disconnected — reconnecting…";
    pillLabel.textContent = "Studio Offline";
  } else if (activity.kind === "active") {
    const ver = client.version ? ` v${client.version}` : "";
    const age = formatAgeLabel(activity.ageMs);
    mcpDot.className = "mcp-dot live";
    tabDot.className = "mcp-dot live";
    connDot.className = "mcp-dot live";
    connText.textContent = `${client.name}${ver} · active ${age}`;
    pillLabel.textContent = `MCP · ${client.name}`;
  } else if (activity.kind === "stale") {
    const age = formatAgeLabel(activity.ageMs);
    mcpDot.className = "mcp-dot waiting";
    tabDot.className = "mcp-dot waiting";
    connDot.className = "mcp-dot waiting";
    connText.textContent = `${client.name} · last seen ${age}`;
    pillLabel.textContent = `MCP · ${client.name} (idle)`;
  } else {
    mcpDot.className = "mcp-dot waiting";
    tabDot.className = "mcp-dot";
    connDot.className = "mcp-dot waiting";
    connText.textContent = `Waiting for MCP client`;
    pillLabel.textContent = "Connect Agent";
  }

  const endpointEl = document.getElementById("mcpEndpointDisplay");
  if (endpointEl) endpointEl.textContent = getMcpUrl();

  const effectiveCollapsed = onboardExplicit ? onboardCollapsed : (activity.kind === "active");
  document.getElementById("onboardBody").style.display = effectiveCollapsed ? "none" : "flex";
  document.getElementById("onboardToggleBtn").textContent = effectiveCollapsed ? "Setup" : "Hide";

  [["codex", "obCodex"], ["cursor", "obCursor"], ["windsurf", "obWindsurf"], ["json", "obJson"]]
    .forEach(([k, id]) => {
      const el = document.getElementById(id);
      if (el) el.classList.toggle("active", k === onboardClient);
    });

  const spec = getOnboardSpec(onboardClient);
  document.getElementById("onboardHint").textContent = spec.hint;
  document.getElementById("onboardCode").textContent = spec.code;

  renderTrustApprovals();

  const actionLabel = hasAgentDispatch() ? `Send to ${dispatch.label}` : "Save & Copy";
  document.getElementById("iosPopAgentBtn").textContent = actionLabel;
  document.getElementById("iosPopNote").placeholder = `Your note… (Enter: Pin · ⌘Enter: ${actionLabel})`;
  document.getElementById("composerAgentBtn").textContent = actionLabel;
  document.getElementById("agentDispatchMode").textContent = dispatch.available ? dispatch.label : "MCP";
  document.getElementById("runAgentBtn").textContent = dispatch.available ? `Send to ${dispatch.label}` : "Copy Prompt";
  document.getElementById("openPinsAgentBtn").textContent = dispatch.available ? `Send Open Pins (${dispatch.label})` : "Copy Open Pins Prompt";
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

function openAgentOnboarding() {
  toggleInspector(true);
  setTab("agent");
  toggleOnboarding(true);
}

async function copyMcpUrl() {
  return await copyText(getMcpUrl(), "MCP endpoint copied", "Copy MCP Endpoint");
}

async function copyOnboardSnippet() {
  const spec = getOnboardSpec(onboardClient);
  return await copyText(spec.code, "MCP setup copied", "Copy MCP Setup");
}

async function copyStarterPrompt() {
  const s = curScreen();
  const screenClause = s
    ? `call sekans_list_pins(screen_id="${s.id}", only_open=true)`
    : `call sekans_list_pins(only_open=true)`;
  const navClause = s
    ? `sekans_navigate(screen_id="${s.id}", reload=true)`
    : `sekans_navigate(reload=true)`;
  const text = `Using the Sekans MCP server (${getMcpUrl()}), ${screenClause}, implement each fix, mark them resolved with sekans_resolve_pin, and verify via ${navClause}.`;
  return await copyText(text, "Starter prompt copied — paste into your agent", "Copy Starter Prompt");
}

async function refreshBootstrap({ notifyNewClient = false } = {}) {
  const myBootSeq = ++bootstrapSeq;
  const epochAtStart = telemetryEpoch;
  const mySeq = ++telemetryFetchSeq;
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
  renderOnboarding();
  updateIosKitPill();
  renderAll();
  if (isIosScreen()) renderIosOverlay();
  const nextClient = DATA.agent?.mcp_client?.name || null;
  if (notifyNewClient && nextClient && nextClient !== prevClient) {
    toast(`MCP client active: ${nextClient}`, "ok");
  }
}

let delegatedListenersBound = false;
function bindDelegatedInspectorEvents() {
  if (delegatedListenersBound) return;
  delegatedListenersBound = true;
  const pList = document.getElementById("pinList");
  if (pList) {
    pList.addEventListener("click", (ev) => {
      const actionBtn = ev.target?.closest?.("button[data-pin-action]");
      if (actionBtn) {
        const action = actionBtn.dataset.pinAction;
        const pid = actionBtn.dataset.pinId || "";
        if (action === "edit") startEditPin(pid);
        else if (action === "copy-grab") copyGrabPin(pid);
        else if (action === "toggle-resolved") togglePinResolved(pid, actionBtn.dataset.nextResolved === "1");
        else if (action === "delete") deletePin(pid);
        else if (action === "cancel-edit") cancelEditPin();
        else if (action === "save-edit") saveEditPin(pid);
        else if (action === "dispatch") runAgentAction({ pinIds: [pid], prompt: "" });
        else if (action === "copy-prompt") copyPinAgentPrompt(pid);
        else if (action === "forgejo") exportPinForgejo(pid);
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
}

async function init() {
  bindDelegatedInspectorEvents();
  await refreshBootstrap();
  bindIosStageEvents();
  connectStudioEvents();
  if (DATA.screens.length > 0) selectScreen(0);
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
        await refreshBootstrap({ notifyNewClient: true });
      } else if (msg.type === "telemetry_updated") {
        await scheduleTelemetrySync();
      } else if (msg.type === "ios_route_changed") {
        // Only auto-follow iOS routes when already viewing an iOS screen (avoid hijacking web review)
        if (!isIosScreen()) return;
        const path = msg.path || "/";
        document.getElementById("iosStageUrl").textContent = path;
        let idx = -1;
        if (msg.screen_id) {
          idx = DATA.screens.findIndex(s => s.target === msg.target && s.id === msg.screen_id);
        }
        if (idx < 0) {
          idx = DATA.screens.findIndex(s => s.target === msg.target && sanitizeDisplayPath(s.path) === sanitizeDisplayPath(path));
        }
        if (idx >= 0 && idx !== currentIdx) {
          currentIdx = idx;
          pickedEl = null;
          renderAll();
          renderIosOverlay();
        }
      } else if (msg.type === "navigate") {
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
            reloadFrame();
            toast("Live preview reloaded", "ok");
          }
        }
      }
    };
  } catch (_) {}
}

function curScreen() { return DATA?.screens?.[currentIdx] || null; }
function getReview(id) { return DATA?.state?.reviews?.[id] || { status: "pending", checks: {} }; }
function getPins(id) { return (DATA?.state?.pins || []).filter(p => p.screen_id === id); }

function toggleRail(force) {
  railOpen = typeof force === "boolean" ? force : !railOpen;
  document.getElementById("leftRail").classList.toggle("collapsed", !railOpen);
  document.getElementById("btnRail").classList.toggle("on", railOpen);
}

function toggleInspector(force) {
  insOpen = typeof force === "boolean" ? force : !insOpen;
  document.getElementById("rightIns").classList.toggle("collapsed", !insOpen);
  document.getElementById("btnIns").classList.toggle("on", insOpen);
}

function toggleFocusMode() {
  const anyOpen = railOpen || insOpen;
  toggleRail(!anyOpen);
  toggleInspector(!anyOpen);
  toast(anyOpen ? "Focus mode on (press F to restore)" : "Panels restored");
}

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
      btn.onclick = () => selectScreen(i);
      btn.innerHTML = `<span class="st-dot ${rev.status}"></span><span class="s-name">${esc(s.title)}</span>` +
        (openPins ? `<span class="pin-cnt">${openPins}</span>` : "");
      box.appendChild(btn);
    }
  }
}

function updateStageChromeForCurrent() {
  const s = curScreen();
  const isIos = isIosScreen(s);
  const inSeq = mode === "sequence";
  document.getElementById("vpSeg").style.display = (inSeq && !isIos) ? "inline-flex" : "none";
  document.getElementById("iosToolbar").classList.toggle("on", inSeq && isIos);
  document.getElementById("liveFrame").style.display = isIos ? "none" : "block";
  document.getElementById("iosStage").classList.toggle("on", isIos);
  document.getElementById("webFootLeft").style.display = isIos ? "none" : "flex";
  document.getElementById("iosFootControls").classList.toggle("on", isIos);
  if (isIos) {
    document.getElementById("frameWrap").className = "frame-wrap";
    updateIosKitPill();
  }
}

function selectScreen(idx, opts = {}) {
  if (!DATA.screens.length) return;
  currentIdx = (idx + DATA.screens.length) % DATA.screens.length;
  liveFramePath = "";
  pickedEl = null;
  iosHoveredNode = null;
  iosSelectedNode = null;
  closeIosPopover();
  togglePick(false);
  const s = curScreen();
  const isIos = isIosScreen(s);
  updateStageChromeForCurrent();

  if (isIos) {
    document.getElementById("liveFrame").src = "about:blank";
    document.getElementById("iosStageUrl").textContent = s.path;
    document.getElementById("stageUrl").textContent = s.path;
    viewport = "mobile";
    syncIosDisplay(s.target);
    if (!iosDevicesLoaded) refreshIosDevices();
    if (mode === "sequence") startIosStream(false);
    if (!opts.skipIosNav) {
      // Navigate simulator/SekansKit to this screen
      fetch(`/api/ios/${encodeURIComponent(s.target)}/navigate`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ screen_id: s.id, path: s.path }),
      }).catch(() => {});
    }
  } else {
    stopIosStream();
    document.getElementById("stageUrl").textContent = s.live_url;
    setViewport(s.viewport || viewport);
    document.getElementById("liveFrame").src = s.live_url;
  }
  renderAll();
}

function step(delta) { selectScreen(currentIdx + delta); }

function setMode(next) {
  mode = next;
  document.getElementById("modeSeq").classList.toggle("active", mode === "sequence");
  document.getElementById("modeGal").classList.toggle("active", mode === "gallery");
  document.getElementById("seqView").classList.toggle("hidden", mode !== "sequence");
  document.getElementById("galView").classList.toggle("active", mode === "gallery");
  updateStageChromeForCurrent();
  if (mode === "gallery") {
    closeIosPopover();
    stopIosStream();
    renderGallery();
  } else if (isIosScreen()) {
    startIosStream(false);
  }
}

function setViewport(vp) {
  viewport = vp;
  if (isIosScreen()) return;
  const wrap = document.getElementById("frameWrap");
  wrap.className = "frame-wrap" + (vp === "desktop" ? "" : " framed " + vp);
  ["desktop", "tablet", "mobile"].forEach(k => {
    const id = "vp" + k[0].toUpperCase() + k.slice(1);
    document.getElementById(id).classList.toggle("active", k === vp);
  });
}

function togglePick(force) {
  pickActive = typeof force === "boolean" ? force : !pickActive;
  document.getElementById("pickBtn").classList.toggle("grab-on", pickActive);
  document.getElementById("pickBanner").classList.toggle("on", pickActive);
  if (isIosScreen()) {
    const overlay = document.getElementById("iosOverlay");
    overlay.classList.toggle("grab-mode", pickActive);
    if (pickActive) {
      fetchIosTree(false);
    } else {
      iosHoveredNode = null;
      document.getElementById("iosTooltip").style.display = "none";
      renderIosOverlay();
    }
  } else {
    postToFrame({ type: "sekans:pick-mode", active: pickActive });
  }
}

function reloadFrame() {
  const s = curScreen();
  if (!s) return;
  if (isIosScreen(s)) {
    relaunchIosApp();
    return;
  }
  postToFrame({ type: "sekans:reload" });
  const frame = document.getElementById("liveFrame");
  setTimeout(() => { if (frame.src === "about:blank") frame.src = s.live_url; }, 200);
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

/* ================= NATIVE iOS STREAM, INPUT, AX GRAB & OVERLAY ================= */

const BLANK_GIF_DATA_URI = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";

function stopIosStream() {
  const img = document.getElementById("iosStream");
  if (img) {
    img.onload = null;
    img.onerror = null;
    if (img.getAttribute("src")) {
      // Setting a data URI avoids spurious GET / requests and forces WebKit to close the MJPEG socket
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
  if (document.hidden) {
    stopIosStream();
  } else {
    startIosStream(true);
  }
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
  const pill = document.getElementById("iosKitPill");
  const lbl = document.getElementById("iosKitLabel");
  pill.classList.toggle("connected", connected);
  lbl.textContent = connected ? "SekansKit" : "Zero-SDK";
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
      document.getElementById("iosAppearanceBtn").textContent = app === "dark" ? "Dark" : "Light";
    }
    const ts = st.textSize || st.text_size || "";
    const sel = document.getElementById("iosTextSizeSel");
    if (ts && Array.from(sel.options).some(o => o.value === ts)) {
      sel.value = ts;
    }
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
      return;
    }
    sel.innerHTML = iosDevices.map(d => {
      const booted = ["booted", "connected", "available", "ready"].includes((d.state || "").toLowerCase());
      const badge = booted ? "● " : "○ ";
      const suffix = d.is_physical ? " (Physical)" : (d.runtime ? ` · ${d.runtime}` : "");
      return `<option value="${esc(d.udid)}">${badge}${esc(d.name)}${esc(suffix)}</option>`;
    }).join("");
    syncIosDeviceSelectValue();
  } catch (_) {}
}

function syncIosDeviceSelectValue() {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return;
  const udid = getTarget(s.target)?.udid;
  const sel = document.getElementById("iosDeviceSel");
  if (udid && Array.from(sel.options).some(o => o.value === udid)) {
    sel.value = udid;
  }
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

async function toggleIosAppearance() {
  const s = curScreen();
  if (!s || !isIosScreen(s)) return;
  const next = iosAppearance === "dark" ? "light" : "dark";
  const r = await fetch(`/api/ios/${encodeURIComponent(s.target)}/settings`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ appearance: next }),
  });
  const j = await r.json();
  if (!r.ok) { toast("Failed to set appearance: " + (j.error || r.status), "err"); return; }
  iosAppearance = next;
  document.getElementById("iosAppearanceBtn").textContent = next === "dark" ? "Dark" : "Light";
  toast(`Appearance: ${next === "dark" ? "Dark Mode" : "Light Mode"}`, "ok");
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
  toast("Capturing screenshot…");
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
  return {
    x: nx * iosDisplay.width,
    y: ny * iosDisplay.height,
    nx,
    ny,
  };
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

function showIosRipple(clientX, clientY) {
  const wrap = document.getElementById("iosScreenWrap");
  const wr = wrap.getBoundingClientRect();
  const dot = document.createElement("div");
  dot.className = "ios-ripple";
  dot.style.left = (clientX - wr.left) + "px";
  dot.style.top = (clientY - wr.top) + "px";
  wrap.appendChild(dot);
  requestAnimationFrame(() => {
    dot.style.transform = "translate(-50%, -50%) scale(1.45)";
    dot.style.opacity = "0";
  });
  setTimeout(() => dot.remove(), 320);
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

function sendIosButton(name) {
  sendIosInput({ action: "button", name });
}

async function iosTypeKey(ev) {
  if (ev.key !== "Enter") return;
  ev.preventDefault();
  const inp = document.getElementById("iosTypeInput");
  const text = inp.value;
  if (!text) return;
  inp.value = "";
  await sendIosInput({ action: "type", text });
  toast(`Typed: "${text.slice(0, 24)}"`, "ok");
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
  if (!r.ok) {
    toast("Failed to relaunch: " + (j.error || r.status), "err");
  } else {
    toast("App reloaded ✓", "ok");
  }
  startIosStream(true);
}

function buildIosPickedPayload(node, pt) {
  const s = curScreen();
  const selector = node?.id ? `#${node.id}` : (node?.path || `point(${Math.round(pt.x)}, ${Math.round(pt.y)})`);
  const compStack = node?.component_stack || (node ? `<${node.role}>` : "");
  const nx = node && node.frame.width > 0
    ? (node.frame.x + node.frame.width / 2) / Math.max(1, iosDisplay.width)
    : pt.nx;
  const ny = node && node.frame.height > 0
    ? (node.frame.y + node.frame.height / 2) / Math.max(1, iosDisplay.height)
    : pt.ny;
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

function openIosPopover(node, pt, clientX, clientY) {
  iosSelectedNode = node;
  iosPopoverContext = buildIosPickedPayload(node, pt);
  pickedEl = iosPopoverContext;
  renderInspector();
  renderIosOverlay();

  const pop = document.getElementById("iosInlinePopover");
  const bezelRect = document.querySelector(".ios-bezel").getBoundingClientRect();
  const popW = 348;
  let left = bezelRect.right + 14;
  if (left + popW > window.innerWidth - 12) {
    left = Math.max(12, bezelRect.left - popW - 14);
  }
  const top = Math.max(54, Math.min(window.innerHeight - 250, clientY - 40));
  pop.style.left = left + "px";
  pop.style.top = top + "px";

  const title = iosPopoverContext.componentStack || `<${iosPopoverContext.tag}>`;
  document.getElementById("iosPopTitle").textContent = title;
  const metaParts = [
    iosPopoverContext.selector,
    iosPopoverContext.sourceLocation,
    iosPopoverContext.text ? `"${iosPopoverContext.text.slice(0, 48)}"` : "",
  ].filter(Boolean);
  document.getElementById("iosPopMeta").textContent = metaParts.join(" · ");

  const ta = document.getElementById("iosPopNote");
  ta.value = "";
  pop.classList.add("open");
  setTimeout(() => ta.focus(), 15);
}

function closeIosPopover() {
  const pop = document.getElementById("iosInlinePopover");
  if (pop) pop.classList.remove("open");
  iosSelectedNode = null;
  iosPopoverContext = null;
  renderIosOverlay();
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
    closeIosPopover();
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

function renderIosOverlay() {
  const svg = document.getElementById("iosOverlay");
  const s = curScreen();
  if (!svg || !s || !isIosScreen(s)) return;
  alignIosOverlay();
  const w = iosDisplay.width || 393;
  const h = iosDisplay.height || 852;
  svg.setAttribute("viewBox", `0 0 ${w} ${h}`);

  let markup = "";
  const activeNode = iosSelectedNode || (pickActive ? iosHoveredNode : null);
  if (activeNode && activeNode.frame && activeNode.frame.width > 0 && activeNode.frame.height > 0) {
    const f = activeNode.frame;
    const stroke = iosSelectedNode ? "#3b82f6" : "#f43f5e";
    const fill = iosSelectedNode ? "rgba(59,130,246,0.16)" : "rgba(244,63,94,0.14)";
    markup += `<rect x="${f.x}" y="${f.y}" width="${f.width}" height="${f.height}" rx="4" fill="${fill}" stroke="${stroke}" stroke-width="2" pointer-events="none" />`;
  }

  const pins = getPins(s.id);
  pins.forEach((p, idx) => {
    if (typeof p.x !== "number" || typeof p.y !== "number") return;
    const px = p.x * w;
    const py = p.y * h;
    const isFocused = iosFocusedPinId === p.id;
    const color = p.resolved ? "#10b981" : "#f43f5e";
    if (isFocused) {
      markup += `<circle cx="${px}" cy="${py}" r="18" fill="rgba(244,63,94,0.22)" stroke="#f43f5e" stroke-width="2" pointer-events="none" />`;
    }
    markup += `<g data-pin-id="${esc(p.id)}" style="cursor:pointer">
      <circle cx="${px}" cy="${py}" r="11" fill="${color}" stroke="#09090b" stroke-width="2" />
      <text x="${px}" y="${py + 3.5}" text-anchor="middle" fill="#fff" font-size="10" font-weight="700" font-family="ui-monospace,monospace" pointer-events="none">${idx + 1}</text>
    </g>`;
  });

  svg.innerHTML = markup;
}

async function fetchIosPointHit(target, pt) {
  try {
    const r = await fetch(
      `/api/ios/${encodeURIComponent(target)}/tree?x=${pt.x.toFixed(1)}&y=${pt.y.toFixed(1)}`
    );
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
    if (e.key === "Escape") { e.preventDefault(); closeIosPopover(); }
    else if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); submitIosPopover("agent"); }
    else if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); submitIosPopover("pin"); }
  });

  overlay.addEventListener("pointermove", (ev) => {
    if (!isIosScreen() || !pickActive) return;
    const pt = clientToIosPoint(ev.clientX, ev.clientY);
    const hit = hitTestIos(iosAxNodes, pt.x, pt.y);
    if (hit !== iosHoveredNode) {
      iosHoveredNode = hit;
      renderIosOverlay();
    }
    if (hit) {
      const parts = [
        hit.component_stack || hit.role,
        hit.id ? `#${hit.id}` : "",
        hit.label ? `"${hit.label.slice(0, 32)}"` : "",
        hit.source_location ? `· ${hit.source_location}` : "",
      ].filter(Boolean);
      tooltip.textContent = parts.join(" ");
      tooltip.style.display = "block";
      tooltip.style.left = Math.min(window.innerWidth - 360, ev.clientX + 14) + "px";
      tooltip.style.top = Math.max(48, ev.clientY - 34) + "px";
    } else {
      tooltip.style.display = "none";
    }
  });

  overlay.addEventListener("pointerleave", () => {
    if (pickActive) {
      iosHoveredNode = null;
      tooltip.style.display = "none";
      renderIosOverlay();
    }
  });

  overlay.addEventListener("pointerdown", async (ev) => {
    if (!isIosScreen()) return;
    // Check if user clicked an existing pin badge
    const pinGroup = ev.target.closest?.("g[data-pin-id]");
    if (pinGroup && ev.button === 0) {
      ev.stopPropagation();
      const pinId = pinGroup.getAttribute("data-pin-id");
      selectPinCardInInspector(pinId);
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
      togglePick(false);
      openIosPopover(hit, pt, ev.clientX, ev.clientY);
      return;
    }
    closeIosPopover();
    iosPointerDown = { pointerId: ev.pointerId, clientX: ev.clientX, clientY: ev.clientY, pt, time: Date.now() };
    try { overlay.setPointerCapture(ev.pointerId); } catch (_) {}
  });

  overlay.addEventListener("pointerup", (ev) => {
    if (!isIosScreen() || !iosPointerDown || ev.button !== 0) return;
    const start = iosPointerDown;
    iosPointerDown = null;
    try {
      if (overlay.hasPointerCapture?.(ev.pointerId)) overlay.releasePointerCapture(ev.pointerId);
    } catch (_) {}
    const endPt = clientToIosPoint(ev.clientX, ev.clientY);
    const dx = ev.clientX - start.clientX;
    const dy = ev.clientY - start.clientY;
    const dist = Math.hypot(dx, dy);
    showIosRipple(ev.clientX, ev.clientY);
    if (dist < 8) {
      sendIosInput({ action: "tap", x: endPt.x, y: endPt.y });
    } else {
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
    try {
      if (overlay.hasPointerCapture?.(ev.pointerId)) overlay.releasePointerCapture(ev.pointerId);
    } catch (_) {}
  });

  overlay.addEventListener("contextmenu", async (ev) => {
    if (!isIosScreen()) return;
    ev.preventDefault();
    const s = curScreen();
    if (!s) return;
    const pt = clientToIosPoint(ev.clientX, ev.clientY);
    // Do NOT overwrite full iosAxNodes cache with single-point --point response
    const hit = await fetchIosPointHit(s.target, pt);
    if (curScreen()?.id !== s.id || mode !== "sequence") return;
    openIosPopover(hit, pt, ev.clientX, ev.clientY);
  });
}

function selectPinCardInInspector(pinId) {
  toggleInspector(true);
  setTab("test");
  if (pinFilter === "open") {
    const targetPin = (DATA?.state?.pins || []).find(p => p.id === pinId);
    if (targetPin?.resolved) setPinFilter("all");
  }
  setTimeout(() => {
    const card = document.getElementById("pinCard-" + pinId);
    if (card) {
      card.scrollIntoView({ behavior: "smooth", block: "center" });
      card.classList.add("flash");
      setTimeout(() => card.classList.remove("flash"), 1200);
    }
  }, 40);
}

function setTab(tab) {
  [["test", "tabBtnTest", "paneTest"], ["agent", "tabBtnAgent", "paneAgent"], ["errors", "tabBtnErr", "paneErrors"]]
    .forEach(([k, b, p]) => {
      document.getElementById(b).classList.toggle("active", k === tab);
      document.getElementById(p).classList.toggle("active", k === tab);
    });
}

async function changeStatus(status) {
  const s = curScreen();
  if (!s) return;
  const r = await fetch(`/api/screens/${encodeURIComponent(s.id)}/review`, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ status }),
  });
  const j = await r.json();
  if (j.review) DATA.state.reviews[s.id] = j.review;
  renderAll();
}

async function approveAndNext() {
  const s = curScreen();
  await changeStatus("approved");
  if (s) toast(`${s.title} approved`, "ok");
  step(1);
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
  renderInspector();
}

function focusPin(pinId) {
  const p = (DATA?.state?.pins || []).find(x => x.id === pinId);
  if (!p) return;
  if (isIosScreen()) {
    iosFocusedPinId = pinId;
    renderIosOverlay();
    setTimeout(() => {
      if (iosFocusedPinId === pinId) {
        iosFocusedPinId = null;
        renderIosOverlay();
      }
    }, 1400);
  } else {
    postToFrame({
      type: "sekans:focus-pin",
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

function cancelEditPin() {
  editingPinId = null;
  renderInspector();
}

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
  setTimeout(() => document.getElementById("addScTitle").focus(), 10);
}

function closeAddScreen() {
  document.getElementById("addScreenBg").classList.remove("open");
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
  } catch (_) {
    return false;
  }
}

function renderForgejoPinButton(p) {
  if (p.forgejo_issue_url && isSafeHttpUrl(p.forgejo_issue_url)) {
    return `<a class="issue-a" href="${esc(p.forgejo_issue_url)}" target="_blank" rel="noopener noreferrer">Forgejo #${Number(p.forgejo_issue_number) || ""} ↗</a>`;
  }
  const fg = DATA?.forgejo;
  if (!fg) return "";
  if (!fg.trusted) {
    return `<button class="sm" disabled title="Approve Forgejo trust in the Agent tab first">Forgejo (Untrusted)</button>`;
  }
  if (!fg.has_token) {
    return `<button class="sm" disabled title="Set ${esc(fg.token_env || "FORGEJO_TOKEN")} in your environment to export issues">Forgejo (No Token)</button>`;
  }
  return `<button class="sm" data-pin-action="forgejo" data-pin-id="${esc(p.id)}">Forgejo Issue</button>`;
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
  [["pending", "stPending"], ["flagged", "stFlagged"], ["approved", "stApproved"]].forEach(([k, id]) => {
    document.getElementById(id).classList.toggle("active", rev.status === k);
  });
  document.getElementById("screenTargetBadge").textContent = s.target;
  document.getElementById("fileChips").innerHTML = s.files.length
    ? s.files.map(f => `<span class="f-chip" title="${esc(f)}">${esc(f.split("/").slice(-2).join("/"))}</span>`).join("")
    : "";

  const cSec = document.getElementById("checklistSec");
  const cBox = document.getElementById("checklistBox");
  if (!s.checklist.length) {
    cSec.style.display = "none";
  } else {
    cSec.style.display = "flex";
    const doneCnt = s.checklist.filter((_, idx) => rev.checks?.[idx]).length;
    document.getElementById("checkCount").textContent = `${doneCnt}/${s.checklist.length}`;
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
    pInfo.innerHTML = `<div class="sel-tag">${pickedEl.componentStack ? `<div style="color:#93c5fd;font-weight:600;margin-bottom:2px">${esc(pickedEl.componentStack)}</div>` : ""}${pickedEl.componentProps ? `<div style="color:#a1a1aa;margin-bottom:2px">${esc(pickedEl.componentProps)}</div>` : ""}${esc(pickedEl.selector || pickedEl.tag || "")}</div>`;
  } else {
    pInfo.style.display = "none";
    pInfo.innerHTML = "";
  }

  const allPins = getPins(s.id);
  const openCount = allPins.filter(p => !p.resolved).length;
  const visiblePins = pinFilter === "open" ? allPins.filter(p => !p.resolved) : allPins;
  document.getElementById("pinCountLabel").textContent = `${openCount} open`;
  const pList = document.getElementById("pinList");
  if (!visiblePins.length) {
    pList.innerHTML = allPins.length
      ? `<div class="empty">No open pins remaining. Switch to <strong>All</strong> to view ${allPins.length} resolved pins.</div>`
      : `<div class="empty">No pins yet. <strong>Right-Click</strong> or press <kbd>P</kbd> on the live preview to pick a component and leave a note.</div>`;
  } else {
    pList.innerHTML = visiblePins.map((p) => {
      const idx = allPins.indexOf(p);
      const isEditing = editingPinId === p.id;
      return `
      <div class="pin-item ${p.resolved ? "resolved" : ""}" id="pinCard-${esc(p.id)}" data-pin-card="1" data-pin-id="${esc(p.id)}">
        <div class="pin-head">
          <div style="display:flex;align-items:center;gap:6px">
            <span class="pin-idx">${idx + 1}</span>
            <span style="font-size:11px;color:var(--text-3)">${esc(p.viewport || "desktop")}</span>
          </div>
          <div style="display:flex;gap:3px">
            <button class="sm ghost" data-pin-action="edit" data-pin-id="${esc(p.id)}" title="Edit note">Edit</button>
            <button class="sm ghost" data-pin-action="copy-grab" data-pin-id="${esc(p.id)}" title="Copy Grab context">Copy</button>
            <button class="sm ghost" data-pin-action="toggle-resolved" data-pin-id="${esc(p.id)}" data-next-resolved="${p.resolved ? "0" : "1"}">${p.resolved ? "Reopen" : "Resolve"}</button>
            <button class="sm ghost" data-pin-action="delete" data-pin-id="${esc(p.id)}">Delete</button>
          </div>
        </div>
        ${p.component_stack ? `<div class="pin-comp">${esc(p.component_stack)}</div>` : ""}
        ${p.component_props ? `<div class="pin-props">${esc(p.component_props)}</div>` : ""}
        ${isEditing
          ? `<textarea class="box" id="editPinTa" style="min-height:54px">${esc(p.note)}</textarea>
             <div style="display:flex;gap:5px;justify-content:flex-end">
               <button class="sm ghost" data-pin-action="cancel-edit" data-pin-id="${esc(p.id)}">Cancel</button>
               <button class="sm primary-btn" data-pin-action="save-edit" data-pin-id="${esc(p.id)}">Save</button>
             </div>`
          : `<div class="pin-txt">${esc(p.note)}</div>`}
        ${p.selector ? `<div class="pin-sel">${esc(p.selector)}</div>` : ""}
        <div class="pin-foot">
          ${p.failed_requests?.length ? `<span class="badge err" title="${esc(p.failed_requests.join('\n'))}">${p.failed_requests.length} HTTP err</span>` : ""}
          ${p.breadcrumbs?.length ? `<span class="badge" title="${esc(p.breadcrumbs.join('\n'))}">${p.breadcrumbs.length} steps</span>` : ""}
          ${hasAgentDispatch()
            ? (p.agent_task_id
                ? `<span class="badge ok" title="${esc(p.agent_task_id)}">Dispatched ✓</span>`
                : `<button class="sm primary-btn" data-pin-action="dispatch" data-pin-id="${esc(p.id)}">Send to ${esc(getAgentDispatchLabel())}</button>`)
            : `<button class="sm" data-pin-action="copy-prompt" data-pin-id="${esc(p.id)}">Copy Prompt</button>`}
          ${renderForgejoPinButton(p)}
        </div>
      </div>`;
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
          <span style="font-size:11.5px;font-weight:600;color:var(--text);overflow:hidden;text-overflow:ellipsis">${esc(r.title)}</span>
          ${linkHtml}
        </div>
        <div class="pin-txt" style="color:var(--text-2)">${esc(r.prompt)}</div>
        <div class="pin-sel">${Number(r.pin_count) || 0} pin · ${esc(r.task_id)}</div>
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
    if (!overrideNote) input.value = "";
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
  return strict
    ? list.filter(x => x.screen_id === screenId)
    : list.filter(x => !x.screen_id || x.screen_id === screenId);
}

function getScreenErrors(screenId) {
  return getScreenItems(runtimeErrors, screenId, false);
}

async function savePinAndAgent() {
  const pin = await savePin();
  if (!pin) return;
  await runAgentAction({ pinIds: [pin.id], prompt: pin.note });
}

async function copyFormattedPrompt({ pinIds = [], includeOpenPins = false, prompt = "", consoleErrors = [] } = {}) {
  const s = curScreen();
  if (!s) return false;
  const r = await fetch("/api/agent/prompt", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      screen_id: s.id,
      prompt,
      pin_ids: pinIds,
      include_open_pins: includeOpenPins,
      console_errors: consoleErrors,
    }),
  });
  const j = await r.json();
  if (!r.ok || !j.prompt) {
    toast("Failed to format prompt: " + (j.error || r.status), "err");
    return false;
  }
  return await copyText(j.prompt, "Agent prompt copied — paste into your coding agent", "Copy Agent Prompt");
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
  const errors = includeErrors
    ? getScreenErrors(s.id).slice(-10).map(e => `[${e.kind}] ${e.message}`)
    : [];

  if (forceCopy || !hasAgentDispatch()) {
    return await copyFormattedPrompt({
      pinIds,
      includeOpenPins,
      prompt,
      consoleErrors: errors,
    });
  }

  agentBusy = true;
  const runBtn = document.getElementById("runAgentBtn");
  const openBtn = document.getElementById("openPinsAgentBtn");
  if (runBtn) runBtn.disabled = true;
  if (openBtn) openBtn.disabled = true;
  toast(`Dispatching to ${getAgentDispatchLabel()}…`);
  try {
    const r = await fetch("/api/agent/dispatch", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        screen_id: s.id,
        prompt,
        pin_ids: pinIds,
        include_open_pins: includeOpenPins,
        console_errors: errors,
      }),
    });
    const j = await r.json();
    if (!r.ok) {
      toast("Agent dispatch failed: " + (j.error || r.status), "err");
      if (j.prompt) {
        openCopyFallback(j.prompt, "Dispatch failed — copy prompt manually");
      }
      return false;
    }
    if (clearDraftOnSuccess) {
      const ta = document.getElementById("agentPrompt");
      if (ta) ta.value = "";
    }
    if (j.warning) {
      toast(j.warning, "err");
    } else {
      toast(`Dispatched to ${getAgentDispatchLabel()} ✓`, "ok");
    }
    return true;
  } catch (err) {
    toast("Agent dispatch error: " + String(err), "err");
    return false;
  } finally {
    agentBusy = false;
    if (runBtn) runBtn.disabled = false;
    if (openBtn) {
      const openCnt = getPins(s.id).filter(p => !p.resolved).length;
      openBtn.disabled = openCnt === 0;
    }
  }
}

async function copyPinAgentPrompt(id) {
  const p = DATA.state.pins.find(x => x.id === id);
  if (!p) return;
  await copyFormattedPrompt({ pinIds: [p.id], prompt: p.note });
}

/*__SEKANS_REDACT_JS__*/

function sanitizeDisplayPath(raw) {
  return sekansSanitizeUrl(raw);
}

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
    if (!r.ok) {
      toast("Failed to update pin: " + (j?.error || r.status), "err");
      return;
    }
    if (!j || typeof j.pin !== "object" || !j.pin || j.pin.id !== id || typeof j.pin.resolved !== "boolean") {
      toast("Failed to update pin: invalid server response", "err");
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
    renderAll();
  } catch (err) {
    toast("Failed to update pin: " + (err?.message || "network error"), "err");
  }
}

async function deletePin(id) {
  try {
    const r = await fetch(`/api/pins/${id}`, { method: "DELETE" });
    if (!r.ok) {
      toast("Failed to delete pin", "err");
      return;
    }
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
    if (!r.ok) { toast("Forgejo error: " + (j?.error || r.status), "err"); return; }
    if (!j || !Number.isInteger(j.number) || j.number <= 0) {
      toast("Forgejo error: invalid server response", "err");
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

function setTelTab(t) {
  telTab = t;
  [["errors", "telErr"], ["network", "telNet"], ["breadcrumbs", "telCrumbs"]].forEach(([k, id]) => {
    document.getElementById(id).classList.toggle("active", k === t);
  });
  renderErrors();
}

function renderErrors() {
  const s = curScreen();
  const screenErrs = s ? getScreenErrors(s.id) : runtimeErrors;
  const screenNet = s ? getScreenItems(networkLog, s.id) : networkLog;
  const screenCrumbs = s ? getScreenItems(breadcrumbs, s.id) : breadcrumbs;
  document.getElementById("errCount").textContent = screenErrs.length ? `(${screenErrs.length})` : "";
  document.getElementById("netCount").textContent = screenNet.length ? `(${screenNet.length})` : "";
  const fixBtn = document.getElementById("fixErrorsBtn");
  if (fixBtn) fixBtn.disabled = screenErrs.length === 0;
  const box = document.getElementById("errorList");
  if (telTab === "errors") {
    if (!screenErrs.length) {
      box.innerHTML = `<div class="empty">No JS, asset, or HTTP errors captured for this screen yet.</div>`;
      return;
    }
    box.innerHTML = screenErrs.slice().reverse().map(e => `
      <div class="err-card">
        <span class="err-k">${esc(e.kind)}</span>${esc(e.message)}
        <div style="color:#fda4af;opacity:0.7;margin-top:2px">${esc(e.source || "")}</div>
      </div>`).join("");
  } else if (telTab === "network") {
    if (!screenNet.length) {
      box.innerHTML = `<div class="empty">No fetch/XHR or URLSession requests captured for this screen yet.</div>`;
      return;
    }
    box.innerHTML = screenNet.slice().reverse().map(n => {
      const safeStatus = Number.isFinite(Number(n.status)) && Number(n.status) > 0 ? String(Math.trunc(Number(n.status))) : "ERR";
      const safeDuration = Number.isFinite(Number(n.duration_ms)) ? String(Math.max(0, Math.round(Number(n.duration_ms)))) : "0";
      return `
      <div class="net-card ${n.ok ? "" : "fail"}">
        <div class="net-top">
          <span><strong style="color:${n.ok ? "#6ee7b7" : "#fb7185"}">${esc(safeStatus)}</strong> ${esc(n.method)} <span style="color:var(--text-3)">${esc(n.kind)}</span></span>
          <span style="color:var(--text-3)">${esc(safeDuration)} ms</span>
        </div>
        <div style="color:var(--text)">${esc(n.url)}</div>
        ${n.error_body ? `<div style="color:#fda4af;font-size:10px">${esc(n.error_body)}</div>` : ""}
      </div>`;
    }).join("");
  } else {
    if (!screenCrumbs.length) {
      box.innerHTML = `<div class="empty">No user actions captured for this screen yet.</div>`;
      return;
    }
    box.innerHTML = screenCrumbs.slice().reverse().map(b => `
      <div class="crumb-row">
        <span style="color:#93c5fd;font-weight:600;margin-right:6px">${esc(b.kind)}</span>${esc(b.label)}
      </div>`).join("");
  }
}

function applyTelemetryIfFresh(tel, epochAtStart, mySeq, render = false) {
  if (epochAtStart !== telemetryEpoch || telemetryClearDepth > 0) {
    telemetrySyncQueued = true;
    return false;
  }
  if (mySeq <= lastAppliedTelemetrySeq) {
    return false;
  }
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
  const url = screenId
    ? `/api/telemetry?screen_id=${encodeURIComponent(screenId)}`
    : "/api/telemetry";
  let failed = false;
  return fetch(url, { method: "DELETE" })
    .then((r) => {
      if (!r.ok) failed = true;
    })
    .catch(() => {
      failed = true;
    })
    .finally(() => {
      telemetryClearDepth = Math.max(0, telemetryClearDepth - 1);
      telemetryEpoch += 1;
      if (failed) {
        telemetrySyncQueued = true;
        if (!silent) {
          toast("Failed to clear server telemetry — resyncing", "err");
        }
      }
      drainTelemetrySync();
    });
}

function clearErrors() {
  if (pickedEl) {
    pickedEl.breadcrumbs = [];
    pickedEl.failedRequests = [];
  }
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
  const screenErrs = getScreenErrors(s.id);
  if (!screenErrs.length) return;
  await runAgentAction({
    includeOpenPins: false,
    includeErrors: true,
    prompt: "Find the root cause of the captured browser/HTTP errors on this screen and fix them.",
  });
}

/* Gallery */
function setGalFilter(f) {
  galFilter = f;
  [["all", "gfAll"], ["pending", "gfPending"], ["flagged", "gfFlagged"], ["approved", "gfApproved"]]
    .forEach(([k, id]) => document.getElementById(id).classList.toggle("active", k === f));
  renderGallery();
}

function setGalThumbMode(m) {
  galThumbMode = m;
  document.getElementById("gmThumb").classList.toggle("active", m === "thumb");
  document.getElementById("gmLive").classList.toggle("active", m === "live");
  renderGallery();
}

function renderGallery() {
  const q = document.getElementById("galSearch").value.trim().toLowerCase();
  const total = DATA.screens.length;
  const approved = DATA.screens.filter(s => getReview(s.id).status === "approved").length;
  const flagged = DATA.screens.filter(s => getReview(s.id).status === "flagged").length;
  const openPins = (DATA.state.pins || []).filter(p => !p.resolved).length;
  document.getElementById("galStats").innerHTML =
    `<span>Approved <strong>${approved}/${total}</strong></span><span>Flagged <strong>${flagged}</strong></span><span>Open Pins <strong>${openPins}</strong></span>`;

  const scroll = document.getElementById("galScroll");
  scroll.innerHTML = "";
  const groups = new Map();
  DATA.screens.forEach((s, i) => {
    const rev = getReview(s.id);
    if (galFilter !== "all" && rev.status !== galFilter) return;
    if (q && !(s.title + " " + s.group + " " + s.path).toLowerCase().includes(q)) return;
    if (!groups.has(s.group)) groups.set(s.group, []);
    groups.get(s.group).push({ s, i, rev });
  });
  for (const [grp, items] of groups.entries()) {
    const sec = document.createElement("div");
    sec.className = "gal-sec";
    sec.innerHTML = `<h2>${esc(grp)} <span style="font-family:var(--mono);opacity:.6">${items.length}</span></h2>`;
    const grid = document.createElement("div");
    grid.className = "gal-grid";
    for (const { s, i, rev } of items) {
      const openCnt = getPins(s.id).filter(p => !p.resolved).length;
      const card = document.createElement("div");
      card.className = "g-card";
      card.onclick = () => { setMode("sequence"); selectScreen(i); };
      let preview = "";
      const iosScreen = isIosScreen(s);
      if (iosScreen) {
        if (s.has_thumbnail) {
          preview = `<img loading="lazy" style="object-fit:contain;background:#050507" src="/api/thumb/${encodeURIComponent(s.id)}?v=${iosThumbVer}" alt="${esc(s.title)}">`;
        } else {
          preview = `<div class="ios-gal-placeholder">
            <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="6" y="2" width="12" height="20" rx="2"/><line x1="12" y1="18" x2="12.01" y2="18"/></svg>
            <div>iOS · ${esc(s.path)}</div>
            <div style="font-size:10px;opacity:.65">Use Shot to capture a preview</div>
          </div>`;
        }
      } else if (galThumbMode === "live") {
        preview = `<iframe loading="lazy" src="${esc(s.live_url)}"></iframe>`;
      } else if (s.has_thumbnail) {
        preview = `<img loading="lazy" src="/api/thumb/${encodeURIComponent(s.id)}" alt="${esc(s.title)}">`;
      } else {
        preview = `<div style="font-family:var(--mono);font-size:11px;color:var(--text-3)">${esc(s.path)}</div>`;
      }
      const badgeCls = rev.status === "approved" ? "ok" : rev.status === "flagged" ? "warn" : "";
      const stLabel = rev.status === "approved" ? "Approved" : rev.status === "flagged" ? "Flagged" : "Pending";
      card.innerHTML = `
        <div class="g-prev">${preview}</div>
        <div class="g-meta">
          <div style="min-width:0">
            <div class="g-t">${i + 1}. ${esc(s.title)}</div>
            <div class="g-p">${esc(s.target)} · ${esc(s.path)}</div>
          </div>
          <div style="display:flex;align-items:center;gap:5px;flex-shrink:0">
            ${openCnt ? `<span class="pin-cnt">${openCnt}</span>` : ""}
            <span class="badge ${badgeCls}">${stLabel}</span>
          </div>
        </div>`;
      grid.appendChild(card);
    }
    sec.appendChild(grid);
    scroll.appendChild(sec);
  }
}

/* Command Palette (⌘K) */
function openCmd() {
  document.getElementById("cmdBg").classList.add("open");
  const inp = document.getElementById("cmdInput");
  inp.value = "";
  cmdSel = 0;
  renderCmd();
  setTimeout(() => inp.focus(), 10);
}
function closeCmd() { document.getElementById("cmdBg").classList.remove("open"); }
function renderCmd() {
  const q = document.getElementById("cmdInput").value.trim().toLowerCase();
  cmdMatches = DATA.screens
    .map((s, i) => ({ s, i }))
    .filter(({ s }) => !q || (s.title + " " + s.group + " " + s.path).toLowerCase().includes(q));
  if (cmdSel >= cmdMatches.length) cmdSel = 0;
  const list = document.getElementById("cmdList");
  list.innerHTML = cmdMatches.map(({ s, i }, k) => {
    const rev = getReview(s.id);
    return `<button class="cmd-item ${k === cmdSel ? "sel" : ""}" onclick="pickCmd(${i})">
      <span style="display:inline-flex;align-items:center;gap:8px;min-width:0">
        <span class="st-dot ${rev.status}"></span>
        <span style="font-size:12.5px;overflow:hidden;text-overflow:ellipsis">${esc(s.title)}</span>
      </span>
      <span style="font-family:var(--mono);font-size:10.5px;color:var(--text-3)">${esc(s.group)}</span>
    </button>`;
  }).join("") || `<div class="empty">No matching screens</div>`;
}
function pickCmd(idx) { closeCmd(); setMode("sequence"); selectScreen(idx); }
function cmdKey(ev) {
  if (ev.key === "Escape") { ev.preventDefault(); closeCmd(); }
  else if (ev.key === "ArrowDown") { ev.preventDefault(); cmdSel = (cmdSel + 1) % Math.max(1, cmdMatches.length); renderCmd(); }
  else if (ev.key === "ArrowUp") { ev.preventDefault(); cmdSel = (cmdSel - 1 + Math.max(1, cmdMatches.length)) % Math.max(1, cmdMatches.length); renderCmd(); }
  else if (ev.key === "Enter" && cmdMatches[cmdSel]) { ev.preventDefault(); pickCmd(cmdMatches[cmdSel].i); }
}

/* SPA Auto-Follow URL Matcher */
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

  // When bridge reports sanitized pathnames without query parameters, preserve the explicitly
  // selected screen if it already matches this pathname (e.g. `/orders?tab=open` vs `/orders`),
  // and avoid switching blindly when multiple screens share the same pathname.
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
  const activeItem = document.querySelector(".s-row.current");
  if (activeItem) activeItem.scrollIntoView({ block: "nearest", behavior: "smooth" });
}

window.addEventListener("message", (ev) => {
  const frame = document.getElementById("liveFrame");
  const expectedOrigin = getExpectedProxyOrigin();
  if (!frame || ev.source !== frame.contentWindow || !expectedOrigin || ev.origin !== expectedOrigin) {
    return;
  }
  const m = ev.data;
  if (!m || typeof m !== "object" || typeof m.type !== "string") return;

  if (m.type === "sekans:ready") {
    if (typeof m.url === "string") liveFramePath = m.url.slice(0, 512);
    postToFrame({ type: "sekans:bridge-config", dispatchActionLabel: getBridgeDispatchLabel() });
    syncFramePins();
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
  } else if (m.type === "sekans:route-reset") {
    // Query-only transition inside the same pathname: invalidate stale telemetry locally and on server
    if (pickedEl) {
      pickedEl.breadcrumbs = [];
      pickedEl.failedRequests = [];
    }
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
    toggleInspector(true);
    setTab("test");
    if (pinFilter === "open") {
      const targetPin = (DATA?.state?.pins || []).find(p => p.id === m.pinId);
      if (targetPin?.resolved) setPinFilter("all");
    }
    setTimeout(() => {
      const card = document.getElementById("pinCard-" + m.pinId);
      if (card) {
        card.scrollIntoView({ behavior: "smooth", block: "center" });
        card.classList.add("flash");
        setTimeout(() => card.classList.remove("flash"), 1200);
      }
    }, 40);
  } else if (m.type === "sekans:picked") {
    pickActive = false;
    document.getElementById("pickBtn").classList.remove("grab-on");
    document.getElementById("pickBanner").classList.remove("on");
    pickedEl = m;
    setTab("test");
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
    fetch("/api/errors", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(entry),
    }).catch(() => {});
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
    fetch("/api/network", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(entry),
    }).catch(() => {});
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
    fetch("/api/breadcrumbs", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(entry),
    }).catch(() => {});
  }
});

document.addEventListener("keydown", (ev) => {
  if ((ev.metaKey || ev.ctrlKey) && (ev.key.toLowerCase() === "k" || ev.code === "KeyK")) {
    ev.preventDefault();
    openCmd();
    return;
  }
  if (ev.key === "Escape") {
    closeCopyFallback();
    closeAddScreen();
    closeCmd();
    closeIosPopover();
    if (pickActive) togglePick(false);
    return;
  }
  const activeEl = document.activeElement;
  const tag = activeEl?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || activeEl?.isContentEditable) return;
  if (ev.altKey && !ev.metaKey && !ev.ctrlKey && ev.key === "ArrowLeft") { ev.preventDefault(); step(-1); return; }
  if (ev.altKey && !ev.metaKey && !ev.ctrlKey && ev.key === "ArrowRight") { ev.preventDefault(); step(1); return; }
  if (ev.metaKey || ev.ctrlKey || ev.altKey) return;
  if (ev.key === "[") { ev.preventDefault(); step(-1); }
  else if (ev.key === "]") { ev.preventDefault(); step(1); }
  else if (ev.key === "p" || ev.key === "P" || ev.code === "KeyP") { ev.preventDefault(); togglePick(); }
  else if (ev.key === "g" || ev.key === "G") { ev.preventDefault(); setMode(mode === "sequence" ? "gallery" : "sequence"); }
  else if (ev.key === "r" || ev.key === "R") { ev.preventDefault(); reloadFrame(); }
  else if (ev.key === "b" || ev.key === "B") { ev.preventDefault(); toggleRail(); }
  else if (ev.key === "i" || ev.key === "I") { ev.preventDefault(); toggleInspector(); }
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
