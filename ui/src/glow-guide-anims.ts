// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// Inline-SVG schematic renderer for the four Windows `how glow works` scenes.
// Zero external dependencies and zero localized prose inside graphics.

const SVG_NS = "http://www.w3.org/2000/svg";

const SUN_BEAMS =
  "M16 2.5 Q17.058 5.008 18.59 7.257 A9.118 9.118 0 0 0 13.41 7.257 Q14.942 5.008 16 2.5 Z " +
  "M23.935 5.078 Q23.317 7.729 23.234 10.449 A9.118 9.118 0 0 0 19.044 7.405 Q21.605 6.485 23.935 5.078 Z " +
  "M28.839 11.828 Q26.781 13.609 25.115 15.761 A9.118 9.118 0 0 0 23.514 10.835 Q26.127 11.597 28.839 11.828 Z " +
  "M28.839 20.172 Q26.127 20.403 23.514 21.165 A9.118 9.118 0 0 0 25.115 16.239 Q26.781 18.391 28.839 20.172 Z " +
  "M23.935 26.922 Q21.605 25.515 19.044 24.595 A9.118 9.118 0 0 0 23.234 21.551 Q23.317 24.271 23.935 26.922 Z " +
  "M16 29.5 Q14.942 26.992 13.41 24.743 A9.118 9.118 0 0 0 18.59 24.743 Q17.058 26.992 16 29.5 Z " +
  "M8.065 26.922 Q8.683 24.271 8.766 21.551 A9.118 9.118 0 0 0 12.956 24.595 Q10.395 25.515 8.065 26.922 Z " +
  "M3.161 20.172 Q5.219 18.391 6.885 16.239 A9.118 9.118 0 0 0 8.486 21.165 Q5.873 20.403 3.161 20.172 Z " +
  "M3.161 11.828 Q5.873 11.597 8.486 10.835 A9.118 9.118 0 0 0 6.885 15.761 Q5.219 13.609 3.161 11.828 Z " +
  "M8.065 5.078 Q10.395 6.485 12.956 7.405 A9.118 9.118 0 0 0 8.766 10.449 Q8.683 7.729 8.065 5.078 Z";

export type GuideSceneKind =
  | "open-windows"
  | "mode-type-desktop"
  | "mode-voice-desktop"
  | "close-desktop";

export interface GuideSceneSpec {
  readonly vb: readonly [number, number, number, number];
  readonly dur: number;
}

export interface GuideSceneHandle {
  readonly svg: SVGSVGElement;
  readonly dur: number;
  update(t: number, isStatic: boolean): void;
}

export const INITIAL_MOUNT_OFFSET = 0.12;
export const MAX_FRAME_DT_MS = 80;

export const WINDOWS_GUIDE_SCENES: readonly GuideSceneKind[] = [
  "open-windows",
  "mode-type-desktop",
  "mode-voice-desktop",
  "close-desktop",
];

export const GUIDE_SCENE_SPECS: Record<GuideSceneKind, GuideSceneSpec> = {
  "open-windows": { vb: [0, 0, 240, 176], dur: 3800 },
  "mode-type-desktop": { vb: [0, 0, 240, 176], dur: 3600 },
  "mode-voice-desktop": { vb: [0, 0, 240, 176], dur: 3600 },
  "close-desktop": { vb: [0, 0, 240, 176], dur: 3500 },
};

let clipSeq = 0;

const clamp = (v: number, lo: number, hi: number): number => (v < lo ? lo : v > hi ? hi : v);
const lerp = (a: number, b: number, t: number): number => a + (b - a) * t;
const inv = (t: number, a: number, b: number): number => clamp((t - a) / (b - a), 0, 1);
const easeOut = (x: number): number => 1 - Math.pow(1 - clamp(x, 0, 1), 3);
const easeInOut = (x: number): number => {
  const t = clamp(x, 0, 1);
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
};

function el<K extends keyof SVGElementTagNameMap>(
  tag: K,
  attrs?: Record<string, string | number>,
  parent?: Element,
): SVGElementTagNameMap[K] {
  const node = document.createElementNS(SVG_NS, tag);
  if (attrs) {
    for (const [k, v] of Object.entries(attrs)) {
      node.setAttribute(k, String(v));
    }
  }
  if (parent) parent.appendChild(node);
  return node;
}

interface ScenePalette {
  bezel: string;
  bezelStroke: string;
  homeTile: string;
  homeTile2: string;
  barBg: string;
  barStroke: string;
  dayBg: string;
  dayWashA: string;
  dayWashB: string;
  dayStar: string;
  dayRipple: string;
  nightBg: string;
  nightStar: string;
  nightText: string;
  nightRipple: string;
  edgeGlow: string;
  touchStrokeDay: string;
  touchStrokeNight: string;
  cursorFill: string;
  cursorStroke: string;
  keyBg: string;
  keyBevel: string;
  keyStroke: string;
  keyInk: string;
  keyHitBg: string;
  keyHitStroke: string;
  keyHitInk: string;
  pipBg: string;
  pipStroke: string;
  pipOnBg: string;
  pipOnStroke: string;
  pipOnInk: string;
  pipOffInk: string;
  deskBg: string;
  deskWin: string;
  deskWinStroke: string;
  menuBg: string;
  menuStroke: string;
  menuHit: string;
  menuHitBar: string;
  menuBar: string;
  ink: string;
}

function palette(dark: boolean): ScenePalette {
  return dark
    ? {
        bezel: "#17120F",
        bezelStroke: "#6E6453",
        homeTile: "#3D3229",
        homeTile2: "#352B23",
        barBg: "#221C19",
        barStroke: "#484038",
        dayBg: "#FEFCF7",
        dayWashA: "rgba(255, 204, 51, 0.34)",
        dayWashB: "rgba(232, 145, 58, 0.14)",
        dayStar: "#D47616",
        dayRipple: "#E8913A",
        nightBg: "#02060E",
        nightStar: "#FCF3E4",
        nightText: "#FCF3E4",
        nightRipple: "rgba(252, 243, 228, 0.32)",
        edgeGlow: "rgba(232, 145, 58, 0.36)",
        touchStrokeDay: "#A15F17",
        touchStrokeNight: "#FCF3E4",
        cursorFill: "#1A1A1A",
        cursorStroke: "#FEFCF8",
        keyBg: "#332820",
        keyBevel: "#15100C",
        keyStroke: "#5C5147",
        keyInk: "#FCF3E4",
        keyHitBg: "#493524",
        keyHitStroke: "#F2A451",
        keyHitInk: "#FCF3E4",
        pipBg: "#2B231C",
        pipStroke: "#514840",
        pipOnBg: "#493524",
        pipOnStroke: "#F2A451",
        pipOnInk: "#F2A451",
        pipOffInk: "#B0A699",
        deskBg: "#1D1713",
        deskWin: "#2E251E",
        deskWinStroke: "#514840",
        menuBg: "#2B231C",
        menuStroke: "#5C5147",
        menuHit: "#493524",
        menuHitBar: "#F2A451",
        menuBar: "#7A6F62",
        ink: "#FCF3E4",
      }
    : {
        bezel: "#FEFCF8",
        bezelStroke: "#4A4239",
        homeTile: "#E5D8BF",
        homeTile2: "#ECDFC8",
        barBg: "#EFE4CF",
        barStroke: "#D5C6AA",
        dayBg: "#FEFCF7",
        dayWashA: "rgba(255, 204, 51, 0.34)",
        dayWashB: "rgba(232, 145, 58, 0.14)",
        dayStar: "#D47616",
        dayRipple: "#E8913A",
        nightBg: "#02060E",
        nightStar: "#FCF3E4",
        nightText: "#FCF3E4",
        nightRipple: "rgba(252, 243, 228, 0.32)",
        edgeGlow: "rgba(232, 145, 58, 0.36)",
        touchStrokeDay: "#A15F17",
        touchStrokeNight: "#FCF3E4",
        cursorFill: "#1A1A1A",
        cursorStroke: "#FEFCF8",
        keyBg: "#FEFCF8",
        keyBevel: "#D5C7AC",
        keyStroke: "#CFC0A4",
        keyInk: "#1A1A1A",
        keyHitBg: "#FBEFDD",
        keyHitStroke: "#B06A1A",
        keyHitInk: "#1A1A1A",
        pipBg: "#FEFCF8",
        pipStroke: "#DFD2B8",
        pipOnBg: "#FBEFDD",
        pipOnStroke: "#B06A1A",
        pipOnInk: "#A15F17",
        pipOffInk: "#6E6453",
        deskBg: "#E6DAC2",
        deskWin: "#FEFCF8",
        deskWinStroke: "#C9B99B",
        menuBg: "#FEFCF8",
        menuStroke: "#C9B99B",
        menuHit: "#FBEFDD",
        menuHitBar: "#B06A1A",
        menuBar: "#9B8F7E",
        ink: "#1A1A1A",
      };
}

function addSunMark(parent: Element, cx: number, cy: number, size: number, fill: string): void {
  const g = el(
    "g",
    { transform: `translate(${cx - size / 2}, ${cy - size / 2}) scale(${size / 27}) translate(-2.5, -2.5)` },
    parent,
  );
  el("path", { d: SUN_BEAMS, fill }, g);
  el("circle", { cx: 16, cy: 16, r: 6.5, fill: "none", stroke: fill, "stroke-width": 2.0 }, g);
}

interface GlowSky {
  ripple(phase: number, maxR: number): void;
}

function addGlowDaySky(
  parent: Element,
  x: number,
  y: number,
  w: number,
  h: number,
  p: ScenePalette,
  uid: number,
): GlowSky {
  const g = el("g", { class: "glow-sky-day" }, parent);
  const defs = el("defs", {}, g);
  const rg = el("radialGradient", { id: `gg-gd-${uid}`, cx: "50%", cy: "46%", r: "62%" }, defs);
  el("stop", { offset: "0%", "stop-color": p.dayWashA }, rg);
  el("stop", { offset: "56%", "stop-color": p.dayWashB }, rg);
  el("stop", { offset: "100%", "stop-color": "rgba(254,252,247,0)" }, rg);
  el("rect", { x, y, width: w, height: h, fill: p.dayBg }, g);
  el("rect", { x, y, width: w, height: h, fill: `url(#gg-gd-${uid})` }, g);
  const stars: readonly (readonly [number, number, number])[] = [
    [0.22, 0.28, 1.6],
    [0.74, 0.24, 1.3],
    [0.32, 0.68, 1.4],
    [0.78, 0.72, 1.7],
    [0.18, 0.56, 1.1],
    [0.62, 0.34, 1.1],
    [0.54, 0.78, 1.2],
  ];
  for (const [fx, fy, r] of stars) {
    el("circle", { cx: x + w * fx, cy: y + h * fy, r, fill: p.dayStar, opacity: 0.42 }, g);
  }
  const r1 = el(
    "circle",
    { cx: x + w * 0.5, cy: y + h * 0.5, r: 4, fill: "none", stroke: p.dayRipple, "stroke-width": 1.5, opacity: 0 },
    g,
  );
  const r2 = el(
    "circle",
    { cx: x + w * 0.5, cy: y + h * 0.5, r: 4, fill: "none", stroke: p.dayRipple, "stroke-width": 1.2, opacity: 0 },
    g,
  );
  const set = (c: SVGCircleElement, ph: number, maxR: number): void => {
    if (ph <= 0 || ph >= 1) {
      c.setAttribute("opacity", "0");
      return;
    }
    const e = easeOut(ph);
    c.setAttribute("r", (6 + e * (maxR - 6)).toFixed(1));
    c.setAttribute("opacity", (Math.sin(ph * Math.PI) * 0.62).toFixed(3));
  };
  return {
    ripple(phase: number, maxR: number): void {
      set(r1, phase, maxR);
      set(r2, phase - 0.34, maxR);
    },
  };
}

// Every scene paints its glow screen through here. A day sky means the microphone is
// taking in, so a refused microphone never gets one.
function addGlowSky(
  parent: Element,
  x: number,
  y: number,
  w: number,
  h: number,
  p: ScenePalette,
  uid: number,
  micRefused: boolean,
): GlowSky {
  if (!micRefused) return addGlowDaySky(parent, x, y, w, h, p, uid);
  addGlowNightSky(parent, x, y, w, h, p);
  return { ripple(): void {} };
}

// A text-free notice: a long bar for the message and a short one for the way out.
function addAccessNotice(parent: Element, x: number, y: number, w: number, h: number) {
  const g = el("g", { class: "glow-access-notice", opacity: 0 }, parent);
  el("rect", { x, y, width: w, height: h, rx: 4, fill: "rgba(30, 25, 22, 0.92)", stroke: "#514840", "stroke-width": 0.9 }, g);
  const inner = w - 10;
  const action = Math.max(inner * 0.3, 8);
  const message = Math.max(inner - action - 4.5, 8);
  const barY = y + (h - 2.4) / 2;
  el("rect", { x: x + 5, y: barY, width: message, height: 2.4, rx: 1.2, fill: "#FCF3E4", opacity: 0.85 }, g);
  el("rect", { x: x + 5 + message + 4.5, y: barY, width: action, height: 2.4, rx: 1.2, fill: "#F2A451", opacity: 0.95 }, g);
  return {
    setOpacity(v: number): void {
      g.setAttribute("opacity", clamp(v, 0, 1).toFixed(3));
    },
  };
}

function addGlowNightSky(parent: Element, x: number, y: number, w: number, h: number, p: ScenePalette): void {
  const g = el("g", { class: "glow-sky-night" }, parent);
  el("rect", { x, y, width: w, height: h, fill: p.nightBg }, g);
  const stars: readonly (readonly [number, number, number, number])[] = [
    [0.16, 0.2, 1.1, 0.55],
    [0.34, 0.14, 0.9, 0.4],
    [0.68, 0.18, 1.2, 0.6],
    [0.84, 0.28, 0.95, 0.45],
    [0.2, 0.44, 1.0, 0.38],
    [0.82, 0.52, 1.1, 0.5],
    [0.28, 0.72, 0.9, 0.4],
    [0.72, 0.76, 1.0, 0.45],
  ];
  for (const [fx, fy, r, op] of stars) {
    el("circle", { cx: x + w * fx, cy: y + h * fy, r, fill: p.nightStar, opacity: op }, g);
  }
}

function addCursor(parent: Element, p: ScenePalette) {
  const g = el("g", { opacity: 0 }, parent);
  const ripple = el(
    "circle",
    { cx: 0, cy: 0, r: 3, fill: "none", stroke: p.touchStrokeDay, "stroke-width": 1.5, opacity: 0 },
    g,
  );
  const ptr = el(
    "path",
    {
      d: "M0 0 L0 12.2 L3.1 9.5 L5.3 14.1 L7.1 13.2 L4.9 8.7 L8.8 8.6 Z",
      fill: p.cursorFill,
      stroke: p.cursorStroke,
      "stroke-width": 1.25,
      "stroke-linejoin": "round",
    },
    g,
  );
  return {
    set(x: number, y: number, op: number, scale: number, ripPhase: number, onNight: boolean): void {
      g.setAttribute("transform", `translate(${x.toFixed(1)}, ${y.toFixed(1)})`);
      g.setAttribute("opacity", clamp(op, 0, 1).toFixed(3));
      ptr.setAttribute("transform", `scale(${scale.toFixed(3)})`);
      ripple.setAttribute("stroke", onNight ? p.touchStrokeNight : p.touchStrokeDay);
      if (ripPhase > 0 && ripPhase < 1) {
        ripple.setAttribute("r", (2 + easeOut(ripPhase) * 12).toFixed(1));
        ripple.setAttribute("opacity", ((1 - ripPhase) * 0.72).toFixed(3));
      } else {
        ripple.setAttribute("opacity", "0");
      }
    },
  };
}

function addKeycap(parent: Element, x: number, y: number, w: number, h: number, label: string, p: ScenePalette) {
  const g = el("g", {}, parent);
  const bevel = el("rect", { x, y: y + 2.5, width: w, height: h, rx: 4.5, fill: p.keyBevel }, g);
  const cap = el("rect", { x, y, width: w, height: h, rx: 4.5, fill: p.keyBg, stroke: p.keyStroke, "stroke-width": 1.1 }, g);
  const txt = el(
    "text",
    {
      x: x + w / 2,
      y: y + h / 2 + 0.5,
      "text-anchor": "middle",
      "dominant-baseline": "central",
      fill: p.keyInk,
      "font-family": '"Segoe UI", system-ui, sans-serif',
      "font-size": label.length > 2 ? "8.5" : "10.5",
      "font-weight": "600",
    },
    g,
  );
  txt.textContent = label;
  return {
    setPressed(pressed: number): void {
      const pr = clamp(pressed, 0, 1);
      const dy = pr * 2.0;
      cap.setAttribute("y", (y + dy).toFixed(2));
      txt.setAttribute("y", (y + h / 2 + 0.5 + dy).toFixed(2));
      bevel.setAttribute("opacity", (1 - pr * 0.55).toFixed(2));
      const hit = pr > 0.35;
      cap.setAttribute("fill", hit ? p.keyHitBg : p.keyBg);
      cap.setAttribute("stroke", hit ? p.keyHitStroke : p.keyStroke);
      txt.setAttribute("fill", hit ? p.keyHitInk : p.keyInk);
    },
  };
}

function addKeycapRow(parent: Element, cx: number, y: number, labels: readonly string[], p: ScenePalette) {
  const h = 20;
  const gap = 5;
  const widths = labels.map((l) => (l.length >= 6 ? 46 : l.length >= 4 ? 34 : l.length === 3 ? 28 : 22));
  const total = widths.reduce((a, b) => a + b, 0) + gap * (labels.length - 1);
  let cur = cx - total / 2;
  const caps = labels.map((l, i) => {
    const c = addKeycap(parent, cur, y, widths[i], h, l, p);
    cur += widths[i] + gap;
    return c;
  });
  return {
    setPressed(v: number): void {
      for (const c of caps) c.setPressed(v);
    },
  };
}

// External schematic mic-state pip drawn outside the device frame.
function addMicPip(parent: Element, cx: number, cy: number, p: ScenePalette) {
  const g = el("g", {}, parent);
  const pill = el(
    "rect",
    { x: cx - 14, y: cy - 10, width: 28, height: 20, rx: 10, fill: p.pipOnBg, stroke: p.pipOnStroke, "stroke-width": 1.2 },
    g,
  );
  const micBody = el("rect", { x: cx - 2.3, y: cy - 5.2, width: 4.6, height: 7.4, rx: 2.3, fill: p.pipOnInk }, g);
  const micArc = el(
    "path",
    { d: `M${cx - 4.4} ${cy - 0.5} A4.4 4.4 0 0 0 ${cx + 4.4} ${cy - 0.5}`, fill: "none", stroke: p.pipOnInk, "stroke-width": 1.3, "stroke-linecap": "round" },
    g,
  );
  const micStem = el(
    "line",
    { x1: cx, y1: cy + 3.9, x2: cx, y2: cy + 6.0, stroke: p.pipOnInk, "stroke-width": 1.3, "stroke-linecap": "round" },
    g,
  );
  const slash = el(
    "line",
    { class: "glow-mic-slash", x1: cx - 5.8, y1: cy + 5.6, x2: cx + 5.8, y2: cy - 5.6, stroke: p.pipOffInk, "stroke-width": 1.6, "stroke-linecap": "round", opacity: 0 },
    g,
  );
  return {
    setMuted(muted: boolean): void {
      pill.setAttribute("fill", muted ? p.pipBg : p.pipOnBg);
      pill.setAttribute("stroke", muted ? p.pipStroke : p.pipOnStroke);
      const col = muted ? p.pipOffInk : p.pipOnInk;
      micBody.setAttribute("fill", col);
      micArc.setAttribute("stroke", col);
      micStem.setAttribute("stroke", col);
      slash.setAttribute("opacity", muted ? "1" : "0");
    },
  };
}

function addDesktopShell(svg: SVGSVGElement, cx: number, cy: number, w: number, h: number, p: ScenePalette, uid: number) {
  const x = cx - w / 2;
  const y = cy - h / 2;
  const r = 8;
  el("rect", { x: cx - 12, y: y + h + 2.5, width: 24, height: 6, rx: 1, fill: p.bezelStroke, opacity: 0.35 }, svg);
  el("rect", { x: cx - 26, y: y + h + 8, width: 52, height: 2.6, rx: 1.3, fill: p.bezelStroke, opacity: 0.5 }, svg);
  el("rect", { x: x - 2.5, y: y - 2.5, width: w + 5, height: h + 5, rx: r + 2, fill: p.bezel, stroke: p.bezelStroke, "stroke-width": 2 }, svg);
  const defs = el("defs", {}, svg);
  const cp = el("clipPath", { id: `gg-sc-${uid}` }, defs);
  el("rect", { x, y, width: w, height: h, rx: r }, cp);
  const screen = el("g", { "clip-path": `url(#gg-sc-${uid})` }, svg);
  return { x, y, w, h, screen };
}

export function createGuideScene(
  kind: GuideSceneKind,
  opts: { dark: boolean; micRefused: boolean },
): GuideSceneHandle {
  const spec = GUIDE_SCENE_SPECS[kind];
  const p = palette(opts.dark);
  const micRefused = opts.micRefused;
  const uid = ++clipSeq;
  const svg = el("svg", {
    viewBox: spec.vb.join(" "),
    width: "100%",
    height: "100%",
    "aria-hidden": "true",
    focusable: "false",
    class: "glow-anim-svg",
  });

  if (kind === "open-windows") {
    const sh = addDesktopShell(svg, 120, 74, 174, 108, p, uid);
    el("rect", { x: sh.x, y: sh.y, width: sh.w, height: sh.h, fill: p.deskBg }, sh.screen);
    el("rect", { x: sh.x + 28, y: sh.y + 22, width: 102, height: 64, rx: 5, fill: p.deskWin, stroke: p.deskWinStroke, "stroke-width": 1 }, sh.screen);
    el("rect", { x: sh.x + 36, y: sh.y + 32, width: 32, height: 4, rx: 2, fill: p.homeTile }, sh.screen);
    el("rect", { x: sh.x + 36, y: sh.y + 42, width: 84, height: 22, rx: 3, fill: p.homeTile2 }, sh.screen);

    const barH = 14;
    const barY = sh.y + sh.h - barH;
    el("rect", { x: sh.x, y: barY, width: sh.w, height: barH, fill: p.barBg }, sh.screen);
    el("line", { x1: sh.x, y1: barY, x2: sh.x + sh.w, y2: barY, stroke: p.barStroke, "stroke-width": 0.9 }, sh.screen);
    const sunX = sh.x + sh.w - 18;
    const sunY = barY + barH / 2;
    const sunHalo = el("circle", { cx: sunX, cy: sunY, r: 6.5, fill: p.menuHit, opacity: 0 }, sh.screen);
    addSunMark(sh.screen, sunX, sunY, 9.5, p.ink);

    const mw = 54;
    const mh = 34;
    const mx = sh.x + sh.w - mw - 6;
    const my = barY - mh - 3;
    const menu = el("g", { opacity: 0 }, sh.screen);
    el("rect", { x: mx, y: my, width: mw, height: mh, rx: 4.5, fill: p.menuBg, stroke: p.menuStroke, "stroke-width": 1 }, menu);
    const rowHit = el("rect", { x: mx + 3, y: my + 3, width: mw - 6, height: 10, rx: 2.5, fill: p.menuHit, opacity: 0 }, menu);
    el("rect", { x: mx + 7, y: my + 6.5, width: 30, height: 3, rx: 1.5, fill: p.menuHitBar }, menu);
    el("line", { x1: mx + 5, y1: my + 16, x2: mx + mw - 5, y2: my + 16, stroke: p.barStroke, "stroke-width": 0.7 }, menu);
    el("rect", { x: mx + 7, y: my + 20, width: 22, height: 2.8, rx: 1.4, fill: p.menuBar, opacity: 0.7 }, menu);
    el("rect", { x: mx + 7, y: my + 26, width: 32, height: 2.8, rx: 1.4, fill: p.menuBar, opacity: 0.55 }, menu);

    const glowWrap = el("g", { opacity: 0 }, sh.screen);
    const sky = addGlowSky(glowWrap, sh.x, sh.y, sh.w, sh.h, p, uid, micRefused);
    const cursor = addCursor(svg, p);
    const keys = addKeycapRow(svg, 120, 148, ["Ctrl", "G"], p);
    const rowCx = mx + mw * 0.52;
    const rowCy = my + 8;

    return {
      svg,
      dur: spec.dur,
      update(t: number, isStatic: boolean): void {
        if (isStatic) {
          menu.setAttribute("opacity", "1");
          rowHit.setAttribute("opacity", "1");
          sunHalo.setAttribute("opacity", "1");
          glowWrap.setAttribute("opacity", "0");
          cursor.set(rowCx, rowCy, 1, 0.96, 0.35, false);
          keys.setPressed(0);
          return;
        }
        const move1 = easeInOut(inv(t, 0.08, 0.22));
        const click1 = inv(t, 0.22, 0.30);
        const menuIn = easeOut(inv(t, 0.24, 0.30));
        const move2 = easeInOut(inv(t, 0.30, 0.39));
        const click2 = inv(t, 0.39, 0.46);
        const openGlow = easeOut(inv(t, 0.43, 0.52));
        const reset = easeInOut(inv(t, 0.82, 0.90));
        const startX = sh.x + sh.w * 0.55;
        const startY = sh.y + sh.h * 0.52;
        const cx = lerp(lerp(startX, sunX, move1), rowCx, move2);
        const cy = lerp(lerp(startY, sunY, move1), rowCy, move2);
        const pressDip = (click1 > 0 && click1 < 0.5) || (click2 > 0 && click2 < 0.5) ? 0.88 : 1;
        const curOp = easeOut(inv(t, 0.05, 0.12)) * (1 - openGlow * 0.85) * (1 - reset);
        cursor.set(cx, cy, curOp, pressDip, click2 > 0 ? click2 : click1, false);
        sunHalo.setAttribute("opacity", (menuIn * (1 - openGlow)).toFixed(3));
        menu.setAttribute("opacity", (menuIn * (1 - openGlow)).toFixed(3));
        rowHit.setAttribute("opacity", easeOut(inv(t, 0.34, 0.40)).toFixed(3));
        glowWrap.setAttribute("opacity", (openGlow * (1 - reset)).toFixed(3));
        sky.ripple(inv(t, 0.48, 0.82), 54);
        keys.setPressed(0);
      },
    };
  }

  if (kind === "mode-type-desktop") {
    const sh = addDesktopShell(svg, 120, 74, 174, 108, p, uid);
    const sky = addGlowSky(sh.screen, sh.x, sh.y, sh.w, sh.h, p, uid, micRefused);
    const nightWrap = el("g", { opacity: 0 }, sh.screen);
    addGlowNightSky(nightWrap, sh.x, sh.y, sh.w, sh.h, p);
    const nRip = el("circle", { cx: 120, cy: 72, r: 4, fill: "none", stroke: p.nightRipple, "stroke-width": 1.2, opacity: 0 }, nightWrap);
    const l1 = el("rect", { x: 120, y: 66, width: 0, height: 4, rx: 2, fill: p.nightText, opacity: 0.9 }, nightWrap);
    const l2 = el("rect", { x: 120, y: 76, width: 0, height: 4, rx: 2, fill: p.nightText, opacity: 0.72 }, nightWrap);
    const caret = el("rect", { x: 120, y: 64, width: 1.5, height: 9, rx: 0.75, fill: p.nightText }, nightWrap);
    const k1 = addKeycap(svg, 86, 148, 20, 18, "", p);
    const k2 = addKeycap(svg, 110, 148, 20, 18, "", p);
    const k3 = addKeycap(svg, 134, 148, 20, 18, "", p);
    const mic = addMicPip(svg, 194, 157, p);
    const cursor = addCursor(svg, p);

    return {
      svg,
      dur: spec.dur,
      update(t: number, isStatic: boolean): void {
        if (isStatic) {
          nightWrap.setAttribute("opacity", "1");
          nRip.setAttribute("opacity", "0");
          l1.setAttribute("x", "92");
          l1.setAttribute("width", "56");
          l2.setAttribute("x", "104");
          l2.setAttribute("width", "32");
          caret.setAttribute("x", "139");
          caret.setAttribute("y", "74");
          caret.setAttribute("opacity", "1");
          k1.setPressed(0);
          k2.setPressed(0.95);
          k3.setPressed(0);
          mic.setMuted(true);
          cursor.set(120, 74, 0, 1, 0, true);
          sky.ripple(0, 52);
          return;
        }
        const reset = easeInOut(inv(t, 0.80, 0.92));
        const isNight = t >= 0.28 && reset < 0.5;
        nightWrap.setAttribute("opacity", isNight ? (1 - inv(t, 0.80, 0.86)).toFixed(3) : "0");
        mic.setMuted(isNight || micRefused);
        if (!isNight) {
          sky.ripple(inv(t, 0.0, 0.28), 52);
          k1.setPressed(0);
          k2.setPressed(0);
          k3.setPressed(0);
        } else {
          sky.ripple(0, 52);
          const w1 = easeOut(inv(t, 0.30, 0.48)) * 68;
          const w2 = easeOut(inv(t, 0.50, 0.64)) * 44;
          l1.setAttribute("width", w1.toFixed(1));
          l1.setAttribute("x", (120 - w1 / 2).toFixed(1));
          l2.setAttribute("width", w2.toFixed(1));
          l2.setAttribute("x", (120 - w2 / 2).toFixed(1));
          const on2 = w2 > 0.5;
          const cx = on2 ? 120 + w2 / 2 + 2 : 120 + w1 / 2 + 2;
          const cy = on2 ? 74 : 64;
          caret.setAttribute("x", cx.toFixed(1));
          caret.setAttribute("y", cy.toFixed(1));
          caret.setAttribute("opacity", Math.sin(t * 40) > -0.25 ? "0.95" : "0.2");
          const rph = inv(t, 0.34, 0.58);
          nRip.setAttribute("cx", cx.toFixed(1));
          nRip.setAttribute("cy", (cy + 4).toFixed(1));
          nRip.setAttribute("r", (4 + easeOut(rph) * 34).toFixed(1));
          nRip.setAttribute("opacity", (Math.sin(rph * Math.PI) * 0.42).toFixed(3));
          k1.setPressed(Math.sin(inv(t, 0.30, 0.40) * Math.PI));
          k2.setPressed(Math.sin(inv(t, 0.40, 0.50) * Math.PI));
          k3.setPressed(Math.sin(inv(t, 0.50, 0.60) * Math.PI));
        }
        const m = easeInOut(inv(t, 0.14, 0.25));
        const click = inv(t, 0.25, 0.33);
        const cOp = easeOut(inv(t, 0.10, 0.16)) * (1 - easeOut(inv(t, 0.32, 0.40)));
        cursor.set(lerp(154, 120, m), lerp(96, 72, m), cOp, click > 0 && click < 0.45 ? 0.88 : 1, click, isNight || micRefused);
      },
    };
  }

  if (kind === "mode-voice-desktop") {
    const sh = addDesktopShell(svg, 120, 74, 174, 108, p, uid);
    const sky = addGlowSky(sh.screen, sh.x, sh.y, sh.w, sh.h, p, uid, micRefused);
    const nightWrap = el("g", {}, sh.screen);
    addGlowNightSky(nightWrap, sh.x, sh.y, sh.w, sh.h, p);
    el("rect", { x: 90, y: 66, width: 60, height: 4, rx: 2, fill: p.nightText, opacity: 0.85 }, nightWrap);
    el("rect", { x: 102, y: 76, width: 36, height: 4, rx: 2, fill: p.nightText, opacity: 0.68 }, nightWrap);
    const edgeRing = el(
      "rect",
      { x: sh.x + 8, y: sh.y + 8, width: sh.w - 16, height: sh.h - 16, rx: 4, fill: "none", stroke: p.edgeGlow, "stroke-width": 16, opacity: 0 },
      nightWrap,
    );
    // Refused, asking for voice stays in typing and shows a notice.
    const notice = micRefused ? addAccessNotice(sh.screen, sh.x + sh.w / 2 - 36, sh.y + 8, 72, 14) : null;
    const keys = addKeycapRow(svg, 108, 148, ["Ctrl", "Shift", "M"], p);
    const mic = addMicPip(svg, 194, 157, p);
    const cursor = addCursor(svg, p);

    return {
      svg,
      dur: spec.dur,
      update(t: number, isStatic: boolean): void {
        if (isStatic) {
          nightWrap.setAttribute("opacity", "1");
          edgeRing.setAttribute("opacity", "0.78");
          cursor.set(sh.x + 11, sh.y + sh.h * 0.48, 1, 0.94, 0.35, true);
          keys.setPressed(0);
          mic.setMuted(micRefused);
          notice?.setOpacity(1);
          sky.ripple(0, 54);
          return;
        }
        const reset = easeInOut(inv(t, 0.80, 0.92));
        const isDay = !micRefused && t >= 0.34 && reset < 0.5;
        nightWrap.setAttribute("opacity", isDay ? "0" : "1");
        mic.setMuted(!isDay);
        const edgeFade = micRefused ? 1 - easeOut(inv(t, 0.38, 0.46)) : isDay ? 0 : 1;
        const edgeGlow = easeOut(inv(t, 0.14, 0.24)) * edgeFade;
        edgeRing.setAttribute("opacity", (edgeGlow * 0.82).toFixed(3));
        notice?.setOpacity(easeOut(inv(t, 0.38, 0.46)) * (1 - easeOut(inv(t, 0.72, 0.80))));
        sky.ripple(isDay ? inv(t, 0.35, 0.78) : 0, 54);
        const m = easeInOut(inv(t, 0.16, 0.30));
        const click = inv(t, 0.30, 0.38);
        const cOp = easeOut(inv(t, 0.10, 0.18)) * (1 - easeOut(inv(t, 0.42, 0.52)));
        cursor.set(lerp(sh.x + 56, sh.x + 10, m), lerp(sh.y + 66, sh.y + 54, m), cOp, click > 0 && click < 0.45 ? 0.88 : 1, click, !isDay);
        keys.setPressed(0);
      },
    };
  }

  // close-desktop
  const sh = addDesktopShell(svg, 120, 74, 174, 108, p, uid);
  el("rect", { x: sh.x, y: sh.y, width: sh.w, height: sh.h, fill: p.deskBg }, sh.screen);
  el("rect", { x: sh.x + 28, y: sh.y + 22, width: 102, height: 64, rx: 5, fill: p.deskWin, stroke: p.deskWinStroke, "stroke-width": 1 }, sh.screen);
  el("rect", { x: sh.x + 36, y: sh.y + 34, width: 34, height: 4, rx: 2, fill: p.homeTile }, sh.screen);

  const glowWrap = el("g", {}, sh.screen);
  const sky = addGlowSky(glowWrap, sh.x, sh.y, sh.w, sh.h, p, uid, micRefused);
  const bx = sh.x + sh.w - 13;
  const by = sh.y + 13;
  const closeBtn = el("g", { opacity: 0 }, glowWrap);
  el("circle", { cx: bx, cy: by, r: 7.5, fill: "#FEFCF7", stroke: "#D5C6AA", "stroke-width": 1 }, closeBtn);
  el("line", { x1: bx - 2.8, y1: by - 2.8, x2: bx + 2.8, y2: by + 2.8, stroke: "#1A1A1A", "stroke-width": 1.4, "stroke-linecap": "round" }, closeBtn);
  el("line", { x1: bx + 2.8, y1: by - 2.8, x2: bx - 2.8, y2: by + 2.8, stroke: "#1A1A1A", "stroke-width": 1.4, "stroke-linecap": "round" }, closeBtn);

  const cursor = addCursor(svg, p);
  const keys = addKeycapRow(svg, 120, 148, ["esc", "Ctrl+W"], p);

  return {
    svg,
    dur: spec.dur,
    update(t: number, isStatic: boolean): void {
      if (isStatic) {
        glowWrap.setAttribute("opacity", "1");
        closeBtn.setAttribute("opacity", "1");
        cursor.set(bx, by, 1, 0.94, 0.3, micRefused);
        keys.setPressed(0);
        sky.ripple(0, 48);
        return;
      }
      const m = easeInOut(inv(t, 0.14, 0.32));
      const reveal = easeOut(inv(t, 0.24, 0.34));
      const click = inv(t, 0.36, 0.44);
      const dismiss = easeOut(inv(t, 0.40, 0.50));
      const reset = easeInOut(inv(t, 0.80, 0.92));
      const gOp = clamp(1 - dismiss + reset * dismiss, 0, 1);
      glowWrap.setAttribute("opacity", gOp.toFixed(3));
      closeBtn.setAttribute("opacity", (reveal * (1 - dismiss)).toFixed(3));
      sky.ripple(inv(t, 0.0, 0.30), 48);
      const cOp = easeOut(inv(t, 0.10, 0.16)) * (1 - easeOut(inv(t, 0.46, 0.56)));
      cursor.set(lerp(sh.x + 116, bx, m), lerp(sh.y + 62, by, m), cOp, click > 0 && click < 0.45 ? 0.86 : 1, click, micRefused && gOp > 0.5);
      keys.setPressed(0);
    },
  };
}

export function createPauseIconSvg(paused: boolean): SVGSVGElement {
  const svg = el("svg", { width: 11, height: 11, viewBox: "0 0 12 12", "aria-hidden": "true", focusable: "false" });
  if (paused) {
    el("path", { d: "M3 1.8 L10 6 L3 10.2 Z", fill: "currentColor" }, svg);
  } else {
    el("rect", { x: 2.2, y: 2, width: 2.6, height: 8, rx: 0.8, fill: "currentColor" }, svg);
    el("rect", { x: 7.2, y: 2, width: 2.6, height: 8, rx: 0.8, fill: "currentColor" }, svg);
  }
  return svg;
}
