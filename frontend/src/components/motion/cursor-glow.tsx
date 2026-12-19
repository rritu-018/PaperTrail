"use client";

import { useEffect, useRef } from "react";

type SpotElement = HTMLElement & {
  _spotReset?: () => void;
};

/**
 * One global pointer listener powers three effects:
 * 1. a soft light that trails the cursor across the page,
 * 2. a spotlight inside any element marked `data-spotlight`,
 * 3. a shadow that shifts away from the pointer on `spotlight-shadow`.
 * All motion is skipped for touch devices and reduced-motion users.
 */
export function CursorGlow() {
  const glowRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    if (window.matchMedia("(hover: none)").matches) return;

    const glow = glowRef.current;
    if (!glow) return;

    let targetX = window.innerWidth / 2;
    let targetY = window.innerHeight / 3;
    let x = targetX;
    let y = targetY;
    let frame = 0;
    let active = false;

    const render = () => {
      x += (targetX - x) * 0.14;
      y += (targetY - y) * 0.14;
      glow.style.transform = `translate3d(${x}px, ${y}px, 0)`;
      const settled = Math.abs(targetX - x) < 0.4 && Math.abs(targetY - y) < 0.4;
      frame = settled ? 0 : window.requestAnimationFrame(render);
    };

    const updateSpot = (event: PointerEvent, element: SpotElement, isLeave: boolean) => {
      if (isLeave) {
        element.style.setProperty("--spot", "0");
        element.style.setProperty("--sx", "0px");
        element.style.setProperty("--sy", "0px");
        element.style.setProperty("--nx", "0");
        element.style.setProperty("--ny", "0");
        return;
      }
      const rect = element.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) return;
      const px = event.clientX - rect.left;
      const py = event.clientY - rect.top;
      const nx = px / rect.width - 0.5;
      const ny = py / rect.height - 0.5;
      element.style.setProperty("--mx", `${px}px`);
      element.style.setProperty("--my", `${py}px`);
      element.style.setProperty("--spot", "1");
      element.style.setProperty("--sx", `${nx * -22}px`);
      element.style.setProperty("--sy", `${ny * -22}px`);
      element.style.setProperty("--nx", nx.toFixed(3));
      element.style.setProperty("--ny", ny.toFixed(3));
    };

    const onPointerMove = (event: PointerEvent) => {
      targetX = event.clientX;
      targetY = event.clientY;
      if (!active) {
        active = true;
        x = targetX;
        y = targetY;
        glow.style.opacity = "1";
      }
      if (!frame) frame = window.requestAnimationFrame(render);

      const target = event.target instanceof Element ? event.target : null;
      const spot = target?.closest<SpotElement>("[data-spotlight]") ?? null;
      if (spot) updateSpot(event, spot, false);
    };

    const onPointerOver = (event: PointerEvent) => {
      const target = event.target instanceof Element ? event.target : null;
      const next = target?.closest<SpotElement>("[data-spotlight]") ?? null;
      const from = event.relatedTarget instanceof Element ? event.relatedTarget : null;
      const previous = from?.closest<SpotElement>("[data-spotlight]") ?? null;
      if (previous && previous !== next) updateSpot(event, previous, true);
    };

    const onPointerLeave = () => {
      active = false;
      glow.style.opacity = "0";
    };

    window.addEventListener("pointermove", onPointerMove, { passive: true });
    window.addEventListener("pointerover", onPointerOver, { passive: true });
    document.documentElement.addEventListener("pointerleave", onPointerLeave);

    return () => {
      if (frame) window.cancelAnimationFrame(frame);
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerover", onPointerOver);
      document.documentElement.removeEventListener("pointerleave", onPointerLeave);
    };
  }, []);

  return (
    <div className="cursor-glow" ref={glowRef} aria-hidden data-motion="cursor-glow" />
  );
}
