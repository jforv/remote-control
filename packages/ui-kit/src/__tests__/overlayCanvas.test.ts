import { describe, expect, it, vi } from "vitest";
import type { OverlayFrameSnapshotDto } from "@slidedeck/shared-types";
import { computeTrailSegments, renderOverlayFrame } from "../utils/overlayCanvas.js";

function createMockContext() {
  const ops: string[] = [];
  const ctx = {
    fillStyle: "",
    strokeStyle: "",
    lineWidth: 1,
    lineCap: "butt",
    lineJoin: "miter",
    globalCompositeOperation: "source-over",
    clearRect: vi.fn(() => ops.push("clearRect")),
    fillRect: vi.fn(() => ops.push("fillRect")),
    beginPath: vi.fn(() => ops.push("beginPath")),
    moveTo: vi.fn(),
    lineTo: vi.fn(),
    arc: vi.fn(() => ops.push("arc")),
    fill: vi.fn(() => ops.push(`fill:${ctx.globalCompositeOperation}`)),
    stroke: vi.fn(() => ops.push("stroke")),
    save: vi.fn(() => ops.push("save")),
    restore: vi.fn(() => {
      ctx.globalCompositeOperation = "source-over";
      ops.push("restore");
    }),
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, raw: ctx, ops };
}

describe("computeTrailSegments", () => {
  it("produces monotonically increasing alpha and width toward the head", () => {
    const segments = computeTrailSegments(
      [
        { x: 0.1, y: 0.1, timestampUs: 0 },
        { x: 0.2, y: 0.2, timestampUs: 8333 },
        { x: 0.3, y: 0.3, timestampUs: 16666 },
        { x: 0.4, y: 0.4, timestampUs: 24999 },
      ],
      1000,
      500,
    );
    expect(segments).toHaveLength(3);
    expect(segments[0].alpha).toBeLessThan(segments[1].alpha);
    expect(segments[1].alpha).toBeLessThan(segments[2].alpha);
    expect(segments[0].lineWidth).toBeLessThan(segments[2].lineWidth);
    expect(segments[2].x2).toBeCloseTo(400);
    expect(segments[2].y2).toBeCloseTo(200);
  });
});

describe("renderOverlayFrame", () => {
  it("clears and skips drawing when Hidden", () => {
    const { ctx, raw, ops } = createMockContext();
    const snap: OverlayFrameSnapshotDto = {
      mode: "Hidden",
      pointer: null,
      spotlightRadius: 0.14,
      trail: [],
      committedStrokes: [],
      activeStroke: [],
    };
    renderOverlayFrame(ctx, 1920, 1080, snap);
    expect(raw.clearRect).toHaveBeenCalledWith(0, 0, 1920, 1080);
    expect(ops).toEqual(["clearRect"]);
  });

  it("renders spotlight dim mask with destination-out cutout", () => {
    const { ctx, ops } = createMockContext();
    const snap: OverlayFrameSnapshotDto = {
      mode: "Spotlight",
      pointer: { x: 0.5, y: 0.5 },
      spotlightRadius: 0.14,
      trail: [],
      committedStrokes: [],
      activeStroke: [],
    };
    renderOverlayFrame(ctx, 1920, 1080, snap);
    expect(ops).toContain("fillRect");
    expect(ops).toContain("fill:destination-out");
    expect(ops).toContain("restore");
  });

  it("renders laser trail and Catmull-Rom ink strokes", () => {
    const { ctx, raw } = createMockContext();
    const snap: OverlayFrameSnapshotDto = {
      mode: "Laser",
      pointer: { x: 0.6, y: 0.4 },
      spotlightRadius: 0.14,
      trail: [
        { x: 0.4, y: 0.4, timestampUs: 100 },
        { x: 0.5, y: 0.4, timestampUs: 200 },
        { x: 0.6, y: 0.4, timestampUs: 300 },
      ],
      committedStrokes: [
        [
          { x: 0.1, y: 0.1 },
          { x: 0.2, y: 0.2 },
        ],
      ],
      activeStroke: [
        { x: 0.3, y: 0.3 },
        { x: 0.4, y: 0.35 },
      ],
    };
    renderOverlayFrame(ctx, 1280, 720, snap);
    expect(raw.stroke).toHaveBeenCalled();
    expect(raw.arc).toHaveBeenCalledTimes(3);
  });
});
