import type { OverlayFrameSnapshotDto, Point2D } from "@slidedeck/shared-types";

export interface TrailSegment {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  alpha: number;
  lineWidth: number;
}

/**
 * Converts a normalized laser trail (`RingBuffer<TrailPoint, 32>`) into tapered fading line segments.
 */
export function computeTrailSegments(
  trail: ReadonlyArray<{ x: number; y: number; timestampUs: number }>,
  width: number,
  height: number,
): TrailSegment[] {
  if (trail.length < 2) {
    return [];
  }
  const segments: TrailSegment[] = [];
  const total = trail.length - 1;
  for (let i = 0; i < total; i++) {
    const progress = (i + 1) / total;
    const p1 = trail[i];
    const p2 = trail[i + 1];
    segments.push({
      x1: p1.x * width,
      y1: p1.y * height,
      x2: p2.x * width,
      y2: p2.y * height,
      alpha: 0.06 + progress * 0.79,
      lineWidth: 2 + progress * 6,
    });
  }
  return segments;
}

function drawStrokePolyline(
  ctx: CanvasRenderingContext2D,
  stroke: ReadonlyArray<Point2D>,
  width: number,
  height: number,
  color: string,
  lineWidth: number,
): void {
  if (stroke.length < 2) {
    return;
  }
  ctx.beginPath();
  ctx.moveTo(stroke[0].x * width, stroke[0].y * height);
  for (let i = 1; i < stroke.length; i++) {
    ctx.lineTo(stroke[i].x * width, stroke[i].y * height);
  }
  ctx.strokeStyle = color;
  ctx.lineWidth = lineWidth;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.stroke();
}

function renderInkStrokes(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  committedStrokes: ReadonlyArray<ReadonlyArray<Point2D>>,
  activeStroke: ReadonlyArray<Point2D>,
): void {
  for (const stroke of committedStrokes) {
    drawStrokePolyline(ctx, stroke, width, height, "rgba(9, 9, 11, 0.55)", 7);
    drawStrokePolyline(ctx, stroke, width, height, "#facc15", 3.5);
  }
  if (activeStroke.length >= 2) {
    drawStrokePolyline(ctx, activeStroke, width, height, "rgba(9, 9, 11, 0.55)", 7);
    drawStrokePolyline(ctx, activeStroke, width, height, "#facc15", 3.5);
  }
}

/**
 * Renders a complete `OverlayFrameSnapshotDto` onto a 2D canvas with zero per-frame allocations
 * retained across frames.
 */
export function renderOverlayFrame(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  snap: OverlayFrameSnapshotDto,
): void {
  ctx.clearRect(0, 0, width, height);

  if (snap.mode === "Hidden") {
    return;
  }

  renderInkStrokes(ctx, width, height, snap.committedStrokes, snap.activeStroke);

  if (snap.mode === "Spotlight" && snap.pointer) {
    const cx = snap.pointer.x * width;
    const cy = snap.pointer.y * height;
    const radius = Math.max(12, snap.spotlightRadius * Math.min(width, height));

    ctx.fillStyle = "rgba(0, 0, 0, 0.62)";
    ctx.fillRect(0, 0, width, height);

    ctx.save();
    ctx.globalCompositeOperation = "destination-out";
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.fillStyle = "rgba(0, 0, 0, 1)";
    ctx.fill();
    ctx.restore();

    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.strokeStyle = "rgba(255, 255, 255, 0.35)";
    ctx.lineWidth = 2;
    ctx.stroke();
    return;
  }

  if (snap.mode === "Laser") {
    const segments = computeTrailSegments(snap.trail, width, height);
    ctx.lineCap = "round";
    for (const seg of segments) {
      ctx.beginPath();
      ctx.moveTo(seg.x1, seg.y1);
      ctx.lineTo(seg.x2, seg.y2);
      ctx.strokeStyle = `rgba(239, 68, 68, ${seg.alpha.toFixed(3)})`;
      ctx.lineWidth = seg.lineWidth;
      ctx.stroke();
    }

    if (snap.pointer) {
      const px = snap.pointer.x * width;
      const py = snap.pointer.y * height;

      ctx.beginPath();
      ctx.arc(px, py, 22, 0, Math.PI * 2);
      ctx.fillStyle = "rgba(239, 68, 68, 0.28)";
      ctx.fill();

      ctx.beginPath();
      ctx.arc(px, py, 7, 0, Math.PI * 2);
      ctx.fillStyle = "#ef4444";
      ctx.fill();

      ctx.beginPath();
      ctx.arc(px, py, 2.5, 0, Math.PI * 2);
      ctx.fillStyle = "#ffffff";
      ctx.fill();
    }
  }
}
