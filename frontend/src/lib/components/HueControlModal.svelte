<script lang="ts">
  import RotateCw from '@lucide/svelte/icons/rotate-cw';
  import { slide } from 'svelte/transition';
  import type { HueLightDto, HueRoomDto } from '$lib/api';
  import SideSheet from './SideSheet.svelte';

  export let open = false;
  export let tone: 'light'|'dark' = 'light';
  export let loading = false;
  export let error: string | null = null;
  export let lights: HueLightDto[] = [];
  export let rooms: HueRoomDto[] = [];
  export let onClose: () => void;
  export let onRefresh: () => void | Promise<void>;
  export let onToggle: (id:string,on:boolean) => Promise<void>;
  export let onSetBrightness: (id:string,brightness:number) => Promise<void>;
  export let onSetColor: (id:string,hexColor:string) => Promise<void>;
  export let onRoomToggle: (id:string,on:boolean) => Promise<void>;
  export let onRoomSetBrightness: (id:string,brightness:number) => Promise<void>;
  export let onAllOff: () => Promise<void>;
  let tab: 'lights'|'rooms' = 'rooms';
  let busy = false;
  let adjusting: {id:string;value:number}|null = null;
  $: showRooms = rooms.length > 0 && (tab==='rooms' || !lights.length);
  $: items = showRooms
    ? rooms.map(r=>({id:r.groupedLightId,key:r.id,name:r.name,on:r.on,brightness:r.brightness,color:null}))
    : lights.map(l=>({id:l.id,key:l.id,name:l.name,on:l.on,brightness:l.brightness,color:l.colorHex}));
  async function apply(request:()=>Promise<void>) {
    if (busy) return;
    busy=true;
    try {await request();} finally {busy=false;adjusting=null;}
  }
  function reveal(node:HTMLElement) {
    return slide(node,{duration:matchMedia('(prefers-reduced-motion: reduce)').matches?0:220});
  }
</script>

{#if open}
  <SideSheet title="Licht" minimal {tone} {onClose}>
    <svelte:fragment slot="headerActions">
      <button class="sheet-icon-button" aria-label="Lichtstatus aktualisieren" disabled={busy || loading} on:click={onRefresh}><RotateCw size={15}/></button>
    </svelte:fragment>
    {#if rooms.length && lights.length}
      <div class="tabs" role="group" aria-label="Lichtauswahl">
        <button aria-pressed={showRooms} on:click={()=>tab='rooms'}>Räume</button>
        <button aria-pressed={!showRooms} on:click={()=>tab='lights'}>Lampen</button>
      </div>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
    {#if !items.length}<p role="status">{loading?'Licht wird geladen …':error?'':'Keine Lichter verfügbar.'}</p>{/if}
    {#each items as item ((showRooms?'room':'light')+item.key)}
      <div class="room">
        <div class="row"><span>{item.name}</span>
          {#if item.on && item.brightness!=null}<small>{Math.round(adjusting?.id===item.id && adjusting ? adjusting.value : item.brightness)} %</small>{/if}
          <button role="switch" aria-label={item.name} aria-checked={item.on} disabled={busy || loading || !item.id}
            on:click={()=>apply(()=>(showRooms?onRoomToggle:onToggle)(item.id!,!item.on))}></button>
        </div>
        {#if item.on && item.id && (item.brightness!=null || item.color)}
          <div class="controls" transition:reveal>
            {#if item.brightness!=null}
              <input type="range" min="1" max="100" step="1" value={Math.round(item.brightness)} aria-label={'Helligkeit für '+item.name}
                disabled={busy || loading} on:input={e=>adjusting={id:item.id!,value:e.currentTarget.valueAsNumber}}
                on:change={e=>{const value=e.currentTarget.valueAsNumber; void apply(()=>(showRooms?onRoomSetBrightness:onSetBrightness)(item.id!,value));}}/>
            {/if}
            {#if item.color}<input type="color" aria-label={'Farbe für '+item.name} title={'Farbe für '+item.name}
              value={item.color} disabled={busy || loading} on:change={e=>{const color=e.currentTarget.value;void apply(()=>onSetColor(item.id!,color));}}/>{/if}
          </div>
        {/if}
      </div>
    {/each}
    <svelte:fragment slot="footer">
      <button class="off" disabled={busy || loading || !lights.some(l=>l.on)} on:click={()=>apply(onAllOff)}>Alle aus</button>
      <button class="done" on:click={onClose}>Fertig</button>
    </svelte:fragment>
  </SideSheet>
{/if}
<style>
  .tabs,.controls,.row {display:flex;align-items:center;gap:12px;}
  .tabs {margin-bottom:8px;font-size:13px;color:#aaa;}
  .tabs button {padding:6px 0;}
  .tabs button[aria-pressed=true] {color:white;border-bottom:1px solid currentColor;}
  .room {padding:14px 0;border-bottom:1px solid #ffffff24;}
  .room:last-child {border-bottom:0;}
  .row span {flex:1;font-size:17px;font-weight:350;}
  small,.off {color:#b6b6b6;}
  [role=switch] {position:relative;width:40px;height:22px;border-radius:20px;background:#ffffff30;}
  [role=switch]::after {content:"";position:absolute;inset:3px auto auto 3px;width:16px;height:16px;border-radius:50%;background:white;}
  [aria-checked=true] {background:#ddd;}
  [aria-checked=true]::after {transform:translateX(18px);background:#141414;}
  .controls {padding:5px 2px 0;min-width:0;}
  input[type=range] {flex:1;min-width:0;appearance:none;height:24px;background:linear-gradient(#ffffff35,#ffffff35) center/100% 2px no-repeat;accent-color:white;}
  input[type=range]::-webkit-slider-thumb {appearance:none;width:14px;height:14px;border-radius:50%;background:white;}
  input[type=color] {width:30px;height:30px;padding:3px;border:1px solid #ffffff40;border-radius:50%;background:none;cursor:pointer;}
  input[type=color]::-webkit-color-swatch-wrapper {padding:0;}
  input[type=color]::-webkit-color-swatch {border:0;border-radius:50%;}
  .done {padding:10px 24px;border-radius:24px;background:#fff;color:#111;}
  p {color:#bbb;font-size:14px;}
  @media(prefers-reduced-motion:no-preference){[role=switch],[role=switch]::after {transition:background .2s,transform .2s;}}
</style>
