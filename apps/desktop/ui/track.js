"use strict";
// The Track screen. Uses the helpers and state defined in index.html.
const NOTE_NAMES=["C","C#","D","D#","E","F","F#","G","G#","A","A#","B"];
const noteNumber=n=>{const m=/^([A-G]#?)(\d)$/.exec(n);return m?NOTE_NAMES.indexOf(m[1])+12*(+m[2]+1):57};
const noteName=m=>NOTE_NAMES[m%12]+(Math.floor(m/12)-1);
// What is being edited: a section, and optionally one sound within it.
const pick={section:null,sound:null,part:0,low:null,length:1,every:null};
const ideas={style:"uplifting",progression:1,key:null,count:{}};
const KEYS=["A","A#","B","C","C#","D","D#","E","F","F#","G","G#"].flatMap(n=>[n+" minor",n+" major"]);

const send_=(name,args={})=>tool(name,{...args,revision:v.revision});
const button=(text,act,props={})=>{const b=el("button",{textContent:text,...props});b.onclick=act;return b};
const select=(options,value,change,label)=>{const s=el("select",{},...options.map(([val,text])=>el("option",{value:val,textContent:text,selected:String(val)===String(value)})));if(label)s.setAttribute("aria-label",label);s.onchange=()=>change(s.value);return s};
const number=(value,min,max,change,label)=>{const i=el("input",{type:"number",value,min,max,size:5});i.setAttribute("aria-label",label);i.onchange=()=>change(+i.value);return el("label",{},label+" ",i)};
const lane=s=>v.lanes.find(l=>l.sound===s);
const partsIn=(s,section)=>(lane(s)?.parts||[]).filter(p=>p.section===section);

const specs=()=>v.sections.map(s=>({name:s.name,bars:s.bars,energy:s.energy}));
const arrange=sections=>send_("set_arrangement",{sections});

function timeline(){
  const columns="190px "+v.sections.map(s=>`minmax(70px,${s.bars}fr)`).join(" ");
  const grid=el("div",{className:"grid"});grid.style.gridTemplateColumns=columns;
  grid.append(el("span",{className:"dim",textContent:"Energy"}),...v.sections.map(s=>{const bar=el("div",{className:"energy"});const fill=el("i");fill.style.height=s.energy*10+"%";bar.append(fill);return bar}));
  grid.append(el("span"),...v.sections.map(s=>{const b=button("",()=>{pick.section=s.name;pick.sound=null;drawTrack()},{className:"head"});b.append(el("b",{textContent:s.name}),el("span",{className:"dim",textContent:s.bars+" bars"}));b.setAttribute("aria-pressed",pick.section===s.name&&!pick.sound);return b}));
  for(const l of v.lanes){
    grid.append(el("span",{className:"name",textContent:l.sound}));
    for(const s of v.sections){
      const parts=partsIn(l.sound,s.name);
      const c=button("",()=>{Object.assign(pick,{section:s.name,sound:l.sound,part:0,low:null,every:null});drawTrack()},{className:"cell"});
      c.setAttribute("aria-label",l.sound+" in "+s.name);
      c.setAttribute("aria-pressed",pick.section===s.name&&pick.sound===l.sound);
      for(const p of parts){const from=(p.from||1)-1,to=p.to||s.bars;const clip=el("i");clip.style.left=from/s.bars*100+"%";clip.style.width=(to-from)/s.bars*100+"%";c.append(clip)}
      grid.append(c);
    }
  }
  return grid;
}

function sectionEditor(s){
  const i=v.sections.indexOf(s),list=specs();
  const change=patch=>{const next=specs();next[i]={...next[i],...patch};arrange(next)};
  const name=el("input",{type:"text",value:s.name,maxLength:40});name.setAttribute("aria-label","Section name");
  name.onchange=()=>{const next=specs();next[i]={...next[i],name:name.value,was:s.name};pick.section=name.value;arrange(next)};
  const move=d=>{const next=specs();[next[i],next[i+d]]=[next[i+d],next[i]];arrange(next)};
  const free=()=>{let n=1;while(v.sections.some(x=>x.name==="Part "+n))n++;return "Part "+n};
  const everything=(what,from,to,text)=>button(text,()=>send_("automate",{section:s.name,what,from,to}));
  return [
    el("div",{className:"row"},el("b",{textContent:"Section"}),name,number(s.bars,1,128,bars=>change({bars}),"Bars"),number(s.energy,1,10,energy=>change({energy}),"Energy"),
      button("Play section",()=>tool("play",{section:s.name}))),
    el("div",{className:"row"},button("Add section after",()=>{const next=list.slice();const n=free();next.splice(i+1,0,{name:n,bars:8,energy:5});pick.section=n;arrange(next)}),
      button("Move left",()=>move(-1),{disabled:i===0}),button("Move right",()=>move(1),{disabled:i===v.sections.length-1}),
      button("Delete section",()=>{const next=list.slice();next.splice(i,1);pick.section=null;arrange(next)},{disabled:v.sections.length===1})),
    el("div",{className:"row"},el("span",{className:"dim",textContent:"Lead into it with"}),
      ...["riser","roll","reverse","impact","fall"].map(kind=>button(kind[0].toUpperCase()+kind.slice(1),()=>send_("add_transition",{kind,into:s.name})))),
    el("div",{className:"row"},el("span",{className:"dim",textContent:"Through this section, everything"}),
      everything("lowpass",300,20000,"Opens up"),everything("lowpass",20000,300,"Closes down"),
      everything("level",-18,0,"Fades in"),everything("level",0,-30,"Fades out"),
      button("Stays put",async()=>{await send_("automate",{section:s.name,what:"lowpass",from:20000,to:20000});await send_("automate",{section:s.name,what:"level",from:0,to:0})}))];
}

function patternEditor(s){
  const l=lane(pick.sound),parts=partsIn(pick.sound,s.name);
  pick.part=Math.min(pick.part,Math.max(0,parts.length-1));
  const part=parts[pick.part];
  const every=pick.every||part?.every||1;
  const notes=part?part.notes:[];
  const home=noteNumber(v.sounds.find(x=>x.name===pick.sound)?.note||"A3");
  const write=(next,bars=every)=>{
    const kept=next.filter(n=>n[0]<bars*16);
    const args={sound:pick.sound,section:s.name};
    if(part){args.from_bar=part.from||1;if(part.to)args.to_bar=part.to}
    if(kept.length)send_("write_pattern",{...args,every:bars,notes:kept});
    else if(part)send_("clear_pattern",{sound:pick.sound,section:s.name});
  };
  const used=notes.map(n=>noteNumber(n[2]));
  if(pick.low===null)pick.low=Math.max(12,Math.min(96,(used.length?Math.min(...used):home)-4));
  const rows=[...new Set([...Array.from({length:14},(_,i)=>pick.low+i),...used])].sort((a,b)=>b-a);
  const roll=el("div",{className:"roll"});roll.style.gridTemplateColumns=`44px repeat(${every*16},minmax(14px,1fr))`;
  rows.forEach((m,row)=>{
    const label=el("span",{className:"dim",textContent:noteName(m)});label.style.gridArea=`${row+1}/1`;roll.append(label);
    for(let step=0;step<every*16;step++){
      const hit=notes.find(n=>noteNumber(n[2])===m&&step>=n[0]&&step<n[0]+n[1]);
      const c=button("",()=>write(hit?notes.filter(n=>n!==hit):[...notes,[step,Math.min(pick.length,every*16-step),noteName(m),1]]),
        {className:(step%4===0?"beat ":"")+(NOTE_NAMES[m%12].length>1?"black":"")+(hit&&step===Math.floor(hit[0])?" start":"")});
      c.setAttribute("aria-label",noteName(m)+" step "+(step+1));c.setAttribute("aria-pressed",!!hit);c.style.gridArea=`${row+1}/${step+2}`;
      roll.append(c);
    }
  });
  const fill=(text,steps)=>button(text,()=>write(Array.from({length:every*16},(_,i)=>i).filter(i=>steps.includes(i%16)).map(i=>[i,1,noteName(home),1])));
  const ramp=(what,rest)=>l?.ramps?.find(r=>r.section===s.name&&r.what===what)||{from:rest,to:rest};
  const rampRow=(what,label,rest,min,max)=>{const r=ramp(what,rest);const go=patch=>send_("automate",{sound:pick.sound,section:s.name,what,from:r.from,to:r.to,...patch});
    return el("span",{className:"row"},el("span",{className:"dim",textContent:label}),number(r.from,min,max,from=>go({from}),"from"),number(r.to,min,max,to=>go({to}),"to"))};
  return [
    el("div",{className:"row"},el("b",{textContent:pick.sound+" in "+s.name}),
      parts.length>1?select(parts.map((p,i)=>[i,`bars ${p.from||1}-${p.to||s.bars}`]),pick.part,i=>{pick.part=+i;pick.every=null;drawTrack()},"Which bars"):"",
      select([[1,"1 bar pattern"],[2,"2 bar pattern"],[4,"4 bar pattern"],[8,"8 bar pattern"]],every,n=>{pick.every=+n;part?write(notes,+n):drawTrack()},"Pattern length"),
      select([[1,"Note length: 1 step"],[2,"2 steps"],[4,"1 beat"],[8,"2 beats"],[16,"1 bar"],[32,"2 bars"]],pick.length,n=>pick.length=+n,"Note length"),
      button("Higher notes",()=>{pick.low=Math.min(96,pick.low+7);drawTrack()}),button("Lower notes",()=>{pick.low=Math.max(12,pick.low-7);drawTrack()}),
      button("Play section",()=>tool("play",{section:s.name})),
      button("Play before last change",()=>tool("play",{section:s.name,before:true})),
      button("Remove from section",()=>send_("clear_pattern",{sound:pick.sound,section:s.name}),{disabled:!part})),
    el("div",{className:"row"},el("span",{className:"dim",textContent:"Give me an idea"}),
      ...["bass","chords","arpeggio","melody"].map(kind=>button(kind[0].toUpperCase()+kind.slice(1),()=>{const id=pick.sound+s.name+kind,idea=ideas.count[id]=(ideas.count[id]||0)+1;pick.low=null;pick.every=null;pick.part=0;send_("suggest_pattern",{sound:pick.sound,section:s.name,kind,idea,key:ideas.key||v.key,progression:ideas.progression,style:ideas.style})})),
      select(KEYS.map(k=>[k,k]),ideas.key||v.key,k=>ideas.key=k,"Key"),
      select([1,2,3,4].map(n=>[n,"Chords "+n]),ideas.progression,n=>ideas.progression=+n,"Chord sequence")),
    el("div",{className:"row"},el("span",{className:"dim",textContent:"Quick rhythms"}),fill("Every beat",[0,4,8,12]),fill("Off the beat",[2,6,10,14]),fill("Beats 2 and 4",[4,12]),fill("Every step",[...Array(16).keys()])),
    roll,
    l?el("div",{className:"row"},number(l.level_db,-60,12,level_db=>send_("set_mix",{sound:pick.sound,level_db}),"Volume (dB)"),number(l.pan||0,-1,1,pan=>send_("set_mix",{sound:pick.sound,pan}),"Left/right"),
      rampRow("lowpass","Brightness through section (Hz)",20000,20,20000),rampRow("level","Volume through section (dB)",0,-60,12)):""];
}

function drawTrack(){
  const root=$("track");
  const scroll=root.querySelector(".editor")?.scrollTop||0;
  if(!v.sections.some(s=>s.name===pick.section)){pick.section=v.sections[0]?.name||null;pick.sound=null}
  if(pick.sound&&!v.sounds.some(s=>s.name===pick.sound))pick.sound=null;
  const s=v.sections.find(x=>x.name===pick.section);
  const bars=v.sections.reduce((n,x)=>n+x.bars,0),seconds=Math.round(bars*240/v.tempo);
  const add=select([["","Add a sound to the track…"],...v.sounds.filter(x=>!lane(x.name)).map(x=>[x.name,x.name])],"",name=>{if(name){Object.assign(pick,{sound:name,part:0,low:null,every:null});drawTrack()}},"Add a sound");
  const editor=el("div",{className:"editor"});
  if(s)editor.append(...(pick.sound?patternEditor(s):sectionEditor(s)));
  root.replaceChildren(
    el("div",{className:"row"},button("Play track",()=>tool("play",{}),{className:"main",disabled:!v.lanes.length}),button("Stop",()=>tool("stop")),
      number(v.tempo,40,300,tempo=>send_("set_arrangement",{sections:specs(),tempo}),"Tempo"),
      el("span",{className:"dim",textContent:`${bars} bars, ${Math.floor(seconds/60)}:${String(seconds%60).padStart(2,"0")}`}),el("span",{className:"sp"}),
      select([["","Lay out a style…"],["uplifting","Uplifting (138)"],["progressive","Progressive (128)"],["psy","Psy (142)"],["tech","Tech (136)"]],"",style=>{if(style){ideas.style=style;pick.section=null;pick.sound=null;send_("lay_out",{style})}},"Lay out a style"),add,button("Save track",()=>tool("export",{}),{disabled:!v.lanes.length})),
    el("div",{className:"timeline"},timeline()),editor);
  editor.scrollTop=scroll;
}
