import { buildFluid, paintFluid } from './fluid';
import { customColorTargets, defaults } from './settings';

type Surface = HTMLCanvasElement | OffscreenCanvas;
export type FieldFrame = { width: number; height: number; seconds: number; level: number; colors: string[] };
export type FieldMessage = { canvas: OffscreenCanvas; grain: ImageBitmap } | FieldFrame;

/** Canvas counterpart of the studio export: contour fill, Gaussian blur, then its
 * original grain tile inside the coloured surface. Scratch surfaces are reused. */
export function createFieldRenderer(canvas: Surface, grain: ImageBitmap) {
  const buffer: Surface = typeof OffscreenCanvas === 'function'
    ? new OffscreenCanvas(1, 1) : document.createElement('canvas');
  const contours = buffer.getContext('2d') as CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
  const output = canvas.getContext('2d') as CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
  const pattern = output.createPattern(grain, 'repeat');
  return ({ width, height, seconds, level, colors }: FieldFrame) => {
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = buffer.width = width;
      canvas.height = buffer.height = height;
    }

    const frame = buildFluid({
      ...Object.fromEntries(customColorTargets.map((key,i) => [key,colors[i]])),
      'field.loopPhase': { phase: (seconds % 48) / 48, duration: 48 },
      'field.wave': defaults.wave + level * 24,
      'field.turbulence': defaults.turbulence + level * 12
    });
    const sceneScale = Math.max(width / 1920, height / 1080) * 1.08 * defaults.compositionSize / 100;
    const scale = sceneScale * (1 + level * 0.045);
    contours.resetTransform();
    contours.clearRect(0, 0, width, height);
    contours.setTransform(scale, 0, 0, scale, width / 2, height / 2);
    paintFluid(contours, frame);

    output.clearRect(0, 0, width, height);
    output.save();
    output.filter = `blur(${4 * scale}px)`;
    output.drawImage(buffer, 0, 0);
    output.restore();
    if (!pattern) return;
    const x = frame.sources.reduce((sum, p) => sum + p.x, 0) / frame.sources.length * 0.08;
    const y = frame.sources.reduce((sum, p) => sum + p.y, 0) / frame.sources.length * 0.08;
    pattern.setTransform(new DOMMatrix().translate(x, y).scale(defaults.grainSize));
    output.save();
    output.setTransform(scale, 0, 0, scale, width / 2, height / 2);
    output.globalCompositeOperation = 'source-atop';
    output.globalAlpha = defaults.grain / 100 * 0.38;
    output.fillStyle = pattern;
    const b = frame.bounds;
    output.fillRect(b.x, b.y, b.width, b.height);
    output.restore();
  };
}
