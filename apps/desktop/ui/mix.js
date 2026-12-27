"use strict";
// The Mix screen: balance, check, finish. Uses helpers from index.html and track.js.
const exporting={style:"club",formats:{wav:true,mp3:true,flac:false,midi:false},parts:false,reference:"",report:null};

function fader(label,value,min,max,step,change,unit=""){
  const out=el("span",{className:"dim",textContent:value+unit});
  const input=el("input",{type:"range",min,max,step,value});input.setAttribute("aria-label",label);
  input.oninput=()=>out.textContent=input.value+unit;
  input.onchange=()=>change(+input.value);
  return el("label",{className:"fader"},el("span",{textContent:label}),input,out);
}
const round=x=>Math.round(x*100)/100;

function strip(l){
  const set=patch=>send_("set_mix",{sound:l.sound,...patch});
  const f=(label,field,min,max,step,unit)=>fader(label,round(l[field]||0),min,max,step,x=>set({[field]:x}),unit);
  const mute=button(l.mute?"Muted":"Mute",()=>set({mute:!l.mute}));mute.setAttribute("aria-pressed",!!l.mute);mute.setAttribute("aria-label","Mute "+l.sound);
  return el("div",{className:"strip"},el("div",{className:"row"},el("b",{textContent:l.sound}),el("span",{className:"sp"}),mute),
    f("Volume","level_db",-60,12,.5," dB"),f("Left/right","pan",-1,1,.05),
    f("Low","low_db",-15,15,.5," dB"),f("Middle","mid_db",-15,15,.5," dB"),f("High","high_db",-15,15,.5," dB"),
    f("Punch","punch",0,1,.05),f("Room","reverb",0,1,.05),f("Echo","echo",0,1,.05));
}

function drawMix(){
  const root=$("mix"),scroll=root.scrollTop,m=v.master;
  const f=(label,field,min=-15,max=15,step=.5,unit=" dB")=>fader(label,round(m[field]),min,max,step,x=>send_("set_master",{[field]:x}),unit);
  const check=async()=>{
    say("Listening to the whole track…");
    try{const text=await invoke("tool",{name:"check_mix",args:exporting.reference?{reference:exporting.reference}:{}});exporting.report=JSON.parse(text);say("")}
    catch(e){say(e)}
    drawMix();
  };
  const tick=(text,on,change)=>{const i=el("input",{type:"checkbox",checked:on});i.onchange=()=>change(i.checked);return el("label",{},i," "+text)};
  const save=()=>tool("export",{style:exporting.style,formats:Object.keys(exporting.formats).filter(k=>exporting.formats[k]),parts:exporting.parts});
  const style=select([["club","Club (loud)"],["streaming","Streaming (a bit quieter)"]],exporting.style,x=>exporting.style=x,"Loudness");
  const reference=select([["","No reference"],...v.references.map(n=>[n,n])],exporting.reference,x=>exporting.reference=x,"Reference track");
  const empty=!v.lanes.length;
  root.replaceChildren(
    el("div",{className:"panel"},el("b",{textContent:"Check"}),
      el("div",{className:"row"},button("Check the mix",check,{className:"main",disabled:empty}),el("span",{className:"dim",textContent:"Compare with"}),reference),
      el("div",{className:"dim",textContent:"To compare with a favourite track, put its WAV, FLAC or MP3 in Documents\\TranceMakr\\references."}),
      el("ul",{},...(exporting.report?.notes||[]).map(n=>el("li",{textContent:n}))),
      el("b",{textContent:"Finish and save"}),
      el("div",{className:"row"},style,button("Hear it finished",()=>tool("play",{finished:exporting.style}),{disabled:empty}),button("Stop",()=>tool("stop"))),
      el("div",{className:"row"},...["wav","mp3","flac","midi"].map(k=>tick(k.toUpperCase(),exporting.formats[k],on=>exporting.formats[k]=on)),tick("Each sound separately",exporting.parts,on=>exporting.parts=on),button("Save",save,{disabled:empty}))),
    el("div",{className:"panel"},el("b",{textContent:"Whole mix"}),
      el("div",{className:"faders"},f("Drums","drums_db"),f("Bass","bass_db"),f("Music","music_db"),f("Effects","effects_db")),
      el("div",{className:"faders"},f("Low","low_db"),f("Middle","mid_db"),f("High","high_db"),f("Glue","glue",0,1,.05,""))),
    el("div",{className:"strips"},...(empty?[el("span",{className:"dim",textContent:"Add sounds on the Track screen and they appear here."})]:v.lanes.map(strip))));
  root.scrollTop=scroll;
}
