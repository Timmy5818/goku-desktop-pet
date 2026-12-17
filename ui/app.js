// 每個視窗共用：資料、與程式溝通、翻譯、macOS 的拉條
const send=m=>window.ipc?.postMessage(JSON.stringify(m));
let {config:C,characters:CH,status:ST,lang:LG,canUndo:UNDO}=INIT;
const $=i=>document.getElementById(i),all=(s,r=document)=>[...r.querySelectorAll(s)];
const esc=s=>String(s).replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const svg=p=>`<svg viewBox="0 0 24 24">${p}</svg>`;
const WIN=navigator.userAgent.includes("Windows"),MAC=!WIN;
document.body.classList.add(WIN?"win":"mac");

const prof=()=>C.profiles.find(p=>p.name==C.profile)||C.profiles[0];
const state=k=>prof().states.find(s=>s.key==k);
const SN={working:"工作中",happy:"開心",sleeping:"睡著",waiting:"等待",idle:"閒置"};
// 使用者取的名字不翻譯；內建的會
const raw=s=>`<span data-raw>${esc(s)}</span>`;
const nm=k=>{const s=state(k);return s?.name||SN[k]||k},nmh=k=>state(k)?.name?raw(nm(k)):nm(k);
const who=id=>CH.find(c=>c.id==id)||CH[0],whoh=c=>c.builtin?esc(c.name):raw(c.name);
const thumb=(id,k)=>`thumb/${id}/${k}`,clip=(id,k)=>`clip/${id}/${k}`;

let timer;const save=()=>{clearTimeout(timer);timer=0;send({cmd:"save",config:C})};
// 打字和拉拉條時不要每一下都存
const later=()=>{clearTimeout(timer);timer=setTimeout(save,180)};
addEventListener("pagehide",()=>timer&&save());
window.onData=d=>{if(timer)return;C=d.config;CH=d.characters;UNDO=d.canUndo;if(d.lang!=LG){LG=d.lang;relabel()}window.redraw?.()};

// ── 翻譯：原始文字是中文，畫面上出現的文字自動換成選擇的語言 ──
const SRC=new WeakMap(),OUT=new WeakMap();
function tr(s){if(LG=="zh")return s;const t=s.trim();if(!t||!/[　-鿿＀-￯]/.test(t))return s;const i=LG=="ja"?0:1;let v=DICT[t]?.[i];
 if(v===undefined)for(const r of RULES){const m=t.match(r[0]);if(m){v=r[i+1].replace(/\$(\d)/g,(_,n)=>tr(m[n]??""));break}}
 if(v===undefined&&t.includes("、")){const p=t.split("、").map(x=>[x,tr(x)]);if(p.every(([a,b])=>a!=b||DICT[a]))v=p.map(x=>x[1]).join(i?", ":"、")}
 if(v===undefined){(window.MISS??=new Set).add(t);return s}return s.replace(t,()=>v)}
const hold=n=>(n.nodeType==1?n:n.parentElement)?.closest("[data-raw],script,style,textarea");
function text(n,force){if(hold(n))return;if(!force&&OUT.get(n)===n.data)return;const z=force&&SRC.has(n)&&OUT.get(n)===n.data?SRC.get(n):n.data;SRC.set(n,z);const v=tr(z);OUT.set(n,v);if(n.data!==v)n.data=v}
function attrs(e,force){if(hold(e)&&e.tagName!="TEXTAREA")return;for(const a of["aria-label","title","placeholder","alt"]){const v=e.getAttribute(a);if(!v)continue;const m=e.TR??={};const z=m[a]&&m[a][1]===v?m[a][0]:v;if(!force&&m[a]?.[1]===v)continue;const t=tr(z);m[a]=[z,t];if(t!==v)e.setAttribute(a,t)}}
function walk(n,force){if(n.nodeType==3)return text(n,force);if(n.nodeType!=1)return;attrs(n,force);for(const e of n.querySelectorAll("[aria-label],[title],[placeholder],[alt]"))attrs(e,force);const w=document.createTreeWalker(n,4);let t;while(t=w.nextNode())text(t,force)}
const relabel=()=>{document.documentElement.lang={zh:"zh-Hant",ja:"ja",en:"en"}[LG];walk(document.body,true)};
new MutationObserver(l=>{for(const m of l)if(m.type=="childList")m.addedNodes.forEach(n=>walk(n));else if(m.type=="characterData")text(m.target);else attrs(m.target)}).observe(document.body,{childList:true,subtree:true,characterData:true,attributes:true,attributeFilter:["aria-label","title","placeholder","alt"]});
relabel();

// ── macOS 的拉條換成 Liquid Glass（Windows 用系統原生的）──
function paint(x){const w=x.parentNode;if(!w.classList.contains("gl"))return;const p=(x.value-x.min)/(x.max-x.min);w.querySelector(".fl").style.width=w.querySelector(".th").style.left=`calc(12px + (100% - 24px)*${p})`}
function glass(root=document){if(MAC)for(const x of root.querySelectorAll("input[type=range]")){if(!x.parentNode.classList.contains("gl")){const w=document.createElement("span");w.className="gl "+x.className;x.className="";x.replaceWith(w);w.innerHTML='<i class="tr"></i><i class="fl"></i><i class="th"></i>';w.append(x);x.addEventListener("input",()=>paint(x))}paint(x)}}
document.addEventListener("mousedown",e=>{if(e.button==0&&e.target.closest(".drag")&&!e.target.closest("button,input,select,textarea,label"))send({cmd:"drag"})});
// 畫面不是網頁：不要跳出瀏覽器的右鍵選單、不要用快速鍵重新整理
document.addEventListener("contextmenu",e=>{if(!e.target.closest("input,textarea,[data-sel]"))e.preventDefault()});
document.addEventListener("keydown",e=>{if(e.key=="F5"||(e.key=="r"&&(e.metaKey||e.ctrlKey)))e.preventDefault()});
for(const e of["dragover","drop"])document.addEventListener(e,x=>x.preventDefault());
const CHILD=location.pathname!="/";
if(CHILD)document.addEventListener("keydown",e=>{if(e.key=="Escape")send({cmd:"close"})});
// 匯入、匯出的結果清單
const results=(el,o)=>{el.innerHTML=o.lines.map(([ok,t])=>`<li class="${ok?"y":"n"}">${esc(t)}</li>`).join("")};
