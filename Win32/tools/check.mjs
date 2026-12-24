// A one-frame, script-free SWF. Only Flash draws the white check on green.
import { writeFileSync } from "node:fs";
let stream = "";
function bits(n,width) { stream += (n & ((1<<width)-1)).toString(2).padStart(width,"0"); }
function finish() {
  const data = stream.padEnd(Math.ceil(stream.length/8)*8,"0").match(/.{8}/g).map(b=>parseInt(b,2));
  stream = "";
  return data;
}
function box(x1,x2,y1,y2) {
  bits(15,5);
  for (const n of [x1,x2,y1,y2]) bits(n*20,15);
  return finish();
}
function u16(n){return [n & 255,(n>>8)&255];}
function u32(n){return [...u16(n),...u16(n>>16)];}
function tag(code,data=[]){
  return [...u16((code<<6)|Math.min(63,data.length)),...(data.length>=63?u32(data.length):[]),...data];
}
const points=[[186,160],[210,136],[259,185],[386,58],[410,82],[259,233],[186,160]];
bits(1,4);bits(0,4); // fill/line index widths
bits(5,6);bits(15,5);bits(points[0][0]*20,15);bits(points[0][1]*20,15);bits(1,1);
for (let i=1;i<points.length;i++){
  bits(3,2);bits(11,4);bits(1,1);
  for(let d=0;d<2;d++) bits(20*(points[i][d]-points[i-1][d]),13);
}
bits(0,6);
const records=finish();
const shape=[1,0,...box(186,410,58,233),1,0,255,255,255,255,0,...records];
const body=[...box(0,600,0,300),0,12,1,0,...tag(9,[19,134,90]),...tag(32,shape),...tag(26,[6,1,0,1,0,0]),...tag(1),...tag(0)];
writeFileSync(new URL("../assets/check.swf",import.meta.url),Buffer.from([70,87,83,7,...u32(body.length+8),...body]));
