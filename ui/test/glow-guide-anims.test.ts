// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
// @vitest-environment jsdom

import { describe, expect, it } from "vitest";

import { createGuideScene, WINDOWS_GUIDE_SCENES } from "../src/glow-guide-anims";

const times = [...Array.from({ length: 101 }, (_, i) => i / 100), 0.83];

const opacity = (svg: SVGSVGElement, selector: string): number =>
  Number(svg.querySelector(selector)?.getAttribute("opacity") ?? "0");

describe("glow guide drawings follow microphone access", () => {
  it("never draw a day sky or a live microphone once access is refused", () => {
    for (const kind of WINDOWS_GUIDE_SCENES) {
      for (const dark of [false, true]) {
        const scene = createGuideScene(kind, { dark, micRefused: true });
        for (const [t, isStatic] of [[0, true] as const, ...times.map((t) => [t, false] as const)]) {
          scene.update(t, isStatic);
          expect(scene.svg.querySelector(".glow-sky-day")).toBeNull();
          expect(scene.svg.querySelector(".glow-sky-night")).not.toBeNull();
          if (scene.svg.querySelector(".glow-mic-slash")) {
            expect(opacity(scene.svg, ".glow-mic-slash")).toBe(1);
          }
        }
      }
    }
  });

  it("draw the day sky when access is allowed", () => {
    for (const kind of WINDOWS_GUIDE_SCENES) {
      const scene = createGuideScene(kind, { dark: false, micRefused: false });
      expect(scene.svg.querySelector(".glow-sky-day")).not.toBeNull();
      expect(scene.svg.querySelector(".glow-access-notice")).toBeNull();
    }
  });

  it("answer a refused request for voice with a notice, in the still frame and after the click", () => {
    const scene = createGuideScene("mode-voice-desktop", { dark: false, micRefused: true });
    scene.update(0, true);
    expect(opacity(scene.svg, ".glow-access-notice")).toBe(1);
    scene.update(0.2, false);
    expect(opacity(scene.svg, ".glow-access-notice")).toBe(0);
    scene.update(0.6, false);
    expect(opacity(scene.svg, ".glow-access-notice")).toBeGreaterThan(0);
  });
});
