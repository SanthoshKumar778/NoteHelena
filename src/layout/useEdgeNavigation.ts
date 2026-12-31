import { useRef, useState, type PointerEvent } from "react";
import { navigation, type PageId } from "./navigation";

const edgeWidth = 28;
const intentDistance = 20;
const navigationDistance = 88;
const protectedTargets = "a, button, input, textarea, select, label, summary, dialog, [contenteditable], [draggable='true'], [role='button'], [role='slider']";

type Gesture = {
  pointerId: number;
  origin: PageId;
  edge: "left" | "right";
  destination: (typeof navigation)[number];
  x: number;
  y: number;
};

export function useEdgeNavigation(page: PageId) {
  const gesture = useRef<Gesture | null>(null);
  const [preview, setPreview] = useState<Gesture | null>(null);

  function start(event: PointerEvent<HTMLElement>) {
    if (!event.isPrimary || event.button !== 0 || event.defaultPrevented ||
        event.altKey || event.ctrlKey || event.metaKey || event.shiftKey ||
        !(event.target instanceof Element) || !event.currentTarget.contains(event.target) ||
        event.target.closest(protectedTargets)) return;

    const { left } = event.currentTarget.getBoundingClientRect();
    const x = event.clientX - left;
    const width = event.currentTarget.clientWidth;
    if (x < 0 || x >= width) return;
    const edge = x < edgeWidth ? "left" : x >= width - edgeWidth ? "right" : null;
    if (!edge) return;

    const index = navigation.findIndex((entry) => entry.id === page);
    const destination = navigation[index + (edge === "right" ? 1 : -1)];
    if (!destination) return;

    gesture.current = { pointerId: event.pointerId, origin: page, edge, destination, x: event.clientX, y: event.clientY };
    event.currentTarget.setPointerCapture(event.pointerId);
    if (event.pointerType === "mouse") event.preventDefault();
  }

  function reset(event: PointerEvent<HTMLElement>) {
    if (gesture.current?.pointerId !== event.pointerId) return;
    gesture.current = null;
    setPreview(null);
  }

  function move(event: PointerEvent<HTMLElement>) {
    const active = gesture.current;
    if (!active || active.pointerId !== event.pointerId) return;
    const { inward, vertical } = displacement(active, event);
    if ((vertical >= intentDistance && vertical >= Math.abs(inward)) || inward <= -intentDistance) {
      reset(event);
      return;
    }
    setPreview(inward >= intentDistance && inward > vertical ? active : null);
  }

  function finish(event: PointerEvent<HTMLElement>) {
    const active = gesture.current;
    if (!active || active.pointerId !== event.pointerId) return;
    reset(event);
    const { inward, vertical } = displacement(active, event);
    if (active.origin === page && inward >= navigationDistance && inward >= vertical * 1.5) {
      // Use the same hash navigation as the links so the unsaved-edit guard runs.
      window.location.hash = active.destination.id;
    }
  }

  return {
    preview: preview?.origin === page ? preview : null,
    handlers: {
      onPointerDown: start,
      onPointerMove: move,
      onPointerUp: finish,
      onPointerCancel: reset,
      onLostPointerCapture: reset,
    },
  };
}

function displacement(gesture: Gesture, event: PointerEvent<HTMLElement>) {
  const horizontal = event.clientX - gesture.x;
  return {
    inward: gesture.edge === "left" ? horizontal : -horizontal,
    vertical: Math.abs(event.clientY - gesture.y),
  };
}
