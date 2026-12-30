<script setup lang="ts">
import RouteResources from "../../shared/RouteResources.vue";
import routeCatalog from "../../shared/routeSets.json";
import { ref, reactive, computed, nextTick, onMounted, watch, shallowRef } from "vue";
import AppPicker from "./AppPicker.vue";
import {googleLinks} from "./googleScope";
import { Channel, invoke } from "./bridge";
import ShareDialog from "../../shared/ShareDialog.vue";
import { canonical } from "../../shared/share";
import {saveProfile} from "./bridge";
import "../../shared/share.css";
import { Share2 } from "lucide-vue-next";
import LineCheck from "./LineCheck.vue";
import aiSites from "./aiSites.json";
import { place, country } from "./location";
import Flag from "./Flag.vue";
import flagsLicense from "../../node_modules/flag-icons/LICENSE?raw";
import { netLabel } from "./location";
import { originOf, keepCustom, serverHost, portList, shaPin } from "./nodes";
import { ScanLine, Keyboard, Download } from "lucide-vue-next";
import { api } from "./bridge";
import {
  LayoutDashboard,
  Server,
  Rss,
  Route,
  Activity,
  Settings,
  Plus,
  ChevronRight,
  ChevronDown,
  Power,
  ArrowDownLeft,
  ArrowUpRight,
  Star,
  Globe2,
  Zap,
  Search,
  RefreshCw,
  Trash2,
  FileUp,
  X,
  Clock3,
  ShieldCheck,
  Check,
  Sun,
  Moon,
  Copy,
  ListFilter,
  ArrowUpDown,
  RadioTower,
  Monitor,
  Network,
  LoaderCircle,
  Info,
  AlertCircle,
  CheckCircle2,
  SlidersHorizontal,
  Square,
  Layers,
  Link2,
  ClipboardPaste,
  Wifi,
  ChevronUp,
} from "lucide-vue-next";
import {
  parseNodes,
  addressType,
  restoredName,
  protocolCounts,
  typeName,
  id,
  size,
  quota,
  type NodeInfo,
  type Obj,
  type Prefs,
  type Sub,
  type Route as Rule,
} from "./nodes";
import {
  protocol,
  eligible,
  engineFor,
  transportName,
  isV6,
  endpoint,
  issue,
  vless,
} from "./transports";
import { Pencil, Gauge } from "lucide-vue-next";
import Graph from "./Graph.vue";
import { Ellipsis } from "lucide-vue-next";

const nav = [
  ["概览", LayoutDashboard],
  ["节点中心", Server],
  ["订阅管理", Rss],
  ["分流规则", Route],
  ["连接监控", Activity],
  ["线路检测", ScanLine],
  ["设置", Settings],
] as const;
const policies: Obj = {
  select: "手动选择",
  "url-test": "最低延迟",
  fallback: "故障转移",
};
const kinds: Obj = {
  "DOMAIN-SUFFIX": "域名后缀",
  "DOMAIN-KEYWORD": "域名关键词",
  "DST-PORT": "目标端口",
  NETWORK: "网络类型",
  DOMAIN: "完整域名",
  "IP-CIDR": "IP 网段",
};
const examples: Obj = {
  "DOMAIN-SUFFIX": "example.com",
  "DOMAIN-KEYWORD": "example",
  "DST-PORT": "443",
  NETWORK: "TCP 或 UDP",
  DOMAIN: "www.example.com",
  "IP-CIDR": "192.0.2.0/24",
};
const actions: Obj = {
  DIRECT: "直接连接",
  NEXUS: "跟随主线路",
  REJECT: "阻止连接",
};
const p = reactive<Prefs>({
  nodes: [],
  subs: [],
  rules: [],
  selected: "",
  mode: "rule",
  policy: "select",
  system: true,
  port: 17890,
  dark: false,
  ipv6: true,
  autoLocation: true,
  chinaRules: true,
  worldList: false,
  compactWorld: false,
  serviceIPs: false,
  tcpRace: false,
  whiteWebProxy: true,
  cnLookup: "local",
  aiTarget: "NEXUS",
  aiBackup: "",
  aiHealth: "chatgpt.com",
  globalAI: false,
  autoRules:false,autoSubs:false,rulesAt:0,subsAt:0,autoCheck:false,autoCore:false,checkedAt:0,hotkeys: [],mtu:1400,boot:false,exclude:"",includeApps:"",onlyApps:false,dnsMode:"core",
  keepAlive: true,
  extraLookup: true,
  realDelay: false,
  latencyVersion: 3,
  downloadMB: 5,
  hyMtu: 0,
  interval: 120,
  tolerance: 60,
  unmatched: "NEXUS",
  engine: "auto",
});
const page = ref(0),
  modal = ref(""),
  toast = ref(""),
  fail = ref(false),
  msg = ref(""),
  ready = ref(false),
  fatal = ref(""),
  busy = ref(""),
  testing = ref(false),
  progress = ref(0),
  cancel = ref(false);
const running = ref(false),
  stats = shallowRef<Obj>({}),
  since = ref(0),
  elapsed = ref("00:00:00"),
  checking = ref(false),
  verified = ref<number>(),
  rates = ref([0, 0]);
const history = ref(Array.from({ length: 61 }, () => [0, 0]));
const raw = ref(""),
  plain = ref("socks5"),
  url = ref(""),
  label = ref(""),
  edit = ref(""),
  port = ref(17890),
  license = ref(""),
  query = ref(""),
  fav = ref(false),
  source = ref(""),
  proto = ref(""),
  sort = ref(false),
  filter = ref(""),
  ask = ref(""),
  decision = shallowRef<() => void>();
const menuNode = shallowRef<NodeInfo>();
const androidVersion=ref("");
const appText=computed({
  get:()=>p.onlyApps?p.includeApps:p.exclude,
  set:(v:string)=>{if(p.onlyApps)p.includeApps=v;else p.exclude=v}
});
const appSet=(value:string)=>new Set(value.split(/[\s,，;；]+/).filter(Boolean));
const allowedApps=computed(()=>appSet(p.includeApps)),bypassedApps=computed(()=>appSet(p.exclude));
const chosenApps=computed(()=>p.onlyApps?allowedApps.value:bypassedApps.value);
const googleGaps=computed(()=>googleLinks(allowedApps.value));
const reviewAvailable=computed(()=>p.system&&p.onlyApps&&(googleGaps.value.host||googleGaps.value.play));
const scopeProblem=ref("");
watch([()=>p.onlyApps,appText,()=>p.system],()=>{scopeProblem.value=""});
const savingApps=ref(false);
async function applyApps(value:string){
  if(locked.value||testing.value||savingApps.value)return;
  const previous=appText.value;
  savingApps.value=true;
  msg.value="";
  try{
    appText.value=value;
    await nextTick();
    await save(true);
    open("");
    notice((p.onlyApps?"白名单":"黑名单")+"已保存 · "+chosenApps.value.size+" 个应用");
  }catch(e){
    appText.value=previous;
    warn(e);
  }finally{savingApps.value=false}
}
const family = ref("");
const families = ["IPv4","IPv6","域名"];
const network = ref<Obj>({});
let networkSeq = 0;
async function refreshNetwork(){
  const seq=++networkSeq;
  const result=await api("network").catch(()=>null);
  if(seq===networkSeq) network.value=result||{};
}
const missingV6=computed(()=>network.value.known && !network.value.v6 && p.nodes.some(n=>isV6(n.cfg)));
function pasteNodes(){
  task("读取剪贴板",async()=>{
    const text=await api("pasteNodes");
    if (modal.value==="import") raw.value=text;
  });
}
const preview = computed(()=>{
  if (modal.value!=="import" || !raw.value.trim()) return;
  try {return parseNodes(raw.value,"",plain.value);} catch {return;}
});
const pastedLinks = computed(()=>{
  const r=preview.value;
  if(!r)return raw.value.trim()?"暂不能解析，请检查文本格式或文件大小":"";
  const old=new Set(p.nodes.map(n=>nodeKey(n.cfg)));
  const rows=r.nodes, repeated=rows.filter(n=>old.has(nodeKey(n.cfg)));
  const counts=families.map(f=>f+" "+rows.filter(n=>addressType(n)===f).length);
  const hy2=rows.filter(n=>n.cfg.type==="hysteria2").length;
  const dupHy=r.duplicateHy2+repeated.filter(n=>n.cfg.type==="hysteria2").length;
  return [
    "可新增 "+(rows.length-repeated.length)+" · 重复 "+(r.dupes+repeated.length)+" · 跳过 "+r.bad,
    "有效地址（去重）："+counts.join(" / "),
    ["HY2 "+hy2,...protocolCounts(rows).filter(([t])=>t!=="hysteria2").map(([t,c])=>typeName(t)+" "+c)].join(" · "),
    rows.some(n=>n.cfg.type==="hysteria2" && issue(n.cfg))?"有 HY2 指纹待核对，可先导入，再编辑获取":"",
    rows.some(n=>n.cfg.type==="hysteria2" && n.cfg.fingerprint?.includes(",") && !issue(n.cfg))?"多指纹已保留，首次连接时匹配证书":"",
    dupHy?"其中 HY2 重复 "+dupHy+" 条":"",

    r.skipped
  ].filter(Boolean).join("\n");
});
const rule = reactive<Rule>({
  kind: "DOMAIN-SUFFIX",
  value: "",
  target: "DIRECT",
});
const editIndex = ref(-1),
  ruleSearch = ref(""),
  probeError = ref(""),
  currentTest = ref(""),
  planned = ref(0);
const shownRules = computed(() =>
  p.rules
    .map((r, i) => ({ r, i }))
    .filter(({ r }) =>
      [r.value, kinds[r.kind], nameOf(r.target)]
        .join(" ")
        .toLowerCase()
        .includes(ruleSearch.value.toLowerCase().trim()),
    ),
);
function blocked(n: NodeInfo) {
  return (
    issue(n.cfg) ||
    (!p.ipv6 && (isV6(n.cfg) || (n.cfg["ip-version"] === "ipv6" && !(n.cfg.type==="hysteria2"&&addressType(n)==="IPv4")))
      ? "IPv6 已关闭"
      : "")
  );
}
function info(n: NodeInfo) {
  const c = n.cfg;
  return [
    n.name,
    endpoint(c),
    protocol(n) + " · " + transportName(n),
    c.sni || c.servername ? "SNI：" + (c.sni || c.servername) : "",
    c.type === "hysteria2"
      ? "HY2 · " +
        (addressType(n)==="域名" ? c["ip-version"] || "自动" : addressType(n)) +
        " · UDP MTU " +
        (c["udp-mtu"] || p.hyMtu || "自动")
      : "",
    c["xhttp-opts"] ? "XHTTP 模式：" + c["xhttp-opts"].mode : "",
    n.certNotice
      ? "源配置请求跳过证书验证；已保留节点，仍验证服务器身份。"
      : "",
    blocked(n),
    n.failure || "",
  ]
    .filter(Boolean)
    .join("\n");
}
const speedText = (n: NodeInfo) =>
  n.speed === undefined ? "" : n.speed ? size(n.speed) + "/s" : "下载失败";
function toggleIPv6() {
  if (!canEdit()) return;
  p.ipv6 = !p.ipv6;
  for (const n of p.nodes) {
    delete n.ping;
    delete n.latency;
    delete n.time;
    delete n.alternate;
    delete n.failure;
    delete n.speed;
    delete n.speedTime;
    delete n.speedError;
    delete n.regionCode;
    delete n.regionTime;
    delete reports[n.id];
  }
  if (selected.value && blocked(selected.value))
    p.selected = p.nodes.find((n) => !blocked(n))?.id || p.selected;
  save();
}
const abi=ref("Android"), hasXray=ref(false), selfTesting=ref(false), health=ref<string[]>([]);
async function selfTest(){
  if(selfTesting.value)return
  selfTesting.value=true;health.value=[]
  try{health.value=await api("selfTest",{compactWorld:p.compactWorld})}catch(e){health.value=[String(e)]}
  finally{selfTesting.value=false}
}
const engines = computed(()=>[
  { kind: "mihomo", name: "Mihomo", repo: "MetaCubeX/mihomo" },
  { kind: "xray", name: "Xray-core", repo: "XTLS/Xray-core" },
].filter(x=>x.kind==="mihomo"||hasXray.value));
const versions = reactive<Obj>({ app:{},mihomo: {}, xray: {} });
const versionText = reactive<Obj>({}),
  versionError = reactive<Obj>({});
const updating = ref(""),
  licenseTitle = ref("");
const compared = ref<NodeInfo>(),
  results = reactive<Obj>({});
function engineName(n: NodeInfo) {
  return engineFor(n, p.engine) === "xray" ? "Xray" : "Mihomo";
}
function clearResults(n: NodeInfo) {
  delete n.time;
  delete n.ping;
  delete n.latency;
  delete n.failure;
  delete n.speed;
  delete n.testedWith;
  delete n.alternate;
  delete n.speedMB;
  delete n.speedTime;
  delete n.speedError;
  delete n.regionCode;
  delete n.regionTime;
  delete n.matchedPin;
  delete reports[n.id];
}
function selectEngine(mode: string) {
  if (mode === p.engine || !canEdit()) return;
  for (const n of p.nodes)
    if (engineFor(n, p.engine) !== engineFor(n, mode)) clearResults(n);
  p.engine = mode;
  save();
}
const releaseFeed=ref("");
const updateCards=computed(()=>[...engines.value,{kind:"app",name:"星枢代理",repo:"Android · "+abi.value}]);
const waitingInstall=computed(()=>updateCards.value.some(e=>versions[e.kind]?.waiting));
const coreBusy=computed(()=>!!busy.value||testing.value||selfTesting.value||!!updating.value||waitingInstall.value);
const coreStep=ref(""),transfer=ref(""),transferProgress=ref<Obj>({});
let queue:string[]=[],pendingCore:{kind:string,ver:string}|undefined;
let refreshSeq=0;
async function refreshUpdates(){
  const seq=++refreshSeq;
  try{
    const list=await Promise.all(updateCards.value.map(async e=>({kind:e.kind,result:await api("kernel",{kind:e.kind,action:"info"})})));
    if(seq!==refreshSeq)return;
    for(const {kind,result} of list){
      if(versions[kind]?.waiting&&!result.waiting||pendingCore?.kind===kind&&!result.waiting&&!updating.value)versionText[kind]="";
      versions[kind]=result;
    }
    await continueInstalls();
  }catch(e){warn(e)}
}
async function continueInstalls(){
  if(updating.value||waitingInstall.value)return;
  if(pendingCore){
    const {kind,ver}=pendingCore;
    pendingCore=undefined;
    if(versions[kind].current!==ver){
      queue=[];coreStep.value=versions[kind].status||"安装未完成，可从已下载的内核继续";
      return;
    }
    coreStep.value=kind+" v"+ver+" 已启用";
    if(running.value)void poll();
  }
  if(!queue.length)return;
  if(!versions.app.allowed){
    queue=[];coreStep.value="已下载并校验，请授权安装后点击「安装已下载」";return;
  }
  if(!visible()||!document.hasFocus()||busy.value||testing.value||selfTesting.value||modal.value){
    coreStep.value="内核已就绪，返回前台后可继续安装";return;
  }
  const kind=queue.shift()!;
  const item=versions[kind];
  if(!item?.staged||!item.available){queue=[];coreStep.value="下载状态已变化，请重新检查";return}
  pendingCore={kind,ver:item.latest};
  coreStep.value="正在安装 "+kind+" v"+item.latest+(queue.length?" · 随后安装 "+queue.join("、"):"");
  const ok=await kernelAction(kind,"apply");
  if(!ok){
    queue=[];pendingCore=undefined;coreStep.value=versionText[kind];return;
  }
  // Native callbacks may arrive before the bridge responds, or after Android
  // closes the confirmation sheet. Always reconcile against the installed slot.
  await refreshUpdates();
}
async function prepareCores(kinds:string[],installNow:boolean){
  queue=[];
  let failures=0;
  for(const [i,kind] of kinds.entries()){
    if(!versions[kind].staged){
      coreStep.value="准备 "+(i+1)+"/"+kinds.length+" · "+kind;
      const ok=await kernelAction(kind,"prepare",true);
      if(!ok){
        failures++;
        if(versionText[kind]?.includes("暂停")){coreStep.value="已暂停 · 重新点击更新可续传";queue=[];return}
        continue;
      }
    }
    if(installNow)queue.push(kind);
  }
  coreStep.value=failures?"有 "+failures+" 个内核未能下载，请查看下方提示":installNow?"内核已校验":"已下载并校验，可随时安装";
}
async function checkCores(auto=false,quick=false){
  if(coreBusy.value)return;
  queue=[];coreStep.value=quick?"正在检查内核…":"";
  updating.value="all";
  try{
    const cards=updateCards.value.filter(e=>e.kind!=="app"||!quick&&!!versions.app.feed);
    await Promise.all(cards.map(e=>kernelAction(e.kind,"check",true)));
    const failed=cards.some(e=>versionError[e.kind]);
    if(!quick&&!failed)p.checkedAt=Date.now();
    if(quick||(auto&&p.autoCore)){
      const targets=engines.value.filter(e=>versions[e.kind].available&&!versions[e.kind].held&&(!auto||!versions[e.kind].paused)&&!versionError[e.kind]);
      if(targets.length)await prepareCores(targets.map(e=>e.kind),true);
      else if(quick)coreStep.value=failed?"检查未完成，请查看下方错误":engines.value.some(e=>versions[e.kind].held)?"已跳过回滚或取消的版本，可单独手动更新":"当前内核已是最新版本";
    }
  }finally{updating.value=""}
  await continueInstalls();
}
async function oneCore(kind:string,installNow:boolean){
  if(coreBusy.value)return;
  updating.value=kind;
  try{
    if(versions[kind].needsCheck&&!await kernelAction(kind,"check",true))return;
    if(!versions[kind].available)return;
    await prepareCores([kind],installNow);
  }finally{updating.value=""}
  await continueInstalls();
}
function revertCore(kind:string,reset=false){
  const v=versions[kind], target=reset?v.base:v.previousVersion;
  confirm("将 "+kind+" 从 v"+v.current+" 切换到 v"+target+"。保留节点和规则，使用中的线路会短暂重连。",()=>{
    queue=[];coreStep.value="";
    void kernelAction(kind,reset?"reset":"rollback");
  },reset?"恢复内置版":"确认切换");
}
let maintenance=false,foreground=true,lastAttempt=0;
const visible=()=>foreground&&!document.hidden;
async function autoUpdate(){
  if(maintenance||!visible()||!ready.value||updating.value||packing.value||waitingInstall.value||busy.value||testing.value||inspecting.value||modal.value||Date.now()-lastAttempt<600000)return;
  const due=(time:number)=>Date.now()-time>=86400000||time>Date.now();
  if(!(p.autoRules&&due(p.rulesAt)||p.autoSubs&&due(p.subsAt)&&!running.value||(p.autoCheck||p.autoCore)&&due(p.checkedAt)))return;
  maintenance=true;lastAttempt=Date.now();
  try{
    if((p.autoCheck||p.autoCore)&&due(p.checkedAt))await checkCores(true);
    if(!visible()||waitingInstall.value||busy.value||testing.value||modal.value||inspecting.value)return;
    if(p.autoRules&&due(p.rulesAt)&&!packing.value)await ruleAction("update");
    if(p.autoSubs&&p.subs.length&&due(p.subsAt)&&visible()&&!running.value&&!busy.value&&!testing.value&&!modal.value&&!inspecting.value)await syncAll(true);
  }finally{maintenance=false}
}
async function kernelAction(kind:string,action:string,batch=false):Promise<boolean>{
  if(updating.value&&!batch)return false;
  if(!batch)updating.value=kind;
  const sink=new Channel<Obj>();
  if(action==="prepare"){transfer.value=kind;transferProgress.value={}}
  sink.onmessage=v=>{
    versionText[kind]=progressLabel(v);
    if(transfer.value===kind)transferProgress.value=v;
  };
  versionError[kind]=false;
  versionText[kind]=action==="check"?"检查版本…":"处理中…";
  try{
    const local=action==="importCore";
    if(local||action==="pick"){
      const picked=await api(local?"pickCore":"pickApk",{kind},sink);
      if(!picked){versionText[kind]="";return false}
      action="info";
    }
    if(action==="cancel"){queue=[];pendingCore=undefined;coreStep.value=""}
    if(local)coreStep.value=kind+" 本地文件已校验，可点击「安装已下载」";
    const result=await api("kernel",{kind,action,url:releaseFeed.value},sink);
    versions[kind]=result;
    if(kind==="app"&&(action==="feed"||!ready.value))releaseFeed.value=result.feed||"";
    versionText[kind]=action==="check"?(result.available?"有新版可用":"已是最新版本"):action==="feed"?"已保存发布地址":local?"已验证本地内核，请确认安装":"";
    if(action!=="info")log(kind+" · "+(versionText[kind]||result.status||"操作完成"));
    if(["reset","rollback","cancel"].includes(action)){await refreshUpdates();if(running.value)void poll()}
    return true;
  }catch(e){
    versionText[kind]=e instanceof Error?e.message:String(e);
    versionError[kind]=!(action==="prepare"&&versionText[kind].includes("已暂停"));
    if(action!=="info")log(kind+" · "+versionText[kind]);
    if(action==="prepare"||action==="apply")try{versions[kind]=await api("kernel",{kind,action:"info"})}catch{}
    return false;
  }finally{
    if(action==="prepare")transfer.value="";
    if(!batch)updating.value="";
  }
}
async function compare(n: NodeInfo) {
  if (busy.value || testing.value || updating.value) return;
  if (blocked(n)) {
    notice(blocked(n), true);
    return;
  }
  compared.value = n;
  results.xray = "等待中";
  results.mihomo = "等待中";
  open("compare");
  await task("双核对测", async () => {
    for (const kind of ["xray", "mihomo"]) {
      results[kind] = "检测中…";
      try {
        await api("probe", config([n], n.id, false, false, kind, p.realDelay));
        const res = await api("delay", n.id);
        results[kind] = res.ms ? res.ms + " ms" : res.reason || "检测失败";
        if (kind === engineFor(n, p.engine)) {
          recordDelay(n,res,kind);
        }
      } catch (e) {
        results[kind] = String(e);
      } finally {
        await api("end").catch(() => {});
      }
    }
    await save();
    log("双核对测 · Xray：" + results.xray + " · Mihomo：" + results.mihomo);
  });
}
const logs = ref<string[]>([]);
const log = (s: string) => {
  logs.value.unshift(new Date().toLocaleTimeString() + "   " + s);
  logs.value.length = Math.min(80, logs.value.length);
};
let timeout = 0,
  revision = 0,
  polling = false,
  pollAgain = false,
  lastTime = 0,
  queued = Promise.resolve();
function notice(s: string, bad = false) {
  toast.value = s;
  fail.value = bad;
  clearTimeout(timeout);
  timeout = window.setTimeout(() => (toast.value = ""), s.length > 40 ? 8500 : 4200);
  log(s);
}
function warn(e: unknown) {
  const s =
    typeof e === "string" ? e : e instanceof Error ? e.message : "操作失败";
  if (modal.value) msg.value = s;
  else notice(s, true);
}
async function task(title: string, fn: () => Promise<void>) {
  if (busy.value) return;
  busy.value = title;
  msg.value = "";
  try {
    await fn();
  } catch (e) {
    warn(e);
  } finally {
    busy.value = "";
  }
}
let saveTimer=0;
function save(strict=false) {
  clearTimeout(saveTimer);saveTimer=0;
  if (!ready.value) return;
  const data = JSON.stringify({...p,nodes:p.nodes.map(({key,...n})=>n)});
  const write=queued.then(async()=>{await saveProfile(data)});
  queued=write.catch((e)=>{if(strict!==true)notice("保存失败："+String(e),true)});
  return strict===true?write:queued;
}
function open(m: string) {
  modal.value = m;
  msg.value = "";
}
function close() {
  if((modal.value==="apps"||modal.value==="links")&&savingApps.value)return;
  if (modal.value==="share") {modal.value="";return}
  if (!busy.value) {
    open("");
    raw.value = "";
    url.value = "";
    label.value = "";
    edit.value = "";
  }
}
const confirmLabel = ref("");
function confirm(s: string, fn: () => void, label = "确认删除") {
  confirmLabel.value = label;
  ask.value = s;
  decision.value = fn;
  open("confirm");
}
function change(i: number) {
  if(i!==1)endPicking()
  page.value = i;
  if (i === 4 && running.value) void poll();

  filter.value = "";
  document.querySelector("main")?.scrollTo(0, 0);
}
function canEdit() {
  if (running.value) {
    notice("请先断开代理，再修改配置", true);
    return false;
  }
  if (testing.value || busy.value || inspecting.value) {
    notice("请等待当前操作完成", true);
    return false;
  }
  return true;
}
function startImport(tab = "import", sub?: Sub) {
  if (!canEdit()) return;
  raw.value = "";
  edit.value = sub?.id || "";
  url.value = sub?.url || "";
  label.value = sub?.name || "";
  open(tab);
}
function config(
  nodes = p.nodes,
  selected = p.selected,
  bandwidth = false,
  validate = false,
  mode = p.engine,
  realDelay = false,
) {
  if (!validate) nodes = nodes.filter((n) => !blocked(n));
  return {
    ipv6: validate || p.ipv6,
    dnsMode:p.dnsMode,mtu:p.mtu,
    appScope:{mode:p.onlyApps?"allow":"bypass",packages:[...chosenApps.value],webProxy:p.onlyApps&&p.whiteWebProxy},
    keepAlive: p.keepAlive,
    interval: p.interval,
    tolerance: p.tolerance,
    chinaRules: p.chinaRules,
    worldList: p.worldList,
    compactWorld: p.compactWorld,
    serviceIPs: p.serviceIPs,
    tcpRace: p.tcpRace,
    cnLookup:p.cnLookup,
    aiTarget: p.aiTarget,
    aiBackup: p.aiBackup,
    aiHealth: p.aiHealth,
    globalAI: p.globalAI,
    unmatched: p.unmatched,
    bandwidth,
    realDelay,
    nodes: nodes.map((n) => ({
      ...n.cfg,
      matchedPin:n.matchedPin,
      ...(n.cfg.type === "hysteria2" && p.hyMtu && !n.cfg["udp-mtu"]
        ? { "udp-mtu": p.hyMtu }
        : {}),
      name: n.id,
      "use-xray": engineFor(n, mode) === "xray",
    })),
    selected,
    mode: p.mode,
    policy: p.policy,
    system: p.system,
    port: p.port,
    rules: p.rules,
  };
}
const selected = computed(() => p.nodes.find((n) => n.id === p.selected));
const active = computed(
  () => p.nodes.find((n) => n.id === stats.value.now) || selected.value,
);
const locked = computed(() => running.value || !!busy.value);
const names = computed(() => new Map(p.nodes.map((n) => [n.id, n.name])));
const sources = computed(() => new Map(p.subs.map((n) => [n.id, n.name])));
const nameOf = (key: string) =>
  actions[key] || names.value.get(key) || "节点已移除";
const available = computed(
  () => p.nodes.filter((n) => !blocked(n) && !n.failure && n.ping).length,
);
const common = computed(() =>
  [...p.nodes]
    .sort(
      (a, b) =>
        Number(b.id === active.value?.id) - Number(a.id === active.value?.id) ||
        +b.star - +a.star ||
        (b.time || 0) - (a.time || 0),
    )
    .slice(0, 4),
);
const protocols = computed(() => protocolCounts(p.nodes));
const groupsOpen=ref(false),folded=reactive(new Set<string>());
const familyTotals=computed(()=>{
  const counts:Record<string,number>={};
  for(const n of p.nodes){const f=addressType(n);counts[f]=(counts[f]||0)+1}
  return counts;
});
const originCounts=computed(()=>{
  const totals=new Map<string,number>();
  for(const n of p.nodes){const k=n.source||"local";totals.set(k,1+(totals.get(k)||0))}
  return totals;
});
const list = computed(() => {
  const q=query.value.toLowerCase().trim();
  const rows = p.nodes.filter(
    (n) =>
      (!fav.value || n.star) && (!family.value || family.value===addressType(n)) &&
      (!proto.value || n.cfg.type === proto.value) &&
      (!source.value || source.value === (n.source || "local")) &&
      (!groupsOpen.value||source.value||!folded.has(n.source||"local"))&&
      (!q||[n.name, n.cfg.server, protocol(n), n.cfg.type==="hysteria2"?"HY2":"", transportName(n)]
        .join(" ")
        .toLowerCase()
        .includes(q)),
  );
  if(groupsOpen.value&&!source.value&&!sort.value){
    const groups=new Map<string,NodeInfo[]>();
    for(const n of rows){
      if(!groups.has(n.source))groups.set(n.source,[]);
      groups.get(n.source)!.push(n);
    }
    return Array.from(groups.values()).flat();
  }
  if (sort.value)
    rows.sort((a, b) => (!a.failure && a.ping || Infinity) - (!b.failure && b.ping || Infinity));
  return rows;
});
const pageNo=ref(1),pageSize=48;
const totalPages=computed(()=>Math.max(1,Math.ceil(list.value.length/pageSize)));
const pageRows=computed(()=>list.value.slice((pageNo.value-1)*pageSize,pageNo.value*pageSize));
watch([fav,query,source,proto,family,sort,groupsOpen,()=>folded.size],()=>{pageNo.value=1});
watch(totalPages,v=>pageNo.value=Math.min(v,pageNo.value));
function stepPage(step:number){
  pageNo.value=Math.max(1,Math.min(totalPages.value,pageNo.value+step));
  document.querySelector("main")?.scrollTo(0,0);
}
const picking = ref(false)
const picked = reactive(new Set<string>())
const pickedRows = computed(()=>p.nodes.filter(n=>picked.has(n.id)))
const visibleCount = computed(()=>list.value.filter(n=>picked.has(n.id)).length)
function togglePick(key:string){ if(picked.has(key))picked.delete(key);else picked.add(key) }
function toggleVisible(){
  const all=visibleCount.value===list.value.length
  for(const n of list.value)if(all)picked.delete(n.id);else picked.add(n.id)
}
function endPicking(){picking.value=false;picked.clear()}
function doneSharing(message:string){
  close();endPicking();notice(message)
}
async function sendNodes(op:string,text:string){
  return api(op,text)
}
const connections = computed(() =>
  (stats.value.rows || []).filter((r: Obj) =>
    [r.process,r.net,r.ip,r.exit,r.host,r.rule,r.match,nameOf(r.via)]
      .join(" ")
      .toLowerCase()
      .includes(filter.value.toLowerCase()),
  ),
);
const ping = (n: NodeInfo) =>
  blocked(n)
    ? isV6(n.cfg) && !p.ipv6
      ? "IPv6 关闭"
      : "检查配置"
    : n.ping === undefined
      ? "未检测"
      : n.ping
        ? (n.failure ? "上次 " : "") + n.ping + " ms"
        : n.failure || "检测失败";
const traffic = computed(() =>
  size((stats.value.down || 0) + (stats.value.up || 0)),
);
const fmtTime = (t: number) =>
  new Date(t).toLocaleString("zh-CN", { hour12: false });
const targetTip = computed(() =>
  p.mode === "rule"
    ? (p.chinaRules
        ? "局域网直连，自定义规则优先于国内直连规则，未匹配流量"
        : "局域网直连，未匹配流量") + nameOf(p.unmatched)
    : p.mode==="direct"?"接入流量全部直连，保留 VPN 接管范围":"除回环及局域网外，接入流量均走代理",
);
function resetFilter() {
  folded.clear();
  family.value = "";
  fav.value = false;
  source.value = "";
  proto.value = "";
  query.value = "";
}
function pickList() {
  resetFilter();
  change(1);
}
function rmNode(n: NodeInfo) {
  if (!canEdit()) return;
  if (
    p.aiBackup === n.id ||
    p.aiTarget === n.id ||
    p.rules.some((r) => r.target === n.id)
  ) {
    notice("请先解除此节点的 AI 线路或自定义规则绑定", true);
    return;
  }
  confirm(
    "删除「" +
      n.name +
      "」？" +
      (n.source ? "下次更新订阅时可能重新导入。" : ""),
    () => {
      delete reports[n.id];
      p.nodes = p.nodes.filter((i) => i.id !== n.id);
      if (p.selected === n.id) p.selected = p.nodes[0]?.id || "";
      save();
    },
  );
}
function rmSub(sub: Sub) {
  if (!canEdit()) return;
  if (
    p.nodes.some(
      (n) =>
        n.source === sub.id && (n.id === p.aiTarget || n.id === p.aiBackup),
    ) ||
    p.rules.some((r) =>
      p.nodes.some((n) => n.source === sub.id && r.target === n.id),
    )
  ) {
    notice("请先移除关联的分流规则", true);
    return;
  }
  confirm("删除「" + sub.name + "」和它提供的全部节点？", () => {
    for (const item of p.nodes)
      if (item.source === sub.id) delete reports[item.id];
    p.nodes = p.nodes.filter((n) => n.source !== sub.id);
    p.subs = p.subs.filter((s) => s.id !== sub.id);
    if (!selected.value) p.selected = p.nodes[0]?.id || "";
    resetFilter();
    save();
  });
}
async function readFile() {
  await task("读取文件",async()=>{
    const text=await api("openText");
    if(typeof text==="string")raw.value=text;
  });
}
const syncing=ref(""), syncNotes=reactive<Record<string,string>>({});
async function syncAll(auto=false){
  if(syncing.value||!canEdit()||!p.subs.length)return;
  let ok=0;
  const list=[...p.subs];
  try{
    for (const [i,s] of list.entries()){
      if(auto&&(!visible()||running.value||!!modal.value||testing.value||busy.value))return;
      syncing.value="更新中 "+(i+1)+"/"+list.length;
      if(await importNow(s,true))ok++;
    }
  }finally{syncing.value=""}
  if(ok===list.length)p.subsAt=Date.now();
  notice("订阅检查完成 · 成功 "+ok+" · 失败 "+(list.length-ok),ok<list.length);
}
async function importNow(sub?: Sub,batch=false) {
  const remote = modal.value === "sub" || !!sub;
  let ok=false,etag="";
  if(sub)syncNotes[sub.id]="更新中…";
  await task(remote ? "更新订阅" : "检查节点", async () => {
    let body = raw.value,
      usage = "",
      addr = sub?.url || url.value.trim(),
      sid = remote ? sub?.id || edit.value || id() : "";
    if (remote) {
      if (!addr.startsWith("https://")) throw Error("请输入 HTTPS 订阅链接");
      if (p.subs.some((x) => x.id !== sid && x.url === addr))
        throw Error("此订阅已经存在");
      const cached=sub && sub.count===p.nodes.filter(n=>n.source===sid).length?sub.etag:"";
      const result = await api("fetch", {url:addr,etag:cached||""});
      if(result.unchanged&&sub){
        const prev={...sub};
        sub.time=Date.now();
        if(result.usage)sub.usage=result.usage;
        try{await save(true)}catch(e){Object.assign(sub,prev);throw e}
        syncNotes[sid]="没有变化";
        ok=true;
        if(!batch)notice("订阅没有变化");
        return;
      }
      etag=result.etag||"";
      body = result.body;
      usage = result.usage;
    }
    let parsed;
    try {
      parsed = (!remote && preview.value) || parseNodes(body, sid, remote ? "socks5" : plain.value);
    } catch {
      throw Error("无法读取，请检查节点文本或配置文件格式");
    }
    let { nodes, dupes, unsafe, skipped } = parsed;
    const before = p.nodes.filter((n) => n.source === sid),
      other = remote ? p.nodes.filter((n) => n.source !== sid) : p.nodes;
    const receivedKeys = new Set(nodes.map(n=>n.key));
    if (remote && parsed.bad && before.some(old=>!receivedKeys.has(old.key)))
      throw Error("订阅含无法解析的条目，已保留旧节点 · " + skipped);
    const seen = new Map(
      (remote ? before : other).map((n) => [
        remote ? n.key : nodeKey(n.cfg),
        n,
      ]),
    );
    if (remote) {
      // 订阅参数修正时，按唯一的名称、协议和端点找回原有收藏和绑定。
      const signature = (n: NodeInfo) =>
        JSON.stringify([
          n.name,
          n.cfg.type,
          n.cfg.server,
          n.cfg.port,
          n.cfg.network || "tcp",
        ]);
      const byEndpoint = new Map<string, NodeInfo | null>();
      const incoming = receivedKeys;
      const unique=new Map<string,number>();
      for(const n of nodes){const key=signature(n);unique.set(key,1+(unique.get(key)||0))}
      for (const old of before) {
        if (incoming.has(old.key)) continue;
        const k = signature({ ...old, ...originOf(old) });
        byEndpoint.set(k, byEndpoint.has(k) ? null : old);
      }
      nodes = nodes.map((n) => {
        const original = seen.get(n.key);
        if (original) return { ...original, ...keepCustom(original, n) };
        const key = signature(n),
          old = byEndpoint.get(key);
        if (!old||unique.get(key)!==1) return n;
        byEndpoint.delete(key);
        return keepCustom(old, n);
      });
    } else {
      const count = nodes.length;
      nodes = nodes.filter((n) => !seen.has(nodeKey(n.cfg)));
      dupes += count - nodes.length;
    }
    if(remote&&before.some(n=>!blocked(n))&&nodes.length&&!nodes.some(n=>!blocked(n)))
      throw Error("订阅没有可连接节点，保留原列表");
    if (!nodes.length)
      throw Error(
        skipped || (dupes
          ? "节点已存在，无需重复导入"
          : "未识别到可用节点，请检查格式或订阅内容"),
      );
    const merged = other.concat(nodes);
    if (p.aiBackup && !merged.some((n) => n.id === p.aiBackup))
      throw Error("更新会移除 AI 备用节点，请先取消绑定");
    if (merged.length > 3000) throw Error("节点总数不能超过 3000 个");
    if (
      (p.aiTarget &&
        p.aiTarget !== "NEXUS" &&
        !merged.some((n) => n.id === p.aiTarget)) ||
      p.rules.some(
        (r) => !actions[r.target] && !merged.some((n) => n.id === r.target),
      )
    )
      throw Error("更新会移除分流规则绑定的节点，请先调整规则");
    const checkable = nodes.filter((n) => !issue(n.cfg));
    // Import and edit are local operations. Native listeners start only for connection or explicit tests.
    const previous={subs:[...p.subs],nodes:p.nodes,selected:p.selected}
    if (remote) {
      const entry = {
        name: sub?.name || label.value.trim() || new URL(addr).hostname,
        url: addr,
        id: sid,
        time: Date.now(),
        etag,count:nodes.length,usage,
      };
      const idx = p.subs.findIndex((s) => s.id === sid);
      if (idx >= 0) p.subs.splice(idx, 1, entry);
      else p.subs.push(entry);
    }
    p.nodes = merged;
    if (!selected.value || blocked(selected.value))
      p.selected = merged.find((n) => !blocked(n))?.id || nodes[0].id;
    try {await save(true)} catch {
      Object.assign(p,previous);
      throw Error("手机本地保存失败，已还原原列表，请检查存储空间和系统密钥状态")
    }
    ok=true;
    if (remote){
      syncNotes[sid]="已更新 "+nodes.length+" 个节点";
      for(const item of before)if(!receivedKeys.has(item.key))delete reports[item.id];
    }
    if(batch)return;
    open("");
    url.value = "";
    raw.value = "";
    label.value = "";
    edit.value = "";
    resetFilter();
    notice(
      (remote ? "已更新 " : "已导入 ") +
        nodes.length +
        " 个节点 · " + protocolCounts(nodes).map(([t, count]) => typeName(t) + " " + count).join(" / ") +
        (dupes ? " · 重复 " + dupes : "") +
        (skipped ? " · " + skipped : "") +
        (unsafe ? " · " + unsafe + " 个证书提示，已保留" : "") +
        (checkable.length < nodes.length
          ? " · " + (nodes.length - checkable.length) + " 个待检查"
          : ""),
    );
    if (!remote || page.value !== 2) change(1);
  });
  if(sub&&!ok)syncNotes[sub.id]="更新失败 · 已保留原节点";
  return ok;
}
function toggleAI() {
  const enable = !p.globalAI;
  const changeMode = enable && p.mode !== "rule";
  const apply = async () => {
    const live = running.value;
    if (live) {
      await connect(true);
      if (running.value) return;
    }
    if (changeMode) p.mode = "rule";
    if (enable && !p.aiTarget) p.aiTarget = "NEXUS";
    p.globalAI = enable;
    if (live) await connect(true);
    if (!live || running.value)
      notice(enable ? "境外 AI 分流已开启" : "已关闭扩展 AI 分流");
  };
  if (running.value || changeMode)
    confirm(
      (changeMode ? "将切换到规则模式。" : "") +
        (running.value ? "需要重连代理，会中断现有会话。" : "") +
        "确认" +
        (enable ? "开启" : "关闭") +
        "境外 AI 分流？",
      apply,
      "确认应用",
    );
  else void apply();
}
const worldOnly=computed(()=>p.chinaRules&&p.unmatched==="DIRECT"&&p.worldList);
const rulePreset=computed(()=>worldOnly.value?"world":p.unmatched==="DIRECT"?"list":p.chinaRules?"china":"custom");
const routingPreset=computed(()=>p.mode==="rule"?rulePreset.value:p.mode);
const appRouting=computed(()=>{
  if(p.mode==="direct")return "全部直连，不走节点";
  if(p.mode==="all")return "全局代理，局域网除外";
  if(worldOnly.value)return "仅境外名单走代理，未命中直连";
  if(p.unmatched==="DIRECT")return "仅指定目标走代理，未命中直连";
  return p.chinaRules?"绕过大陆，国内直连":"自定义优先，未命中走代理";
});
const liveScope=computed(()=>stats.value.vpn?.active?stats.value.vpn.scope:null);
const scopeSummary=computed(()=>{
  const s=liveScope.value;
  if(!s)return "";
  const group=s.uids<s.count?"（"+s.uids+" 个 UID）":"";
  const web=s.webProxy==="configured"?" · 网页兼容已配置":s.webProxy==="existing"?" · 已保留原网络代理":s.webProxy==="unsupported"?" · 系统未接受网页兼容设置":"";
  return (s.only?"白名单 · 仅接管 ":"黑名单 · 绕过 ")+s.count+" 个应用"+group+web;
});
let routeRevision = 0;
async function switchMode(next: string) {
  if (busy.value || p.mode === next || !["rule", "all","direct"].includes(next)) return;
  if (!running.value) {
    p.mode = next;
    return;
  }
  await task("切换路由", async () => {
    await api("routeMode", next);
    routeRevision++;
    p.mode = next;
    recheck();
    diagnostics.value = [];
    notice(
      "已切换到" + (next === "rule" ? "规则" : next==="direct"?"直连":"全局") + "模式 · 仅新连接生效",
    );
  });
}
function presetAllowed(key: string) {
  return (
    !busy.value &&
    (!running.value ||
      key === "all" || key==="direct" ||
      key === rulePreset.value)
  );
}
function usePreset(key: string) {
  if (!presetAllowed(key)) return;
  if (running.value) {
    void switchMode(key==="direct"?"direct":key === "all" ? "all" : "rule");
    return;
  }
  if (key === "all"||key==="direct") {
    p.mode = key;
    return;
  }
  p.mode = "rule";
  p.chinaRules = key === "china" || key === "world";
  p.worldList = key === "world";
  p.unmatched = key === "list" || key === "world" ? "DIRECT" : "NEXUS";
}
const diagnostics = ref<Obj[]>([]),
  diagnosing = ref(false),
  diagTime = ref(0);
const diagSite = ref("chatgpt.com");
const diagSummary = computed(() => {
  const rows = diagnostics.value;
  const http = rows.filter((r) => r.kind === "HTTPS");
  const ws = rows.filter((r) => r.kind === "WebSocket");
  return (
    "收到 HTTP 响应 " +
    rows.filter((r) => !!r.status).length +
    "/" +
    rows.length +
    "　·　HTTPS 2xx " +
    http.filter((r) => r.passed).length +
    "/" +
    http.length +
    (ws.length
      ? "　·　WebSocket 握手 " +
        ws.filter((r) => r.passed).length +
        "/" +
        ws.length
      : "") +
    "　·　无响应 " +
    rows.filter((r) => !r.status).length
  );
});
watch(
  () => p.aiTarget,
  (id) => {
    if (!id || id === "NEXUS" || p.aiBackup === id) p.aiBackup = "";
  },
);
async function diagnose() {
  if (!running.value || diagnosing.value) return;
  const epoch = revision;
  const routeEpoch = routeRevision;
  diagnosing.value = true;
  diagnostics.value = [];
  try {
    const data = await api("aiCheck", diagSite.value);
    if (revision !== epoch || routeEpoch !== routeRevision) return;
    diagnostics.value = data;
    diagTime.value = Date.now();
  } catch (e) {
    if (revision === epoch && routeEpoch === routeRevision) warn(e);
  } finally {
    diagnosing.value = false;
  }
}
const tracing = ref(false),
  flagging = ref(""),
  failedFlags = reactive(new Set<string>());
function regionOf(n: NodeInfo) {
  return reports[n.id]?.code || n.regionCode || "";
}
function flagTitle(n: NodeInfo) {
  const c = regionOf(n);
  const when = n.regionTime ? " · " + fmtTime(n.regionTime) : "";
  return [
    failedFlags.has(n.id) ? "查询失败" : "",
    c ? "上次出口：" + country(c) + when : "尚未查询出口",
    "点击重新查询该节点",
  ]
    .filter(Boolean)
    .join(" · ");
}
function cacheRegion(n: NodeInfo, code: unknown, when: number) {
  if (typeof code !== "string" || !/^[a-z]{2}$/i.test(code)) return false;
  n.regionCode = code.toUpperCase();
  n.regionTime = when;
  failedFlags.delete(n.id);
  return true;
}
async function flagsFor(items: NodeInfo[]) {
  if (testing.value || busy.value || inspecting.value) return;
  void refreshNetwork();
  const rows = items.filter((n) => !blocked(n));
  if (!rows.length) {
    notice("没有可查询的节点", true);
    return;
  }
  testing.value = true;
  tracing.value = true;
  progress.value = 0;
  planned.value = rows.length;
  cancel.value = false;
  let count = 0;
  try {
    await matchPins(rows,true);
    if(cancel.value)return;
    await api("probe", config(rows, rows[0].id, true));
    for (const n of rows) {
      if (cancel.value) break;
      flagging.value = n.id;
      try {
        const v = await api("flag", { id: n.id });
        if (cacheRegion(n, v.code, Date.now())) {
          count++;
          if (reports[n.id] && reports[n.id].code !== n.regionCode)
            delete reports[n.id];
        } else failedFlags.add(n.id);
      } catch {
        failedFlags.add(n.id);
      }
      progress.value++;
    }
    if (count) await save();
    notice(
      (cancel.value ? "查询已停止" : "查询完成") +
        " · 获取 " +
        count +
        " 个出口地区" +
        (progress.value > count
          ? "，失败 " + (progress.value - count) + " 个，保留已有国旗"
          : ""),
      !count,
    );
  } catch (e) {
    warn(e);
  } finally {
    await api("end").catch(() => {});
    flagging.value = "";
    tracing.value = false;
    testing.value = false;
  }
}
function recordDelay(n:NodeInfo,res:Obj,kind:string){
  if(res.ms>0){
    n.ping=res.ms;
    n.latency=latencyDetails(res);
    n.alternate=!!res.alternate;
    n.time=Date.now();
    n.testedWith=kind;
    delete n.failure;
  }else{
    if(!n.ping)n.ping=0;
    n.failure=res.reason||"未收到响应";
  }
}
async function measure(items: NodeInfo[], bandwidth = false) {
  if (testing.value) {
    stopMeasure();
    return;
  }
  if (!items.length || busy.value) return;
  void refreshNetwork();
  if (bandwidth && inspecting.value) {
    notice("请等出口检测结束后再测下载速度", true);
    return;
  }
  const rows = items.filter((n) => !blocked(n));
  if (!rows.length) {
    notice(blocked(items[0]), true);
    return;
  }
  downloading.value = bandwidth;
  testing.value = true;
  cancel.value = false;
  progress.value = 0;
  planned.value = rows.length;
  try {
    await matchPins(rows,true);
    if(cancel.value)return;
    const single = rows.length === 1 && !bandwidth;
    if (single) delayIds.add(rows[0].id);
    await api(
      "probe",
      config(
        rows,
        rows[0].id,
        bandwidth || (single && rows[0].cfg.type === "hysteria2"),
        false,
        p.engine,
        !bandwidth && p.realDelay,
      ),
    );
    let next = 0;
    await Promise.all(
      Array.from(
        { length: bandwidth ? 1 : Math.min(rows.length, 3) },
        async () => {
          while (next < rows.length && !cancel.value) {
            const n = rows[next++];
            if (bandwidth) {
              currentTest.value = n.id;
              measuredMB.value = 0;
              const tick = window.setInterval(async () => {
                try {
                  const b = await api("progress");
                  if (currentTest.value === n.id)
                    measuredMB.value = Math.floor(b / 1e6);
                } catch {}
              }, 600);
              try {
                const v = await api("bandwidth", {
                  id: n.id,
                  mb: p.downloadMB,
                });
                if (cancel.value) break;
                n.speed = v;
                delete n.speedError;
              } catch (e) {
                if (cancel.value) break;
                n.speed = 0;
                n.speedError = String(e);
              } finally {
                clearInterval(tick);
              }
              n.speedTime = Date.now();
              n.speedMB = p.downloadMB;
            } else {
              delayIds.add(n.id);
              try {
                const res = single
                  ? await api("singleDelay", {
                      id: n.id,
                      hy2: n.cfg.type === "hysteria2",
                    })
                  : await api("delay", n.id);
                if (cancel.value) break;
                recordDelay(n,res,engineFor(n,p.engine));
              } catch (e) {
                if (cancel.value) break;
                recordDelay(n,{reason:String(e)},engineFor(n,p.engine));
              } finally {
                delayIds.delete(n.id);
              }

            }
            progress.value++;
          }
        },
      ),
    );
    await save();
    const skipped = items.length - rows.length;
    if (!cancel.value && rows.length === 1) {
      const n = rows[0];
      if (!bandwidth && n.cfg.type === "hysteria2" && n.failure) {
        hyProblem.value = n;
        open("hyError");
      } else
        notice(
          n.name +
            " · " +
            (bandwidth
              ? n.speedError || speedText(n)
              : n.failure || ping(n) + (n.alternate ? " · 备用目标 Cloudflare" : "")),
          bandwidth ? !n.speed : !!n.failure,
        );
    } else
      notice(
        (cancel.value ? "检测已停止" : bandwidth ? "测速完成" : "检测完成") +
          " · " +
          progress.value +
          " 个节点" + (!cancel.value && !bandwidth ? " · 成功 "+rows.filter(n=>n.ping&&!n.failure).length+" · 失败 "+rows.filter(n=>n.failure).length : "") +
          (skipped ? " · 跳过 " + skipped + " 个不可用节点" : ""),
      );
  } catch (e) {
    warn(e);
  } finally {
    await api("end").catch(() => {});
    delayIds.clear();
    currentTest.value = "";
    downloading.value = false;
    testing.value = false;
  }
}
function resetStats() {
  routeResults.value=[];
  diagnostics.value = [];
  probeError.value="";
  stats.value = {};
  rates.value = [0, 0];
  verified.value = undefined;
  history.value = Array.from({ length: 61 }, () => [0, 0]);
  lastTime = 0;
  elapsed.value = "00:00:00";
}
function recheck(automatic=false){
  routeResults.value=[];
  revision++;
  verified.value=undefined;
  checking.value=false;
  void check(automatic);
}
async function check(automatic=false) {
  if (!running.value || checking.value) return;
  const epoch = revision;
  checking.value = true;
  probeError.value="";
  void refreshNetwork();
  try {
    const res = await api("check",automatic);
    if (epoch !== revision || !running.value) return;
    if (res.id && stats.value.now && res.id !== stats.value.now) {
      verified.value=undefined;
      probeError.value="线路已变更，请重新验证";
      return;
    }
    verified.value = res.ms || 0;
    if(res.ms&&stats.value.path)void poll();
    probeError.value = res.ms ? "" : res.reason || "验证失败";
    const label=p.mode==="direct"?"直连":p.mode==="rule"&&p.unmatched==="DIRECT"?"所选节点":"主线路";
    log(res.ms ? label+"检测 " + res.ms + " ms" + (res.alternate?" · 备用目标":"") : label+"：" + probeError.value);
  } catch (e) {
    if (epoch === revision) {
      verified.value=0;
      probeError.value=String(e)||"验证失败";
    }
  } finally {
    if (epoch === revision) checking.value = false;
  }
}
async function poll() {
  if (
    !visible() ||
    busy.value === "连接中" ||
    busy.value === "断开中" ||
    !ready.value
  )
    return;
  if(polling){pollAgain=true;return}
  polling = true;
  const epoch = revision;
  try {
    const s = await api("status", page.value === 4);
    if (epoch !== revision) return;
    if (s.error) {
      if(s.error.startsWith("应用分流"))scopeProblem.value=s.error;
      notice(s.error, true);
    }
    if (!s.running) {
      if (running.value) {
        running.value = false;
        resetStats();
        revision++;
        checking.value = false;
      }
      return;
    }
    let needsCheck=!running.value||!!stats.value.offline;
    if(stats.value.generation && stats.value.link!==s.link){
      routeResults.value=[];diagnostics.value=[];routeRevision++;
      needsCheck=true;
      void refreshNetwork();
    }
    if(stats.value.path&&!s.path)needsCheck=true;
    if(s.path&&s.path!==stats.value.path){revision++;checking.value=false;probeError.value="";verified.value=undefined;}
    if (stats.value.generation && stats.value.generation !== s.generation) {
      revision++;
      resetStats();
      since.value = Date.now();
      autoId = "";
      needsCheck=true;
    }
    if(s.mode!==p.mode&&!busy.value&&s.mode)p.mode=s.mode;
    if(!running.value){since.value=Date.now()-(s.elapsedMs||0); if(s.mode)p.mode=s.mode; if(p.policy==='select'&&p.nodes.some(n=>n.id===s.now))p.selected=s.now}
    const t = Date.now(),
      dt = (t - lastTime) / 1000;
    if (lastTime && dt > 0) {
      rates.value = ["down", "up"].map((k) =>
        Math.max(0, (s[k] - stats.value[k]) / dt),
      );
      history.value.shift();
      history.value.push(rates.value);
    }
    if (s.aiNow && stats.value.aiNow && s.aiNow !== stats.value.aiNow) {
      diagnostics.value = [];
      log("AI 线路已切换：" + nameOf(s.aiNow));
    }
    const changedNode=stats.value.now && stats.value.now !== s.now;
    if (changedNode) {
      diagnostics.value = [];
      needsCheck=true;
      log("主线路已切换：" + nameOf(s.now));
    }
    lastTime = t;
    if (p.aiBackup && !s.aiNow && s.generation === stats.value.generation)
      s.aiNow = stats.value.aiNow;
    stats.value = s;
    running.value = true;
    if(needsCheck&&!s.path)recheck(!changedNode);
    if(!since.value)since.value=t-(s.elapsedMs||0);
    const sec = Math.floor((s.elapsedMs??(t-since.value))/1000);
    elapsed.value = [
      Math.floor(sec / 3600),
      Math.floor((sec % 3600) / 60),
      sec % 60,
    ]
      .map((x) => String(x).padStart(2, "0"))
      .join(":");
  } catch {
    if (running.value&&epoch===revision) stats.value = { ...stats.value, offline: true };
  } finally {
    polling = false;
    if(pollAgain){pollAgain=false;void poll()}
  }
}
async function connect(hot = false) {
  if (!selected.value) {
    startImport();
    return;
  }
  const on = running.value;
  await task(on ? "断开中" : "连接中", async () => {
    revision++;
    checking.value = false;
    if (on) {
      await api("stop");
      running.value = false;
      resetStats();
      notice("代理已停止");
      return;
    }
    if (
      p.aiTarget &&
      p.aiTarget !== "NEXUS" &&
      !p.nodes.some((n) => n.id === p.aiTarget && !blocked(n))
    )
      throw Error("AI 固定节点不可用，请先调整分流规则");
    if (selected.value && blocked(selected.value))
      throw Error(blocked(selected.value));
    const invalid =
      p.mode === "rule" &&
      p.rules.find(
        (r) =>
          r.enabled !== false &&
          p.nodes.some((n) => r.target === n.id && blocked(n)),
      );
    if (invalid)
      throw Error(
        "规则「" + invalid.value + "」指向不可用节点，请调整或停用该规则",
      );
    if (
      p.aiBackup &&
      (!p.nodes.some((n) => n.id === p.aiBackup && !blocked(n)) ||
        p.aiBackup === p.aiTarget)
    )
      throw Error("AI 备用节点不可用，请在分流规则中重新选择");
    if(p.system && p.onlyApps && !chosenApps.value.size)throw Error("请先在「设置 → 网络 → 应用分流」选择至少一个白名单应用")
    if(selected.value)await matchPins([selected.value]);
    await nextTick();
    if(saveTimer)await save(true);else await queued;
    scopeProblem.value="";
    try{await api("start", config())}
    catch(e){
      if(e instanceof Error&&e.message.startsWith("应用分流"))scopeProblem.value=e.message;
      throw e;
    }
    resetStats();
    since.value = Date.now();
    running.value = true;
    notice(
      p.system
        ? "VPN 已启动 · 正在验证"+(p.mode==="direct"?"直连":"主线路")
        : "本地端口已启动 · 未接管其他应用",
    );
  });
  if (!on && running.value) {
    if (!hot) change(0);
    void poll();
    void check();
  }
}
async function choose(n: NodeInfo, start = false) {
  if (busy.value) return;
  if (blocked(n)) {
    notice(blocked(n), true);
    return;
  }
  if (running.value) {
    if (p.policy !== "select") {
      notice("当前使用自动策略，请先断开并改为手动选择", true);
      return;
    }
    await task("切换中", async () => {
      await api("select", n.id);
      routeResults.value=[];
      revision++;
      checking.value = false;
      verified.value = undefined;
      p.selected = n.id;
      diagnostics.value = [];
      stats.value = { ...stats.value, now: n.id };
      await save();
      notice("新连接将使用 " + n.name);
      check();
    });
  } else {
    p.selected = n.id;
    await save();
    if (start) await connect();
    else notice("已选择 " + n.name);
  }
}
function newRule(i = -1) {
  if (!canEdit()) return;
  editIndex.value = i;
  Object.assign(
    rule,
    { kind: "DOMAIN-SUFFIX", value: "", target: "DIRECT", enabled: true },
    i >= 0 ? p.rules[i] : {},
  );
  open("rule");
}
function validSubnet(s: string) {
  const m = s.match(/^([^/]+)\/(\d{1,3})$/);
  if (!m) return false;
  if (m[1].includes(":")) {
    try {
      return (
        Number(m[2]) <= 128 &&
        new URL("http://[" + m[1] + "]/").hostname.startsWith("[")
      );
    } catch {
      return false;
    }
  }
  return (
    Number(m[2]) <= 32 &&
    m[1].split(".").length === 4 &&
    m[1]
      .split(".")
      .every((x) => /^(0|[1-9]\d{0,2})$/.test(x) && Number(x) <= 255)
  );
}
function addRule() {
  const k = rule.kind;
  let v = rule.value.trim();
  if (k === "NETWORK") v = v.toUpperCase();
  if (k === "DOMAIN-SUFFIX") v = v.replace(/^(\*\.)/, "");
  if (
    !v ||
    /[\r\n,]/.test(v) ||
    (k.startsWith("DOMAIN") && /[:/\s*]/.test(v)) ||
    (k === "IP-CIDR" && !validSubnet(v)) ||
    (k === "DST-PORT" && (!/^\d+$/.test(v) || +v < 1 || +v > 65535)) ||
    (k === "NETWORK" && !["TCP", "UDP"].includes(v))
  ) {
    msg.value = "匹配内容无效，示例：" + examples[k];
    return;
  }
  if (
    p.rules.some(
      (r, i) =>
        i !== editIndex.value &&
        r.kind === k &&
        r.value.toLowerCase() === v.toLowerCase(),
    )
  ) {
    msg.value = "该条件已存在，请编辑原规则";
    return;
  }
  const next = { ...rule, value: v };
  if (editIndex.value >= 0) p.rules.splice(editIndex.value, 1, next);
  else p.rules.push(next);
  save();
  close();
}
function shift(i: number, delta: number) {
  const [r] = p.rules.splice(i, 1);
  p.rules.splice(i + delta, 0, r);
  save();
}
function setPort() {
  if (
    !Number.isInteger(port.value) ||
    port.value < 1024 ||
    port.value > 65535
  ) {
    msg.value = "请输入 1024 到 65535 之间的整数";
    return;
  }
  p.port = port.value;
  save();
  close();
}
async function copy() {
  try {
    await api("copy","127.0.0.1:" + p.port);
    notice("已复制本地代理地址");
  } catch {
    notice("本地地址：127.0.0.1:" + p.port);
  }
}
watch(
  () => [
    p.autoRules,p.autoSubs,p.rulesAt,p.subsAt,p.autoCheck,p.autoCore,p.checkedAt,p.dark,p.boot,p.mtu,p.dnsMode,p.exclude,p.includeApps,p.onlyApps,
    p.system,
    p.policy,
    p.mode,
    p.unmatched,
    p.autoLocation,
    p.chinaRules,
    p.worldList,
    p.compactWorld, p.serviceIPs,
    p.tcpRace,p.whiteWebProxy,
    p.cnLookup,
    p.aiTarget,
    p.aiBackup,
    p.aiHealth,
    p.globalAI,
    p.extraLookup,
    p.keepAlive,
    p.realDelay,
    p.interval,
    p.tolerance,
  ],
  () => {
    if(ready.value){clearTimeout(saveTimer);saveTimer=window.setTimeout(()=>save(),260)}
  },
  { flush: "post" },
);
const reports = reactive<Obj>({}),
  inspecting = ref(""),
  downloading = ref(false);
const exitLabel = computed(() => {
  const n = active.value;
  if (!n) return "出口位置";
  if (inspecting.value === n.id && !reports[n.id]?.partial) return "正在检测…";
  const report = reports[n.id];
  if (report?.error) return "出口查询失败";
  const label = place(report);
  return label
    ? (running.value && report.time >= since.value ? "出口 · " : "上次 · ") +
        label
    : "查询出口位置";
});
async function inspect(n: NodeInfo, quality = false, auto = false) {
  if (inspecting.value || testing.value) return;
  if (blocked(n)) {
    if (!auto) notice(blocked(n), true);
    return;
  }
  inspecting.value = n.id;
  const before = reports[n.id];
  const startTime = Date.now();
  try {
    await matchPins([n]);
    const sink = new Channel<Obj>();
    let final = false;
    sink.onmessage = (part) => {
      if (!final && inspecting.value === n.id && p.nodes.includes(n))
        reports[n.id] = {
          ...part,
          extra: p.extraLookup,
          partial: true,
          time: Date.now(),
        };
    };
    const result = await invoke<Obj>("probe_exit", {
      sink,
      d: {
        ...config([n], n.id, true, false, p.engine, quality && p.realDelay),
        quality,
        extra: p.extraLookup,
      },
    });
    final = true;
    result.extra = p.extraLookup;
    if (p.nodes.includes(n)) {
      if (!quality && before?.samples && before.ip && before.ip === result.ip) {
        result.cold = before.cold;
        result.sampleMode = before.sampleMode;
        result.samples = before.samples;
        result.sampleTime = before.sampleTime;
      }
      if (quality) {
        result.sampleTime = Date.now();
        result.sampleMode = delayLabel.value;
      }
      reports[n.id] = { ...result, time: startTime };
      if (cacheRegion(n, result.code, startTime)) void save();
      if (result.error && !auto) notice(result.error, true);
    }
  } catch (e) {
    reports[n.id] = { error: String(e), time: Date.now() };
    if (!auto) warn(e);
  } finally {
    inspecting.value = "";
  }
}
let autoId = "";
watch(
  () => [
    running.value && p.autoLocation ? stats.value.now : "",
    verified.value,
    inspecting.value,
    testing.value,
    busy.value,
  ],
  () => {
    const id = running.value && p.autoLocation ? stats.value.now : "";
    if (!id) {
      autoId = "";
      return;
    }
    if (
      !visible()||p.mode==="direct"||!verified.value || autoId === id ||
      inspecting.value ||
      testing.value ||
      busy.value ||
      active.value?.id !== id
    )
      return;
    autoId = id;
    if (
      (reports[id]?.time || 0) < since.value ||
      Date.now() - (reports[id]?.time || 0) > 30000
    )
      void inspect(active.value!, false, true);
  },
);
const ruleProgress=ref(""),ruleError=ref(""),routeBusy=ref(false),routeResults=ref<Obj[]>([]);
function routeLabel(rule:string){
  if(rule==="RuleSet CN-IP")return "国内 IP 网段 · CN-IP";
  if(rule==="RuleSet CN-Domain")return "国内域名 · CN-Domain";
  if(rule==="RuleSet World-Domain")return "境外域名 · World-Domain";
  const resource=routeCatalog.sets.find(s=>"RuleSet "+s.id===rule);
  if(resource)return resource.title+" · "+resource.id;
  if(rule?.startsWith("SubRules "))return p.mode==="all"?"全局模式":"直连模式";
  return rule?.trim()==="Match"?"未匹配 · 默认出口":rule;
}
function progressLabel(v:Obj){
  return v.step+(v.size?" · "+size(v.size)+(v.total>0?" / "+size(v.total)+" ("+Math.floor(100*v.size/v.total)+"%)":""):"")
}
const routeDouyin=ref(false);
async function runRoutes(douyin=false){
  if(!running.value||routeBusy.value)return;
  const epoch=revision,route=routeRevision;
  routeBusy.value=true;routeResults.value=[];routeDouyin.value=douyin;
  const sink=new Channel<Obj>();
  sink.onmessage=v=>{if(epoch===revision&&route===routeRevision)routeResults.value.push(v)};
  try{await api("routeTest",douyin?"douyin":"default",sink)}catch(e){if(epoch===revision&&route===routeRevision)warn(e)}
  finally{routeBusy.value=false}
}
const pack = ref<Obj>({}),
  packing = ref("");
async function ruleAction(action: string) {
  if (packing.value) return;
  packing.value = action;ruleProgress.value="";ruleError.value="";
  try {
    const prev = pack.value.rev, incomplete=pack.value.incomplete;
    const sink=new Channel<Obj>();
    sink.onmessage=v=>ruleProgress.value=progressLabel(v);
    pack.value = await api("rulepack",action,sink);
    if(action!=="info"){
      p.rulesAt=Date.now();
      if(pack.value.changed){
        routeRevision++;routeResults.value=[];diagnostics.value=[];
        if(running.value)recheck();
      }
      if(running.value)void poll();
      ruleProgress.value=(action==="reset"?"已恢复内置规则":prev!==pack.value.rev?"已更新并校验规则":incomplete?"已补齐并校验规则":"已是最新规则")+
        (pack.value.mounted?(pack.value.changed?" · 已热加载 "+pack.value.changed+" 个规则集":" · 已回读，无需重载"):"");
      notice(ruleProgress.value)
    }
  }catch(e){
    ruleProgress.value="";
    ruleError.value=String(e);
    warn(e)
  } finally {
    packing.value = "";
  }
}
async function ruleLicense() {
  try {
    licenseTitle.value = "MetaCubeX/meta-rules-dat · 许可";
    license.value = await api("rulesLicense");
    open("license");
  } catch (e) {
    warn(e);
  }
}
const editingNode = shallowRef<NodeInfo>();
const nodeDraft = reactive({
  name: "",
  host: "",
  port: 443,
  sni: "",
  ports: "",
  mtu: 0,
  pin: "",
  family: "",
});
const observed=ref<{pin:string,verified:boolean,signature:string}>();
function certRequest(c:Obj){
  const ports=portList(String(c.ports||c.port));
  return {host:serverHost(c.server),sni:c.sni||"",ports,alpn:c.alpn,obfs:c.obfs||"",
    key:c["obfs-password"]||"",family:c["ip-version"]||""};
}
function draftRequest(){
  return certRequest({...editingNode.value!.cfg,server:nodeDraft.host,sni:nodeDraft.sni.trim(),
    port:nodeDraft.port,ports:nodeDraft.ports,"ip-version":nodeDraft.family});
}
function readCert(){
  if (locked.value || !editingNode.value)return;
  observed.value=undefined;
  task("读取证书",async()=>{
    const request=draftRequest();
    const result=await api("hy2Fingerprint",request);
    if(!result?.pin)throw Error("未获得证书指纹");
    observed.value={pin:shaPin(result.pin),verified:!!result.verified,signature:JSON.stringify(request)};
  });
}
function useCert(){
  try{
    const v=observed.value;
    if(!v||JSON.stringify(draftRequest())!==v.signature)throw Error("连接参数已改动，请重新获取");
    nodeDraft.pin=v.pin;
    observed.value=undefined;
    msg.value="";
  }catch(e){warn(e)}
}
// Only match against fingerprints already supplied by the user.
async function matchPins(nodes:NodeInfo[],batch=false){
  const pending=nodes.filter(n=>n.cfg.type==="hysteria2" && n.cfg.fingerprint?.includes(",") &&
    !issue(n.cfg) && (!n.matchedPin || n.failure || !n.cfg.fingerprint.split(",").includes(n.matchedPin)));
  let i=0;
  await Promise.all(Array.from({length:Math.min(2,pending.length)},async()=>{
    while(i<pending.length && (!batch||!cancel.value)){
      const n=pending[i++];
      try{
        const v=await api("hy2Fingerprint",certRequest(n.cfg));
        if(n.cfg.fingerprint.split(",").includes(v.pin))n.matchedPin=v.pin;
        else if(!batch)throw Error("当前 HY2 证书不在已导入的指纹列表中，请向提供方核对");
      }catch(e){
        if(!batch)throw e;
        // The core still enforces an imported pin if observation timed out.
      }
    }
  }));
}
function fillNode(base: { name: string; cfg: Obj }) {
  observed.value=undefined;
  const c = base.cfg;
  Object.assign(nodeDraft, {
    name: base.name,
    host: c.server,
    port: c.port,
    sni: c.sni || "",
    ports: c.ports || "",
    mtu: c["udp-mtu"] || 0,
    pin: c.fingerprint || "",
    family: c["ip-version"] || "",
  });
}
function editNode(n: NodeInfo) {
  if (testing.value || busy.value) return;
  editingNode.value = n;
  fillNode(n);
  open("node");
}
function saveNode() {
  const n = editingNode.value;
  if (!n) return;
  const f = { ...nodeDraft };
  task("检查节点", async () => {
    const name = f.name.trim();
    if (!name || name.length > 120) throw Error("名称长度应为 1–120 个字符");
    const cfg: Obj = { ...n.cfg };
    if (!running.value) {
      cfg.server = serverHost(f.host);
      cfg.port = Number(f.port);
      if (!Number.isInteger(cfg.port) || cfg.port < 1 || cfg.port > 65535)
        throw Error("端口范围 1–65535");
      if (cfg.type === "hysteria2") {
        if (f.sni.trim()) cfg.sni = serverHost(f.sni);
        else delete cfg.sni;
        if (f.ports.trim()) cfg.ports = portList(f.ports);
        else delete cfg.ports;
        if (f.pin.trim()) cfg.fingerprint = shaPin(f.pin);
        else delete cfg.fingerprint;
        if (f.mtu) cfg["udp-mtu"] = validMtu(f.mtu);
        else delete cfg["udp-mtu"];
        if (f.family) cfg["ip-version"] = f.family;
        else delete cfg["ip-version"];
      }
    }
    const changed = JSON.stringify(cfg) !== JSON.stringify(n.cfg);
    if (changed) {
      if (inspecting.value) throw Error("出口查询进行中，请稍后保存");
      if (
        !n.source &&
        p.nodes.some(
          (o) => o !== n && !o.source && nodeKey(o.cfg) === nodeKey(cfg),
        )
      )
        throw Error("已有相同参数的本地节点");
      const error=issue(cfg);
      if(error)throw Error(error);
    }
    if (n.source && !n.origin) n.origin = { name: n.name, cfg: n.cfg };
    n.name = name;
    if (changed) {
      n.cfg = cfg;
      if (!n.source) n.key = nodeKey(cfg);
      clearResults(n);
    }
    if (
      n.origin &&
      n.origin.name === name &&
      nodeKey(n.origin.cfg) === nodeKey(cfg)
    )
      delete n.origin;
    await save();
    open("");
    editingNode.value = undefined;
    notice("已保存节点：" + name);
  });
}
function nodeKey(c: Obj) {
  return canonical(c);
}
function validMtu(raw: number) {
  const mtu = Number(raw);
  if (!Number.isInteger(mtu) || (mtu !== 0 && (mtu < 512 || mtu > 9000)))
    throw Error("MTU 填 0（自动）或 512–9000 的整数");
  return mtu;
}
const mtuDraft = ref(0);
function applyMtu() {
  if (!canEdit()) return;
  try {
    const v = validMtu(mtuDraft.value);
    if (v !== p.hyMtu) {
      p.hyMtu = v;
      for (const n of p.nodes)
        if (n.cfg.type === "hysteria2" && !n.cfg["udp-mtu"]) clearResults(n);
      save();
    }
    notice("HY2 UDP MTU 已设置");
  } catch (e) {
    warn(e);
  }
}
const hyProblem = shallowRef<NodeInfo>();
const delayIds = reactive(new Set<string>());
const delayLabel = computed(() => (p.realDelay ? "真实延迟" : "内核延迟"));
const settingTabs = ["常规","网络","测速","内核","快捷操作"];
const settingTab = ref(0);
const delayLocked = computed(
  () => testing.value || !!busy.value || !!inspecting.value || checking.value,
);
function switchDelay(real: boolean) {
  if (delayLocked.value || real === p.realDelay) return;
  p.realDelay = real;
  for (const n of p.nodes) {
    delete n.ping;
    delete n.latency;
    delete n.failure;
    delete n.alternate;
    delete n.time;
  }
  notice("已切换至" + delayLabel.value + "，请重新测延迟");
}

function latencyDetails(res: Obj) {
  return res.cold
    ? { cold: res.cold }
    : undefined;
}
function delayTip(n: NodeInfo) {
  return (
    blocked(n) ||
    [
      delayLabel.value,
      n.latency ? "独立 HTTPS 请求（含连接与握手） "+n.latency.cold+" ms" : "",
      n.time ? "测于 " + fmtTime(n.time) : "",
      n.alternate ? "备用目标：Cloudflare" : "目标：www.gstatic.com",
      n.failure,
      "点击只测该节点",
    ]
      .filter(Boolean)
      .join(" · ")
  );
}
const downloadRows = shallowRef<NodeInfo[]>([]),
  mbEdit = ref(8),
  measuredMB = ref(0);
function requestSpeed(items: NodeInfo[]) {
  if (testing.value || busy.value) return;
  const rows = items.filter((n) => !blocked(n));
  if (!rows.length) {
    notice("没有可测速的节点", true);
    return;
  }
  mbEdit.value = p.downloadMB;
  downloadRows.value = rows;
  open("speed");
}
function startSpeed() {
  const mb = Number(mbEdit.value);
  if (!Number.isInteger(mb) || mb < 1 || mb > 500) {
    msg.value = "请填写 1–500 的整数";
    return;
  }
  if (inspecting.value) {
    msg.value = "请等待本次出口查询完成后再开始测速";
    return;
  }
  p.downloadMB = mb;
  save();
  close();
  void measure(downloadRows.value, true);
}
function stopMeasure() {
  cancel.value = true;
  if (downloading.value) api("cancelSpeed").catch(warn);
}
const activeReport = computed(() =>
  active.value ? reports[active.value.id] : undefined,
);
const exitType = computed(() =>
  p.extraLookup &&
  (inspecting.value !== active.value?.id || activeReport.value?.partial)
    ? netLabel(activeReport.value)
    : "",
);

onMounted(async () => {
  try {
    const platform=await api("platform");
    androidVersion.value=platform.android+" · API "+platform.sdk;
    abi.value=platform.abi;
    hasXray.value=platform.xray;
    const data = await api("load");
    if (data) {
      Object.assign(p, data);
      if(typeof data.includeApps!=="string"){
        p.includeApps=data.onlyApps?data.exclude||"":"";
        if(data.onlyApps)p.exclude="";
      }
      p.latencyVersion=3;
      if(!hasXray.value)p.engine="mihomo";
      for (const n of p.nodes) {
        n.key ||= JSON.stringify(originOf(n).cfg);
        n.name = restoredName(n);
        if (n.origin) n.origin.name = restoredName(n.origin);
        if (data.latencyVersion !== 3 && (p.realDelay || n.latency || n.alternate || data.latencyVersion!==2)) {
          delete n.ping;
          delete n.time;
          delete n.alternate;
          delete n.failure;
          delete n.latency;
        }
        if (!n.speedTime) delete n.speed;
        if (n.cfg.type === "vless" && n.testedWith && n.testedWith !== engineFor(n, p.engine))
          clearResults(n);
        if (
          n.cfg.type === "vless" &&
          n.cfg["reality-opts"] &&
          n.cfg.network !== "xhttp"
        ) {
          const cfg = vless(n.cfg);
          n.cfg.tls = cfg.tls;
          n.cfg["client-fingerprint"] = cfg["client-fingerprint"];
          n.cfg["reality-opts"] = cfg["reality-opts"];
        }
      }
    }
    if(!hasXray.value)p.engine="mihomo";
    for (const e of updateCards.value) await kernelAction(e.kind, "info");
    ;(window as any).refreshUpdates=refreshUpdates;
    ;(window as any).mobileUpdateFocus=()=>{if(pendingCore||queue.length||waitingInstall.value)void refreshUpdates()};
    mtuDraft.value = p.hyMtu;
    await ruleAction("info");
    ;(window as any).mobileBack=()=>{if(modal.value){close();return true}if(picking.value){endPicking();return true}if(page.value){change(0);return true}return false}
    ;(window as any).mobileToggle=()=>{if(!busy.value&&!running.value)void connect(true)}
    let refreshTimer=0,maintenanceTimer=0;
    function schedule(){
      clearTimeout(refreshTimer);
      if(!visible()||!running.value)return;
      const wait=page.value===4?1800:page.value===0?(p.system?1500:3000):9000;
      refreshTimer=window.setTimeout(async()=>{await poll();schedule()},wait);
    }
    watch([page,running],schedule);
    function onVisibility(){
      clearTimeout(refreshTimer);clearTimeout(maintenanceTimer);
      if(!visible()){
        if(saveTimer){clearTimeout(saveTimer);saveTimer=0;void save()}
        return
      }
      lastTime=0;
      void refreshNetwork();void poll();schedule();
      if(page.value===6||waitingInstall.value||pendingCore||queue.length||versions.app.prepared)void refreshUpdates();
      function maintain(){
        if(!visible())return;
        void autoUpdate();
        if(p.autoCheck||p.autoCore||p.autoRules||p.autoSubs)maintenanceTimer=window.setTimeout(maintain,900000);
      }
      maintenanceTimer=window.setTimeout(maintain,2500);
    }
    ;(window as any).mobileVisible=(v:boolean)=>{foreground=v;onVisibility()};
    ;(window as any).mobileSync=()=>{if(ready.value&&visible())void poll()};
    ready.value=true;
    log("已加载本地配置");
    onVisibility();
    document.addEventListener("visibilitychange",onVisibility);
    watch([()=>p.autoCheck,()=>p.autoCore,()=>p.autoRules,()=>p.autoSubs],onVisibility);
  } catch (e) {
    fatal.value = String(e);
  } finally {
    api("show").catch(() => {});
  }
});
</script>
<template>
  <div class="shell" :class="{ dark: p.dark }" @keydown.esc="close">
    <aside aria-label="主导航">
      <button v-for="i in [0,1,3,4,6]" :key="i" :class="{active:page===i||i===1&&page===2||i===4&&page===5}" @click="change(i)">
        <component :is="nav[i][1]" />{{ ["首页","节点","","分流","诊断","","设置"][i] }}
      </button>
    </aside>
    <main v-if="ready">
      <header class="space">
        <h1><img v-if="page===0" src="../res/drawable/icon.png"/>{{page===0?"NexusProxy":nav[page][0]}}</h1>
        <div class="row">
          <button
            class="light location" v-if="page===0&&p.mode!=='direct'"
            :title="
              active
                ? active.name +
                  ' · ' +
                  exitLabel +
                  (exitType ? ' · ' + exitType : '') +
                  ' · 点击经所选节点向 IPQuery 重新查询出口地区'
                : '请先导入节点'
            "
            :disabled="!!inspecting || !active || !!busy || testing"
            @click="active && inspect(active)"
          >
            <LoaderCircle
              class="spin"
              v-if="
                inspecting &&
                inspecting === active?.id &&
                !activeReport?.partial
              "
            /><Flag v-else :code="activeReport?.code" /><span class="cut"
              >{{ exitLabel }}{{ exitType ? " · " + exitType : "" }}</span
            >
          </button>
          <button
            class="icon"
            v-if="page===6||page===0" :title="p.dark ? '浅色外观' : '深色外观'"
            @click="p.dark = !p.dark"
          >
            <Sun v-if="p.dark" /><Moon v-else />
          </button>
          <button class="icon" title="运行记录" @click="open('log')">
            <Clock3 />
          </button>
          <div class="divider"></div>
          <button
            v-if="page<=3" class="primary" :aria-label="page===2?'添加订阅':page===3?'添加规则':'导入节点'"
            @click="
              page === 2
                ? startImport('sub')
                : page === 3
                  ? newRule()
                  : startImport()
            "
          >
            <Plus />{{
              page === 2 ? "添加订阅" : page === 3 ? "添加规则" : "导入节点"
            }}
          </button>
        </div>
      </header>
      <nav v-if="[1,2,4,5].includes(page)" class="mobileTabs">
        <button v-for="i in (page<3?[1,2]:[4,5])" :key="i" :class="{chosen:page===i}" @click="change(i)">{{nav[i][0]}}</button>
      </nav>
      <div class="networkHint" v-if="missingV6&&(page===0||page===1)">
        <span>{{network.kind}} 未发现可用 IPv6 路由。可切换网络或选 IPv4 节点。</span>
        <button class="link" @click="refreshNetwork">复查</button>
      </div>
      <section v-if="page === 0" class="stack">
        <div class="phoneHero" :class="{online:running, trouble:running&&(stats.path||verified===0||stats.offline||p.system&&stats.system===false)}">
          <div class="space">
            <div class="phoneTitle">
              <small>{{p.system?"Android VPN":"仅本地端口"}} · {{running?elapsed:network.kind||"待机"}}{{running&&network.known?" · "+network.kind:""}}</small>
              <h2>{{busy==="连接中"||busy==="断开中"?busy:!running?"未连接":stats.offline?"内核无响应":p.system&&stats.system===false?"VPN 已断开":stats.path?stats.path:verified===0?"线路验证失败":verified?(p.mode==="direct"?"直连可用":"主线路可用"):checking?"正在验证线路":"待重新验证"}}</h2>
            </div>
            <button class="phonePower" :disabled="!!busy" :aria-label="running?'断开代理':'开启代理'" @click="connect()">
              <LoaderCircle v-if="busy" class="spin"/><Power v-else/>
            </button>
          </div>
          <button class="phoneChoice" @click="active?pickList():startImport()">
            <Flag v-if="activeReport?.code&&p.mode!=='direct'" :code="activeReport.code"/><Globe2 v-else/>
            <span class="cut"><b>{{p.mode==="direct"&&active?"全部直连 · 不经节点":active?.name||"导入第一个节点"}}</b>
              <small v-if="p.mode==='direct'&&active">已选 {{active.name}} · 切回规则或全局后使用</small><small v-else-if="active">{{addressType(active)}} · {{protocol(active)}} · 节点 {{ping(active)}}</small>
              <small v-else>粘贴分享链接或添加订阅</small>
            </span><ChevronDown/>
          </button>
          <button v-if="running" class="liveCheck" :disabled="checking" @click="check()">
            <span>{{checking?"验证中…":verified?"线路验证 "+verified+" ms":probeError||"待验证"}}</span>
            <b>{{checking?"":"重新验证"}}</b>
          </button>
          <small v-if="running&&p.system&&stats.vpn?.active">VPN 包 · 发 {{stats.vpn.sent??"—"}} / 收 {{stats.vpn.received??"—"}}　{{stats.vpn.dns==="core"?"内核 DNS":"兼容 DNS"}}</small>
          <small v-if="running&&!p.system">仅监听本地端口，其他应用不会自动使用代理。</small>
        </div>
        <div v-if="running && (verified===0||stats.offline||p.system&&stats.system===false||stats.vpn?.sent>0&&stats.vpn?.received===0)" class="networkHint">
          <span>{{stats.offline?"内核未响应，请重新连接":p.system&&stats.system===false?"VPN 未运行，请检查系统授权":verified===0?"请单测当前节点，或切换节点后重试。":"VPN 暂无回包。若持续无法上网，断开后切换 DNS 再试。"}}</span>
          <button class="link" @click="settingTab=1;change(6)">网络设置</button>
        </div>
        <div v-if="!running&&scopeProblem" class="networkHint"><span>{{scopeProblem}}</span><button class="link" @click="open('apps')">核对名单</button></div>
        <div v-else-if="!running&&reviewAvailable&&googleGaps.host" class="networkHint">
          <span>Gemini 由 Google 应用托管，当前白名单未包含 Google 应用。</span>
          <button class="link" :disabled="locked||!!testing" @click="open('links')">核对关联应用</button>
        </div>
        <div v-else-if="!running&&p.system&&p.onlyApps&&p.mode!=='direct'" class="networkHint">
          <span v-if="allowedApps.size">白名单 · {{allowedApps.size}} 个应用。旧连接可能仍走原网络。若要从首次请求就走代理，请先停止目标应用，连上后再打开。</span>
          <span v-else>白名单为空，请先选择需要接管的应用。</span>
          <button class="link" :disabled="locked||!!testing" @click="open('apps')">{{allowedApps.size?"核对名单":"选择应用"}}</button>
        </div>
        <div v-else-if="running&&liveScope&&(liveScope.only||liveScope.count||liveScope.lockdown)" class="networkHint">
          <span>{{scopeSummary}}<br/>接管后：{{appRouting}}
            <template v-if="liveScope.lockdown"><br/>系统正在阻止非 VPN 流量，绕过的应用可能无法联网。</template>
            <template v-else-if="liveScope.only&&googleGaps.host"><br/>若使用 Gemini，请断开后核对 Google 应用是否已加入。</template>
            <template v-else-if="liveScope.only&&p.mode!=='direct'"><br/>旧连接可能仍走原网络。可从「查看名单 → 应用信息」停止并重开目标应用。</template>
          </span>
          <button class="link" @click="open('apps')">查看名单</button>
        </div>
        <div class="card phonePanel">
          <div class="space"><button class="link" @click="settingTab=1;change(6)">{{policies[p.policy]}} <ChevronDown/></button>
            <div class="seg"><button v-for="m in ['rule','all','direct']" :class="{sel:p.mode===m}" :disabled="!!busy" @click="switchMode(m)">{{m==='rule'?'规则':m==='direct'?'直连':'全局'}}</button></div>
          </div>
          <button class="phoneRates" @click="change(4)">
            <span><ArrowDownLeft/>{{size(rates[0])}}/s</span><span><ArrowUpRight/>{{size(rates[1])}}/s</span><span>累计 {{traffic}}</span>
          </button>
          <div class="space"><button class="link" @click="copy">127.0.0.1:{{p.port}} <Copy/></button>
            <button class="link" @click="settingTab=1;change(6)">{{p.system?(p.onlyApps?"指定应用":"VPN 设置"):"本地设置"}} <Settings/></button></div>
        </div>
        <div class="card quick">
          <div class="space">
            <div class="row">
              <h2><Layers />快捷节点</h2>
              <button
                class="light speedBtn"
                :disabled="
                  !common.length || !!busy || downloading || (cancel && testing)
                "
                @click="measure(common)"
                :title="delayLabel + ' · 仅测试快捷节点，不下载测速文件'"
              >
                <Square v-if="testing" /><Gauge v-else />{{
                  testing
                    ? cancel
                      ? "停止中"
                      : "停止 " + progress + "/" + planned
                    : "一键测延迟"
                }}
              </button>
            </div>
            <button class="link" @click="pickList">
              全部节点<ChevronRight />
            </button>
          </div>
          <div v-if="!common.length" class="welcome">
            <div class="row">
              <span class="square"><ClipboardPaste /></span>
              <div><b>本地节点</b><small>粘贴链接或导入配置文件</small></div>
              <button class="light" @click="startImport()">导入</button>
            </div>
            <div class="row">
              <span class="square violet"><Rss /></span>
              <div><b>在线订阅</b><small>通过 HTTPS 链接获取节点</small></div>
              <button class="light" @click="startImport('sub')">添加</button>
            </div>
          </div>
          <div v-else class="quickRows">
            <div
              v-for="n in common"
              :key="n.id"
              class="quickItem"
              :class="{ picked: active?.id === n.id }"
            >
              <button class="quickChoose" :title="info(n)" @click="choose(n)">
                <Flag v-if="regionOf(n)" :code="regionOf(n)" /><Check
                  v-else-if="active?.id === n.id"
                /><Globe2 v-else /><span
                  ><b>{{ n.name }}</b
                  ><small
                    >{{ typeName(n.cfg.type) }}{{ transportName(n) ? " · " + transportName(n) : "" }} ·
                    {{ ping(n) }}</small
                  ></span
                >
              </button>
              <button
                class="oneDelay"
                :title="delayTip(n)"
                :aria-label="'测延迟：' + n.name"
                :disabled="testing || !!busy || !!blocked(n)"
                @click="measure([n])"
              >
                <LoaderCircle v-if="delayIds.has(n.id)" class="spin" /><Zap
                  v-else
                />{{ delayIds.has(n.id) ? "检测中" : "测延迟" }}
              </button>
              <button
                class="oneDelay quickDownload"
                title="只测此节点下载速度"
                :aria-label="'测下载：' + n.name"
                :disabled="testing || !!busy || !!blocked(n)"
                @click="requestSpeed([n])"
              >
                <Download />测下载
              </button>
            </div>
          </div>
        </div>
      </section>
      <section v-else-if="page === 1" class="stack nodePage">
        <div class="space nodeTabs">
          <div class="row">
            <button class="tab" :class="{ current: !fav }" @click="fav = false">
              全部节点 {{ p.nodes.length }}</button
            ><button class="tab" :class="{ current: fav }" @click="fav = true">
              <Star />收藏 {{ p.nodes.filter((n) => n.star).length }}
            </button>
          </div>
          <button v-if="!picking" class="light" :disabled="!p.nodes.length||!!busy||testing" @click="picking=true"><Share2/>多选分享</button>
          <button v-else class="outline" @click="endPicking">退出多选</button>
        </div>
        <div v-if="picking" class="shareToolbar">
          <div>
            <label class="shareSelect">
              <input class="shareCheck" type="checkbox" :checked="!!list.length&&visibleCount===list.length"
                :indeterminate="visibleCount>0&&visibleCount<list.length" :disabled="!list.length" @change="toggleVisible"/>
              全选当前 {{list.length}} 条
            </label>
            <small>已选 {{pickedRows.length}} 条{{pickedRows.length>visibleCount?'（含隐藏 '+(pickedRows.length-visibleCount)+' 条）':''}}</small>
          </div>
          <div>
            <button class="link" :disabled="!pickedRows.length" @click="picked.clear()">清空选择</button>
            <button class="primary" :disabled="!pickedRows.length" @click="open('share')"><Share2/>导出分享 · {{pickedRows.length}}</button>
          </div>
        </div>
        <div v-else class="nodeActions">
          <div class="nodeTools">
            <small class="nodeCount" v-if="p.nodes.length"
              >{{ available }} 个延迟检测通过</small
            >
            <button
              v-if="!testing"
              class="outline"
              :disabled="!!busy || !!inspecting || !list.length"
              title="用当前筛选的各条节点查询出口地区，不切换主线路"
              @click="flagsFor(list)"
            >
              <Globe2 />查出口
            </button>
            <button
              v-if="testing"
              class="outline"
              :disabled="cancel"
              @click="stopMeasure"
            >
              <Square />{{
                cancel
                  ? "停止中…"
                  : (tracing
                      ? "停止查询 "
                      : downloading
                        ? "停止测速 "
                        : "停止检测 ") +
                    progress +
                    "/" +
                    planned
              }}
            </button>
            <template v-else
              ><button
                class="outline"
                :disabled="!list.length || !!busy"
                @click="measure(list)"
              >
                <Zap />批量测延迟
              </button>
              <button
                class="light"
                :disabled="!list.length || !!busy"
                title="自选下载量，逐条真实下载"
                @click="requestSpeed(list)"
              >
                <Gauge />批量测下载
              </button></template
            >
          </div>
        </div>
        <div class="card table">
          <div class="tools row">
            <label class="search grow"
              ><Search /><input
                placeholder="搜索节点名称、地址或协议"
                v-model="query"
            /></label>
            <select v-model="proto">
              <option value="">全部协议</option>
              <option
                v-for="[t, count] in protocols"
                :key="t"
                :value="t"
              >
                {{ t==="hysteria2"?"HY2 · Hysteria2":typeName(t) }} ({{ count }})
              </option>
            </select>
            <select v-model="source">
              <option value="">全部来源</option>
              <option value="local">本地导入</option>
              <option v-for="s in p.subs" :value="s.id">{{ s.name }}</option>
            </select>
          </div>
          <div class="sourceGroups" v-if="!source&&originCounts.size>1">
            <button class="link" @click="groupsOpen=!groupsOpen">{{groupsOpen?"关闭分组":"按来源分组"}}</button>
            <template v-if="groupsOpen">
              <button v-for="[k,count] in originCounts" :key="k" :aria-expanded="!folded.has(k)" @click="folded.has(k)?folded.delete(k):folded.add(k)">{{folded.has(k)?"＋":"−"}} {{sources.get(k)||"本地导入"}} · {{count}}</button>
            </template>
          </div>
          <div class="ipTabs">
            <button v-for="f in ['',...families]" :class="{chosen:family===f}" @click="family=f">{{f||"全部"}} {{f?(familyTotals[f]||0):p.nodes.length}}</button>
            <button :class="{chosen:sort}" aria-label="按延迟排序" @click="sort=!sort"><ArrowUpDown/></button>
          </div>
          <div class="nodePager" v-if="totalPages>1"><button class="link" :disabled="pageNo===1" @click="stepPage(-1)">上一页</button><span>{{pageNo}} / {{totalPages}} · {{list.length}} 个</span><button class="link" :disabled="pageNo===totalPages" @click="stepPage(1)">下一页</button></div>
          <article class="mobileNode" v-for="n in pageRows" :key="n.id" :class="{chosen:picking?picked.has(n.id):active?.id===n.id}">
            <div class="nodeHeading">
              <button v-if="!picking" class="icon" aria-label="查询出口" :disabled="testing||!!busy||!!inspecting||!!blocked(n)" @click="flagsFor([n])">
                <LoaderCircle v-if="flagging===n.id||inspecting===n.id" class="spin"/><Flag v-else-if="regionOf(n)" :code="regionOf(n)"/><Globe2 v-else/>
              </button>
              <input v-else class="shareCheck" type="checkbox" :checked="picked.has(n.id)" @change="togglePick(n.id)" :aria-label="'选择节点 '+n.name"/>
              <button class="phoneName" @click="picking?togglePick(n.id):choose(n)">
                <b class="cut">{{n.name}}</b>
                <small class="cut">{{addressType(n)}} · {{n.cfg.type==="hysteria2"?"HY2":protocol(n)}} {{transportName(n)}} · {{engineName(n)}}</small>
              </button>
              <button class="icon" aria-label="收藏" @click="n.star=!n.star;save()"><Star :class="{gold:n.star}"/></button>
              <button v-if="!picking" class="icon" aria-label="节点操作" @click="menuNode=n;open('actions')"><Ellipsis/></button>
            </div>
            <small class="nodeAddress">{{groupsOpen?(sources.get(n.source)||'本地导入')+' · ':''}}{{endpoint(n.cfg)}}{{n.origin?" · 已自定义":""}}</small>
            <small v-if="n.certNotice" class="cert">源要求跳过验证 · 仍校验</small>
            <button v-if="n.cfg.type==='hysteria2'&&!picking&&(!n.cfg.fingerprint||blocked(n)||n.failure)" class="link certLink" :disabled="locked||testing" @click="editNode(n);readCert()">获取证书指纹</button>
            <small class="bad" v-if="blocked(n)||n.failure">{{blocked(n)||n.failure}}</small>
            <div class="nodeMeasures" v-if="!picking">
              <button :disabled="testing||!!busy||!!blocked(n)" @click="measure([n])" :class="{good:n.ping&&!n.failure}">
                <Zap/>{{delayIds.has(n.id)?"检测中…":n.ping?ping(n):"测延迟"}}
              </button>
              <button :disabled="testing||!!busy||!!blocked(n)" @click="requestSpeed([n])">
                <Download/>{{currentTest===n.id?measuredMB+" MB":speedText(n)||"测下载"}}
              </button>
              <button :class="active?.id===n.id?'primary':'light'" :disabled="!!busy" @click="active?.id===n.id&&running?connect():choose(n,true)">
                {{running?(active?.id===n.id?"断开":"切换"):"连接"}}
              </button>
            </div>
          </article>
          <div class="nodePager" v-if="totalPages>1"><button class="link" :disabled="pageNo===1" @click="stepPage(-1)">上一页</button><span>{{pageNo}} / {{totalPages}}</span><button class="link" :disabled="pageNo===totalPages" @click="stepPage(1)">下一页</button></div>
          <div v-if="!list.length" class="empty">
            <span class="square"><Server /></span>
            <h3>{{ p.nodes.length ? "没有符合条件的节点" : "还没有节点" }}</h3>
            <p>
              {{
                p.nodes.length
                  ? "试试其他关键词或筛选条件"
                  : "可批量导入节点链接、配置文件，也可以添加订阅。"
              }}
            </p>
            <button
              class="light"
              @click="p.nodes.length ? resetFilter() : startImport()"
            >
              {{ p.nodes.length ? "重置筛选" : "导入节点" }}
            </button>
          </div>
        </div>
        <p v-if="picking" class="hint"><Info/>点击名称或勾选框选择节点，筛选时保留已选项。全选包含所有筛选结果，跨页保留。</p>
        <p v-else class="hint">
          <Info />点击国旗或地球单查出口地区，「查出口」批量刷新。国旗为上次查询结果，不代表服务器位置。{{
            delayLabel
          }}通过 www.gstatic.com 检测，未通过时可用 Cloudflare
          复核。下载测速流量可选，每条 {{ p.downloadMB }} MB（上次设置）。
        </p>
      </section>
      <section v-else-if="page === 2" class="stack">
        <div class="notice">
          <ShieldCheck />仅导入节点参数，不执行订阅中的脚本或系统设置。更新失败时保留原节点。
        </div>
        <div v-if="p.subs.length" class="space"><b>订阅 {{p.subs.length}}</b><button class="light" :disabled="locked||!!syncing" @click="syncAll()"><RefreshCw :class="{spin:!!syncing}"/>{{syncing||"全部更新"}}</button></div>
        <div class="card space" v-for="s in p.subs" :key="s.id">
          <div class="row grow">
            <span class="square violet"><Rss /></span>
            <div class="grow">
              <h3 class="cut">{{ s.name }}</h3>
              <p>
                {{ originCounts.get(s.id)||0 }}
                个节点　·　{{ quota(s.usage) }}
              </p>
              <small>上次检查　{{ fmtTime(s.time) }}</small><small v-if="syncNotes[s.id]">{{syncNotes[s.id]}}</small>
            </div>
          </div>
          <div class="row">
            <button
              class="outline"
              :disabled="!!busy"
              @click="canEdit() && importNow(s)"
            >
              <RefreshCw />更新</button
            ><button
              class="icon"
              title="编辑订阅"
              @click="startImport('sub', s)"
            >
              <Settings /></button
            ><button class="icon" title="删除订阅" @click="rmSub(s)">
              <Trash2 />
            </button>
          </div>
        </div>
        <div class="card empty" v-if="!p.subs.length">
          <span class="square"><Rss /></span>
          <h3>集中管理订阅</h3>
          <p>添加 HTTPS 订阅地址，查看节点数量、套餐流量和到期时间。</p>
          <button class="primary" @click="startImport('sub')">
            <Plus />添加订阅
          </button>
        </div>
      </section>
      <section v-else-if="page === 3" class="stack">
        <div class="card options">
          <div class="space">
            <h2><Route />分流预设</h2>
            <small>{{
              running
                ? "规则 / 全局 / 直连可直接切换，新连接生效。更换规则集请先断开。"
                : "保留已有自定义规则"
            }}</small>
          </div>
          <div class="routePresets">
            <button
              v-for="opt in [
                ['china', '绕过大陆', '国内直连，其他走代理'],
                ['world', '境外名单', '已知境外域名走代理，其余直连'],
                ['list', '仅指定代理', '指定目标走代理，其余直连'],
                ['custom','自定义优先','关闭地域库，未匹配走代理'],
                ['all', '全局代理', '除回环及局域网外，全部走代理'],
                ['direct','全部直连','保留 VPN，不经过代理节点'],
              ]"
              :class="{ current: routingPreset === opt[0] }"
              :disabled="!presetAllowed(opt[0])"
              @click="usePreset(opt[0])"
            >
              <b>{{ opt[1] }} <Check v-if="routingPreset === opt[0]" /></b
              ><small>{{ opt[2] }}</small>
            </button>
          </div>
          <small v-if="routingPreset==='world'" class="presetNote">自定义和 AI 规则优先。未收录域名及无法识别域名的公网 IP 默认直连，可能无法访问部分境外服务。</small>
          <div class="space appJump" v-if="p.system">
            <div><b>应用范围 · {{p.onlyApps?"白名单":"黑名单"}}</b>
            <small>{{p.onlyApps?"仅名单内应用进入 VPN":"名单内应用绕过 VPN"}} · {{chosenApps.size}} 项</small></div>
            <button class="light" @click="settingTab=1;change(6)">管理应用<ChevronRight/></button>
          </div>
        </div>
        <div class="card options aiRule">
          <div class="space">
            <h2><RadioTower />境外 AI 一键分流</h2>
            <button
              class="toggle"
              :class="{ checked: p.globalAI }"
              aria-label="境外 AI 走代理"
              role="switch"
              :aria-checked="p.globalAI"
              :disabled="!!busy || testing"
              @click="toggleAI"
            >
              <i />
            </button>
          </div>
          <small
            >{{ p.globalAI ? "已启用 · " : "" }}规则模式：境外 AI
            走代理，已识别的大陆 AI
            直连，其余流量保持原规则。手动规则优先。</small
          >
          <div class="aiTags">
            <span
              v-for="label in [
                'ChatGPT / Codex',
                'Claude',
                'Gemini',
                'Grok',
                'Copilot',
                'Cursor',
                'Windsurf',
                'OpenClaw',
                'OpenCode',
                'Perplexity',
                'OpenRouter',
              ]"
              >{{ label }}</span
            >
          </div>
          <div class="setting">
            <div>
              {{ p.globalAI ? "境外 AI 线路" : "ChatGPT / Codex 线路"
              }}<small
                >固定节点可避免其他流量自动换线时 AI
                跟着切换。全局模式不会为大陆 AI 直连。</small
              >
            </div>
            <select
              v-model="p.aiTarget"
              aria-label="AI 专用线路"
              :disabled="locked"
            >
              <option value="NEXUS">跟随主线路</option>
              <option value="" v-if="!p.globalAI">不单独分流</option>
              <optgroup label="固定节点">
                <option
                  v-for="n in p.nodes"
                  :key="n.id"
                  :value="n.id"
                  :disabled="!!blocked(n)"
                >
                  {{ n.name }}
                </option>
              </optgroup>
            </select>
          </div>
          <template v-if="p.aiTarget && p.aiTarget !== 'NEXUS'">
            <div class="setting">
              <div>
                AI 备用节点<small
                  >可选。每 120
                  秒用主、备节点分别检测指定入口。主节点检测失败时，新连接优先使用可用备用节点。</small
                >
              </div>
              <select
                v-model="p.aiBackup"
                aria-label="AI 备用节点"
                :disabled="locked"
              >
                <option value="">关闭 · 仅用固定节点</option>
                <option
                  v-for="n in p.nodes.filter((n) => n.id !== p.aiTarget)"
                  :key="n.id"
                  :value="n.id"
                  :disabled="!!blocked(n)"
                >
                  {{ n.name }}
                </option>
              </select>
            </div>
            <div class="setting" v-if="p.aiBackup">
              <div>
                主备检查入口<small
                  >按 HTTP 200–399
                  判断，不验证账号。恢复后优先回到主节点，既有会话不能迁移。</small
                >
              </div>
              <select
                v-model="p.aiHealth"
                :disabled="locked"
                aria-label="主备检查入口"
              >
                <option
                  v-for="site in aiSites.filter(
                    (s) => !s[1].startsWith('api.'),
                  )"
                  :key="site[1]"
                  :value="site[1]"
                >
                  {{ site[0] }}
                </option>
              </select>
            </div>
          </template>
          <small
            >MetaCubeX · 境外 AI {{ pack.ai || "—" }} 条 / 大陆 AI
            {{ pack.mainland || "—" }}
            条，随规则包更新。安卓版按域名和目标地址匹配，不读取应用列表。</small
          >
        </div>
        <div class="card options rulepack">
          <div class="space">
            <h2><Globe2 />分流资源</h2>
            <div class="row">
              <button
                class="link"
                v-if="pack.rev && (!pack.builtin || pack.fallback)"
                :disabled="!!packing"
                @click="ruleAction('reset')"
              >
                恢复内置
              </button>
              <button
                class="light"
                :disabled="!!packing || !!updating"
                @click="ruleAction('update')"
              >
                <RefreshCw :class="{ spin: !!packing }" />{{
                  packing ? "读取中…" : "一键更新规则"
                }}
              </button>
            </div>
          </div>
          <small v-if="ruleProgress" class="blue" role="status">{{ruleProgress}}</small>
          <small v-if="ruleError" class="bad">{{ruleError}}</small>
          <div class="setting">
            <div>
              MetaCubeX / meta-rules-dat
              <button class="link" @click="ruleLicense">许可</button>
              <small v-if="pack.rev" :title="pack.rev"
                >{{ pack.builtin ? "内置" : "已更新" }} ·
                {{ pack.date.slice(0, 10) }} · {{ pack.rev.slice(0, 7) }} ·
                {{ pack.domains.toLocaleString() }} 条国内域名 ·
                {{ pack.ips.toLocaleString() }} 条 IP 网段 ·
                {{ pack.world.toLocaleString() }} 条境外域名</small>
              <small v-if="pack.incomplete">部分资源暂用内置库，一键更新可补齐。</small>
              <small v-if="pack.fallback" class="bad"
                >缓存不可用，已回退到内置规则。</small>
              <small class="blue" v-if="running&&stats.rulesRevision&&stats.rulesRevision!==pack.rev">已保存新规则，断开重连后生效</small
              >
            </div>
            <button
              class="toggle"
              role="switch"
              aria-label="国内直连规则"
              :aria-checked="p.chinaRules"
              :class="{ checked: p.chinaRules }"
              :disabled="locked"
              @click="p.chinaRules = !p.chinaRules;p.worldList=false"
            >
              <i />
            </button>
          </div>
          <RouteResources v-if="pack.rev"
            v-model:compact="p.compactWorld" v-model:serviceIPs="p.serviceIPs" v-model:auto="p.autoRules"
            :pack="pack" :counts="running ? stats.ruleCounts : undefined" :checked="p.rulesAt"
            :active="p.chinaRules && (p.unmatched !== 'DIRECT' || p.worldList)"
            :locked="locked || !!packing" :mode="p.mode" :running="running" />
          <small
            >{{
              p.mode === "all"
                ? "全局模式不使用国内直连规则。": p.mode==="direct"?"当前全部直连。"
                : !p.chinaRules
                  ? "国内直连规则已关闭。"
                  : running &&
                      stats.rulesRevision &&
                      stats.rulesRevision !== pack.rev
                    ? "规则版本未同步，请重新更新或断开重连。"
                    : worldOnly?"境外名单：命中境外库走主线路，未知域名和未识别的公网 IP 直连。"
                    : p.unmatched==="DIRECT"?"未匹配流量直连，不启用境外域名库。"
                    : "国内域名、已知国内 IP 直连，已知境外域名走主线路；其余域名解析后按国内 IP 库复核。"
            }}更新从 GitHub 拉取，不覆盖手动规则。</small>
          <div class="setting" v-if="p.chinaRules&&p.unmatched!=='DIRECT'">
            <div>国内 IP 复核<small>断开后可修改。已知境外域名仍走代理。</small></div>
            <select v-model="p.cnLookup" :disabled="locked" aria-label="国内 IP 复核">
              <option value="local">本地复核</option>
              <option value="real" :disabled="!p.system||p.dnsMode==='mapped'">国内真实 IP</option>
              <option value="proxy">代理复核</option>
            </select>
          </div>
          <small v-if="p.chinaRules&&p.unmatched!=='DIRECT'">{{p.cnLookup==="proxy"?"未分类域名通过代理 DNS 复核，依赖节点可用性。":"未分类域名可能交给系统或国内 DNS 解析，命中国内 IP 才直连。如不希望本地查询未分类域名，可选代理复核。"}}{{p.cnLookup==="real"?(p.system&&p.dnsMode!=="mapped"?" 国内域名返回真实 IP，适合图片加载异常；切换全局后国内 DNS 仍在本地解析，连接走代理。":" 当前 DNS 不支持真实 IP，使用本地复核。"):""}}</small>
        </div>
        <div class="notice">
          <Info />{{
            targetTip
          }}。VPN 仅接管应用分流范围内的流量；仅端口模式需在其他应用中配置代理。
        </div>
        <div class="card table">
          <div class="space tools">
            <h2><Route />路由模式</h2>
            <small v-if="running">切换不重启内核，已有连接保持原线路</small>
            <div class="seg">
              <button
                :disabled="!!busy"
                @click="switchMode('rule')"
                :class="{ sel: p.mode === 'rule' }"
              >
                规则</button
              ><button
                :disabled="!!busy"
                @click="switchMode('all')"
                :class="{ sel: p.mode === 'all' }"
              >
                全局
              </button><button :disabled="!!busy" :class="{sel:p.mode==='direct'}" @click="switchMode('direct')">直连</button>
            </div>
          </div>
          <div class="tools row ruleTools" v-if="p.mode === 'rule'">
            <label class="search grow"
              ><Search /><input
                v-model="ruleSearch"
                placeholder="查找域名、端口或目标"
            /></label>
            <small>未匹配流量</small
            ><select v-model="p.unmatched" :disabled="locked" @change="p.worldList=false">
              <option value="NEXUS">跟随主线路</option>
              <option value="DIRECT">直接连接</option>
            </select>
          </div>
          <div v-if="p.mode==='direct'" class="notice">所有新连接均走 DIRECT，不应用自定义或 AI 路由。</div>
          <div v-else-if="p.mode === 'all'" class="notice">
            全局模式下回环和局域网直连，若设有 AI
            固定线路仍会生效。切回「规则」可查看和编辑
            {{ p.rules.length }} 条自定义规则。
          </div>
          <template v-else>
            <div class="tr rule thead">
              <span>顺序</span><span>匹配方式</span><span>匹配内容</span
              ><span>目标</span><span>操作</span>
            </div>
            <div class="tr rule muted">
              <span>优先</span><span>内置规则</span><span>回环与局域网</span
              ><span>直接连接</span><span>只读</span>
            </div>
            <div
              class="tr rule"
              v-for="{ r, i } in shownRules"
              :key="i"
              :class="{ disabledRule: r.enabled === false }"
            >
              <span>{{ i + 1 }}</span><span>{{ kinds[r.kind] }}</span
              ><span class="cut" :title="r.value">{{ r.value }}</span
              ><span class="cut" :title="nameOf(r.target)">{{
                nameOf(r.target)
              }}</span>
              <div class="row ruleButtons">
                <button
                  class="toggle"
                  :disabled="locked"
                  :class="{ checked: r.enabled !== false }"
                  :title="r.enabled === false ? '启用' : '停用'"
                  @click="
                    r.enabled = r.enabled === false;
                    save();
                  "
                >
                  <i />
                </button>
                <button
                  class="icon"
                  :disabled="locked"
                  title="编辑"
                  @click="newRule(i)"
                >
                  <Pencil />
                </button>
                <button
                  class="icon"
                  :disabled="locked || i === 0"
                  title="上移"
                  @click="shift(i, -1)"
                >
                  <ChevronUp />
                </button>
                <button
                  class="icon"
                  :disabled="locked || i === p.rules.length - 1"
                  title="下移"
                  @click="shift(i, 1)"
                >
                  <ChevronDown />
                </button>
                <button
                  class="icon"
                  :disabled="locked"
                  title="删除"
                  @click="
                    confirm('删除规则「' + r.value + '」？', () => {
                      p.rules.splice(i, 1);
                      save();
                    })
                  "
                >
                  <Trash2 />
                </button>
              </div>
            </div>
            <div v-if="p.aiTarget || p.globalAI" class="tr rule muted">
              <span>随后</span><span>AI 分流</span
              ><span>{{
                p.globalAI ? "境外 AI / 大陆 AI" : "ChatGPT / Codex"
              }}</span
              ><span class="cut" :title="nameOf(p.aiTarget)"
                >{{ nameOf(p.aiTarget) }}{{ p.globalAI ? " / 直连" : "" }}</span
              ><span>内置</span>
            </div>
            <div v-if="p.chinaRules" class="tr rule muted">
              <span>随后</span><span>国内规则</span
              ><span>中国大陆域名 / IP</span><span>直接连接</span
              ><span>MetaCubeX</span>
            </div>
            <template v-if="p.chinaRules&&(p.unmatched!=='DIRECT'||worldOnly)">
              <div class="tr rule muted">
                <span>随后</span><span>境外名单</span><span>{{ p.compactWorld ? "精简域名" : "完整域名" }}{{ p.serviceIPs ? " + 服务 IP" : "" }}</span><span>跟随主线路</span><span>MetaCubeX</span>
              </div>
              <div v-if="!worldOnly" class="tr rule muted">
                <span>复核</span><span>国内 IP</span><span>其余域名解析结果</span><span>直接连接</span><span>命中时</span>
              </div>
            </template>
            <div class="tr rule muted">
              <span>最后</span><span>默认规则</span><span>其他流量</span>
              <span>{{ nameOf(p.unmatched) }}</span><span>默认处理方式</span>
            </div></template
          >
        </div>
        <p class="hint">
          <ListFilter />{{
            p.mode === "all"
              ? "全局模式下保留本机和局域网直连，自定义规则不生效。":p.mode==="direct"?"全部直连，忽略其他规则。"
              : "规则从上到下依次匹配。断开代理后可修改规则。"
          }}
        </p>
      </section>
      <section v-else-if="page === 4" class="stack">
          <div class="card traffic">
            <div class="space">
              <h2><Activity />实时流量</h2>
              <small
                >本次累计　<b>{{ traffic }}</b></small
              >
            </div>
            <div class="metrics">
              <div v-for="(r, i) in rates" :key="i" class="row">
                <span class="square" :class="{ teal: i }"
                  ><ArrowUpRight v-if="i" /><ArrowDownLeft v-else
                /></span>
                <div>
                  <small>{{ i ? "上传速度" : "下载速度" }}</small>
                  <div class="num">
                    {{ size(r).split(" ")[0] }}
                    <small>{{ size(r).split(" ")[1] }}/s</small>
                  </div>
                </div>
              </div>
            </div>
            <Graph :values="history" />
          </div>

        <div class="card space">
          <div>
            <h2><Activity />{{ running ? "正在运行" : "代理未开启" }}</h2>
            <p>
              当前连接 {{ stats.count || 0 }}　·　累计下载
              {{ size(stats.down || 0) }}　·　累计上传 {{ size(stats.up || 0) }}
            </p>
          </div>
          <div class="row">
            <small v-if="verified !== undefined">{{
              verified ? verified + " ms" : probeError || "检测失败"
            }}</small><button
              class="outline"
              :disabled="!running || checking"
              @click="check()"
            >
              <Wifi />{{ checking ? "检测中" : p.mode==="direct"?"验证直连":"验证主线路" }}
            </button>
          </div>
        </div>
        <div class="card options">
          <div class="space"><h2><Route/>分流诊断</h2>
            <div class="row">
              <button class="light" :disabled="!running||routeBusy||!!busy" @click="runRoutes(true)">{{routeBusy&&routeDouyin?"测试中…":"测抖音"}}</button>
              <button class="light" :disabled="!running||routeBusy||!!busy" @click="runRoutes()">{{routeBusy&&!routeDouyin?"测试中…":"实测出口"}}</button>
            </div>
          </div>
          <small v-if="running">{{p.mode==="direct"?"直连 · 所有目标":p.mode==="all"?"全局 · 仅局域网和本地直连":worldOnly?"规则 · 境外名单":p.chinaRules?"规则 · 国内直连已开启":"规则 · 未启用国内直连"}} · 未匹配{{p.mode==="direct"?"直连":p.mode==="all"?"走代理":nameOf(p.unmatched)}}</small>
          <small v-if="stats.ruleCounts">内核已加载 {{ Object.keys(stats.ruleCounts).length }} 个资源，详见「分流 → 资源详情」。</small>
          <div v-for="r in routeResults" class="resultLine">
            <div class="space"><b>{{r.host}}</b><b :class="{good:r.exit==='DIRECT',blue:r.exit==='PROXY'}">{{r.exit||"未获取出口"}}</b></div>
            <small>{{routeLabel(r.rule)}} {{r.http?" · HTTP "+r.http:""}}</small>
            <small v-if="r.ip&&!r.literal">目标 IP · {{r.ip}}</small>
            <small>{{r.literal?"直接测 IP":r.dns==null?"按域名请求":(r.virtual?"虚拟 DNS ":"DNS ")+r.dns+" ms"}} · 建连含 TLS {{r.connect==null?"—":r.connect+" ms"}}</small>
            <small v-if="r.imageBytes" class="good">已收到并核对图标 · {{size(r.imageBytes)}}</small>
            <small class="bad" v-if="r.error">{{r.error}}</small>
          </div>
          <small v-if="routeDouyin">通过当前线路请求抖音服务和图片域名，并下载一张公开小图标，不读取账号。403 / 404 只表示服务器有响应，不代表评论或头像加载成功。若仍白图，断开后可在「分流」试用「国内真实 IP」。</small>
          <small v-else>通过当前 SOCKS 入口访问百度、QQ、223.5.5.5、Cloudflare、Gstatic 和 example.org，不携带账号。IP 测试只看出口，HTTP 404 也表示已收到响应。虚拟 DNS 只计本地应答，不含上游解析。下方实时连接按内核实际命中显示。</small>
        </div>
        <div class="card options aiPanel">
          <div class="space">
            <h2><RadioTower />AI 连接诊断</h2>
            <div class="row">
              <select
                v-model="diagSite"
                aria-label="检测 AI 目标"
                :disabled="diagnosing"
                @change="diagnostics = []"
              >
                <option value="all">全部 {{ aiSites.length }} 个入口</option>
                <option v-for="site in aiSites" :key="site[1]" :value="site[1]">
                  {{ site[0] }}
                </option>
              </select>
              <button
                class="light"
                :disabled="diagnosing || !running || !!busy"
                @click="diagnose"
              >
                <LoaderCircle v-if="diagnosing" class="spin" /><Activity
                  v-else
                />{{ diagnosing ? "检测中…" : "检测 AI 通路" }}
              </button>
            </div>
          </div>
          <div class="space">
            <span class="cut"
              >AI 线路 ·
              {{
                p.aiTarget ? nameOf(stats.aiNow || p.aiTarget) : "使用普通分流"
              }}{{
                p.aiBackup
                  ? stats.aiNow === p.aiBackup
                    ? " · 正在使用备用节点"
                    : " · 已配置主备"
                  : ""
              }}</span
            ><button class="link" @click="change(3)">
              分流设置<ChevronRight />
            </button>
          </div>
          <div
            class="notice"
            v-if="running && (!p.system || stats.system === false)"
          >
            未接管 VPN。请确认 AI 客户端使用本地代理 127.0.0.1:{{
              p.port
            }}。
          </div>
          <template v-if="stats.ai?.length">
            <div v-for="item in stats.ai.slice(0, 5)" class="aiRow">
              <b class="cut" :title="item.host">{{ item.host }}</b><span
                class="cut"
                :title="item.rule + ' · ' + (item.match || '')"
                >{{ item.match || item.rule }}</span
              ><span
                class="cut"
                :class="{ bad: item.via === 'DIRECT' || item.via === 'REJECT' }"
                :title="nameOf(item.via)"
                >{{ nameOf(item.via) }}</span
              ><small>{{ size(item.down) }} ↓</small>
            </div></template
          >
          <small v-else>{{
            running
              ? "当前未观察到 AI 域名连接。发消息时再看；短连接、仅有 IP 的连接或绕开代理的请求可能不显示。"
              : "开启代理后可以查看实际命中的 AI 规则和线路。"
          }}</small>
          <div v-for="item in stats.aiErrors?.slice(0, 3)" class="notice bad">
            {{ new Date(item.time).toLocaleTimeString() }} · {{ item.host }} ·
            {{ item.reason }}
          </div>
          <div v-if="diagnostics.length" class="aiResults">
            <b>{{ diagSummary }}</b>　
            <small
              >{{ fmtTime(diagTime) }} ·
              通过正在运行的本地代理，未携带账号凭据</small
            >
            <div class="aiRow" v-for="r in diagnostics" :key="r.host + r.kind">
              <span class="cut" :title="r.host"
                >{{ r.name
                }}<small class="transport cut">{{ r.host }}</small></span
              ><span>{{ r.kind }}</span
              ><b :class="{ good: r.passed, bad: !r.status || r.status >= 400 }"
                >{{ r.status ? "HTTP " + r.status : "未连通" }} ·
                {{ r.ms }} ms</b
              ><span>{{ r.note }}{{ r.tries > 1 ? " · 已重试" : "" }}</span>
            </div>
          </div>
          <small
            >经当前代理测试网页和 API。未携带账号或密钥，401、403、404
            只代表收到响应，不验证模型是否可用。ChatGPT / Codex
            额外尝试公开地址的 WebSocket 握手，未升级不能判定会话故障。</small
          >
        </div>
        <div class="card table">
          <div class="tools">
            <label class="search"
              ><Search /><input
                v-model="filter"
                placeholder="搜索地址、规则或节点"
            /></label>
          </div>
          <div class="tr conn thead">
            <span>应用</span><span>目的地址</span><span>命中规则</span
            ><span>线路</span><span>下载 / 上传</span>
          </div>
          <div v-for="r in connections" class="tr conn">
            <span class="cut">{{ r.process || "未知" }}</span><span
              class="cut"
              :title="r.host"
              >{{ r.host }}:{{ r.port }}<small class="transport cut">{{r.net}} · {{r.ip||"目标 IP 未返回"}}</small></span
            ><span class="cut" :title="r.rule + ' · ' + (r.match || '')"
              >{{ r.rule
              }}<small class="transport cut">{{ r.match }}</small></span
            ><span class="cut" :title="nameOf(r.via)">{{r.exit}}<small v-if="r.exit==='PROXY'" class="transport cut">{{nameOf(r.via)}}</small></span
            ><span>{{ size(r.down) }} / {{ size(r.up) }}</span>
          </div>
          <div class="empty" v-if="!connections.length">
            <span class="square"><Activity /></span>
            <h3>暂无匹配的连接</h3>
            <p>仅显示经过代理内核的实时连接，最多展示 500 条。</p>
          </div>
        </div>
      </section>
      <LineCheck
        v-else-if="page === 5"
        :nodes="p.nodes"
        :reports="reports"
        :extra="p.extraLookup"
        :checking="inspecting"
        :active="active?.id || ''"
        :locked="!!busy || testing"
        @inspect="inspect($event, true)"
      />
      <section v-else class="stack">
        <nav class="settingTabs" aria-label="设置分类">
          <button
            v-for="(item, i) in settingTabs"
            :key="item"
            :aria-pressed="settingTab === i"
            :class="{ on: settingTab === i }"
            @click="settingTab = i"
          >
            {{ item }}
          </button>
        </nav>
        <div v-if="settingTab===0" class="card options">
        <div class="space"><h2><Settings/>启动与外观</h2><span class="chip">Android · {{abi}}</span></div>
        <div class="setting">
           <div>开机自动连接<small>需授予 VPN 权限，修改节点或分流后请先连接一次。部分手机需在系统设置允许自启动。</small></div>
           <button class="toggle" role="switch" :disabled="!p.system" :aria-checked="p.boot" :class="{checked:p.boot}" @click="p.boot=!p.boot"><i/></button>
        </div>
        <div class="setting"><div>
              后台保活<small
                >使用前台服务；内核退出或连续 3 次无响应时尝试恢复，2
                分钟最多 3 次。手动断开或退出后不重启。</small
              >
            </div>
            <button
              class="toggle"
              role="switch"
              aria-label="后台保活"
              :class="{ checked: p.keepAlive }"
              :aria-checked="p.keepAlive"
              @click="p.keepAlive = !p.keepAlive"
            >
              <i />
            </button>
          </div>
          <div class="setting">
            <div>深色外观<small>切换整个应用的界面配色</small></div>
            <button
              class="toggle"
              :class="{ checked: p.dark }"
              @click="p.dark = !p.dark"
            >
              <i />
            </button>
          </div>
          <div class="setting">
            <div>
              VPN 权限<small>无需 Root。Android 同一用户通常只能运行一个 VPN。</small></div>
               <button class="link" @click="api('vpnSettings').catch(warn)">系统设置<ChevronRight/></button></div></div>
        <div v-if="settingTab === 0" class="card options">
          <h2><ShieldCheck />本地数据与版本</h2>
          <p>
            节点与订阅凭据由 Android Keystore 加密保护。连接明细不写入本地记录。
          </p>
          <p>
            连接后经本地 SOCKS 入口验证主线路，先试 Google，再试 Cloudflare；未匹配直连时通过内核验证当前节点，全部直连时验证百度。验证结果与节点延迟分开，不代表其他应用一定联网成功。
          </p>
          <div class="setting">
            <span>NexusProxy 0.7.10 · Android {{abi}}</span
            ><button
              class="link"
              @click="
                licenseTitle = 'flag-icons · MIT';
                license = flagsLicense;
                open('license');
              "
            >
              国旗图标许可
            </button>
            <div class="row">
              <button
                v-for="e of engines"
                class="link"
                @click="
                  api(e.kind === 'xray' ? 'xlicense' : 'license').then((t) => {
                    licenseTitle =
                      e.name +
                      ' · ' +
                      (e.kind === 'xray' ? 'MPL-2.0' : 'GPL-3.0');
                    license =
                      'https://github.com/' +
                      e.repo +
                      '/tree/v' +
                      versions[e.kind].base +
                      '\n' +
                      t;
                    open('license');
                  })
                "
              >
                {{ e.name }} 许可<ChevronRight />
              </button>
            </div>
          </div>
        </div>
        <div v-if="settingTab === 1" class="card options">
          <div class="setting" v-if="p.system"><div>VPN 域名解析<small>默认由 Mihomo 接管。若连接后无法打开网页，断开后换用兼容映射。</small></div>
          <select :disabled="locked" v-model="p.dnsMode"><option value="core">内核 DNS</option><option value="mapped">兼容 DNS</option></select></div>
          <div class="setting"><div>{{network.kind||"手机网络"}}<small>{{network.known?(network.v6?"发现 IPv6 默认路由":"未发现可用 IPv6 路由"):"暂时无法判断 IPv6 路由"}}</small></div><button class="light" @click="refreshNetwork">复查</button></div>
          <h2><Settings />网络连接</h2>
          <div v-if="p.system" class="appRoutes">
            <div class="space"><b>应用分流</b><small>进入 VPN 后仍遵循路由模式</small></div>
            <div class="seg wide">
              <button v-for="m in [true,false]" :key="String(m)" :class="{sel:p.onlyApps===m}" :disabled="locked||testing" :aria-pressed="p.onlyApps===m" @click="p.onlyApps=m">{{m?"白名单":"黑名单"}} · {{m?allowedApps.size:bypassedApps.size}}</button>
            </div>
            <small>{{p.onlyApps?"仅选中应用进入 VPN，其他应用使用原网络。至少选择一项。":"选中应用使用原网络，其余应用进入 VPN。留空即全部接管。"}}两份名单独立保存。</small>
            <button class="light appManage" @click="open('apps')">{{locked||testing?"查看名单":"选择应用"}} · 已选 {{chosenApps.size}} 个<ChevronRight/></button>
            <small v-if="!p.onlyApps&&!locked&&!testing">想让少数应用进入 VPN？在「选择应用」里勾选它们后点「反选全部」，或直接「按白名单反选」。</small>
            <template v-if="reviewAvailable">
              <small>{{googleGaps.host?"仅勾选 Gemini 不会接管 Google 应用代发的请求。":"Google 账号登录异常时，可检查是否需要接管 Google Play 服务。"}}</small>
              <button class="link" @click="open('links')">核对关联应用<ChevronRight/></button>
            </template>
            <small v-if="scopeProblem" class="bad">{{scopeProblem}}</small>
            <small v-if="liveScope">本次 VPN：{{scopeSummary}}</small>
            <div v-if="p.onlyApps" class="setting">
              <div>白名单网页兼容<small>为支持系统代理的浏览器和应用内网页指定本机代理，减少切换后沿用旧连接的问题。仅对本次 VPN 生效，仍按下方路由分流。若应用拒绝 HTTP 代理可关闭。</small></div>
              <button class="toggle" role="switch" aria-label="白名单网页兼容" :aria-checked="p.whiteWebProxy" :class="{checked:p.whiteWebProxy}" :disabled="locked||!!testing" @click="p.whiteWebProxy=!p.whiteWebProxy"><i/></button>
            </div>
            <div class="space"><b>接管后的路由</b><button class="link" @click="change(3)">分流规则<ChevronRight/></button></div>
            <div class="seg wide">
              <button :disabled="!!busy||!!testing" :class="{sel:p.mode==='rule'}" @click="switchMode('rule')">按规则分流</button>
              <button :disabled="!!busy||!!testing" :class="{sel:p.mode==='all'}" @click="switchMode('all')">{{p.onlyApps?'仅名单内全局代理':'名单外全局代理'}}</button>
            </div>
            <small>当前：{{appRouting}}。与首页路由模式同步，不改变应用范围。{{p.aiBackup||p.aiTarget&&p.aiTarget!=="NEXUS"?"AI 仍使用指定线路。":""}}</small>
            <small v-if="liveScope?.lockdown" class="bad">系统正在阻止非 VPN 流量，未接管的应用可能无法联网。</small>
            <small v-if="network.httpProxy" class="bad">原网络设有 HTTP 代理。绕过 VPN 的应用仍可能使用该代理，请核对 Wi-Fi 代理设置。</small>
            <small v-if="network.privateDns">系统指定了私人 DNS。若网页打不开，请检查该 DNS 在当前网络是否可用。</small>
            <small>{{locked||testing?"断开并结束检测后可修改。":""}}名单按实际联网的应用生效。网页跳转到外部浏览器时，需单独设置浏览器。修改后请重开目标应用以建立新连接。</small>
          </div>
          <div class="setting">
            <div>多地址并发拨号<small>默认关闭，与 IPv6 独立。若部分 IP 经常超时，可开启并行尝试，但会增加连接数。</small></div>
            <button class="toggle" role="switch" :aria-checked="p.tcpRace" :class="{checked:p.tcpRace}" :disabled="locked||testing" aria-label="多地址并发拨号" @click="p.tcpRace=!p.tcpRace"><i/></button>
          </div>
          <div class="setting"><div>VPN MTU<small>默认 1400，节点 HY2 参数单独设置。</small></div>
          <select v-model.number="p.mtu" :disabled="locked"><option v-for="v in [1280,1360,1400,1420,1500]" :value="v">{{v}}</option></select></div>
          <div class="setting"><div>
              接管 Android VPN<small
                >开启后手机应用通过 VPN 连接；关闭时仅提供本地端口。</small
              >
            </div>
            <button
              class="toggle"
              :disabled="locked"
              :class="{ checked: p.system }"
              @click="p.system = !p.system"
            >
              <i />
            </button>
          </div>
          <div class="setting">
            <div>
              HTTP / SOCKS5 混合端口<small>仅监听 127.0.0.1，手机上的其他应用也可使用</small>
            </div>
            <button
              class="outline"
              :disabled="locked"
              @click="
                port = p.port;
                open('port');
              "
            >
              {{ p.port }}<ChevronRight />
            </button>
          </div>
          <div class="setting">
            <div>
              IPv6
              <small
                >{{
                  p.ipv6
                    ? "允许 IPv6 节点和双栈解析。"
                    : "只用 IPv4 连接节点。IPv6 节点仍显示，不参与测速和自动选择。"
                }}仅影响代理内核，断开后可修改。</small
              >
            </div>
            <button
              class="toggle"
              role="switch"
              :aria-checked="p.ipv6"
              aria-label="IPv6"
              :disabled="locked || testing"
              :class="{ checked: p.ipv6 }"
              @click="toggleIPv6"
            >
              <i />
            </button>
          </div>
          <div class="setting">
            <div>
              HY2 UDP MTU<small
                >0 自动，或 512–9000 字节。节点值优先，不修改网卡，不控制 QUIC
                握手。</small
              >
            </div>
            <div class="row">
              <input
                type="number"
                class="mtuField"
                :disabled="locked || testing"
                min="0"
                max="9000"
                v-model.number="mtuDraft"
                aria-label="HY2 UDP MTU"
              /><button
                class="light"
                :disabled="locked || testing"
                @click="applyMtu"
              >
                应用
              </button>
            </div>
          </div>
          <div class="setting">
            <div>
              节点策略<small
                >{{
                  p.policy === "select"
                    ? "始终使用所选节点，可在运行时切换。"
                    : p.policy === "fallback"
                      ? "优先所选节点，超时后按列表顺序回退。"
                      : "每 " +
                        p.interval +
                        " 秒检查延迟，切换容差为 " +
                        p.tolerance +
                        " ms。"
                }}{{
                  p.policy !== "select" ? " 检测目标：www.gstatic.com。" : ""
                }}</small
              >
            </div>
            <select v-model="p.policy" :disabled="locked">
              <option v-for="(v, k) in policies" :value="k">{{ v }}</option>
            </select>
          </div>
          <div class="setting" v-if="p.policy !== 'select'">
            <div>
              自动检查间隔<small
                >间隔越短，失效发现越快，检测流量也越多。</small
              >
            </div>
            <select v-model.number="p.interval" :disabled="locked">
              <option v-for="v in [30, 60, 120, 300]" :value="v">
                {{ v }} 秒
              </option>
            </select>
          </div>
          <div class="setting" v-if="p.policy === 'url-test'">
            <div>换线容差<small>容差越大，越不容易因短时波动换线。</small></div>
            <select v-model.number="p.tolerance" :disabled="locked">
              <option v-for="v in [0, 30, 60, 100, 150]" :value="v">
                {{ v }} ms
              </option>
            </select>
          </div>
        </div>
        <div v-if="settingTab === 2" class="card options">
          <div class="space">
            <h2><Zap />延迟测试</h2>
            <span class="chip">HTTPS · 204</span>
          </div>
          <div class="delayModes" role="group" aria-label="延迟测试方式">
            <button
              v-for="real in [false, true]"
              :key="String(real)"
              :disabled="delayLocked"
              :aria-pressed="p.realDelay === real"
              :class="{ on: p.realDelay === real }"
              @click="switchDelay(real)"
            >
              <b
                >{{ real ? "真实延迟" : "内核延迟"
                }}<span>{{ real ? "独立 HTTPS 请求" : "统一延迟" }}</span></b
              >
              <small>{{
                real
                  ? "每次新建连接，经指定节点发起 HTTPS GET，计时至完整收到 204，含代理连接和 TLS 握手，不复用上次连接。"
                  : "由 Mihomo 测试 HTTPS 往返时间，尽量排除握手耗时，适合批量筛选节点。"
              }}</small>
            </button>
          </div>
          <div class="setting">
            <div class="grow">
              <div class="cut">{{ active?.name || "尚未选择节点" }}</div>
              <small
                >{{ delayLabel }} ·
                {{
                  active
                    ? delayIds.has(active.id)
                      ? "检测中…"
                      : ping(active)
                    : "请先在节点中心选择节点"
                }}</small
              >
            </div>
            <button
              class="light"
              :disabled="!active || delayLocked || !!blocked(active)"
              @click="active && measure([active])"
            >
              <Zap />测试当前节点
            </button>
          </div>
          <div
            class="delayDetail"
            v-if="active?.latency && !delayIds.has(active.id)"
          >
            <div>
              <small>首次 HTTPS · 含握手</small
              ><b>{{ active.latency.cold }} ms</b>
            </div>
          </div>
          <small
            >切换后清空旧延迟，保留下载速度。适用于单测、批量、快捷节点、双核对测和线路质量。目标为
            Google 和备用 Cloudflare，不下载测速文件。连接后单独验证，自动选线仍由内核检测。</small
          >
        </div>
        <div v-if="settingTab === 2" class="card options">
          <h2><Globe2 />出口检测</h2>
          <div class="setting">
            <div>
              自动显示出口位置<small
                >连接或换线后经所选节点访问 IPQuery
                查询出口地区。关闭后仍可点击顶栏手动查询。</small
              >
            </div>
            <button
              class="toggle"
              role="switch"
              aria-label="自动查询出口位置"
              :aria-checked="p.autoLocation"
              :class="{ checked: p.autoLocation }"
              @click="p.autoLocation = !p.autoLocation"
            >
              <i />
            </button>
          </div>
          <div class="setting">
            <div>
              出口类型与风险复核<small
                >通过节点向 ProxyCheck 和 RIPEstat 提交出口
                IP，核对家宽、机房及登记地。关闭后不再发起这两项查询。</small
              >
            </div>
            <button
              class="toggle"
              role="switch"
              aria-label="出口类型与风险复核"
              :disabled="!!inspecting"
              :class="{ checked: p.extraLookup }"
              :aria-checked="p.extraLookup"
              @click="p.extraLookup = !p.extraLookup"
            >
              <i />
            </button>
          </div>
        </div>
        <div v-if="settingTab === 3" class="card options">
          <div class="space">
            <h2><Layers />代理内核</h2>
            <span class="chip">{{abi}}</span>
          </div>
          <div class="setting">
            <div>本机内核自检<small>在独立端口检查内核、VPN 模块、分流规则和模式切换。不访问你的节点，不改变当前代理。</small></div>
            <button class="light" :disabled="coreBusy" @click="selfTest">{{selfTesting?"检测中…":"开始自检"}}</button>
          </div>
          <div v-if="health.length" class="stack">
            <p v-for="line in health" :key="line">{{line}}</p>
          </div>
          <div class="setting">
            <div>
              节点处理方式<small v-if="!hasXray">当前架构使用原生 Mihomo 单核。</small><small v-else
                >智能双核：Xray 处理 VLESS + XHTTP，Mihomo
                负责其他节点及统一分流。</small
              >
              <small v-if="p.engine === 'xray'"
                >优先将兼容的 VLESS 节点交给 Xray；其余节点仍使用
                Mihomo。</small
              >
            </div>
            <select
              :value="p.engine"
              :disabled="locked || testing || !!updating"
              @change="selectEngine(($event.target as HTMLSelectElement).value)"
            >
              <option v-if="hasXray" value="auto">智能双核</option>
              <option v-if="hasXray" value="xray">Xray 优先</option>
              <option value="mihomo">纯 Mihomo</option>
            </select>
          </div>
          <div class="coreHub">
            <div class="space">
              <h2><RefreshCw :class="{spin:updating==='all'}"/>内核更新</h2>
              <button class="link" :disabled="coreBusy" @click="checkCores()">全部检查</button>
            </div>
            <small>按 {{abi}} 匹配官方版本，先下载再逐个安装。安装时需系统确认，正在使用的线路会短暂重连。</small>
            <button class="primary" :disabled="coreBusy" @click="checkCores(false,true)">
              <Download/>{{updating==="all"?"正在检查和准备…":hasXray?"一键更新双内核":"一键更新内核"}}
            </button>
            <small v-if="coreStep" role="status">{{coreStep}}</small>
            <div v-if="transfer" class="coreTransfer">
              <div class="space"><small>{{versionText[transfer]}}</small>
                <button class="link" @click="api('kernel',{kind:transfer,action:'pause'}).catch(warn)">暂停</button>
              </div>
              <progress v-if="transferProgress.total>0" :value="transferProgress.size" :max="transferProgress.total"/>
            </div>
            <button v-if="!versions.app.allowed" class="outline" @click="api('installPermission').catch(warn)">授权系统安装应用和内核</button>
          </div>
          <div v-for="e in updateCards" :key="e.kind" class="releaseItem">
            <div class="space"><h2>{{e.name}}</h2>
              <button class="light" v-if="e.kind!=='app'||versions.app.feed" :disabled="coreBusy" @click="kernelAction(e.kind,'check')">检查更新</button>
            </div>
            <div class="coreVersions">
              <span><small>当前{{e.kind==='app'?'':versions[e.kind].external?' · 独立':' · 内置'}}</small><b>v{{versions[e.kind].current}}</b></span>
              <span><small>最新稳定版</small><b :class="{blue:versions[e.kind].available}">{{versions[e.kind].latest?'v'+versions[e.kind].latest:'未检查'}}</b></span>
              <span v-if="e.kind!=='app'"><small>{{versions[e.kind].previousNewer?"可切回至":"可回滚至"}}</small><b>{{versions[e.kind].previous?'v'+versions[e.kind].previousVersion:'—'}}</b></span>
            </div>
            <small>{{e.repo}} <span v-if="stats.versions?.[e.kind]"> · 运行中 v{{stats.versions[e.kind]}}</span></small>
            <template v-if="e.kind==='app'">
              <small>本体仅安装同签名的新版 APK。没有在线发布源时，可直接选择本地文件。</small>
              <details><summary>设置 HTTPS 发布清单</summary>
                <input type="password" inputmode="url" autocomplete="off" v-model.trim="releaseFeed" placeholder="HTTPS 清单地址（可选）"/>
                <button class="outline" :disabled="coreBusy" @click="kernelAction('app','feed')">保存地址</button>
              </details>
              <button class="outline" :disabled="coreBusy" @click="kernelAction('app','pick')">选择本地 APK</button>
            </template>
            <details v-if="versions[e.kind].notes"><summary>更新日志</summary><pre>{{versions[e.kind].notes}}</pre></details>
            <small v-if="versions[e.kind].held" class="blue">已暂停自动安装此版本，{{versions[e.kind].previousVersion===versions[e.kind].latest?"可直接切回，无需下载。":"仍可手动更新。"}}</small>
            <small v-if="versionText[e.kind]&&transfer!==e.kind" role="status" :class="versionError[e.kind]?'bad':'blue'">{{versionText[e.kind]}}</small>
            <small v-if="versions[e.kind].status&&!updating">{{versions[e.kind].status}}</small>
            <div v-if="e.kind==='app'" class="row">
              <button v-if="versions.app.available" class="primary" :disabled="coreBusy" @click="kernelAction('app','update')">立即更新</button>
              <button v-if="versions.app.prepared" class="primary" :disabled="!versions.app.allowed||coreBusy" @click="kernelAction('app','install')">安装 v{{versions.app.prepared}}</button>
            </div>
            <template v-else>
              <div class="row coreBtns">
                <template v-if="versions[e.kind].available&&!versions[e.kind].waiting&&(versions[e.kind].previousVersion!==versions[e.kind].latest||versionError[e.kind])">
                  <button class="primary" :disabled="coreBusy||versions[e.kind].staged&&!versions.app.allowed" @click="oneCore(e.kind,true)">
                    {{versions[e.kind].staged?"安装已下载":versions[e.kind].partial?"继续更新":"立即更新"}}
                  </button>
                  <button v-if="!versions[e.kind].staged" class="outline" :disabled="coreBusy" @click="oneCore(e.kind,false)">仅下载</button>
                </template>
                <button class="outline" :disabled="coreBusy||!versions[e.kind].previous" @click="revertCore(e.kind)">{{versions[e.kind].previousNewer?"切回新版":"回滚内核"}}</button>
                <button v-if="versions[e.kind].external&&!versions[e.kind].previousBuiltin" class="link" :disabled="coreBusy" @click="revertCore(e.kind,true)">恢复内置版</button>
              </div>
              <small v-if="!versions[e.kind].previous&&!versions[e.kind].external">首次升级后可回滚至内置版，不用重新下载。</small>
              <small v-if="versions[e.kind].available&&versions[e.kind].staged" class="good">已校验 · v{{versions[e.kind].latest}} · {{size(versions[e.kind].size)}}</small>
              <small v-else-if="versions[e.kind].partial&&!transfer">已保留 {{size(versions[e.kind].partial)}} · 支持断点续传</small>
              <details v-if="!versions[e.kind].staged&&versions[e.kind].available&&(versions[e.kind].previousVersion!==versions[e.kind].latest||versionError[e.kind])">
                <summary>从本地导入内核</summary>
                <small>请先联网检查版本，获取官方 SHA-256。仅接受匹配本机架构、与该版本完全一致的原始 {{e.kind==='mihomo'?'.gz':'.zip'}} 文件，不要解压。</small>
                <button class="outline" :disabled="coreBusy||!versions[e.kind].available||versions[e.kind].needsCheck" @click="kernelAction(e.kind,'importCore')"><FileUp/>选择官方压缩包</button>
              </details>
            </template>
            <button v-if="versions[e.kind].waiting" class="outline" :disabled="!!updating" @click="kernelAction(e.kind,'cancel')">取消等待</button>
          </div>
          <small>内核使用独立安装包，安装后会核对签名、文件摘要并尝试启动。失败时保留原版本。回滚不会删除节点或规则。</small>
          <div class="space"><h2><Clock3/>自动维护</h2></div>
          <div class="setting"><div>自动检查更新<small>打开应用或返回前台时，每 24 小时检查一次。</small></div>
            <button class="toggle" role="switch" :aria-checked="p.autoCheck" :class="{checked:p.autoCheck}" @click="p.autoCheck=!p.autoCheck"><i/></button>
          </div>
          <div class="setting"><div>自动更新代理内核<small>前台空闲时检查并预下载可用内核，可能使用移动数据。安装需系统确认，回滚的版本不自动重装。</small></div>
            <button class="toggle" role="switch" :aria-checked="p.autoCore" :class="{checked:p.autoCore}" @click="p.autoCore=!p.autoCore"><i/></button>
          </div>
          <div class="setting"><div>自动更新分流资源<small>前台空闲时每天检查，验证通过后热加载，失败保留旧规则。</small></div>
            <button class="toggle" role="switch" aria-label="自动更新规则" :aria-checked="p.autoRules" :class="{checked:p.autoRules}" @click="p.autoRules=!p.autoRules"><i/></button></div>
          <div class="setting"><div>自动更新订阅<small>前台空闲且代理断开时，每天按顺序更新，不打断连接。</small></div>
            <button class="toggle" role="switch" aria-label="自动更新订阅" :aria-checked="p.autoSubs" :class="{checked:p.autoSubs}" @click="p.autoSubs=!p.autoSubs"><i/></button></div>
          <small v-if="p.checkedAt">上次批量检查：{{fmtTime(p.checkedAt)}}</small>
        </div>
        <div v-if="settingTab===4" class="card options">
        <h2><Info/>系统图标与通知</h2>
        <small>Android {{androidVersion}} · {{abi}}</small>
        <p>系统 VPN 钥匙图标由 Android 管理，普通应用无法隐藏。部分手机可在系统设置搜索「状态栏图标」或「图标管理」，查找 VPN 选项；若没有该项则不支持。</p>
        <button class="outline" @click="api('statusSettings').catch(warn)">打开系统设置</button>
        <p>星枢代理的常驻通知是另一项。可在「代理运行状态」中选择静默或最小化（视系统支持）。不会隐藏系统 VPN 图标。</p>
        <button class="light" @click="api('notifySettings').catch(warn)">管理代理通知</button>
        <h2><Zap/>通知栏快捷开关</h2><p>下拉系统快捷设置，点击编辑，把「星枢代理」添加到常用磁贴。轻触磁贴即可连接或断开。</p>
        <div class="setting"><div>当前状态<small>{{running?"正在运行，可通过通知断开":"首次连接请确认系统 VPN 授权"}}</small></div>
        <button class="light" @click="connect(true)" :disabled="!!busy">{{running?"断开":"连接"}}</button></div>
        <p>若经常在后台断开，请允许本应用发送通知并检查系统的后台用电限制。</p>
        </div>
      </section>
    </main>
    <div v-else class="empty">
      <h3>{{ fatal ? "配置读取失败" : "正在加载星枢代理" }}</h3>
      <p>{{ fatal }}</p>
    </div>

    <AppPicker v-if="modal==='apps'||modal==='links'" :review="modal==='links'" :value="appText" :allow-names="allowedApps" :only="p.onlyApps" :locked="locked||!!testing" :saving="savingApps" :error="msg" @close="close" @apply="applyApps"/>
    <ShareDialog v-else-if="modal==='share'" :items="pickedRows" :mobile="true" :parse="parseNodes" :send="sendNodes" @done="doneSharing" @close="close"/>
    <div v-else-if="modal" class="overlay" @mousedown.self="close">
      <div class="dialog card">
        <div class="space">
          <h2>
            {{
              (
                {
                  import: "导入节点",
                  sub: edit ? "编辑订阅" : "导入节点",
                  rule: editIndex >= 0 ? "编辑分流规则" : "添加分流规则",
                  port: "修改本地端口",
                  node: "编辑节点",
                  speed: "下载测速",
                  actions:"节点操作",
                  hyError: "HY2 单节点诊断",
                  confirm: "确认操作",
                  license: licenseTitle,
                  compare: "双核对测",
                  log: "运行记录",
                } as Obj
              )[modal]
            }}
          </h2>
          <button class="icon" @click="close"><X /></button>
        </div>
        <template v-if="modal === 'import' || modal === 'sub'">
          <div class="seg wide" v-if="!edit">
            <button
              :disabled="!!busy"
              :class="{ sel: modal === 'import' }"
              @click="open('import')"
            >
              <ClipboardPaste />节点文本 / 文件</button
            ><button
              :disabled="!!busy"
              :class="{ sel: modal === 'sub' }"
              @click="open('sub')"
            >
              <Link2 />订阅链接
            </button>
          </div>
          <template v-if="modal === 'import'">
            <textarea
              v-model="raw"
              placeholder="在这里粘贴节点分享链接，或输入 IP:端口:用户名:密码，每行一个节点。"
              spellcheck="false"
              autocapitalize="off"
              autocorrect="off"
              autofocus
            ></textarea>
            <div v-if="pastedLinks" class="importSummary" role="status">{{ pastedLinks }}</div>
            <button class="light" :disabled="!!busy" @click="pasteNodes"><ClipboardPaste/>从剪贴板读取全部条目</button>
            <div class="space">
              <button class="outline" :disabled="!!busy" @click="readFile">
                <FileUp />选择文件</button
              ><label
                >无协议前缀时　<select v-model="plain">
                  <option value="socks5">SOCKS5</option>
                  <option value="http">HTTP</option>
                </select></label
              >
            </div>
            <p>
              支持 HTTP(S)、SOCKS5、SS、VMess、VLESS（REALITY /
              XHTTP）、Trojan、Hysteria2、TUIC 常见链接，以及 Clash YAML / JSON
              节点列表。
            </p>
          </template>
          <template v-else>
            <label
              >订阅名称（选填）<input
                v-model="label"
                placeholder="默认使用订阅域名"
                maxlength="80"
            /></label>
            <label
              >订阅地址<input
                type="password"
                v-model="url"
                placeholder="https://"
                autocomplete="off"
            /></label>
            <p>
              仅使用可信的 HTTPS
              订阅链接。订阅地址保存在本机，更新失败不会覆盖已有节点。
            </p>
          </template></template
        >
        <div class="actionList" v-if="modal==='actions' && menuNode">
          <b>{{menuNode.name}}</b><small>{{endpoint(menuNode.cfg)}} · {{sources.get(menuNode.source)||"本地导入"}}</small>
          <small>{{protocol(menuNode)}} · {{engineName(menuNode)}} · {{delayTip(menuNode)}}</small>
          <button class="light" :disabled="testing||!!busy" @click="close();editNode(menuNode)"><Pencil/>编辑节点</button>
          <button v-if="hasXray && eligible(menuNode)" class="outline" :disabled="testing||!!busy||!!updating" @click="close();compare(menuNode)"><Activity/>双核对测</button>
          <button class="outline bad" :disabled="testing||!!busy" @click="close();rmNode(menuNode)"><Trash2/>删除节点</button>
        </div>
        <template v-if="modal === 'rule'">
          <label
            >匹配方式<select v-model="rule.kind" @change="rule.value = ''">
              <option v-for="(v, k) in kinds" :value="k">{{ v }}</option>
            </select></label
          >
          <label
            >匹配内容<select
              v-if="rule.kind === 'NETWORK'"
              v-model="rule.value"
            >
              <option value="">选择网络类型</option>
              <option>TCP</option>
              <option>UDP</option></select
            ><input
              v-else
              v-model="rule.value"
              :placeholder="examples[rule.kind]"
              maxlength="250"
          /></label>
          <label
            >处理方式<select v-model="rule.target">
              <option v-for="(v, k) in actions" :value="k">{{ v }}</option>
              <optgroup label="指定节点">
                <option v-for="n in p.nodes" :value="n.id">{{ n.name }}</option>
              </optgroup>
            </select></label
          >
        </template>
        <template v-if="modal === 'node' && editingNode">
          <div class="space">
            <small
              >{{ protocol(editingNode) }} ·
              {{
                editingNode.source
                  ? "订阅节点，更新时保留自定义字段"
                  : "本地节点"
              }}</small
            ><button
              v-if="editingNode.origin"
              :disabled="running || !!busy"
              class="link"
              @click="fillNode(editingNode.origin)"
            >
              填回订阅原值
            </button>
          </div>
          <label
            >节点名称<input
              v-model="nodeDraft.name"
              maxlength="120"
              :disabled="!!busy"
          /></label>
          <div class="editPair">
            <label
              >服务器地址<input
                v-model.trim="nodeDraft.host"
                spellcheck="false"
                :disabled="locked"
                placeholder="域名 / IPv4 / IPv6" /></label
            ><label
              >端口<input
                type="number"
                v-model.number="nodeDraft.port"
                min="1"
                max="65535"
                :disabled="locked"
            /></label>
          </div>
          <template v-if="editingNode.cfg.type === 'hysteria2'">
            <div class="editPair">
              <label
                >TLS 域名（SNI）<input
                  v-model.trim="nodeDraft.sni"
                  :disabled="locked"
                  placeholder="按服务端证书填写" /></label
              ><label
                >域名解析<select :disabled="locked" v-model="nodeDraft.family">
                  <option value="">自动</option>
                  <option value="ipv6">仅 IPv6</option>
                  <option value="ipv6-prefer">优先 IPv6</option>
                  <option value="ipv4">仅 IPv4</option>
                  <option value="ipv4-prefer">优先 IPv4</option>
                  <option value="dual">双栈</option>
                </select></label
              >
            </div>
            <div class="editPair">
              <label
                >跳端口（非空时优先于单端口）<input
                  v-model.trim="nodeDraft.ports"
                  placeholder="可选：443,5000-5010"
                  :disabled="locked" /></label
              ><label
                >UDP MTU<input
                  type="number"
                  min="0"
                  max="9000"
                  v-model.number="nodeDraft.mtu"
                  :disabled="locked"
                  title="0 继承全局设置"
              /></label>
            </div>
            <div class="space"><b>证书 SHA-256 指纹</b>
              <button class="light" :disabled="locked" @click="readCert"><RefreshCw/>{{busy==="读取证书"?"获取中…":"获取指纹"}}</button>
            </div>
            <label>可选，多枚用逗号分隔<input
                v-model.trim="nodeDraft.pin"
                :disabled="locked"
                placeholder="仅填写从可信来源获得的指纹"
            /></label>
            <div class="certResult" v-if="observed">
              <b :class="observed.verified?'good':'bad'">{{observed.verified?"证书链验证通过":"证书链未通过验证，请先与提供方核对"}}</b>
              <code>{{observed.pin}}</code>
              <small>只读取 QUIC 证书，不发送节点登录密码。应用后会替换原指纹，保存后生效。</small>
              <button class="outline" :disabled="locked" @click="useCert">已核对，填入指纹</button>
            </div>
            <small v-else>留空时正常验证证书链与域名。自签证书请获取并核对指纹，勿直接信任未知证书。</small>
            <small
              >IPv6 地址可带或不带方括号。使用 IP 连接时，请核对 SNI。节点 MTU
              为 0 时沿用全局设置。</small
            >
          </template>
          <small>{{
            running
              ? "运行时可改名称。修改连接参数请先断开。"
              : "请只填写受信任的服务器。更改地址不会自动改变原有认证参数。"
          }}</small>
        </template>
        <template v-if="modal === 'speed'">
          <div class="notice">
            <Gauge />Cloudflare ·
            {{
              downloadRows.length === 1
                ? downloadRows[0].name
                : downloadRows.length + " 个节点逐条测速"
            }}
          </div>
          <div class="seg wide">
            <button
              v-for="mb in [8, 20, 50, 100, 200]"
              :class="{ sel: mbEdit === mb }"
              @click="mbEdit = mb"
            >
              {{ mb }} MB
            </button>
          </div>
          <label
            >每条节点下载量（1–500 MB）<input
              type="number"
              min="1"
              max="500"
              step="1"
              v-model.number="mbEdit"
              @keydown.enter="startSpeed"
          /></label>
          <p>
            预计下载测试数据
            {{
              Number.isInteger(mbEdit) && mbEdit > 0 && mbEdit <= 500
                ? (downloadRows.length * mbEdit).toLocaleString() + " MB"
                : "—"
            }}，另有少量协议开销。通过节点单连接分段下载，按实际字节和传输用时计算。可中途停止。
          </p>
        </template>
        <template v-if="modal === 'hyError' && hyProblem">
          <div class="notice bad">
            <AlertCircle />{{ hyProblem.name }} ·
            {{ hyProblem.failure || "检测失败" }}
          </div>
          <p>
            {{ isV6(hyProblem.cfg) ? "IPv6 服务器" : "服务器" }} ·
            {{ endpoint(hyProblem.cfg) }} · UDP
          </p>
          <p v-if="hyProblem.failure?.includes('证书') || !hyProblem.cfg.sni">
            检查 TLS 域名是否与服务端证书一致；自签证书可填入可信的 SHA-256
            指纹。不会自动跳过验证。
          </p>
          <p>
            两个延迟目标均未通过。请核对本机的 IPv6 通路、服务端 UDP
            端口、跳端口和混淆参数。旧链接如包含用户名及密码或证书指纹，请更新订阅或重新导入。
          </p>
          <button class="light" @click="editNode(hyProblem)">
            <Pencil />检查节点参数
          </button>
        </template>
        <label v-if="modal === 'port'"
          >端口号<input
            v-model.number="port"
            type="number"
            min="1024"
            max="65535"
        /></label>
        <p v-if="modal === 'confirm'">{{ ask }}</p>
        <pre v-if="modal === 'license'">{{ license }}</pre>
        <template v-if="modal === 'compare' && compared">
          <h3 class="cut">{{ compared.name }}</h3>
          <p>
            {{ protocol(compared) }} · {{ transportName(compared) }} ·
            {{ isV6(compared.cfg) ? "IPv6" : "域名或 IPv4" }} ·
            {{ compared.cfg["xhttp-opts"]?.mode || "默认模式" }}
          </p>
          <div class="duelResult" v-for="e of engines">
            <b>{{ e.name }} v{{ versions[e.kind].current }}</b>
            <span :class="results[e.kind]?.endsWith(' ms') ? 'good' : ''">{{
              results[e.kind]
            }}</span>
          </div>
          <p>
            {{ delayLabel }} · 通过两种出站内核分别访问
            www.gstatic.com，不改动当前线路。要切换内核，请先断开连接，再到「设置
            → 内核管理」选择。
          </p>
        </template>
        <pre v-if="modal === 'log'">{{ logs.join("\n") }}</pre>
        <div v-if="msg" class="notice bad"><AlertCircle />{{ msg }}</div>
        <footer
          v-if="!['license', 'log', 'compare', 'hyError','actions'].includes(modal)"
        >
          <button class="outline" :disabled="!!busy" @click="close">取消</button
          ><button
            class="primary"
            :disabled="!!busy"
            @click="
              modal === 'confirm'
                ? (close(), decision?.())
                : modal === 'node'
                  ? saveNode()
                  : modal === 'speed'
                    ? startSpeed()
                    : modal === 'rule'
                      ? addRule()
                      : modal === 'port'
                        ? setPort()
                        : importNow()
            "
          >
            <LoaderCircle class="spin" v-if="busy" />{{
              busy ||
              (modal === "speed"
                ? "开始测速"
                : modal === "import"
                  ? "确认导入"
                  : modal === "sub"
                    ? "保存并更新"
                    : modal === "confirm"
                      ? confirmLabel
                      : "保存")
            }}
          </button>
        </footer>
      </div>
    </div>
    <div v-if="toast" class="toast" @click="toast = ''">
      <AlertCircle v-if="fail" class="bad" /><CheckCircle2
        v-else
        class="good"
      />{{ toast }}
    </div>
  </div>
</template>
