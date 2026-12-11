(function(){
var D=__DATA__, S=__STATE__, PROBE=__PROBE__, PATH=__PATH__, THEME="__THEME__";
var post=function(m){try{m.ob=m.ob||"msg";m.path=PATH;parent.postMessage(m,"*");}catch(e){}};
// ---- errors go to the app (a banner with "Fix with AI") ----
var errors=[];
function report(msg){msg=String(msg||"error").slice(0,400);if(errors.indexOf(msg)<0&&errors.length<20){errors.push(msg);if(!PROBE)post({ob:"error",msg:msg});}}
window.addEventListener("error",function(e){if(e&&e.message){report(e.message+(e.lineno?" (line "+e.lineno+")":""));}else if(e&&e.target&&e.target!==window){var t=e.target;report("could not load "+(t.src||t.href||t.tagName));}},true);
window.addEventListener("unhandledrejection",function(e){report("unhandled promise rejection: "+(e.reason&&e.reason.message||e.reason));});
var ce=console.error;console.error=function(){try{report(Array.prototype.map.call(arguments,function(a){return a&&a.message?a.message:typeof a==="object"?JSON.stringify(a):String(a);}).join(" "));}catch(_){}return ce.apply(console,arguments);};
// ---- spreadsheets ----
function file(f){var k=Object.keys(D);if(!k.length)return null;if(f==null)return D[k[0]];if(D[f])return D[f];
var l=String(f).toLowerCase();for(var i=0;i<k.length;i++){var n=k[i].toLowerCase();if(n===l||n.replace(/\.[^.]+$/,"")===l||n.split("/").pop()===l)return D[k[i]];}return null;}
function sheet(f,s){var x=file(f);if(!x)return null;if(s==null)return x.sheets[0]||null;if(typeof s==="number")return x.sheets[s]||null;
for(var i=0;i<x.sheets.length;i++)if(x.sheets[i].name===s)return x.sheets[i];return null;}
function rows(f,s){var x=sheet(f,s);return x?x.rows.map(function(r){return r.slice();}):[];}
function table(f,s){var r=rows(f,s);while(r.length&&!r[0].some(function(c){return c!=null&&c!=="";}))r.shift();if(!r.length)return[];
var h=r[0].map(function(c,i){return c==null||c===""?"col"+(i+1):String(c);});
return r.slice(1).filter(function(row){return row.some(function(c){return c!=null&&c!=="";});}).map(function(row){var o={};h.forEach(function(k,i){o[k]=row[i]==null?null:row[i];});return o;});}
// ---- saved state: localStorage works and the app keeps it per artifact ----
var mem={};try{if(S&&typeof S==="object")for(var k in S)mem[k]=String(S[k]);}catch(_){}
var timer=null;function save(){if(PROBE)return;clearTimeout(timer);timer=setTimeout(function(){post({ob:"state",data:mem});},250);}
var store={getItem:function(k){k=String(k);return Object.prototype.hasOwnProperty.call(mem,k)?mem[k]:null;},setItem:function(k,v){mem[String(k)]=String(v);save();},
removeItem:function(k){delete mem[String(k)];save();},clear:function(){mem={};save();},key:function(i){return Object.keys(mem)[i]||null;}};
Object.defineProperty(store,"length",{get:function(){return Object.keys(mem).length;}});
var native=true;try{window.localStorage.getItem("_");}catch(e){native=false;}
if(!native){try{Object.defineProperty(window,"localStorage",{configurable:true,get:function(){return store;}});}catch(_){}
try{var ss={};var sess={getItem:function(k){return ss.hasOwnProperty(k)?ss[k]:null;},setItem:function(k,v){ss[k]=String(v);},removeItem:function(k){delete ss[k];},clear:function(){ss={};}};
Object.defineProperty(window,"sessionStorage",{configurable:true,get:function(){return sess;}});}catch(_){}}
// ---- links to vault pages: [[Title]] in the text, or openblocks.open("Title") ----
function open(t){if(t)post({ob:"open",target:String(t)});}
var LINK=/\[\[([^\]|#]+)(#[^\]|]*)?(?:\|([^\]]+))?\]\]/g;
function linkify(root){if(!root||!document.body)return;var w=document.createTreeWalker(root,NodeFilter.SHOW_TEXT,{acceptNode:function(n){var p=n.parentNode&&n.parentNode.nodeName;return n.nodeValue.indexOf("[[")>=0&&p!=="SCRIPT"&&p!=="STYLE"&&p!=="TEXTAREA"&&p!=="CODE"?1:2;}});
var list=[];while(w.nextNode())list.push(w.currentNode);
list.forEach(function(n){var s=n.nodeValue,f=document.createDocumentFragment(),last=0,m;LINK.lastIndex=0;
while((m=LINK.exec(s))){f.appendChild(document.createTextNode(s.slice(last,m.index)));var a=document.createElement("a");a.href="#";a.className="ob-link";a.textContent=(m[3]||m[1]).trim();
a.setAttribute("data-ob-target",m[1].trim());a.addEventListener("click",function(e){e.preventDefault();open(this.getAttribute("data-ob-target"));});f.appendChild(a);last=LINK.lastIndex;}
f.appendChild(document.createTextNode(s.slice(last)));n.parentNode.replaceChild(f,n);});}
var lt=null;function relink(){clearTimeout(lt);lt=setTimeout(function(){linkify(document.body);},60);}
document.addEventListener("DOMContentLoaded",function(){linkify(document.body);try{new MutationObserver(function(ms){for(var i=0;i<ms.length;i++){if(ms[i].type==="childList"||ms[i].type==="characterData"){relink();return;}}}).observe(document.body,{childList:true,subtree:true,characterData:true});}catch(_){}
var st=document.createElement("style");st.textContent="a.ob-link{color:inherit;text-decoration:underline;text-decoration-style:dotted;cursor:pointer}@media print{.ob-noprint{display:none!important}}";document.head.appendChild(st);});
window.addEventListener("message",function(e){if(e.source!==parent||!e.data)return;if(e.data.ob==="print")window.print();});
window.openblocks={data:D,files:Object.keys(D),theme:THEME,path:PATH,file:file,sheets:function(f){var x=file(f);return x?x.sheets:[];},sheet:sheet,rows:rows,table:table,
open:open,print:function(){window.print();},store:store,errors:errors};
document.documentElement.dataset.theme=THEME;
// ---- check mode: the app loads the artifact hidden, clicks what looks clickable and reports ----
if(PROBE){
var side=0;window.alert=function(){side++;};window.confirm=function(){side++;return true;};window.prompt=function(){side++;return "";};window.print=function(){side++;};window.open=function(){side++;return null;};
var scrolls=0;window.addEventListener("scroll",function(){scrolls++;},true);
var visible=function(el){if(!el.isConnected)return false;var r=el.getBoundingClientRect();if(r.width<2||r.height<2)return false;var s=getComputedStyle(el);return s.visibility!=="hidden"&&s.display!=="none"&&s.opacity!=="0";};
var label=function(el){var t=(el.innerText||el.value||el.getAttribute("aria-label")||el.title||"").replace(/\s+/g," ").trim();if(t)return "\""+t.slice(0,48)+"\"";var d=el.tagName.toLowerCase();if(el.id)d+="#"+el.id;if(el.className&&typeof el.className==="string")d+="."+el.className.trim().split(/\s+/).join(".");return d;};
var clickable=function(){var out=[];var all=document.body?document.body.querySelectorAll("*"):[];for(var i=0;i<all.length&&out.length<400;i++){var el=all[i],tag=el.tagName;
if(tag==="BUTTON"||tag==="SUMMARY"||(tag==="A"&&el.hasAttribute("href"))||el.hasAttribute("onclick")||el.getAttribute("role")==="button"||(tag==="INPUT"&&/^(button|submit|checkbox|radio)$/i.test(el.type))){out.push(el);continue;}
if(tag!=="HTML"&&tag!=="BODY"&&getComputedStyle(el).cursor==="pointer"&&!(el.parentElement&&getComputedStyle(el.parentElement).cursor==="pointer"))out.push(el);}return out;};
var done=[],dead=[],clicks=0,changes=0;
var mo=new MutationObserver(function(ms){changes+=ms.length;});
var wait=function(ms){return new Promise(function(r){setTimeout(r,ms);});};
var run=async function(){await wait(500);try{mo.observe(document.documentElement,{subtree:true,childList:true,attributes:true,characterData:true});}catch(_){}
for(var round=0;round<8&&clicks<60;round++){var list=clickable().filter(function(el){return done.indexOf(el)<0&&visible(el);});if(!list.length)break;
for(var i=0;i<list.length&&clicks<60;i++){var el=list[i];if(done.indexOf(el)>=0||!visible(el))continue;done.push(el);
if(el.disabled||el.getAttribute("aria-disabled")==="true")continue;
var before=changes,hash=location.hash,y=window.scrollY,ne=errors.length,sd=side,sc=scrolls;try{el.click();}catch(e){report(e.message);}clicks++;await wait(90);
var same=function(){return changes===before&&location.hash===hash&&window.scrollY===y&&errors.length===ne&&side===sd&&scrolls===sc;};if(same())await wait(350);
var native=/^(INPUT|SELECT|TEXTAREA|LABEL)$/.test(el.tagName)||el.closest("label");
if(same()&&!native&&!el.classList.contains("ob-link")&&!el.closest("canvas")&&!el.querySelector("canvas"))dead.push(label(el));}}
post({ob:"probe",id:PROBE,errors:errors.slice(0,12),dead:dead.slice(0,12),clicked:clicks,text:(document.body&&document.body.innerText||"").length});};
if(document.readyState==="complete")run();else window.addEventListener("load",run);}
})();
