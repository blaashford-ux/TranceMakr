"use strict";
// The Recreate screen: work from an existing track. Uses helpers from index.html and track.js.
const copying={file:"",start:0,length:1,name:"",reading:null,wait:""};

function drawRecreate(){
  const root=$("recreate");
  if(!v.references.includes(copying.file)){copying.file=v.references[0]||"";copying.reading=null}
  const none=!copying.file,busy=!!copying.wait;
  const clip=()=>({reference:copying.file,start:copying.start,length:copying.length});
  const work=async(message,run)=>{copying.wait=message;say(message);drawRecreate();try{await run()}catch(e){say(e)}copying.wait="";drawRecreate()};
  const read=()=>work("Reading the track…",async()=>{copying.reading=JSON.parse(await invoke("tool",{name:"analyse_track",args:{reference:copying.file}}));say("")});
  const build=()=>work("Laying out the song…",async()=>{say(await invoke("tool",{name:"build_from_track",args:{reference:copying.file,revision:v.revision}}));await refresh(true)});
  const find=()=>work("Trying thousands of settings; this takes up to a minute…",async()=>{
    const name=copying.name.trim();
    if(!name)throw "Give the new sound a name first.";
    say(await invoke("tool",{name:"match_sound",args:{...clip(),name,revision:v.revision}}));
    selected=name;copying.name="";await refresh(true);show("lab");
  });
  const num=(label,key,min,max,step)=>{const i=el("input",{type:"number",min,max,step,value:copying[key]});i.setAttribute("aria-label",label);i.onchange=()=>copying[key]=+i.value;return el("label",{},label+" ",i)};
  const name=el("input",{type:"text",placeholder:"Name for the sound",maxLength:40,value:copying.name});name.setAttribute("aria-label","Name for the sound");name.oninput=()=>copying.name=name.value;
  const r=copying.reading;
  root.replaceChildren(
    el("div",{className:"panel"},el("b",{textContent:"1. Choose a track"}),
      el("div",{className:"row"},none?el("span",{className:"dim",textContent:"No tracks yet."}):select(v.references.map(n=>[n,n]),copying.file,x=>{copying.file=x;copying.reading=null;drawRecreate()},"Track to work from"),
        button("Add a track…",async()=>{try{say(await invoke("open_references"))}catch(e){say(e)}}),button("Look again",()=>refresh(true)))),
    el("div",{className:"panel"},el("b",{textContent:"2. Lay out a song like it"}),
      el("div",{className:"row"},button("Read it",read,{disabled:none||busy}),button("Build this layout",build,{disabled:!r||busy}),el("span",{className:"dim",textContent:"Building replaces the song on the Track screen. Undo brings it back."})),
      ...(r?[el("div",{textContent:`${r.tempo} BPM, ${r.key}`}),el("div",{textContent:r.sections.map(s=>`${s.name} (${s.bars} bars)`).join(", ")}),el("div",{className:"dim",textContent:`Kick ${r.kick}   Bass ${r.bass}`})]:[])),
    el("div",{className:"panel"},el("b",{textContent:"3. Copy a sound"}),
      el("div",{className:"dim",textContent:"Find a moment where the sound plays on its own, such as a lone kick in the intro."}),
      el("div",{className:"row"},num("Starts at (seconds)","start",0,600,.1),num("Lasts (seconds)","length",.05,4,.05),button("Play this bit",()=>tool("hear_reference",clip()),{disabled:none||busy}),button("Stop",()=>tool("stop"))),
      el("div",{className:"row"},name,button("Find this sound",find,{className:"main",disabled:none||busy}),el("span",{className:"dim",textContent:copying.wait}))));
}
