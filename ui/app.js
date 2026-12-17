// 兩個視窗共用：與程式溝通、macOS 的拉條換成 Liquid Glass（Windows 用系統原生的）
const send=m=>window.ipc?.postMessage(m);
if(navigator.userAgent.includes("Windows"))document.body.classList.add("win");
const MAC=/Macintosh/.test(navigator.userAgent);if(MAC)document.body.classList.add("mac");
function paint(x){const w=x.parentNode;if(!w.classList.contains("gl"))return;const p=(x.value-x.min)/(x.max-x.min),l=`calc(12px + (100% - 24px)*${p})`;w.querySelector(".fl").style.width=w.querySelector(".th").style.left=l}
function glass(root=document){if(MAC)for(const x of root.querySelectorAll("input[type=range]")){if(!x.parentNode.classList.contains("gl")){const w=document.createElement("span");w.className="gl "+x.className;x.className="";x.replaceWith(w);w.innerHTML='<i class="tr"></i><i class="fl"></i><i class="th"></i>';w.append(x);x.addEventListener("input",()=>paint(x))}paint(x)}}
document.addEventListener("mousedown",e=>{if(e.button==0&&e.target.closest(".drag")&&!e.target.closest("button,input,select,textarea,label"))send("drag")});
