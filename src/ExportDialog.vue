<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue"
import { FileJson, ClipboardCopy, Link2, Braces, Share2, X, ChevronDown, FileDown, Copy, ShieldAlert } from "lucide-vue-next"
import type { ShareNode } from "../shared/share"
import { exportData } from "./export"
const props=defineProps<{items:ShareNode[],port:number,ipv6:boolean,mtu:number,send:(op:string,text:string)=>Promise<any>}>()
const emit=defineEmits<{close:[],done:[msg:string]}>()
const options=[
 ["save", FileJson, "导出所选完整配置", "保存 JSON"],
 ["config", ClipboardCopy, "复制所选完整配置", "剪贴板"],
 ["links", Link2, "复制分享链接", "Ctrl + C"],
 ["base64", Braces, "复制分享链接 · Base64 编码", "UTF-8"],
 ["inner", Share2, "复制 v2rayN 内部分享链接", "v2rayn://"]
] as const
const busy=ref(false),failure=ref(""),panel=ref<HTMLDivElement>(),more=ref(false)
const last=document.activeElement
function close(){if(!busy.value)emit("close")}
async function output(action:string,file=false){
  if(busy.value)return
  failure.value="";busy.value=true
  try{
    const text=exportData(action,props.items,props.port,props.ipv6,props.mtu)
    if(new TextEncoder().encode(text).length>8388608)throw Error("超过 8 MB，请分批导出")
    const op=action==="save"?"exportConfig":file?"exportFile":"copyNodes"
    if(await props.send(op,text)===false)return
    emit("done",(op==="copyNodes"?"已复制":"已保存")+" · "+props.items.length+" 个节点")
  }catch(e){failure.value=e instanceof Error?e.message:typeof e==="string"?e:"导出失败，请检查所选节点"}
  finally{busy.value=false}
}
function keys(e:KeyboardEvent){
 if(e.key==="Escape"){e.stopPropagation();close();return}
 if(e.ctrlKey&&!e.altKey&&!e.shiftKey&&e.key.toLowerCase()==="c"){
   if(window.getSelection()?.toString())return
   e.preventDefault();e.stopPropagation();void output("links");return
 }
 if(e.key!=="Tab")return
 const nodes=panel.value?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")
 if(!nodes?.length)return
 const first=nodes[0],end=nodes[nodes.length-1]
 if(e.shiftKey&&document.activeElement===first){end.focus();e.preventDefault()}
 else if(!e.shiftKey&&document.activeElement===end){first.focus();e.preventDefault()}
}
onMounted(()=>{panel.value?.querySelector("button")?.focus();document.addEventListener("keydown",keys,true)})
onUnmounted(()=>{document.removeEventListener("keydown",keys,true);if(last instanceof HTMLElement)last.focus()})
</script>
<template>
 <div class="overlay" @mousedown.self="close">
  <div ref="panel" class="dialog card exportBox" role="dialog" aria-modal="true" aria-label="导出节点">
   <div class="space"><h2><Share2/>导出节点 <small>已选 {{items.length}} 条</small></h2><button class="icon" aria-label="关闭" @click="close"><X/></button></div>
   <details><summary>查看所选节点 · {{items[0]?.name}}{{items.length>1?' 等':''}}</summary><div class="names"><span v-for="(n,i) in items" :key="i">{{i+1}}. {{n.name}}</span></div></details>
   <div class="choices">
    <button v-for="[action,icon,label,hint] in options" :key="action" class="item" :class="{accent:action==='links'}" :disabled="busy" @click="output(action)">
     <component :is="icon"/>{{label}}<small>{{hint}}</small>
    </button>
   </div>
   <p>完整配置为独立的 Mihomo JSON，包含本地端口、所选节点、选择组和基础分流。普通链接每行一条，Base64 对整组链接编码。</p>
   <button class="link" :aria-expanded="more" @click="more=!more">更多格式 · TXT / YAML / 无损链接<ChevronDown/></button>
   <div v-if="more" class="extra">
    <button class="outline" :disabled="busy" @click="output('links',true)"><FileDown/>链接 TXT</button>
    <button class="outline" :disabled="busy" @click="output('yaml',true)"><FileDown/>YAML 文本</button>
    <button class="outline" :disabled="busy" @click="output('yaml')"><Copy/>复制 YAML</button>
    <button class="outline" :disabled="busy" @click="output('native')"><Copy/>NexusProxy 无损链接</button>
   </div>
   <div class="privacy"><ShieldAlert/>含明文凭据，Base64 不是加密。仅分享给可信任的人。</div>
   <small class="bad" role="alert" v-if="failure">{{failure}}</small>
  </div>
 </div>
</template>
<style scoped>
.exportBox{gap:12px;width:min(510px,94vw)}
h2 small{font-weight:500;font-size:13px}
details{padding:9px 12px;border-radius:9px;color:var(--sub);background:var(--fade);font-size:13px}
summary{cursor:pointer;white-space:nowrap;text-overflow:ellipsis;overflow:hidden}
.names{margin-top:8px;display:grid;line-height:1.9;overflow:auto;max-height:120px;overflow-wrap:anywhere}
.choices{display:grid;gap:2px;background:var(--card);border:1px solid var(--border);border-radius:14px;padding:6px}
.item{height:45px;padding:0 12px;gap:12px;font-size:14px;font-weight:550;justify-content:flex-start}
.item svg{color:var(--brand)}
.item small{margin-left:auto;font-size:12px;font-weight:500}
.item:hover,.item:focus-visible{background:var(--fade);color:var(--brand)}
.item.accent{color:var(--brand);background:var(--light)}
.item.accent small{background:var(--card);color:var(--brand);border-radius:5px;padding:3px 6px}
.extra{display:grid;grid-template-columns:1fr 1.3fr;gap:8px}
.privacy{display:flex;align-items:center;gap:7px;font-size:12px;background:#ffb60015;color:var(--sub);border-radius:9px;padding:10px}
.privacy svg{color:#eb8b12}
.exportBox .link{align-self:flex-start}
</style>
