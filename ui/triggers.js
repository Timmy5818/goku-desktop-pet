// 設定視窗與顯示時機視窗共用：有哪些時機、排程時間怎麼比較
// 第 4 欄：1 = 需要 AI 連動。第 5 欄：1 = 可以用在好幾個狀態（各自設定內容）
const T=[["think","AI 思考、產生訊息",["你送出問題，AI 還在想","AI 正在打字回覆你"],1],["tool","AI 使用工具",["AI 在讀檔案、改程式","AI 在執行指令或上網查資料"],1],["ask","等你同意或回覆",["AI 問你能不能執行指令","AI 有問題要你回答"],1],["done","AI 剛做完",["AI 回覆完，任務剛結束"],1],["idle","太久沒用 AI",["離上次 AI 工作已經過了一段時間"],1],["app","開啟某個程式",["你指定的程式開著的時候"],0,1],["time","排程",["到了你設定的星期和時間"],0,1],["away","電腦沒人用",["一段時間沒動滑鼠和鍵盤"],0],["free","平常",["沒有符合其他情境的時候"],0]];
const DAYS=["每天","平日","週末"],trig=k=>T.find(t=>t[0]==k),live=k=>C.ai_on||!trig(k)[3];
// 中文頓號是句子的一部分，所以每個名稱分開放，翻譯才認得
const names=l=>l.map(k=>`<span>${trig(k)[1]}</span>`).join('<span data-sep></span>');
const hm=m=>String(m/60|0).padStart(2,0)+":"+String(m%60).padStart(2,0),mins=t=>{const[h,m]=t.split(":");return h*60+ +m||0};
// 跨午夜的時段拆成兩天比較；這樣「星期五晚上到星期六凌晨」和「週末」也比得出來
const spans=o=>{const r=[];for(let d=0;d<7;d++){if(o.days==1&&d>4||o.days==2&&d<5)continue;const s=d*1440;if(o.from<o.to)r.push([s+o.from,s+o.to]);else{r.push([s+o.from,s+1440]);const n=(d+1)%7*1440;r.push([n,n+o.to])}}return r};
const clash=(a,b)=>spans(a).some(([x,y])=>spans(b).some(([u,v])=>x<v&&u<y));
