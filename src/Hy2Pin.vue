<script setup lang="ts">
import { computed, ref, watch, onBeforeUnmount, nextTick } from "vue"
import { AlertCircle, CheckCircle2, Copy, Fingerprint, LoaderCircle, RefreshCw } from "lucide-vue-next"
import { api } from "./bridge"
import { portList, serverHost, shaPin, type Obj } from "./nodes"

const props=defineProps<{
  modelValue:string
  nodeId:string
  host:string
  port:number
  ports:string
  sni:string
  family:string
  ipv6:boolean
  cfg:Obj
  busy:boolean
}>()
const emit=defineEmits<{"update:modelValue":[pin:string];loading:[value:boolean]}>()
type Snapshot={pin:string;verified:boolean;address:string;name:string}
const data=ref<Snapshot>()
const loading=ref(false), error=ref(""), acknowledged=ref(false), copied=ref(false)
const input=ref<HTMLTextAreaElement>()
const panel=ref<HTMLElement>()
const current=computed(()=>{
  if(!props.modelValue.trim())return ""
  try{return shaPin(props.modelValue)}catch{return props.modelValue.trim().toLowerCase()}
})
const same=computed(()=>!!data.value&&current.value===data.value.pin)
const member=computed(()=>!!data.value&&current.value.split(",").includes(data.value.pin))
const different=computed(()=>!!current.value&&!member.value)
const caution=computed(()=>different.value||!data.value?.verified)
let epoch=0, applied="", previous=""
watch(loading,value=>emit("loading",value),{flush:"sync"})
onBeforeUnmount(()=>{epoch++;emit("loading",false)})
watch(()=>[props.nodeId,props.host,props.port,props.ports,props.sni,props.family,props.ipv6],()=>{
  epoch++
  loading.value=false
  data.value=undefined
  error.value=""
  copied.value=acknowledged.value=false
  if(applied&&current.value===applied)emit("update:modelValue",previous)
  applied=previous=""
})
watch(current,()=>{acknowledged.value=false})
function manual(){
  input.value?.focus()
  input.value?.select()
}
async function paste(){
  const key=epoch, original=props.modelValue
  let text=""
  try{text=await navigator.clipboard.readText()}
  catch{error.value="剪贴板无法读取，请在输入框按 Ctrl+V";manual();return}
  if(key!==epoch||props.busy||props.modelValue!==original)return
  try{
    const pin=shaPin(text)
    if(pin.includes(","))throw Error("请一次只粘贴一枚指纹")
    edit(pin)
  }catch(e){error.value=String(e instanceof Error?e.message:e)}
  await nextTick()
  manual()
}
function edit(value:string){
  error.value=""
  applied=previous=""
  emit("update:modelValue",value)
}
async function retrieve(){
  if(loading.value||props.busy)return
  const key=++epoch
  data.value=undefined
  error.value=""
  acknowledged.value=copied.value=false
  loading.value=true
  try{
    const host=serverHost(props.host)
    const sni=props.sni?serverHost(props.sni):""
    const ports=props.ports?portList(props.ports):""
    const port=Number(props.port)
    if(!ports&&(!Number.isInteger(port)||port<1||port>65535))throw Error("请填写 1–65535 的端口")
    if(!props.ipv6&&host.includes(":"))throw Error("请先在网络设置中启用 IPv6")
    const result:Snapshot=await api("hy2Fingerprint",{
      host,sni,port,ports,family:props.family,ipv6:props.ipv6,alpn:props.cfg.alpn,
      obfs:props.cfg.obfs,obfsPassword:props.cfg["obfs-password"]
    })
    if(key===epoch)data.value={...result,pin:shaPin(result.pin)}
  }catch(e){
    if(key===epoch)error.value=e instanceof Error?e.message:String(e)
  }finally{
    if(key===epoch){
      loading.value=false
      await nextTick()
      if(key===epoch)panel.value?.scrollIntoView({block:"nearest"})
    }
  }
}
function usePin(){
  if(!data.value||props.busy||same.value||(caution.value&&!acknowledged.value))return
  if(!applied)previous=props.modelValue
  applied=data.value.pin
  emit("update:modelValue",applied)
  void nextTick(()=>input.value?.focus())
}
async function copyPin(){
  if(!data.value)return
  const key=epoch
  try{await navigator.clipboard.writeText(data.value.pin);if(key===epoch)copied.value=true}
  catch{if(key===epoch)error.value="请选中下方的指纹手动复制"}
}
</script>
<template>
  <section class="pinBlock">
    <div class="space">
      <label for="hy2Pin">证书 SHA-256 指纹（可选）</label>
      <button class="light" type="button" :disabled="loading||busy" @click="retrieve">
        <LoaderCircle v-if="loading" class="spin"/><RefreshCw v-else-if="data"/><Fingerprint v-else/>
        {{loading?"获取中…":data?"重新获取":"获取指纹"}}
      </button>
    </div>
    <textarea id="hy2Pin" ref="input" spellcheck="false" autocomplete="off" :value="modelValue"
      :disabled="busy" @input="edit(($event.target as HTMLTextAreaElement).value)"
      placeholder="手动输入或粘贴一枚 SHA-256 指纹，可带冒号" />
    <div class="pinActions">
      <button class="link" type="button" :disabled="busy" @click="manual">手动输入</button>
      <button class="link" type="button" :disabled="busy" @click="paste">粘贴指纹</button>
      <button class="link" type="button" :disabled="busy||!modelValue" @click="edit('');manual()">清空</button>
    </div>
    <small v-if="modelValue.includes(',')" :class="member?'good':'blue'">
      {{member?"实测指纹在原列表内，核对后可选用。":"当前内核只支持一枚指纹，请获取并核对后填入，或手动选填一枚。"}}
    </small>
    <small v-if="!data&&!error">直连节点的 UDP 端口读取证书，不发送登录密码。{{ports?"跳端口最多尝试两个候选端口。":""}}</small>
    <small v-if="error" role="alert" class="bad">{{error}}</small>
    <div v-if="data" ref="panel" class="pinResult" aria-live="polite">
      <div class="space">
        <b :class="data.verified?'good':'warnPin'">
          <CheckCircle2 v-if="data.verified"/><AlertCircle v-else/>
          {{data.verified?"证书链和名称验证通过":"证书未通过可信验证"}}
        </b>
        <button class="link" type="button" @click="copyPin"><Copy/>{{copied?"已复制":"复制指纹"}}</button>
      </div>
      <small>QUIC · {{data.address}} · {{data.name}}</small>
      <code>{{data.pin}}</code>
      <small v-if="different" class="bad">与输入框中的指纹不一致，请先确认是否换证。</small>
      <label v-if="caution&&!same" class="ack">
        <input type="checkbox" v-model="acknowledged"/>
        已通过其他可信渠道核对该指纹
      </label>
      <div class="space">
        <small :class="{good:same}">{{same ? (applied ? "已填入，保存后生效" : "与当前指纹一致") : caution ? "核对后勾选再填入" : "填入后仍可手动修改"}}</small>
        <button type="button" class="primary" :disabled="busy||same||(caution&&!acknowledged)" @click="usePin">
          {{same?"已填入":different?"一键替换":"一键填入"}}
        </button>
      </div>
    </div>
  </section>
</template>
<style scoped>
.pinBlock,.pinResult{display:grid;gap:8px;font-size:13px;min-width:0}
.pinBlock>.space button{padding:0 10px;font-size:12px}
.pinBlock #hy2Pin{min-width:0;width:100%;height:58px;resize:vertical;user-select:text;cursor:text;word-break:break-all;font:13px/18px Consolas,monospace;padding:9px 11px}
.pinActions{display:flex;align-items:center;gap:16px}
.pinActions button{color:var(--brand);font-size:12px;height:24px}
.pinActions button:last-child{margin-left:auto;color:var(--sub)}
.pinResult .primary{font-size:12px;height:30px;padding:0 12px}
.pinResult{scroll-margin-block:14px}
.pinResult{background:var(--fade);border-radius:11px;padding:13px;overflow-wrap:anywhere}
.pinResult b,.ack{display:flex;gap:6px;align-items:center}
.pinResult code{display:block;user-select:all;line-height:1.55;word-break:break-all;font:13px/1.5 Consolas,monospace}
.warnPin{color:#d88720}
.pinResult .ack input{accent-color:var(--brand);height:17px;width:17px;margin:0}
.pinResult small,.pinBlock small{line-height:1.5}
</style>
