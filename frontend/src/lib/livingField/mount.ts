import grainUrl from './grain.png';
import { fieldVoiceLevel } from './audio';
import type { FieldFrame } from './render';
import type { FieldAppearance } from './appearance';

/** Frames are scheduled only after the previous draw finishes. Slow devices
 * skip frames without queuing work or changing the speed of the composition. */
export function mountLivingField(canvas: HTMLCanvasElement, appearance: FieldAppearance, preview: boolean, animatePreview: boolean) {
  const staticPreview = preview && !animatePreview;
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  let visible = false;
  let disposed = false;
  let dirty = true;
  let busy = false;
  let width = 0, height = 0;
  let voice = 0, level = 0, seconds = 0;
  let previous = 0, next = 0;
  let timer: ReturnType<typeof setTimeout>;
  let worker: Worker | undefined;
  let bitmap: ImageBitmap | undefined;
  let draw: ((frame: FieldFrame) => void) | undefined;

  function schedule() {
    clearTimeout(timer);
    const still = staticPreview || reduced.matches;
    if (document.hidden || !visible || still || !appearance.opacity) previous = 0;
    if (disposed || document.hidden || !visible || !appearance.opacity || !width || !height || !draw || busy || (still && !dirty)) return;
    timer = setTimeout(paint, dirty ? 0 : Math.max(0, next - performance.now()));
  }
  function paint() {
    if (!draw || disposed) return;
    const now = performance.now();
    const still = staticPreview || reduced.matches;
    const dt = still || !previous ? 0 : Math.min(1, (now - previous) / 1000);
    previous = still ? 0 : now;
    seconds += dt * appearance.speed;
    // Fast attack and a softer release, including a clean fade after the mic or speaker stops.
    level = still ? 0 : level + (voice - level) * (1 - Math.exp(-dt / (voice > level ? 0.12 : 0.64)));
    next = now + 1000 / (level > 0.02 || voice > 0.02 ? 18 : 12);
    busy = true;
    dirty = false;
    draw({ width, height, seconds, level, colors: appearance.colors });
  }
  function drawn() {
    canvas.dataset.painted = '';
    busy = false;
    schedule();
  }
  function resize() {
    const box = canvas.getBoundingClientRect();
    // The soft contours are resolution independent. Cap the backing bitmap on 4K walls.
    const density = Math.min(devicePixelRatio || 1, (preview ? 450 : 1320) / Math.max(1, box.width, box.height));
    width = Math.round(box.width * density);
    height = Math.round(box.height * density);
    dirty = true;
    schedule();
  }
  function motionChanged() {
    dirty = true;
    schedule();
  }

  const grain = new Image();
  grain.src = grainUrl;
  async function prepare() {
    await grain.decode();
    if (disposed) return;
    bitmap = await createImageBitmap(grain);
    if (disposed) { bitmap.close(); return; }
    if (canvas.transferControlToOffscreen && typeof Worker !== 'undefined') {
      worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
      worker.onerror = usePoster;
      worker.onmessageerror = usePoster;
      worker.onmessage = drawn;
      const surface = canvas.transferControlToOffscreen();
      worker.postMessage({ canvas: surface, grain: bitmap }, [surface, bitmap]);
      bitmap = undefined;
      draw = frame => worker!.postMessage(frame);
    } else {
      const { createFieldRenderer } = await import('./render');
      if (disposed) return;
      const render = createFieldRenderer(canvas, bitmap);
      draw = frame => {
        try { render(frame); drawn(); } catch { usePoster(); }
      };
    }
    schedule();
  }
  const observer = new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; schedule(); });
  observer.observe(canvas);
  const sizeObserver = new ResizeObserver(resize);
  sizeObserver.observe(canvas);
  reduced.addEventListener('change', motionChanged);
  document.addEventListener('visibilitychange', schedule);
  const unsubscribe = preview ? undefined : fieldVoiceLevel.subscribe(value => { voice = value; });
  function usePoster() {
    clearTimeout(timer);
    worker?.terminate();
    draw = undefined;
    delete canvas.dataset.painted;
  }
  void prepare().catch(usePoster);
  function destroy() {
    disposed = true;
    clearTimeout(timer);
    worker?.terminate();
    bitmap?.close();
    unsubscribe?.();
    observer.disconnect();
    sizeObserver.disconnect();
    reduced.removeEventListener('change', motionChanged);
    document.removeEventListener('visibilitychange', schedule);
  }
  return {destroy, setAppearance(next: FieldAppearance) {
    appearance = next;
    dirty = true;
    schedule();
  }};
}
