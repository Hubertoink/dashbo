import {defaults,fieldColors,customColorTargets} from './settings';
import type {Values} from './geometry';
export type FlowClock={elapsed:number;cursor:number;interactionTime?:number;rate?:number};
export function advanceFlow(clock:FlowClock|undefined,cursor:number,duration:number,speed:number,playing:boolean):FlowClock {
 if(!clock)return {elapsed:0,cursor,interactionTime:0};
 let delta=cursor-clock.cursor;
 if(playing&&delta<-duration*.5)delta+=duration;
 // Signed procedural time preserves continuous scrubbing/export after a speed change.
 return {elapsed:clock.elapsed+delta*Math.max(0,speed),cursor,interactionTime:Math.max(0,(clock.interactionTime??0)+delta)};
}
export function evaluatedFlowValues(values:Values,timeline:{currentTimeSeconds:number;durationSeconds:number;isPlaying:boolean}):Values {
 const anchor=values['field.flowClock'] as FlowClock|undefined;
 const rate=anchor?.rate??Number(values['field.speed']??defaults.speed);
 const duration=Math.max(.001,timeline.durationSeconds);
 const phase=((timeline.currentTimeSeconds%duration)+duration)%duration/duration;
 return {...values,'field.loopPhase':values['field.loop']===false?undefined:{phase,duration},'field.flowClock':advanceFlow(anchor,timeline.currentTimeSeconds,duration,rate,timeline.isPlaying)};
}
export type FluidLayer={path:string;color:string;endColor:string;stops:string[];angle:number;opacity:number};
export type FluidFrame={layers:FluidLayer[];bounds:{x:number;y:number;width:number;height:number};sources:{x:number;y:number;r:number}[]};
const tau=Math.PI*2;
const mix=(a:number,b:number,t:number)=>a+(b-a)*t;
const ease=(t:number)=>t*t*t*(t*(t*6-15)+10);
function random(n:number){let x=n|0;x=Math.imul(x^(x>>>16),0x21f0aaad);x=Math.imul(x^(x>>>15),0x735a2d97);return ((x^(x>>>15))>>>0)/4294967296;}
export function fluidTime(values:Values){return (values['field.flowClock'] as FlowClock|undefined)?.elapsed??0;}
let retainedKey='';
let retainedFrame:FluidFrame|undefined;
export function buildFluid(values:Values,time=fluidTime(values)):FluidFrame {
 const key=JSON.stringify([time,values['field.loopPhase'],values['field.speed'],...Object.keys(defaults).filter(k=>k!=='speed'&&k!=='brightness').map(k=>values[`field.${k}`]??defaults[k as keyof typeof defaults]),values['field.orientation'],...customColorTargets.map(k=>values[k]),values['field.pointerRipples'],values['field.ripples'],values['field.ripples']?(values['field.flowClock'] as FlowClock|undefined)?.interactionTime:0]);
 if(retainedFrame&&key===retainedKey)return retainedFrame;
 const frame=computeFluid(values,time);retainedKey=key;retainedFrame=frame;return frame;
}
function computeFluid(values:Values,time:number):FluidFrame {
 const v=(key:keyof typeof defaults)=>Number(values[`field.${key}`]??defaults[key]);
 const seed=v('seed'),count=6+Math.round((v('count')-1000)/1000),period=38-v('reconnect')*.18;
 const loop=values['field.loopPhase'] as {phase:number;duration:number}|undefined;
 const travel=loop?1-Math.exp(-v('speed')*loop.duration/(period*.6)):1;
 const phase=(loop?.phase??0)*tau;
 const epoch=loop?Math.floor(loop.phase*3):Math.floor(time/period);
 const u=ease(loop?loop.phase*3-epoch:time/period-epoch),drift=loop?0:time*.028;
 // Integer harmonics describe a closed forward orbit, never a mirrored clock.
 const oscillate=(frequency:number,offset:number,harmonic=1)=>loop
  ? Math.sin(offset)+travel*(Math.sin(phase*harmonic+offset)-Math.sin(offset))
  : Math.sin(drift*frequency+offset);
 const colors=fieldColors(values);
 const rippleTime=(values['field.flowClock'] as FlowClock|undefined)?.interactionTime??0;
 const ripples=values['field.pointerRipples']===false?[]:((values['field.ripples']??[]) as Ripple[]).filter(r=>rippleTime-r.born>=0&&rippleTime-r.born<3);
 const position=(values['field.orientation'] as {position:number[]}|undefined)?.position??[0,0,5];
 const yaw=Math.atan2(position[0],position[2]),pitch=Math.atan2(position[1],Math.hypot(position[0],position[2]));
 const target=(i:number,e:number)=>{
  if(loop)e=((e%3)+3)%3;
  const group=(i+Math.floor(random(seed+e*317+i*71)*4))%4;
  const angle=group*tau/4+random(seed+e*113)*tau;
  const spread=200+(100-v('attraction'))*2.4;
  return [Math.cos(angle)*spread+(random(seed+i*23+e*811)-.5)*300,Math.sin(angle)*spread*.66+(random(seed+i*83+e*419)-.5)*220];
 };
 const sources=Array.from({length:count},(_,i)=>{
  const a=target(i,epoch),b=target(i,epoch+1),h=random(seed+i*97);
  const start=loop?target(i,0):a;
  let x=mix(start[0],mix(a[0],b[0],u),travel)+oscillate(1,h*7)*v('wave')*.8;
  let y=mix(start[1],mix(a[1],b[1],u),travel)+oscillate(.73,h*9+Math.PI/2)*v('wave')*.6;
  x+=oscillate(1.37,i,2)*v('turbulence')*.5;y+=oscillate(.91,i*2+Math.PI/2,2)*v('turbulence')*.4;
  const z=(h-.5)*v('depth')*3,rx=x*Math.cos(yaw)-z*Math.sin(yaw),rz=x*Math.sin(yaw)+z*Math.cos(yaw);
  y=y*Math.cos(pitch)-rz*Math.sin(pitch);
  const perspective=1400/(1400-rz);
  return {x:rx*perspective,y:y*perspective,r:(48+v('cluster')*.42+v('size')*9)*perspective*(0.75+h*.5)*(1+oscillate(1,i)*.1)};
 });
 const bounds={x:Math.min(...sources.map(p=>p.x-p.r*3)),y:Math.min(...sources.map(p=>p.y-p.r*3)),width:0,height:0};
 bounds.width=Math.max(...sources.map(p=>p.x+p.r*3))-bounds.x;bounds.height=Math.max(...sources.map(p=>p.y+p.r*3))-bounds.y;
 const step=19,nx=Math.ceil(bounds.width/step)+1,ny=Math.ceil(bounds.height/step)+1;
 const field:number[]=Array(nx*ny).fill(0);
 for(let y=0;y<ny;y++)for(let x=0;x<nx;x++){
  const worldX=bounds.x+x*step,worldY=bounds.y+y*step;
  const warp=50+v('turbulence')*.8;
  let px=worldX+oscillate(1,worldY*.011)*warp+oscillate(-.6,worldX*.006+Math.PI/2,2)*warp*.4;
  let py=worldY+oscillate(-.7,worldX*.009,1)*warp*.7;
  for(const ripple of ripples){const displacement=rippleDisplacement(worldX,worldY,ripple,rippleTime,v('rippleStrength'),v('rippleRadius'));px+=displacement.x;py+=displacement.y;}
  let sum=0;for(const p of sources){const dx=(px-p.x)/p.r,dy=(py-p.y)/p.r;sum+=Math.exp(-(dx*dx*.66+dy*dy*2.1)*1.65);}
  field[y*nx+x]=sum;
 }
 const layers:FluidLayer[]=[];
 for(let level=0;level<64;level++){
  const depth=level/63,threshold=.08+depth*2.25;
  const shift=depth*1.4,base=Math.floor(shift),fraction=shift-base;
  const stops:string[]=[];for(let i=0;i<6;i++)stops.push(blendColor(colors[(i+base)%6],colors[(i+base+1)%6],fraction));
  layers.push({path:contour(field,nx,ny,step,bounds.x,bounds.y,threshold),color:colors[level%6],endColor:colors[(level+3)%6],stops,angle:.15+depth*1.2+(loop?travel*Math.sin(phase)*.35:drift*.15),opacity:.09});
 }
 return {layers,bounds,sources};
}
const contourEdges:readonly (readonly number[])[]=[[],[3,0],[0,1],[3,1],[1,2],[3,2,0,1],[0,2],[3,2],[2,3],[0,2],[0,3,1,2],[1,2],[1,3],[0,1],[3,0],[]];
// Reuse a numeric edge graph across levels/frames instead of allocating string-keyed objects per cell.
const graph={stamp:0,seen:[] as number[],visited:[] as number[],x:[] as number[],y:[] as number[],a:[] as number[],b:[] as number[]};
function contour(f:readonly number[],nx:number,ny:number,step:number,ox:number,oy:number,t:number):string {
 const stamp=++graph.stamp,touched:number[]=[];
 function vertex(edge:number,x:number,y:number,v0:number,v1:number,v2:number,v3:number){
  const id=edge===0?(y*nx+x)*2:edge===1?(y*nx+x+1)*2+1:edge===2?((y+1)*nx+x)*2:(y*nx+x)*2+1;
  if(graph.seen[id]===stamp)return id;
  let px=x,py=y;
  if(edge===0)px=mix(x,x+1,(t-v0)/(v1-v0));
  else if(edge===1){px=x+1;py=mix(y,y+1,(t-v1)/(v2-v1));}
  else if(edge===2){px=mix(x+1,x,(t-v2)/(v3-v2));py=y+1;}
  else py=mix(y+1,y,(t-v3)/(v0-v3));
  graph.x[id]=ox+px*step;graph.y[id]=oy+py*step;graph.a[id]=-1;graph.b[id]=-1;graph.seen[id]=stamp;touched.push(id);return id;
 }
 for(let y=0;y<ny-1;y++)for(let x=0;x<nx-1;x++){
  const index=y*nx+x,v0=f[index],v1=f[index+1],v2=f[index+nx+1],v3=f[index+nx];
  const mask=(v0>t?1:0)|(v1>t?2:0)|(v2>t?4:0)|(v3>t?8:0);if(mask===0||mask===15)continue;
  const edges=contourEdges[mask];
  for(let e=0;e<edges.length;e+=2){const a=vertex(edges[e],x,y,v0,v1,v2,v3),b=vertex(edges[e+1],x,y,v0,v1,v2,v3);if(graph.a[a]<0)graph.a[a]=b;else graph.b[a]=b;if(graph.a[b]<0)graph.a[b]=a;else graph.b[b]=a;}
 }
 let path='';const n=(v:number)=>v.toFixed(2);
 for(const id of touched){
  if(graph.visited[id]===stamp)continue;const points:number[]=[];let next=id,previous=-1;
  while(next>=0&&graph.visited[next]!==stamp){graph.visited[next]=stamp;points.push(next);const last=next;next=graph.a[next]!==previous?graph.a[next]:graph.b[next];previous=last;}
  if(points.length<3)continue;const first=points[0],last=points[points.length-1];path+=`M${n((graph.x[last]+graph.x[first])/2)},${n((graph.y[last]+graph.y[first])/2)}`;
  for(let i=0;i<points.length;i++){const p=points[i],q=points[(i+1)%points.length];path+=`Q${n(graph.x[p])},${n(graph.y[p])} ${n((graph.x[p]+graph.x[q])/2)},${n((graph.y[p]+graph.y[q])/2)}`;}path+='Z';
 }
 return path;
}
export function paintFluid(context:CanvasRenderingContext2D|OffscreenCanvasRenderingContext2D,frame:FluidFrame){
 context.save();context.filter='none';
 for(const layer of frame.layers){const g=gradientLine(frame,layer);const gradient=context.createLinearGradient(g.x1,g.y1,g.x2,g.y2);layer.stops.forEach((color,i)=>gradient.addColorStop(i/(layer.stops.length-1),color));context.fillStyle=gradient;context.globalAlpha=layer.opacity;context.fill(new Path2D(layer.path),'evenodd');}
 context.restore();
}

export function gradientLine(frame:FluidFrame,layer:FluidLayer){const b=frame.bounds,cx=b.x+b.width/2,cy=b.y+b.height/2;const dx=Math.cos(layer.angle)*b.width*.32,dy=Math.sin(layer.angle)*b.height*.32;return {x1:cx-dx,y1:cy-dy,x2:cx+dx,y2:cy+dy};}

function blendColor(a:string,b:string,t:number):string {const channels=[1,3,5].map(start=>Math.round(mix(parseInt(a.slice(start,start+2),16),parseInt(b.slice(start,start+2),16),t)));return '#'+channels.map(c=>c.toString(16).padStart(2,'0')).join('');}

export type Ripple={x:number;y:number;born:number};
export function rippleDisplacement(x:number,y:number,ripple:Ripple,time:number,strength:number,reach:number){const age=time-ripple.born;if(age<0||age>3)return {x:0,y:0};const dx=x-ripple.x,dy=y-ripple.y,d=Math.hypot(dx,dy);const envelope=Math.exp(-Math.pow((d-age*130)/reach,2))*Math.exp(-age*1.1);const wave=Math.sin(d*.045-age*8)*envelope*strength*.65;return {x:dx/Math.max(1,d)*wave,y:dy/Math.max(1,d)*wave};}
