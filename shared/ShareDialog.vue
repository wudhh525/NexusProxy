<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted } from "vue"
import { X, Copy, FileDown, Share2, Link2, FileText, ShieldAlert } from "lucide-vue-next"
import { shareLinks, shareText, type ShareNode, type Reader } from "./share"

const props=defineProps<{
  items:ShareNode[]
  parse:Reader
  mobile:boolean
  send:(op:string, data:string)=>Promise<any>
}>()
const emit=defineEmits<{ close:[], done:[message:string] }>()
const links=ref(true),sending=ref(false),failure=ref(""),panel=ref<HTMLDivElement>()
const lastFocus=document.activeElement
function close(){if(!sending.value)emit("close")}
function keys(e:KeyboardEvent){
  if(e.key==="Escape"){e.stopPropagation();close()}
  if(e.key!=="Tab")return
  const buttons=panel.value?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")
  if(!buttons?.length)return
  const first=buttons[0],last=buttons[buttons.length-1]
  if(e.shiftKey&&document.activeElement===first){last.focus();e.preventDefault()}
  if(!e.shiftKey&&document.activeElement===last){first.focus();e.preventDefault()}
}
onMounted(()=>{panel.value?.querySelector("button")?.focus();document.addEventListener("keydown",keys,true)})
onUnmounted(()=>{document.removeEventListener("keydown",keys,true);if(lastFocus instanceof HTMLElement)lastFocus.focus()})
const result=computed(()=>{
  try{
    const data=links.value?shareLinks(props.items,props.parse):{text:shareText(props.items),custom:0}
    if(new TextEncoder().encode(data.text).length>8388608)return {error:"超过 8 MB，请分批导出"}
    return {...data,error:""}
  }catch{return {error:links.value?"有节点无法转换成链接，请改用分享文本":"生成失败，请检查节点配置"}}
})
async function output(action:string){
  const data=result.value
  if(sending.value||!("text" in data)||!data.text||!props.items.length)return
  failure.value="";sending.value=true
  try{
    const count=props.items.length
    if(await props.send(action,data.text)===false)return
    emit("done",action==="shareText"?"已打开系统分享面板":(action==="exportFile"?"已保存 TXT":"已复制")+` · ${count} 个节点`)
  }catch(e){failure.value=typeof e==="string"?e:e instanceof Error?e.message:"导出失败，请改用保存 TXT"}
  finally{sending.value=false}
}
</script>
<template>
  <div class="overlay" @mousedown.self="close">
    <div class="dialog card sharePanel" ref="panel" role="dialog" aria-modal="true" aria-label="分享所选节点">
      <div class="space"><h2><Share2/>分享节点 · {{items.length}}</h2>
        <button class="icon" :disabled="sending" aria-label="关闭分享" @click="close"><X/></button>
      </div>
      <div class="picked">
        <span v-for="(n,i) in items.slice(0,16)" :key="i">{{n.name}}</span>
        <span v-if="items.length>16">另 {{items.length-16}} 个</span>
      </div>
      <div class="formats">
        <button v-for="b in [true,false]" :key="String(b)" :aria-pressed="links===b" :disabled="sending" @click="links=b;failure=''">
          <component :is="b?Link2:FileText"/>{{ b?"分享链接":"分享文本" }}
        </button>
      </div>
      <p>{{links?"每行一个节点链接，使用当前名称和地址。":"Clash YAML · proxies 列表，保留传输、认证和自定义配置。可直接导回两端。"}}</p>
      <p v-if="'custom' in result && result.custom" class="warning">{{result.custom}} 条含扩展参数，已用 NexusProxy 专用链接保留，请用 0.5.7 或更高版导入。</p>
      <div class="warning"><ShieldAlert/>包含节点密码或密钥，未加密。仅发给可信任的人，不含订阅地址、测速记录和分流规则。</div>
      <small role="alert" v-if="failure||result.error" class="bad">{{failure||result.error}}</small>
      <div class="exportActions">
        <button class="outline" :disabled="sending||!!result.error" @click="output('exportFile')"><FileDown/>保存 TXT</button>
        <button class="primary" :disabled="sending||!!result.error" @click="output('copyNodes')"><Copy/>复制{{links?"链接":"文本"}}</button>
        <button v-if="mobile" class="light" :disabled="sending||!!result.error" @click="output('shareText')"><Share2/>系统分享</button>
      </div>
    </div>
  </div>
</template>
<style scoped>
.sharePanel{gap:15px}
.picked{display:flex;flex-wrap:wrap;gap:6px;max-height:17vh;overflow:auto}
.picked span{background:var(--fade);border-radius:6px;padding:5px 9px;font-size:12px;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.formats,.exportActions{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:9px}
.formats button{border:1px solid var(--border);padding:14px 5px;font-weight:600}
.formats [aria-pressed=true]{color:var(--brand);border-color:var(--brand);background:var(--light)}
.warning{padding:11px 13px;color:var(--ink);border-radius:10px;background:#ffae231a;font-size:13px;line-height:1.65}
.warning svg{vertical-align:middle;margin-right:6px;color:#eb8b12}
.exportActions .light{grid-column:1/-1}
.exportActions button{padding:0 6px;min-height:42px}
</style>
