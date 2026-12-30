<script setup lang="ts">
import {computed, onMounted, onBeforeUnmount, ref, shallowRef, watch} from "vue";
import {Check, ChevronLeft, ChevronRight, RefreshCw, Search, Undo2, X} from "lucide-vue-next";
import {api} from "./bridge";
import {GOOGLE_APP, GOOGLE_PLAY, googleLinks} from "./googleScope";

type Item={pkg:string;label:string;system?:boolean;uid?:number;shared?:boolean;helper?:boolean;enabled?:boolean};
const props=defineProps<{value:string;only:boolean;locked:boolean;saving:boolean;error:string;review?:boolean}>();
const emit=defineEmits<{apply:[value:string];close:[]}>();
const draft=ref(props.value), previous=ref<string|null>(null), editing=ref(false);
const items=shallowRef<Item[]>([]), loading=ref(false), failed=ref(""), refresh=ref(0);
const term=ref(""), scope=ref(props.only&&props.locked?"yes":"all"), kind=ref("all"), page=ref(0), list=ref<HTMLElement>();
const detailsError=ref("");
async function showDetails(pkg:string){
  detailsError.value="";
  try{await api("appDetails",pkg)}
  catch{detailsError.value="无法打开应用信息，请在系统设置中选择目标应用。"}
}
const failedIcons=ref(new Set<string>());
const selected=computed(()=>new Set(draft.value.split(/[\s,，;；]+/).filter(Boolean)));
const sharedSelected=computed(()=>new Set(items.value
  .filter(a=>a.shared&&selected.value.has(a.pkg)).map(a=>a.uid)));
const invalid=computed(()=>[...selected.value].some(pkg=>!/^[a-zA-Z0-9_.]+$/.test(pkg)||pkg==="app.nexusproxy.mobile"));
const readonly=computed(()=>props.locked||props.saving);
const reviewing=ref(!!props.review&&props.only);
const links=computed(()=>googleLinks(selected.value));
const suggestions=computed(()=>{
  if(!props.only)return [];
  const results=[];
  if(links.value.host)results.push({pkg:GOOGLE_APP,label:"Google 应用",note:"Gemini 由它托管。仅选 Gemini 时，由 Google 应用发出的请求不在白名单内。"});
  if(links.value.play)results.push({pkg:GOOGLE_PLAY,label:"Google Play 服务（可选）",note:"部分登录和账号服务由它处理。勾选后，其他应用委托给它的网络请求也会进入 VPN。"});
  return results.map(x=>({...x,available:items.value.some(a=>a.pkg===x.pkg&&a.enabled)}));
});
const extras=ref<string[]>([]);
const additions=computed(()=>suggestions.value.filter(x=>x.available&&extras.value.includes(x.pkg)).map(x=>x.pkg));
function saveSelection(){
  if(readonly.value||invalid.value)return;
  if(!reviewing.value&&suggestions.value.length){
    extras.value=[];
    reviewing.value=true;
    return;
  }
  const names=new Set(selected.value);
  if(reviewing.value)for(const pkg of additions.value)names.add(pkg);
  emit("apply",[...names].join("\n"));
}
const catalog=computed(()=>{
  // Keep non-launcher services out of bulk select/invert unless already selected.
  const map=new Map(items.value.filter(a=>!a.helper||selected.value.has(a.pkg)).map(a=>[a.pkg,a]));
  for(const pkg of selected.value)if(!map.has(pkg))map.set(pkg,{pkg,label:"手动添加 / 未列出"});
  return [...map.values()];
});
const matches=computed(()=>{
  const q=term.value.trim().toLowerCase();
  return catalog.value.filter(a=>{
    if(kind.value==="manual"&&a.system!==undefined)return false;
    if(kind.value==="user"&&a.system!==false)return false;
    if(kind.value==="system"&&a.system!==true)return false;
    return !q||(a.label+" "+a.pkg).toLowerCase().includes(q);
  });
});
const hits=computed(()=>matches.value.filter(a=>selected.value.has(a.pkg)).length);
const tabs=computed(()=>[
  {id:"all",name:"全部",count:matches.value.length},
  {id:"yes",name:"已选",count:hits.value},
  {id:"no",name:"未选",count:matches.value.length-hits.value},
]);
const shown=computed(()=>scope.value==="all"?matches.value:
  matches.value.filter(a=>selected.value.has(a.pkg)===(scope.value==="yes")));
const pageSize=32;
const pages=computed(()=>Math.max(1,Math.ceil(shown.value.length/pageSize)));
const rows=computed(()=>shown.value.slice(page.value*pageSize,(page.value+1)*pageSize));
watch([term,scope,kind,refresh],()=>{page.value=0;if(list.value)list.value.scrollTop=0});
watch(pages,n=>{if(page.value>=n)page.value=n-1});
watch(page,()=>{if(list.value)list.value.scrollTop=0});
async function load(){
  if(loading.value)return;
  loading.value=true;
  failed.value="";
  try{items.value=await api("apps",props.only);failedIcons.value.clear();refresh.value++}
  catch(e){failed.value="读取应用列表失败，可刷新或手动输入包名。"}
  finally{loading.value=false}
}
function modify(action:"add"|"remove"|"invert",one?:Item){
  if(readonly.value)return;
  const set=new Set(selected.value);
  // Take one snapshot: changing the selection may also change the active filter.
  for(const a of one?[one]:shown.value){
    if(action==="remove"||(action==="invert"&&set.has(a.pkg)))set.delete(a.pkg);
    else set.add(a.pkg);
  }
  const next=[...set].join("\n");
  if(draft.value!==next){previous.value=draft.value;draft.value=next}
}
function undo(){
  if(previous.value===null||readonly.value)return;
  draft.value=previous.value;
  previous.value=null;
}
function resumed(){if(!document.hidden)void load()}
onMounted(()=>{document.addEventListener("visibilitychange",resumed);void load()});
onBeforeUnmount(()=>{
  document.removeEventListener("visibilitychange",resumed);
  void api("closeApps").catch(()=>{});
});
</script>

<template>
  <div class="overlay catalogBackdrop">
    <section class="card catalog" role="dialog" aria-modal="true" aria-label="选择应用">
      <header>
        <div><h2>{{only?"白名单":"黑名单"}} · {{reviewing?"核对关联应用":"选择应用"}}</h2>
          <small>{{only?"仅勾选的应用进入 VPN":"勾选的应用绕过 VPN"}} · 已选 {{selected.size}}</small>
        </div>
        <button aria-label="关闭" :disabled="saving" @click="emit('close')"><X/></button>
      </header>
      <template v-if="reviewing">
        <div class="catalogRows reviewApps">
          <p>其他应用代发的请求不会自动跟随白名单。请确认是否一起接管：</p>
          <small v-if="loading">正在核对本机安装状态…</small>
          <small v-else-if="failed" class="bad">{{failed}}</small>
          <label v-else v-for="a in suggestions" :key="a.pkg" :class="{marked:extras.includes(a.pkg)}">
            <span><b>{{a.label}}</b><small>{{a.pkg}}</small><small>{{a.note}}</small>
              <small v-if="!a.available" class="bad">当前用户未安装、未启用或不可见，无法加入。</small>
            </span>
            <input type="checkbox" v-model="extras" :value="a.pkg" :disabled="readonly||!a.available"/>
          </label>
          <small>按整个应用接管，非仅限登录请求。未勾选的应用不会加入。更改后请重开目标应用。</small>
        </div>
      </template>
      <template v-else-if="!editing">
        <div class="catalogSearch">
          <label><Search/><input type="search" placeholder="应用名称或包名" v-model="term" aria-label="搜索应用"/></label>
          <select v-model="kind" aria-label="应用类型">
            <option value="all">所有类型</option><option value="user">用户应用</option>
            <option value="system">系统应用</option><option value="manual">未列出</option>
          </select>
          <button :disabled="loading" aria-label="刷新应用" @click="load"><RefreshCw :class="{spin:loading}"/></button>
        </div>
        <div class="catalogTabs">
          <button v-for="tab in tabs" :key="tab.id" :aria-pressed="scope===tab.id"
            :aria-label="tab.id==='no'?'仅显示未选择':tab.id==='yes'?'仅显示已选择':'全部应用'"
            @click="scope=tab.id">{{tab.name}} {{tab.count}}</button>
        </div>
        <div class="catalogActions" v-if="!locked">
          <button :disabled="!shown.length||loading||saving||scope==='yes'" @click="modify('add')">全选结果</button>
          <button :disabled="!shown.length||loading||saving" @click="modify('invert')">反选</button>
          <button :disabled="!hits||loading||saving||scope==='no'" @click="modify('remove')">移除结果</button>
          <button :disabled="previous===null||saving" @click="undo"><Undo2/>撤销</button>
        </div>
        <small v-if="only&&selected.size">旧连接可能仍走原网络。请保存工作，在「应用信息」中停止目标应用，连上后再打开。无需清除数据。</small>
        <small v-if="failed||detailsError" class="bad">{{failed||detailsError}}</small>
        <div class="catalogRows" ref="list">
          <div v-for="a in rows" :key="a.pkg" class="catalogItem">
          <label :class="{marked:selected.has(a.pkg)}">
            <img v-if="a.system!==undefined&&!failedIcons.has(a.pkg)" :src="'/app-icon/'+encodeURIComponent(a.pkg)+'?v='+refresh"
              alt="" loading="lazy" decoding="async" @error="failedIcons.add(a.pkg)"/>
            <i v-else>{{a.system===undefined?'#':a.label.slice(0,1)}}</i>
            <span><b>{{a.label}}</b><small>{{a.pkg}}</small>
              <small v-if="a.shared" class="shared">共享 UID {{a.uid}}{{!selected.has(a.pkg)&&sharedSelected.has(a.uid)?(only?" · 同组已接管":" · 同组已绕过"):""}}</small>
            </span>
            <input type="checkbox" :disabled="readonly" :checked="selected.has(a.pkg)" @change="modify('invert',a)"/>
          </label>
          <button v-if="only&&selected.has(a.pkg)&&a.enabled&&!a.helper&&a.pkg!==GOOGLE_PLAY" :disabled="saving" :aria-label="a.label+' · 应用信息'" @click="showDetails(a.pkg)">应用信息</button>
          </div>
          <div v-if="!rows.length" class="catalogEmpty">{{loading?"正在读取本机应用…":scope==="no"&&matches.length?"当前结果已全部选中":"没有符合条件的应用"}}</div>
        </div>
        <div class="catalogPages" v-if="pages>1">
          <button aria-label="上一页" :disabled="page===0" @click="page--"><ChevronLeft/></button>
          <small>{{page+1}} / {{pages}} · 批量操作包含全部 {{shown.length}} 条结果</small>
          <button aria-label="下一页" :disabled="page>=pages-1" @click="page++"><ChevronRight/></button>
        </div>
      </template>
      <template v-else>
        <small>每行一个包名。未在启动器中显示的应用也可手动添加。重复项自动合并。</small>
        <textarea v-model="draft" :readonly="readonly" @input="previous=null" spellcheck="false" placeholder="com.example.app" aria-label="编辑应用包名"/>
      </template>
      <small v-if="error||invalid" class="bad">{{error||"包名无效或包含星枢代理自身，请手动修正。"}}</small>
      <small v-else-if="sharedSelected.size" class="shared">Android 按 UID 分流。同一 UID 的应用不能单独设置，勾选其中一个会影响整组。</small>
      <small v-else-if="locked">当前只读，断开 VPN 并停止检测后可修改。</small>
      <small v-else-if="!selected.size">{{only?"白名单为空，连接前请至少选择一项。":"黑名单为空，所有其他应用都将进入 VPN。"}}</small>
      <footer>
        <button v-if="reviewing" :disabled="saving" @click="reviewing=false;extras=[]">返回名单</button>
        <button v-else @click="editing=!editing">{{editing?"返回列表":"手动包名"}}</button>
        <button v-if="!locked" :disabled="saving" @click="emit('close')">取消</button>
        <button v-if="locked" class="primary" @click="emit('close')">完成</button>
        <button v-else class="primary" :disabled="invalid||saving||(reviewing&&loading)" @click="saveSelection"><Check/>{{saving?"保存中":reviewing?(additions.length?"加入并保存":"只存原名单"):suggestions.length?"核对并保存":"保存名单"}}</button>
      </footer>
    </section>
  </div>
</template>

<style scoped>
.catalogBackdrop{padding:12px;backdrop-filter:none;background:#101b3e66;z-index:15}
.catalog{display:flex;flex-direction:column;min-height:0;width:min(560px,100%);height:min(790px,94vh);height:min(790px,94dvh);max-height:100%;padding:15px;gap:9px;overflow:hidden;border-radius:22px}
.catalog header,.catalogSearch,.catalogActions,.catalogPages,.catalog footer{display:flex;align-items:center;justify-content:space-between;gap:6px}
.catalog header{height:auto;min-height:44px;padding:2px 0 4px}
.catalog h2{font-size:17px;margin:0 0 4px}
.catalog small{font-size:12px;line-height:1.45;display:block;color:var(--sub)}
.catalog .bad{color:#ef5555}
.catalog .shared{color:var(--brand);font-weight:500}
.catalog button{min-height:38px;font-size:13px;color:var(--brand);padding:0 6px;flex-shrink:0}
.catalog button svg,.catalogSearch svg{width:17px;height:17px;flex:none}
.catalogSearch label,.catalogSearch select{display:flex;align-items:center;gap:6px;height:42px;background:var(--fade);border-radius:12px;color:var(--sub);padding:0 9px;min-width:0;font-size:13px}
.catalogSearch label{flex:1}
.catalogSearch input{border:0;background:none;min-width:0;width:100%;padding:0;font-size:14px}
.catalogSearch select{width:108px;padding-right:22px}
.catalogTabs{display:grid;grid-template-columns:repeat(3,1fr);padding:4px;background:var(--fade);border-radius:12px}
.catalogTabs button{font-weight:500;color:var(--sub);padding:0 2px;font-variant-numeric:tabular-nums}
.catalogTabs button[aria-pressed=true]{background:var(--card);box-shadow:0 1px 6px #12275912;color:var(--brand);font-weight:700}
.catalogActions{margin:-7px 0;gap:0}
.catalogRows,.catalog textarea{flex:1;min-height:0;border-block:1px solid var(--border);overflow:auto;overscroll-behavior:contain}
.catalog textarea{padding:12px;background:var(--fade);font-size:14px;resize:none}
.catalogRows label{display:flex;align-items:center;flex-direction:row;gap:11px;padding:10px 9px;border-radius:12px;cursor:pointer}
.catalogRows label.marked{background:var(--light)}
.catalogItem{display:flex;align-items:center;gap:4px}
.catalogItem label{flex:1;min-width:0}
.reviewApps p{font-size:14px;line-height:1.6}
.reviewApps label{margin:8px 0;border:1px solid var(--border)}
.reviewApps span small{margin-top:6px}
.catalogRows img,.catalogRows i{width:38px;height:38px;flex:none;object-fit:contain}
.catalogRows i{background:var(--fade);border-radius:12px;color:var(--brand);font:600 17px/38px sans-serif;text-align:center}
.catalogRows span{flex:1;min-width:0;overflow-wrap:anywhere}
.catalogRows b{font-size:14px;font-weight:600}
.catalogRows small{margin-top:2px}
.catalogRows input{flex:none;width:21px;height:21px;accent-color:var(--brand);margin:0}
.catalogEmpty{padding:34px 8px;font-size:14px;color:var(--sub);text-align:center}
.catalog footer button:nth-last-child(2){margin-left:auto;color:var(--sub)}
.catalog footer button.primary{color:white;padding:0 14px;min-height:42px}
@media(max-width:560px){.catalogBackdrop{padding:0;place-items:end center}.catalog{height:96vh;height:96dvh;max-height:100%;border-radius:22px 22px 0 0;padding:16px 14px max(12px,env(safe-area-inset-bottom))}}
@media(max-height:480px){.catalog{padding:8px 12px;gap:5px;overflow:auto}.catalogRows,.catalog textarea{flex:1 0 112px}.catalog button{min-height:32px}.catalog header small{display:none}}
</style>
