<script lang="ts">
  import { onMount, createEventDispatcher } from 'svelte';
  export let width = 400;
  export let height = 300;
  export let strokeColor = '#000000';
  export let strokeWidth = 5;
  export let backgroundColor = 'transparent';

  const dispatch = createEventDispatcher<{ save: {imageData:string}; change:boolean }>();
  let canvas: HTMLCanvasElement;
  let ctx: CanvasRenderingContext2D | null = null;
  let blank: ImageData;
  let history: ImageData[] = [];
  let pointer: number | null = null;
  let last = {x:0,y:0};
  onMount(() => {
    ctx = canvas.getContext('2d',{willReadFrequently:true});
    if (!ctx) return;
    if (backgroundColor !== 'transparent') { ctx.fillStyle=backgroundColor; ctx.fillRect(0,0,width,height); }
    blank=ctx.getImageData(0,0,width,height);
    history=[blank];
  });
  function coords(e: PointerEvent) {
    const rect=canvas.getBoundingClientRect();
    return {x:(e.clientX-rect.left)*width/rect.width,y:(e.clientY-rect.top)*height/rect.height};
  }
  function down(e:PointerEvent) {
    if (!ctx || !e.isPrimary || e.button !== 0 || pointer !== null) return;
    e.preventDefault();
    pointer=e.pointerId;
    canvas.setPointerCapture(pointer);
    last=coords(e);
    ctx.beginPath();
    ctx.fillStyle=strokeColor;
    ctx.arc(last.x,last.y,strokeWidth/2,0,Math.PI*2);
    ctx.fill();
  }
  function move(e:PointerEvent) {
    if (!ctx || e.pointerId!==pointer) return;
    const point=coords(e);
    ctx.beginPath();
    ctx.strokeStyle=strokeColor;
    ctx.lineWidth=strokeWidth*(.5+(e.pressure || .5)*.8);
    ctx.lineCap=ctx.lineJoin='round';
    ctx.moveTo(last.x,last.y);
    ctx.lineTo(point.x,point.y);
    ctx.stroke();
    last=point;
  }
  function finish(e:PointerEvent) {
    if (!ctx || e.pointerId!==pointer) return;
    pointer=null;
    if (canvas.hasPointerCapture(e.pointerId)) canvas.releasePointerCapture(e.pointerId);
    history=[...history.slice(-19),ctx.getImageData(0,0,width,height)];
    dispatch('change',!isEmpty());
  }
  export function undo() {
    if (!ctx || history.length<=1) return;
    history=history.slice(0,-1);
    ctx.putImageData(history[history.length-1]!,0,0);
    dispatch('change',!isEmpty());
  }
  export function clear() {
    if (!ctx || isEmpty()) return;
    ctx.putImageData(blank,0,0);
    history=[...history.slice(-19),blank];
    dispatch('change',false);
  }
  export function isEmpty():boolean {
    const frame=history[history.length-1];
    if (!frame || frame===blank) return true;
    return frame.data.every((byte,i)=>byte===blank.data[i]);
  }
  export function getImageData():string { return canvas.toDataURL('image/png'); }
  export function save() { dispatch('save',{imageData:getImageData()}); }
</script>

<canvas bind:this={canvas} {width} {height} aria-label="Zeichenfläche für die Notiz"
  on:pointerdown={down} on:pointermove={move} on:pointerup={finish}
  on:pointercancel={finish} on:lostpointercapture={finish}></canvas>

<style>
  canvas {display:block;width:100%;height:auto;max-width:100%;border-radius:var(--dialog-control-radius);cursor:crosshair;touch-action:none;user-select:none;-webkit-touch-callout:none;}
</style>
