<script setup lang="ts">
import RouteResources from "../shared/RouteResources.vue";
import routeCatalog from "../shared/routeSets.json";
import { ref, reactive, computed, onMounted, nextTick, watch, shallowRef, toRaw } from "vue";
import { Channel, invoke } from "@tauri-apps/api/core";
import Hy2Pin from "./Hy2Pin.vue";
import ExportDialog from "./ExportDialog.vue";
import { exportData } from "./export";
import { canonical } from "../shared/share";
import "../shared/share.css";
import { Share2 } from "lucide-vue-next";
import LineCheck from "./LineCheck.vue";
import aiSites from "./aiSites.json";
import { place, country } from "./location";
import Flag from "./Flag.vue";
import flagsLicense from "../node_modules/flag-icons/LICENSE?raw";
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
  linkPreview,
  protocolCounts,
  restoredName,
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
import Orbit from "./Orbit.vue";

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
  "PROCESS-NAME": "程序名称",
  "IP-CIDR": "IP 网段",
};
const examples: Obj = {
  "DOMAIN-SUFFIX": "example.com",
  "DOMAIN-KEYWORD": "example",
  "DST-PORT": "443",
  NETWORK: "TCP 或 UDP",
  DOMAIN: "www.example.com",
  "PROCESS-NAME": "chrome.exe",
  "IP-CIDR": "192.0.2.0/24",
};
const actions: Obj = {
  DIRECT: "直接连接",
  NEXUS: "跟随主线路",
  REJECT: "阻止连接",
};
const defaultKeys = [
  "Ctrl+Alt+F6",
  "Ctrl+Alt+F7",
  "Ctrl+Alt+F8",
  "Ctrl+Alt+F9",
];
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
  autoRules: false,
  rulesAt: 0,
  cnLookup: "local",
  tcpRace: false,
  aiTarget: "NEXUS",
  aiBackup: "",
  aiHealth: "chatgpt.com",
  globalAI: false,
  hotkeys: [...defaultKeys],
  keepAlive: true,
  extraLookup: true,
  realDelay: false,
  latencyVersion: 3,
  autoSubscriptions:false,autoCheck:false,checkedAt:0,updateFeed:"",
  downloadMB: 8,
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
  file = ref<HTMLInputElement>(),
  filter = ref(""),
  routeScope = ref(""),
  ask = ref(""),
  decision = shallowRef<() => void>();
const pastedLinks = computed(() => linkPreview(raw.value));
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
// A suffix also matches itself. An earlier, broader suffix can make a
// later exception unreachable. Keep user order and only explain the conflict.
const shadowedRules = computed(() => {
  const suffixes = new Map<string, number>();
  const covered = new Map<number, number>();
  p.rules.forEach((r, index) => {
    if (r.enabled === false || !["DOMAIN", "DOMAIN-SUFFIX"].includes(r.kind)) return;
    const host = r.value.toLowerCase().replace(/\.$/, "");
    let first = index;
    for (let part = host; part; ) {
      first = Math.min(first, suffixes.get(part) ?? index);
      const dot = part.indexOf(".");
      if (dot < 0) break;
      part = part.slice(dot + 1);
    }
    if (first < index) covered.set(index, first + 1);
    else if (r.kind === "DOMAIN-SUFFIX") suffixes.set(host, index);
  });
  return covered;
});
const shownRules = computed(() =>
  p.rules
    .map((r, i) => ({ r, i }))
    .filter(({ r }) =>
      [r.value, r.kind, kinds[r.kind], r.target, nameOf(r.target)]
        .join(" ")
        .toLowerCase()
        .includes(ruleSearch.value.toLowerCase().trim()),
    ),
);
function blocked(n: NodeInfo) {
  return (
    issue(n.cfg) ||
    (!p.ipv6 && (isV6(n.cfg) || n.cfg["ip-version"] === "ipv6")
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
        (isV6(c) ? "IPv6" : c["ip-version"] || "自动") +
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
const engines = [
  { kind: "mihomo", name: "Mihomo", repo: "MetaCubeX/mihomo" },
  { kind: "xray", name: "Xray-core", repo: "XTLS/Xray-core" },
];
const versions = reactive<Obj>({ mihomo: {}, xray: {}, app:{} });
const versionText = reactive<Obj>({}),
  versionError = reactive<Obj>({});
const updating = ref(""),
  licenseTitle = ref("");
const compared = ref<NodeInfo>(),
  results = reactive<Obj>({});
function engineName(n: NodeInfo) {
  return engineFor(n, p.engine) === "xray" ? "Xray" : "Mihomo";
}
function clearResults(n: NodeInfo, clearReport = true) {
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
  if (clearReport) delete reports[n.id];
}
function selectEngine(mode: string) {
  if (mode === p.engine || !canEdit()) return;
  for (const n of p.nodes)
    if (engineFor(n, p.engine) !== engineFor(n, mode)) clearResults(n);
  p.engine = mode;
  save();
}
function withProgress(op:string,data:unknown,set:(msg:string)=>void) {
  const progress=new Channel<Obj>();
  let finished=false;
  progress.onmessage=v=>{
    if(finished)return;
    set(v.step+(v.total?" · "+Math.floor(100*v.bytes/v.total)+"% · "+size(v.bytes)+" / "+size(v.total):v.bytes?" · "+size(v.bytes):""))
  };
  return invoke<Obj>("update_task",{op,data,progress}).finally(()=>finished=true);
}
async function kernelAction(kind: string, action: string) {
  if (updating.value) return;
  if (action !== "info" && packing.value) {
    notice("请等待规则更新完成", true);
    return;
  }
  updating.value = kind;
  versionText[kind] = (
    {
      info: "读取版本…",
      check: "正在检查 GitHub…",
      update: "检查并下载稳定版，完成后自动校验…",
      reset: "恢复内置版本…",
    } as Obj
  )[action];
  versionError[kind] = false;
  try {
    const result = action==="info"?await api("kernel",{kind,action}):
      await withProgress("kernel",{kind,action,feed:kind==="app"?p.updateFeed:undefined},s=>versionText[kind]=s);
    versions[kind] = result;
    const text = result.path?"已下载并验证，请退出托盘后运行安装包":result.invalid
      ? "内核文件异常，已回退到内置版本"
      : action === "info"
        ? ""
        : action === "rollback" ? "已切回 v"+result.current : action === "reset"
          ? "已恢复内置版"
          : result.installed
            ? "已安装 v" + result.current
            : result.available
              ? "可更新至 v" + result.latest
              : "已是最新稳定版";
    versionText[kind] = text;
    versionError[kind] = result.invalid;
    if (action !== "info") log(kind + " · " + text);
  } catch (e) {
    versionError[kind] = true;
    versionText[kind] = String(e);
  } finally {
    updating.value = "";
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
          delete n.alternate;
          n.latency = latencyDetails(res);
          n.ping = res.ms;
          n.failure = res.reason;
          n.testedWith = kind;
          n.time = Date.now();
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
  const safe=s.replace(/[a-z][a-z0-9+.-]*:\/\/[^\s]+/gi,"[链接已隐藏]").slice(0,500);
  logs.value.unshift(new Date().toLocaleTimeString() + "   " + safe);
  logs.value.length = Math.min(80, logs.value.length);
};
let timeout = 0,
  revision = 0,
  polling = false,
  pollPending = false,
  lastTime = 0,
  switchCheck = 0,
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
let pendingSave: Promise<void> | undefined;
function save(strict = false, patch?: Partial<Prefs>, restartPin = false) {
  if (!ready.value) return;
  // Merge bursts of non-critical writes. Take the snapshot at the head of
  // the queue so a delayed write cannot undo an import that just committed.
  if (!strict && pendingSave) return pendingSave;
  const write = queued.then(async () => {
    if (!strict) pendingSave = undefined;
    const snapshot={...toRaw(p),...patch};
    // key is a canonical copy of the entire node, including credentials.
    // Recompute for incoming links only, never persist it twice.
    const profile = {...snapshot,nodes:toRaw(snapshot.nodes).map(({key,...n})=>n)};
    if (restartPin) await api("savePin", {profile,plan:config(snapshot.nodes)});
    else await api("save", profile);
    if (patch) Object.assign(p, patch);
  });
  queued = write.catch((e) => {
    if (strict !== true) notice("保存失败：" + String(e), true);
  });
  if (!strict) pendingSave = queued;
  return strict === true ? write : queued;
}
function open(m: string) {
  modal.value = m;
  msg.value = "";
}
function close() {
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
  if ((i === 4 || i === 0) && running.value) {if(i===0)lastTime=0;void poll();}
  if (i === 4 || i === 6) void readProxyHints();
  filter.value = "";
  routeScope.value = "";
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
    keepAlive: p.keepAlive,
    interval: p.interval,
    tolerance: p.tolerance,
    chinaRules: p.chinaRules,
    worldList: p.worldList,
    compactWorld: p.compactWorld,
    serviceIPs: p.serviceIPs,
    cnLookup: p.cnLookup,
    tcpRace: p.tcpRace,
    aiTarget: p.aiTarget,
    aiBackup: p.aiBackup,
    aiHealth: p.aiHealth,
    globalAI: p.globalAI,
    unmatched: p.unmatched,
    bandwidth,
    realDelay,
    nodes: nodes.map((n) => ({
      ...n.cfg,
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
const byId = computed(() => new Map(p.nodes.map(n => [n.id, n])));
const selected = computed(() => byId.value.get(p.selected));
const active = computed(
  () => byId.value.get(stats.value.now) || selected.value,
);
const locked = computed(() => running.value || !!busy.value);
const names = computed(() => new Map(p.nodes.map((n) => [n.id, n.name])));
const sources = computed(() => new Map(p.subs.map((n) => [n.id, n.name])));
const sourceCounts = computed(() => {
  const counts = new Map<string, number>();
  for (const n of p.nodes) {
    if (n.source) counts.set(n.source, (counts.get(n.source) || 0) + 1);
  }
  return counts;
});
const nameOf = (key: string) =>
  actions[key] || names.value.get(key) || "节点已移除";
const available = computed(
  () => p.nodes.filter((n) => !blocked(n) && n.ping).length,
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
const starCount = computed(() => p.nodes.reduce((count,n) => count + Number(n.star), 0));
const list = computed(() => {
  const needle = query.value.trim().toLowerCase();
  const rows = p.nodes.filter(
    (n) =>
      (!fav.value || n.star) &&
      (!proto.value || n.cfg.type === proto.value) &&
      (!source.value || source.value === (n.source || "local")) &&
      (!needle || [n.name, n.cfg.server, protocol(n), typeName(n.cfg.type), transportName(n)]
        .join(" ")
        .toLowerCase()
        .includes(needle)),
  );
  if (sort.value)
    rows.sort((a, b) => (a.ping || Infinity) - (b.ping || Infinity));
  return rows;
});
const nodePage=ref(1),perPage=60;
const pageCount=computed(()=>Math.max(1,Math.ceil(list.value.length/perPage)));
const pageNodes=computed(()=>list.value.slice((nodePage.value-1)*perPage,nodePage.value*perPage));
watch([query,source,proto,fav,sort,()=>p.nodes],()=>nodePage.value=1);
watch(pageCount,last=>{nodePage.value=Math.min(nodePage.value,last)});
function turnPage(delta:number){
  nodePage.value=Math.max(1,Math.min(pageCount.value,nodePage.value+delta));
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
function contextExport(n:NodeInfo){
  if(busy.value||testing.value||modal.value)return
  if(!picked.has(n.id)){picked.clear();picked.add(n.id)}
  picking.value=true
  open("share")
}
function copySelection(e:KeyboardEvent){
  if(page.value!==1||!picking.value||!pickedRows.value.length||modal.value||!e.ctrlKey||e.altKey||e.shiftKey||e.key.toLowerCase()!=="c")return
  if(e.target instanceof HTMLElement&&e.target.closest("input:not([type=checkbox]),textarea,select,[contenteditable]"))return
  if(window.getSelection()?.toString())return
  e.preventDefault()
  if(e.repeat)return
  try{
    const text=exportData("links",pickedRows.value,p.port,p.ipv6,p.hyMtu)
    const count=pickedRows.value.length
    void sendNodes("copyNodes",text).then(()=>notice("已复制 "+count+" 条分享链接")).catch(warn)
  }catch(e){warn(e)}
}
function endPicking(){picking.value=false;picked.clear()}
function doneSharing(message:string){
  close();endPicking();notice(message)
}
async function sendNodes(op:string,text:string){
  if(op==="copyNodes"){
    try{await navigator.clipboard.writeText(text);return true}
    catch{throw Error("无法写入剪贴板，请改用保存 TXT")}
  }
  return api(op,text)
}
async function liveRoutes() {
  change(4);
  await nextTick();
  document.getElementById("liveRoutes")?.scrollIntoView({ block: "start" });
}
const providerLabels = new Map(routeCatalog.sets.map(s => [s.id, s.title]));
const overseasSets = new Set(routeCatalog.sets.filter(s => !["CN-IP","CN-Domain","AI-CN","AI-World","LAN-Domain"].includes(s.id)).map(s=>s.id));
const matchLabel = (r: Obj) => {
  if (r.rule === "Match") return "默认兜底";
  if (r.rule === "SubRules") return r.match?.startsWith("(OR,((NETWORK,udp)") ? "直连模式" : "全局模式";
  return r.rule === "RuleSet" ? providerLabels.get(r.match) || r.rule : r.rule;
};
const connections = computed(() => {
  const term = filter.value.trim().toLowerCase();
  return (stats.value.rows || []).filter((r: Obj) => {
    if (routeScope.value === "direct" && r.via !== "DIRECT") return false;
    if (routeScope.value === "proxy" && !names.value.has(r.via)) return false;
    if (routeScope.value === "default" && r.rule !== "Match") return false;
    if (routeScope.value === "global" && matchLabel(r) !== "全局模式") return false;
    if (routeScope.value === "world" && !(r.rule === "RuleSet" && overseasSets.has(r.match))) return false;
    if (routeScope.value === "china" && !(r.rule === "RuleSet" && ["CN-Domain","CN-IP"].includes(r.match))) return false;
    return !term || [r.process, r.host, r.ip, r.port, r.network, r.rule, r.match,
      matchLabel(r), r.via, nameOf(r.via), r.via === "DIRECT" ? "直连" : ""]
      .join(" ").toLowerCase().includes(term);
  });
});
const ping = (n: NodeInfo) =>
  blocked(n)
    ? isV6(n.cfg) && !p.ipv6
      ? "IPv6 关闭"
      : "检查配置"
    : n.ping === undefined
      ? "未检测"
      : n.ping
        ? n.ping + " ms"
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
    : p.mode === "direct" ? "本地代理保持运行，所有接入流量直连" : "除本机与局域网外，接入流量均走代理",
);
function resetFilter() {
  fav.value = false;
  source.value = "";
  proto.value = "";
  query.value = "";
}
function pickList() {
  resetFilter();
  change(1);
}
async function commitList(nodes: NodeInfo[], subs: Sub[]) {
  const current = nodes.find(n => n.id === p.selected);
  const next = current && !blocked(current) ? current :
    nodes.find(n => !blocked(n)) || current || nodes[0];
  try {
    await save(true, {nodes, subs, selected: next?.id || ""});
  } catch {
    throw Error("保存失败，原列表未变更。请检查磁盘空间和写入权限后重试。");
  }
  endPicking();
  resetFilter();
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
    () => task("删除节点", async () => {
      await commitList(p.nodes.filter(i => i.id !== n.id), p.subs);
      delete reports[n.id];
    }),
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
  confirm("删除「" + sub.name + "」和它提供的全部节点？", () => task("删除订阅", async () => {
    const old = p.nodes;
    await commitList(old.filter(n => n.source !== sub.id), p.subs.filter(s => s.id !== sub.id));
    for (const item of old)
      if (item.source === sub.id) delete reports[item.id];
  }));
}
async function readFile() {
  const f = file.value?.files?.[0];
  if (!f) return;
  file.value!.value = "";
  if (f.size > 8 * 1024 * 1024) {
    msg.value = "文件大小不能超过 8 MB";
    return;
  }
  await task("读取文件",async()=>{
    raw.value = "";
    try{raw.value = await f.text()}catch{throw Error("无法读取文件，请检查文件权限")}
  });
}
function importNow(sub?: Sub,automatic=false) {
  const remote = modal.value === "sub" || !!sub;
  return task(remote ? "更新订阅" : "检查节点", async () => {
    let body = raw.value,
      usage = "",
      addr = sub?.url || url.value.trim(),
      sid = remote ? sub?.id || edit.value || id() : "";
    if (remote) {
      if (!addr.startsWith("https://")) throw Error("请输入 HTTPS 订阅链接");
      if (p.subs.some((x) => x.id !== sid && x.url === addr))
        throw Error("此订阅已经存在");
      const result = await api("fetch", addr);
      body = result.body;
      usage = typeof result.usage === "string" ? result.usage : "";
    }
    let parsed;
    try {
      parsed = parseNodes(body, sid, remote ? "socks5" : plain.value);
    } catch {
      throw Error("无法读取，请检查节点文本或配置文件格式");
    }
    let { nodes, bad, dupes, unsafe, skipped } = parsed;
    const before = remote ? p.nodes.filter((n) => n.source === sid) : [],
      other = remote ? p.nodes.filter((n) => n.source !== sid) : p.nodes;
    const seen = new Map(
      (remote ? before : other).map((n) => [
        nodeKey(remote ? originOf(n).cfg : n.cfg),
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
          // Older HY2 imports stored the first hopping port as the base port.
          n.cfg.type === "hysteria2" && n.cfg.ports ? n.cfg.ports : n.cfg.port,
          // A subscription may rotate credentials without changing the endpoint.
        ]);
      const byEndpoint = new Map<string, NodeInfo | null>();
      const uniqueNew=new Map<string,number>();
      for (const n of nodes) if(!seen.has(n.key)){
        const k=signature(n);uniqueNew.set(k,(uniqueNew.get(k)||0)+1)
      }
      const incoming = new Set(nodes.map((n) => n.key));
      for (const old of before) {
        if (incoming.has(nodeKey(originOf(old).cfg))) continue;
        const k = signature({ ...old, ...originOf(old) });
        byEndpoint.set(k, byEndpoint.has(k) ? null : old);
      }
      nodes = nodes.map((n) => {
        const original = seen.get(n.key);
        if (original) return { ...original, ...keepCustom(original, n) };
        const key = signature(n),
          old = byEndpoint.get(key);
        if (!old || uniqueNew.get(key)!==1) return n;
        byEndpoint.delete(key);
        return keepCustom(old, n);
      });
    } else {
      const count = nodes.length;
      nodes = nodes.filter((n) => !seen.has(n.key));
      dupes += count - nodes.length;
    }
    if (!nodes.length)
      throw Error(
        skipped || (dupes
          ? "节点已存在，无需重复导入"
          : "未识别到可用节点，请检查格式或订阅内容"),
      );
    // The canonical dedup key contains a second copy of all credentials.
    // Matching is complete; do not retain this string for the UI session.
    for (const n of nodes) n.key = "";
    const merged = other.concat(nodes);
    const ids = new Set(merged.map(n => n.id));
    if (remote && bad && before.some(n => !ids.has(n.id)))
      throw Error("订阅存在解析失败的项目，为避免误删节点，已保留原列表 · " + skipped);
    if (p.aiBackup && !ids.has(p.aiBackup))
      throw Error("更新会移除 AI 备用节点，请先取消绑定");
    if (merged.length > 3000) throw Error("节点总数不能超过 3000 个");
    if (
      (p.aiTarget &&
        p.aiTarget !== "NEXUS" &&
        !ids.has(p.aiTarget)) ||
      p.rules.some((r) => !actions[r.target] && !ids.has(r.target))
    )
      throw Error("更新会移除分流规则绑定的节点，请先调整规则");
    const checkable = nodes.filter((n) => !issue(n.cfg));
    if (remote && before.length && checkable.length < nodes.length) {
      const usable = new Set(checkable.map(n => n.id));
      if (before.some(n => !issue(n.cfg) && !usable.has(n.id))) {
        const invalid = nodes.find(n => issue(n.cfg))!;
        throw Error("订阅参数异常，已保留原列表 · " + typeName(invalid.cfg.type) + "：" + issue(invalid.cfg));
      }
    }
    if (checkable.length) {
      try { await api("probe", config(checkable, checkable[0].id, false, true)); }
      finally { await api("end").catch(() => {}); }
    }
    const subs = [...p.subs];
    if (remote) {
      const entry = {
        name: sub?.name || label.value.trim() || new URL(addr).hostname,
        url: addr,
        id: sid,
        time: Date.now(),
        usage,
      };
      const idx = subs.findIndex((s) => s.id === sid);
      if (idx >= 0) subs.splice(idx, 1, entry);
      else subs.push(entry);
    }
    await commitList(merged, subs);
    if (remote) for (const item of before) delete reports[item.id];
    open("");
    url.value = "";
    raw.value = "";
    label.value = "";
    edit.value = "";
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
    if (!automatic && (!remote || page.value !== 2)) change(1);
  });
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
const presets = [
  ["china", "绕过大陆", "国内直连，未收录域名查 IP，其他走代理"],
  ["world", "境外名单", "收录的境外域名走代理，其余默认直连"],
  ["list", "仅指定代理", "仅按手动和 AI 规则代理，其他直连"],
  ["custom", "自定义优先", "不查地区库，未匹配流量走主线路"],
  ["all", "全局代理", "本机和局域网直连，其余走代理"],
  ["direct", "全部直连", "保留本地端口，接入流量全部直连"],
];
const worldOnly = computed(() => p.chinaRules && p.worldList && p.unmatched === "DIRECT");
const rulePreset = computed(() => worldOnly.value ? "world"
  : p.unmatched === "DIRECT" ? "list" : p.chinaRules ? "china" : "custom");
const routingPreset = computed(() => p.mode === "rule" ? rulePreset.value : p.mode);
const presetLabel = computed(() => presets.find(([key]) => key === routingPreset.value)?.[1] || "规则");
let routeRevision = 0;
async function switchMode(next: string, world?: boolean) {
  if (busy.value || !["rule", "all", "direct"].includes(next)) return;
  if (next === p.mode && (world === undefined || world === worldOnly.value)) return;
  const apply = () => {
    p.mode = next;
    if (world !== undefined) {
      p.worldList = world;
      p.unmatched = world ? "DIRECT" : "NEXUS";
    }
  };
  if (!running.value) return apply();
  await task("切换路由", async () => {
    await api("routeMode", world === undefined ? next : { mode: next, worldList: world });
    const wasDirect = p.mode === "direct";
    routeRevision++;
    apply();
    diagnostics.value = [];
    if (wasDirect && next !== "direct") void check();
    notice("已切换到「" + presetLabel.value + "」· 仅新连接生效");
  });
}
function presetAllowed(key: string) {
  return !busy.value && (!running.value || key === "all" || key === "direct" ||
    key === rulePreset.value || (["china", "world"].includes(key) &&
      ["china", "world"].includes(rulePreset.value)));
}
function usePreset(key: string) {
  if (!presetAllowed(key)) return;
  if (key === "all" || key === "direct") return void switchMode(key);
  const geo = key === "china" || key === "world";
  if (running.value) return void switchMode("rule", geo ? key === "world" : undefined);
  p.mode = "rule";
  p.chinaRules = geo;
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
const routeSamples = shallowRef<Obj[]>([]);
const checkingRoutes = ref(false);
let sampleEpoch = 0;
watch([running, routingPreset, () => p.selected, () => stats.value.now,
  () => stats.value.generation, () => stats.value.rulesRevision], () => {
  sampleEpoch++;
  routeSamples.value = [];
});
async function checkRoutes() {
  if (!running.value || checkingRoutes.value) return;
  const epoch = sampleEpoch, route = routeRevision;
  checkingRoutes.value = true;
  routeSamples.value = [];
  try {
    const rows = await api("checkRoutes");
    if (epoch === sampleEpoch && route === routeRevision) routeSamples.value = rows;
    else if (running.value) notice("线路或规则有变动，请重新实测");
  } catch (e) {
    if (epoch === sampleEpoch) warn(e);
  } finally {
    checkingRoutes.value = false;
  }
}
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
    await api("probe", config(rows, rows[0].id, true));
    for (const n of rows) {
      if (cancel.value) break;
      flagging.value = n.id;
      try {
        const v = await api("flag", { id: n.id });
        if (cancel.value) break;
        if (cacheRegion(n, v.code, Date.now())) {
          count++;
          if (reports[n.id] && reports[n.id].code !== n.regionCode)
            delete reports[n.id];
        } else failedFlags.add(n.id);
      } catch {
        if (cancel.value) break;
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
    if (!cancel.value) warn(e);
  } finally {
    await finishProbe();
    flagging.value = "";
    tracing.value = false;
    testing.value = false;
  }
}
async function measure(items: NodeInfo[], bandwidth = false) {
  if (testing.value) {
    stopMeasure();
    return;
  }
  if (!items.length || busy.value) return;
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
        { length: bandwidth ? 1 : Math.min(rows.length, 6) },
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
                n.alternate = !!res.alternate;
                n.latency = latencyDetails(res);
                n.ping = res.ms;
                n.failure = res.reason;
              } catch (e) {
                if (cancel.value) break;
                delete n.alternate;
                delete n.latency;
                n.ping = 0;
                n.failure = String(e) || "检测失败";
              } finally {
                delayIds.delete(n.id);
              }
              n.testedWith = engineFor(n, p.engine);
              n.time = Date.now();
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
      if (!bandwidth && n.cfg.type === "hysteria2" && !n.ping) {
        hyProblem.value = n;
        open("hyError");
      } else
        notice(
          n.name +
            " · " +
            (bandwidth
              ? n.speedError || speedText(n)
              : ping(n) + (n.alternate ? " · 备用目标 Cloudflare" : "")),
          bandwidth ? !n.speed : !n.ping,
        );
    } else
      notice(
        (cancel.value ? "检测已停止" : bandwidth ? "测速完成" : "检测完成") +
          " · " +
          progress.value +
          " 个节点" +
          (skipped ? " · 跳过 " + skipped + " 个不可用节点" : ""),
      );
  } catch (e) {
    if (!cancel.value) warn(e);
  } finally {
    await finishProbe();
    delayIds.clear();
    currentTest.value = "";
    downloading.value = false;
    testing.value = false;
  }
}
function resetStats() {
  clearTimeout(switchCheck);
  checking.value = false;
  probeError.value = "";
  diagnostics.value = [];
  stats.value = {};
  rates.value = [0, 0];
  verified.value = undefined;
  history.value = Array.from({ length: 61 }, () => [0, 0]);
  lastTime = 0;
  elapsed.value = "00:00:00";
}
async function check() {
  if (!running.value || checking.value || p.mode === "direct") return;
  const epoch = revision;
  const measuredAt = selected.value?.time;
  clearTimeout(switchCheck);
  checking.value = true;
  verified.value = undefined;
  probeError.value = "";
  try {
    const res = await api("check"),
      v = res.ms;
    if (epoch === revision) {
      verified.value = v;
      probeError.value = res.reason || "";

      if (
        !p.realDelay &&
        (v || !selected.value?.ping) &&
        p.policy === "select" &&
        selected.value &&
        selected.value.time === measuredAt &&
        !delayIds.has(selected.value.id) &&
        busy.value !== "双核对测"
      ) {
        delete selected.value.latency;
        selected.value.ping = v;
        selected.value.testedWith = engineFor(selected.value, p.engine);
        selected.value.failure = res.reason;
        delete selected.value.alternate;
        selected.value.time = Date.now();
        save();
      }
      log(
        v
          ? "主线路检测 " + v + " ms"
          : "主线路" + res.reason + "，建议检查节点",
      );
    }
  } catch (e) {
    if (epoch === revision) {
      verified.value = 0;
      probeError.value = "验证未完成";
      warn(e);
    }
  } finally {
    if (epoch === revision) checking.value = false;
  }
}
const statusKind = () => page.value === 4 ? true : page.value === 0 ? false : "idle";
async function poll(periodic = false) {
  if (polling) {
    // Coalesce explicit requests (page changes, tray disconnect, hot reload).
    // Periodic ticks alone must never build a backlog.
    if (!periodic) pollPending = true;
    return;
  }
  if (
    busy.value === "连接中" ||
    busy.value === "断开中" ||
    !ready.value
  )
    return;
  polling = true;
  const epoch = revision, routeEpoch = routeRevision, kind = statusKind();
  try {
    const s = await api("status", kind);
    if (epoch !== revision || (s.mode && routeEpoch !== routeRevision)) return;
    // Never apply an idle snapshot to the traffic chart or connection list.
    if (s.running && kind !== statusKind()) {
      pollPending = true;
      if (s.error) notice(s.error, true);
      return;
    }
    if (s.error) notice(s.error, true);
    if (s.running && s.mode && !busy.value) {
      p.mode = s.mode;
      if (typeof s.worldList === "boolean") p.worldList = s.worldList;
      if (typeof s.chinaRules === "boolean") p.chinaRules = s.chinaRules;
      if (s.unmatched) p.unmatched = s.unmatched;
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
    if (stats.value.generation && stats.value.generation !== s.generation) {
      revision++;
      resetStats();
      since.value = Date.now();
      autoId = "";
      checking.value = false;
      void check();
    }
    const t = Date.now(),
      dt = (t - lastTime) / 1000;
    if (kind === false && (!lastTime || dt >= 5 || stats.value.down == null)) {
      rates.value = s.rates || [0, 0];
      if (dt >= 5) history.value = Array.from({ length: 61 }, () => [0, 0]);
    } else if (kind === false && dt > 0) {
      rates.value = s.rates || ["down", "up"].map((k) =>
        Math.max(0, (s[k] - stats.value[k]) / dt),
      );
      history.value.shift();
      history.value.push(rates.value);
    }
    if (s.aiNow && stats.value.aiNow && s.aiNow !== stats.value.aiNow) {
      diagnostics.value = [];
      log("AI 线路已切换：" + nameOf(s.aiNow));
    }
    if (stats.value.now && stats.value.now !== s.now) {
      revision++;
      checking.value=false;
      diagnostics.value = [];
      verified.value = undefined;
      probeError.value = "";
      log("主线路已切换：" + nameOf(s.now));
      const current = revision;
      clearTimeout(switchCheck);
      // Debounce rapid changes in automatic policy groups.
      switchCheck = window.setTimeout(() => {
        if (current === revision && running.value && !inTray && !document.hidden && !checking.value)
          void check();
      }, 1200);
    }
    lastTime = t;
    if (kind !== true && p.aiBackup && s.generation === stats.value.generation)
      s.aiNow = stats.value.aiNow;
    stats.value = s;
    running.value = true;
    const sec = Math.max(0,Math.floor((t - since.value) / 1000));
    elapsed.value = [
      Math.floor(sec / 3600),
      Math.floor((sec % 3600) / 60),
      sec % 60,
    ]
      .map((x) => String(x).padStart(2, "0"))
      .join(":");
  } catch {
    if (running.value && epoch === revision && routeEpoch === routeRevision) {
      stats.value = { ...stats.value, offline: true };
      lastTime = Date.now();
    }
  } finally {
    polling = false;
    if (pollPending) {
      pollPending = false;
      void poll();
    }
  }
}
async function connect(hot = false) {
  const on = running.value;
  if (!on && !selected.value) {
    if (p.nodes.length) {
      pickList();
      notice("当前节点不存在，请重新选择节点", true);
    } else startImport();
    return;
  }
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
    await api("start", config());
    resetStats();
    since.value = Date.now();
    running.value = true;
    notice(
      p.system
        ? "已开启系统代理 · 关闭窗口后驻留托盘"
        : "本地端口已启动 · 关闭窗口后驻留托盘",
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
  if (k === "DOMAIN" || k === "DOMAIN-SUFFIX") {
    try {
      if (/^https?:\/\//i.test(v)) {
        const url = new URL(v);
        if (url.username || url.password) throw Error();
        v = url.hostname;
      }
      if (k === "DOMAIN-SUFFIX") v = v.replace(/^[*+]?\./, "");
      v = serverHost(v).replace(/\.$/, "");
      if (v.includes(":") || /^\d+(\.\d+){3}$/.test(v)) {
        msg.value = "请改用「IP 网段」，单个 IPv4 加 /32，IPv6 加 /128";
        return;
      }
    } catch {
      msg.value = "请输入有效域名或不含账号密码的网页地址";
      return;
    }
  }
  if (k === "DST-PORT" && /^\d+$/.test(v)) v = String(Number(v));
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
const hintPorts = ref<number[]>([]);
const customEnv = ref(false),
  hintError = ref("");
const conflict = computed(() => hintPorts.value.some((v) => v !== p.port));
const compatiblePort = computed(() =>
  !customEnv.value && conflict.value && hintPorts.value.length === 1
    ? hintPorts.value[0]
    : 0,
);
const hintText = computed(() => {
  if (hintError.value) return hintError.value;
  if (conflict.value)
    return (
      "本机代理环境变量指向 " +
      hintPorts.value.join("、") +
      "，NexusProxy 使用 " +
      p.port +
      "。部分 AI 应用可能仍在使用其他端口，即使浏览器正常。"
    );
  if (customEnv.value)
    return "存在其他代理环境变量，请核对 AI 客户端的代理配置。";
  return hintPorts.value.length
    ? "本机代理环境变量与当前端口一致。"
    : "未检测到固定的本机代理环境变量。";
});
async function readProxyHints() {
  try {
    const h = await api("proxyHints");
    hintPorts.value = h.ports;
    customEnv.value = h.unknown;
    hintError.value = "";
  } catch (e) {
    hintError.value = String(e);
    hintPorts.value = [];
  }
}
function matchPort() {
  const target = compatiblePort.value;
  if (!target || !canEdit()) return;
  confirm(
    "只把 NexusProxy 本地端口改为 " +
      target +
      "，不修改 Windows 环境变量。请先退出占用这个端口的旧代理。两个客户端不能同时使用同一端口。",
    async () => {
      if (!canEdit()) return;
      try {
        await api("proxyHints", target);
        if (!canEdit()) return;
        await save(true, {port: target});
        notice("端口已改为 " + target + "，开启代理后请重启 AI 客户端");
      } catch (e) {
        warn(e);
      }
    },
    "更改本地端口",
  );
}
async function setPort() {
  if (
    !Number.isInteger(port.value) ||
    port.value < 1024 ||
    port.value > 65535
  ) {
    msg.value = "请输入 1024 到 65535 之间的整数";
    return;
  }
  await task("保存端口", async () => {
    await save(true, {port: port.value});
    open("");
  });
}
async function copy() {
  try {
    await navigator.clipboard.writeText("127.0.0.1:" + p.port);
    notice("已复制本地代理地址");
  } catch {
    notice("本地地址：127.0.0.1:" + p.port);
  }
}
watch(
  () => [
    p.dark,
    p.system,
    p.policy,
    p.mode,
    p.unmatched,
    p.autoLocation,
    p.chinaRules,
    p.worldList,
    p.compactWorld, p.serviceIPs, p.autoRules, p.rulesAt,
    p.cnLookup,
    p.tcpRace,
    p.aiTarget,
    p.aiBackup,
    p.aiHealth,
    p.globalAI,
    p.extraLookup,
    p.keepAlive,
    p.autoSubscriptions,p.autoCheck,p.checkedAt,p.updateFeed,
    p.realDelay,
    p.interval,
    p.tolerance,
  ],
  () => {
    if (ready.value) save();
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
    running.value && p.mode !== "direct" && p.autoLocation ? stats.value.now : "",
    inspecting.value,
    testing.value,
    busy.value,
  ],
  () => {
    const id = running.value && p.mode !== "direct" && p.autoLocation ? stats.value.now : "";
    if (!id) {
      autoId = "";
      return;
    }
    if (
      autoId === id ||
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
const pack = ref<Obj>({}),
  packing = ref(""),packText=ref(""),packFailed=ref(false);
async function ruleAction(action: string) {
  if (packing.value) return;
  if (action !== "info" && updating.value) {
    notice("请等待版本检查或更新完成", true);
    return;
  }
  packing.value = action;
  try {
    const prev = pack.value;
    packFailed.value = false;
    packText.value = "";
    const result = action === "info" ? await api("rulepack", action)
      : await withProgress("rulepack", action, s => packText.value = s);
    pack.value = result;
    if (action !== "info") {
      p.rulesAt = Date.now();
      if (result.changed > 0) {
        routeSamples.value = [];
        routeRevision++;
        diagnostics.value = [];
      }
      const same = prev.rev === result.rev && !prev.incomplete && !prev.fallback;
      const title = action === "reset" ? "已恢复内置规则" : same ? "规则已是最新" : "规则已更新";
      const applied = result.changed ? `热加载 ${result.changed} 个规则集` : "无需重新加载";
      packText.value = result.mounted
        ? `${title} · ${applied}，内核已核对 ${result.mounted} 个规则集。已有连接保持原线路。`
        : `${title} · 当前未加载规则集，下次启用时生效。`;
      if (running.value) void poll();
      notice(title);
    }
  } catch (e) {
    packFailed.value=true;packText.value=String(e);warn(e);
  } finally {
    packing.value = "";
  }
}
async function ruleLicense() {
  try {
    licenseTitle.value = "分流规则与解码组件许可";
    license.value = await api("rulesLicense");
    open("license");
  } catch (e) {
    warn(e);
  }
}
const keyLabels = ["开启代理", "关闭代理", "切换代理", "显示主窗口"];
const keyDraft = ref<string[]>([...defaultKeys]),
  keySaving = ref(false),
  keyError = ref("");
let keyWorking = false;
let pendingKey = "";
async function handleKey(action: string) {
  if (action === "window") {
    await api("show");
    return;
  }
  if (!ready.value) return;
  if (keyWorking) {
    pendingKey = action;
    return;
  }
  keyWorking = true;
  try {
    do {
      pendingKey = "";
      if (busy.value) break;
      const on = await api("running");
      if (busy.value) break;
      if (!on && running.value) {
        revision++;
        resetStats();
      }
      running.value = on;
      if ((action === "on" && on) || (action === "off" && !on)) continue;
      if (modal.value && !on) {
        await api("show");
        break;
      }
      if (!selected.value && !on) await api("show");
      await connect(true);
      if(!on && !running.value)await api("show");
    } while ((action = pendingKey) !== "");
  } finally {
    keyWorking = false;
  }
}
async function applyKeys(initial = false) {
  if (keySaving.value) return;
  keySaving.value = true;
  keyError.value = "";
  try {
    const keys = keyDraft.value.map((v) => v.trim().replace(/\s+/g, ""));
    const sink = new Channel<string>();
    sink.onmessage = (action) => void handleKey(action).catch(warn);
    await invoke("shortcuts", { bindings: keys, sink });
    keyDraft.value = [...keys];
    if (!initial) {
      try {
        await save(true, {hotkeys: keys});
      } catch {
        try {
          await invoke("shortcuts", { bindings: [...p.hotkeys], sink });
        } catch {
          throw Error("快捷键保存失败，无法恢复原绑定，请重启后检查快捷键");
        }
        throw Error("快捷键保存失败，已恢复原绑定");
      }
      notice("全局快捷键已应用");
    }
  } catch (e) {
    keyError.value = String(e);
    notice(initial ? "快捷键未启用，请在设置里检查按键" : String(e), true);
  } finally {
    keySaving.value = false;
  }
}
const editingNode = shallowRef<NodeInfo>();
const pinLoading = ref(false);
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
const pinRestart = computed(() => {
  const n = editingNode.value;
  if (!running.value || n?.cfg.type !== "hysteria2") return false;
  const raw = nodeDraft.pin.trim();
  if (raw === (n.cfg.fingerprint || "")) return false;
  try { return (raw ? shaPin(raw) : "") !== (n.cfg.fingerprint || ""); }
  catch { return true; }
});
function fillNode(base: { name: string; cfg: Obj }) {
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
  if (pinLoading.value) return;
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
        if (f.mtu) cfg["udp-mtu"] = validMtu(f.mtu);
        else delete cfg["udp-mtu"];
        if (f.family) cfg["ip-version"] = f.family;
        else delete cfg["ip-version"];
      }
    }
    if (cfg.type === "hysteria2" && f.pin !== (n.cfg.fingerprint || "")) {
      if (f.pin.trim()) {
        const pin = shaPin(f.pin);
        if (pin.includes(",") && pin !== n.cfg.fingerprint)
          throw Error("请仅填入一枚已核对的指纹");
        cfg.fingerprint = pin;
      } else delete cfg.fingerprint;
    }
    const changed = JSON.stringify(cfg) !== JSON.stringify(n.cfg);
    const restart = changed && running.value;
    if (restart && !pinRestart.value) throw Error("线路已变化，请重新打开节点编辑");
    if (changed) {
      if(issue(cfg))throw Error(issue(cfg));
      if (inspecting.value) throw Error("出口查询进行中，请稍后保存");
      if (
        !n.source &&
        p.nodes.some(
          (o) => o !== n && !o.source && nodeKey(o.cfg) === nodeKey(cfg),
        )
      )
        throw Error("已有相同参数的本地节点");
      try {
        await api("probe", config([{ ...n, cfg }], n.id, false, true));
      } finally {
        await api("end").catch(() => {});
      }
    }
    const next = { ...n, name, cfg };
    if (n.source && !n.origin) next.origin = { name: n.name, cfg: n.cfg };
    if (changed) {
      next.key = "";
      clearResults(next, false);
    }
    if (next.origin && next.origin.name === name && nodeKey(next.origin.cfg) === nodeKey(cfg))
      delete next.origin;
    if (restart) {
      revision++;
      checking.value = false;
      busy.value = "应用指纹并重连";
    }
    try {
      await save(true, {nodes:p.nodes.map(o => o.id === n.id ? next : o)}, restart);
    } catch (e) {
      if (restart) { void poll(); throw e; }
      throw Error("保存失败，已保留原节点与指纹。请检查磁盘空间和权限后重试。");
    }
    if (changed) delete reports[n.id];
    if (restart) {
      resetStats();
      since.value = Date.now();
      void poll();
      void check();
    }
    open("");
    editingNode.value = undefined;
    notice((restart ? "已保存并重启内核：" : "已保存节点：") + name);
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
  void task("保存 MTU", async () => {
    const v = validMtu(mtuDraft.value);
    if (v !== p.hyMtu) {
      const affected: string[] = [];
      const nodes = p.nodes.map(n => {
        if (n.cfg.type !== "hysteria2" || n.cfg["udp-mtu"]) return n;
        const next = {...n};
        clearResults(next, false);
        affected.push(n.id);
        return next;
      });
      await save(true, {hyMtu: v, nodes});
      for (const id of affected) delete reports[id];
    }
    notice("HY2 UDP MTU 已设置");
  });
}
const hyProblem = shallowRef<NodeInfo>();
const delayIds = reactive(new Set<string>());
const delayLabel = computed(() => (p.realDelay ? "真延迟" : "内核延迟"));
const settingTabs = ["常规", "网络连接", "测速与检测", "内核管理", "快捷键"];
const settingTab = ref(0);
const startup = ref<Obj>({});
const launchSaving = ref(false),
  launchError = ref("");
async function startupAction(option?: "auto" | "admin", enabled?: boolean) {
  if (launchSaving.value) return;
  launchSaving.value = true;
  launchError.value = "";
  try {
    startup.value = await api("startup", option ? { option, enabled } : null);
    if (option)
      notice(
        option === "admin"
          ? "管理员启动设置已保存，下次启动生效"
          : "开机启动设置已保存",
      );
  } catch (e) {
    launchError.value = String(e);
  } finally {
    launchSaving.value = false;
  }
}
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
    ? { cold: res.cold, warm: res.warm || [], fallback: res.fallback || "" }
    : undefined;
}
function delayTip(n: NodeInfo) {
  return (
    blocked(n) ||
    [
      delayLabel.value,
      n.latency
        ? "首次 " +
          n.latency.cold +
          " ms · " +
          (n.latency.fallback
            ? "未完成三次复用，显示首次耗时"
            : "复用 " + n.latency.warm.join(" / ") + " ms，主值为首连")
        : "",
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
let stoppingProbe: Promise<unknown> | undefined;
let finishingProbe = false;
async function finishProbe() {
  finishingProbe = true;
  try {
    await stoppingProbe;
    await api("end").catch(() => {});
  } finally {
    stoppingProbe = undefined;
    finishingProbe = false;
  }
}
function stopMeasure() {
  if (!testing.value || cancel.value || finishingProbe) return;
  cancel.value = true;
  stoppingProbe = api("cancelSpeed").catch(warn);
}
function hotKeyInput(i: number, e: KeyboardEvent) {
  if (e.key === "Tab" || e.isComposing) return;
  e.preventDefault();
  if (
    e.repeat ||
    ["Control", "Alt", "Meta", "Shift", "Process", "Unidentified"].includes(
      e.key,
    )
  )
    return;
  if (e.key === "Backspace" || e.key === "Delete") {
    keyDraft.value[i] = "";
    return;
  }
  if (e.key === "Escape") {
    (e.target as HTMLInputElement)?.blur();
    return;
  }
  const code = e.code.replace(/^Key(?=[A-Z]$)|^Digit(?=\d$)/, "");
  keyDraft.value[i] = [
    e.ctrlKey && "Ctrl",
    e.altKey && "Alt",
    e.shiftKey && "Shift",
    e.metaKey && "Super",
    code,
  ]
    .filter(Boolean)
    .join("+");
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

let maintaining=false,checkRetry=0,inTray=false;
watch(()=>p.updateFeed,()=>{versions.app={};versionText.app="";checkRetry=0});
const subRetry=new Map<string,number>();
let rulesRetry = 0;
async function maintenance(){
  const idle=()=>ready.value&&!inTray&&!document.hidden&&!modal.value&&!busy.value&&!testing.value&&!inspecting.value&&!updating.value&&!packing.value&&!picking.value;
  if(maintaining||!idle())return;
  maintaining=true;
  try{
    const now=Date.now(),day=86400000;
    if(p.autoCheck && now>=checkRetry && (now-p.checkedAt>=day||p.checkedAt>now)){
      checkRetry=now+3600000;
      const targets=p.updateFeed?[...engines,{kind:"app",name:"星枢代理"}]:engines;
      for(const e of targets){
        if(!idle()||!p.autoCheck)return;
        await kernelAction(e.kind,"check");
      }
      if(!targets.some(e=>versionError[e.kind]))p.checkedAt=Date.now();
      const newer=targets.filter(e=>versions[e.kind].available).map(e=>e.name);
      if(newer.length)notice(newer.join("、")+" 有新版，前往设置 → 内核查看");
    }
    if(idle() && p.autoRules && now>=rulesRetry && (now-p.rulesAt>=day || p.rulesAt>now)){
      rulesRetry = now+3600000;
      await ruleAction("update");
    }
    if(!p.autoSubscriptions||running.value||page.value===1)return;
    for(const sub of [...p.subs]){
      if(!idle()||running.value||!p.autoSubscriptions||Number(page.value)===1)return;
      if(now-(sub.time||0)<day || now<(subRetry.get(sub.id)||0))continue;
      subRetry.set(sub.id,now+3600000);
      await importNow(sub,true);
    }
  }finally{maintaining=false}
}
onMounted(async () => {
  try {
    const data = await api("load");
    if (data) {
      Object.assign(p, data);
      for (const n of p.nodes) {
        n.key = "";
        n.name = restoredName(n);
        if (data.latencyVersion===2 && p.realDelay && n.latency?.cold) n.ping=n.latency.cold;
        if (n.origin) n.origin.name = restoredName(n.origin);
        if (![2,3].includes(data.latencyVersion)) {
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
    p.latencyVersion=3;
    for (const e of engines) await kernelAction(e.kind, "info");
    mtuDraft.value = p.hyMtu;
    keyDraft.value = [...p.hotkeys];
    await Promise.all([
      applyKeys(true),
      ruleAction("info"),
      startupAction(),
      readProxyHints(),
    ]);
    (window as any).nexusSync=()=>{if(ready.value)void poll()};
    (window as any).nexusToggle=()=>void handleKey("on").catch(warn);
    (window as any).nexusVisible=(visible:boolean)=>{
      inTray=!visible;
      if(visible && ready.value){lastTime=0;void poll()}
    };
    ready.value = true;
    log("已加载本地配置");
    setTimeout(maintenance,5000);
    setInterval(maintenance,60000);
    poll();
    let lastTick=Date.now(),lastCheck=0,onlineTimer=0,revalidate=false;
    function resume(){
      if(!running.value || document.hidden || inTray)return;
      void poll();
      if(!revalidate||Date.now()-lastCheck<30000)return;
      clearTimeout(onlineTimer);
      onlineTimer=window.setTimeout(()=>{
        onlineTimer=0;
        if(!running.value||busy.value||checking.value||document.hidden||inTray||!navigator.onLine)return;
        revalidate=false;
        lastCheck=Date.now();
        void check();
      },1800)
    }
    window.addEventListener("online",()=>{revalidate=true;resume()});
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden) {lastTime=0;resume();}
    });
    setInterval(() => {
      const now=Date.now();
      if(now-lastTick>20000&&running.value)revalidate=true;
      lastTick=now;
      if(!running.value||document.hidden||inTray)return;
      if(revalidate&&navigator.onLine&&now-lastCheck>=30000&&!onlineTimer)resume();
      if(page.value===0||page.value===4||now-lastTime>=5000) void poll(true);
    }, 1000);
  } catch (e) {
    fatal.value = String(e);
  } finally {
    api("show").catch(() => {});
  }
});
</script>
<template>
  <div class="shell" :class="{ dark: p.dark }" @keydown.esc="close" @keydown="copySelection">
    <aside>
      <div class="brand"><img src="../desktop/icons/icon.png" />NexusProxy</div>
      <small class="group">工作台</small>
      <button
        v-for="([title, icon], i) in nav.slice(0, 6)"
        :key="title"
        :class="{ active: page === i }"
        @click="change(i)"
      >
        <component :is="icon" />{{ title
        }}<span class="badge" v-if="i === 1">{{ p.nodes.length }}</span
        ><i v-if="i === 4 && running" class="dot green"></i>
      </button>
      <div class="grow"></div>
      <button :class="{ active: page === 6 }" @click="change(6)">
        <Settings />设置
      </button>
      <div class="kernel">
        <i class="dot" :class="{ green: running }"></i>
        <div>
          <b>{{ running ? "内核运行中" : "内核待命" }}</b><small
            >Mihomo
            {{ stats.versions?.mihomo || versions.mihomo.current }}</small
          ><small
            v-if="stats.versions?.xray || (!running && p.engine !== 'mihomo')"
            >Xray {{ stats.versions?.xray || versions.xray.current }}</small
          >
        </div>
      </div>
    </aside>
    <main v-if="ready">
      <header class="space">
        <h1>{{ nav[page][0] }}</h1>
        <div class="row">
          <button
            v-if="!running || p.mode !== 'direct'"
            class="light location"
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
            :title="p.dark ? '浅色外观' : '深色外观'"
            @click="p.dark = !p.dark"
          >
            <Sun v-if="p.dark" /><Moon v-else />
          </button>
          <button class="icon" title="运行记录" @click="open('log')">
            <Clock3 />
          </button>
          <div class="divider"></div>
          <button
            class="primary"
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
      <section v-if="page === 0" class="stack">
        <div class="hero" :class="{ on: running }">
          <Orbit />
          <div class="heroInfo">
            <div class="pill">
              <i class="dot" :class="{ green: running }"></i
              >{{
                busy === "连接中" || busy === "断开中"
                  ? busy
                  : running
                    ? stats.offline
                      ? "内核无响应"
                      : p.system && stats.system === false
                        ? "系统代理已变更"
                        : p.system
                          ? "系统代理已开启"
                          : "本地端口运行中"
                    : "未连接"
              }}
            </div>
            <button class="choice" @click="active ? pickList() : startImport()">
              <Flag
                v-if="
                  running &&
                  p.mode !== 'direct' &&
                  activeReport?.code &&
                  activeReport.time >= since &&
                  (!inspecting ||
                    inspecting !== active?.id ||
                    activeReport.partial)
                "
                :code="activeReport.code"
              /><span>{{ active?.name || "添加首个节点" }}</span
              ><ChevronRight />
            </button>
            <div
              class="row info"
              :title="running ? targetTip : delayLabel"
            >
              <template v-if="running && p.mode === 'direct'"><Route />全部直连 · 主线路待命<em /><Clock3 />{{ elapsed }}</template>
              <template v-else-if="active"
                ><RadioTower />{{ protocol(active) }} {{ transportName(active)
                }}<em />{{
                  running
                    ? checking
                      ? "正在验证线路"
                      : verified === undefined
                        ? "未验证"
                        : verified
                          ? verified + " ms"
                          : probeError || "检测失败"
                    : ping(active)
                }}<em /><Clock3 />{{ elapsed }}</template
              ><template v-else>导入节点或订阅链接，开始使用代理</template>
            </div>
          </div>
          <div class="switchZone">
            <button
              class="power"
              :disabled="!!busy"
              :aria-label="running ? '断开代理' : '启动代理'"
              @click="connect()"
            >
              <LoaderCircle class="spin" v-if="busy" /><Power v-else />
            </button>
            <b>{{
              running ? "断开代理" : selected ? "开启代理" : "立即导入"
            }}</b>
          </div>
        </div>
        <div
          class="notice"
          v-if="
            running &&
            ((verified === 0 && p.mode !== 'direct') ||
              stats.offline ||
              (p.system && stats.system === false))
          "
        >
          <AlertCircle /><span class="grow">{{
            stats.offline
              ? "内核暂时没有响应，请尝试断开后重新连接。"
              : p.system && stats.system === false
                ? "系统代理已被其他程序更改，当前应用可能没有经过此线路。"
                : "主线路" +
                  (probeError || "检测失败") +
                  "，请尝试其他节点或再次验证。"
          }}</span
          ><button v-if="p.mode !== 'direct'" class="outline" :disabled="checking" @click="check">
            重新检测
          </button>
        </div>
        <div v-if="running && conflict" class="notice">
          <AlertCircle /><span class="grow">{{ hintText }}</span
          ><button
            class="outline"
            @click="
              settingTab = 1;
              change(6);
            "
          >
            检查端口
          </button>
        </div>
        <div class="overview">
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
          <div class="card opts">
            <h2><SlidersHorizontal />连接设置</h2>
            <div class="setting">
              <span><Monitor />系统代理</span
              ><button
                class="toggle"
                :class="{ checked: p.system }"
                :disabled="locked"
                @click="p.system = !p.system"
                title="关闭后仅监听本地端口"
              >
                <i />
              </button>
            </div>
            <div class="setting" :title="targetTip">
              <span><Route />{{ presetLabel }}</span>
              <div class="seg overviewModes">
                <button
                  v-for="m in ['rule', 'all', 'direct']" :key="m"
                  :class="{ sel: p.mode === m }"
                  :disabled="!!busy"
                  @click="switchMode(m)"
                >
                  {{ m === "rule" ? "规则" : m === "direct" ? "直连" : "全局" }}
                </button>
              </div>
            </div>
            <div class="setting">
              <span><Zap />节点策略</span
              ><label class="select"
                ><select v-model="p.policy" :disabled="locked">
                  <option v-for="(v, k) in policies" :value="k">
                    {{ v }}
                  </option></select
                ><ChevronDown
              /></label>
            </div>
            <div class="setting">
              <span><Network />本地端口</span
              ><button class="link mono" @click="copy" title="复制地址">
                127.0.0.1:{{ p.port }} <Copy />
              </button>
            </div>
          </div>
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
              <Star />收藏 {{ starCount }}
            </button>
          </div>
          <button v-if="!picking" class="light" :disabled="!p.nodes.length||!!busy||testing" @click="picking=true"><Share2/>多选导出</button>
          <button v-else class="outline" @click="endPicking">退出多选</button>
        </div>
        <div v-if="picking" class="shareToolbar">
          <div>
            <label class="shareSelect">
              <input class="shareCheck" type="checkbox" :checked="!!list.length&&visibleCount===list.length"
                :indeterminate="visibleCount>0&&visibleCount<list.length" :disabled="!list.length" @change="toggleVisible"/>
              全选筛选结果 {{list.length}} 条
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
                {{ typeName(t) }} ({{ count }})
              </option>
            </select>
            <select v-model="source">
              <option value="">全部来源</option>
              <option value="local">本地导入</option>
              <option v-for="s in p.subs" :value="s.id">{{ s.name }}</option>
            </select>
          </div>
          <div class="pager" v-if="pageCount>1">
            <small>筛选到 {{list.length}} 条 · 批量操作包含所有结果页</small>
            <button class="link" @click="turnPage(-1)" :disabled="nodePage===1">上一页</button>
            <select v-model.number="nodePage" aria-label="节点页码"><option v-for="i in pageCount" :value="i">{{i}} / {{pageCount}}</option></select>
            <button class="link" @click="turnPage(1)" :disabled="nodePage===pageCount">下一页</button>
          </div>
          <div class="tr thead">
            <span>节点名称</span><span>协议 / 内核</span><span>来源</span
            ><button class="link" @click="sort = !sort" :class="{ blue: sort }">
              {{ p.realDelay ? "真延迟" : "延迟" }}<ArrowUpDown /></button
            ><span>下载速度</span><span>操作</span>
          </div>
          <div
            class="tr"
            v-for="n in pageNodes"
            :key="n.id"
            @contextmenu.prevent="contextExport(n)"
            :class="{ selected: !picking && active?.id === n.id, marked: picking && picked.has(n.id) }"
          >
            <div class="row">
              <label v-if="picking" class="shareHit">
                <input type="checkbox" class="shareCheck"  :checked="picked.has(n.id)" @change="togglePick(n.id)" :aria-label="'选择节点 '+n.name"/>
              </label>
              <button
                v-else
                class="icon"
                @click="
                  n.star = !n.star;
                  save();
                "
                title="收藏"
              >
                <Star :class="{ gold: n.star }" />
              </button>
              <button
                class="regionButton"
                :title="flagTitle(n)"
                :aria-label="'查询出口地区：' + n.name"
                :disabled="picking || testing || !!busy || !!inspecting || !!blocked(n)"
                @click="flagsFor([n])"
              >
                <LoaderCircle
                  v-if="flagging === n.id || inspecting === n.id"
                  class="spin"
                /><Flag v-else-if="regionOf(n)" :code="regionOf(n)" /><Globe2
                  v-else
                />
              </button>
              <button class="node" :title="info(n)" @click="picking?togglePick(n.id):choose(n)">
                <b>{{ n.name }}</b><small>{{ endpoint(n.cfg) }}</small>
                <small v-if="n.origin || n.certNotice" class="cert"
                  :title="[n.origin && '已自定义，订阅更新时保留', n.certNotice && '源要求跳过验证，仍执行校验'].filter(Boolean).join(' · ')"
                  >{{ [n.origin && '已自定义', n.certNotice && '仍校验证书'].filter(Boolean).join(' · ') }}</small>
                <small class="bad" v-if="blocked(n)">{{ blocked(n) }}</small>
              </button>
            </div>
            <span
              ><span class="chip" :title="info(n)">{{ protocol(n) }}</span
              ><small class="transport" v-if="transportName(n)"
                >{{ transportName(n) }} · {{ engineName(n) }}</small
              ></span
            ><span class="cut" :title="sources.get(n.source) || '本地导入'"
              >{{ sources.get(n.source) || "本地导入"
              }}<button
                v-if="eligible(n)"
                class="link duel"
                :disabled="picking || testing || !!busy || !!updating"
                @click="compare(n)"
              >
                <Activity />双核对测
              </button></span
            >
            <button
              class="delayCell"
              :disabled="picking || testing || !!busy || !!blocked(n)"
              :title="delayTip(n)"
              @click="measure([n])"
            >
              <span class="cut" :class="{ good: n.ping, bad: n.ping === 0 }">{{
                delayIds.has(n.id) ? "检测中…" : ping(n)
              }}</span><small
                ><LoaderCircle class="spin" v-if="delayIds.has(n.id)" /><Zap
                  v-else
                />测延迟</small
              >
            </button>
            <button
              class="delayCell speedRead"
              :aria-label="'测下载：' + n.name"
              :disabled="picking || testing || !!busy || !!blocked(n)"
              :title="
                blocked(n) ||
                [
                  n.speedError,
                  n.speedTime ? '测于 ' + fmtTime(n.speedTime) : '',
                  n.speedMB ? '上次设置 ' + n.speedMB + ' MB' : '',
                  '点击设置下载量 · Cloudflare',
                ]
                  .filter(Boolean)
                  .join(' · ')
              "
              @click="requestSpeed([n])"
            >
              <span
                class="cut"
                :class="{ bad: n.speed === 0, good: !!n.speed }"
                >{{
                  currentTest === n.id
                    ? measuredMB + "/" + p.downloadMB + " MB"
                    : speedText(n) || "未检测"
                }}</span
              >
              <small
                ><LoaderCircle
                  v-if="currentTest === n.id"
                  class="spin"
                /><Download v-else />{{
                  currentTest === n.id ? "测速中" : "测下载"
                }}</small
              >
            </button>
            <div v-if="picking" class="row">
              <button class="light" :aria-pressed="picked.has(n.id)" @click="togglePick(n.id)">{{picked.has(n.id)?"取消选择":"选择"}}</button>
            </div>
            <div v-else class="row">
              <button
                class="light"
                @click="
                  active?.id === n.id && running ? connect() : choose(n, true)
                "
                :disabled="!!busy"
              >
                {{ running ? (active?.id === n.id ? "断开" : "切换") : "连接" }}
              </button>
              <button
                class="icon"
                :disabled="testing || !!busy"
                title="编辑名称、服务器和端口"
                aria-label="编辑节点"
                @click="editNode(n)"
              >
                <Pencil />
              </button>
              <button class="icon" @click="rmNode(n)" title="删除">
                <Trash2 />
              </button>
            </div>
          </div>
          <div v-if="pageCount>1" class="pager">
            <small>第 {{nodePage}} / {{pageCount}} 页</small>
            <button class="link" @click="turnPage(-1)" :disabled="nodePage===1">上一页</button>
            <button class="link" @click="turnPage(1)" :disabled="nodePage===pageCount">下一页</button>
          </div>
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
        <p v-if="picking" class="hint"><Info/>勾选后右键导出，Ctrl+C 复制已选节点的明文链接（含密码）。跨筛选保留选择，全选覆盖筛选结果的所有页。</p>
        <p v-else class="hint">
          <Info />右键导出 · 点击国旗刷新出口位置 · {{delayLabel}}使用 gstatic，HY2 失败时以 Cloudflare 复核 · 下载量可选，上次 {{p.downloadMB}} MB/节点
        </p>
      </section>
      <section v-else-if="page === 2" class="stack">
        <div class="notice">
          <ShieldCheck />仅导入节点参数，不执行订阅中的脚本或系统设置。更新失败时保留原节点。
        </div>
        <div class="card space" v-if="p.subs.length">
          <div><b>自动更新订阅</b><small>每 24 小时检查一次。仅在前台空闲、代理已断开时逐个更新，不打断现有连接。</small></div>
          <button class="toggle" role="switch" aria-label="自动更新订阅" :class="{checked:p.autoSubscriptions}" :aria-checked="p.autoSubscriptions" @click="p.autoSubscriptions=!p.autoSubscriptions"><i/></button>
        </div>
        <div class="card space" v-for="s in p.subs" :key="s.id">
          <div class="row grow">
            <span class="square violet"><Rss /></span>
            <div class="grow">
              <h3 class="cut">{{ s.name }}</h3>
              <p>
                {{ sourceCounts.get(s.id) || 0 }}
                个节点　·　{{ quota(s.usage) }}
              </p>
              <small>上次更新　{{ fmtTime(s.time) }}</small>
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
                ? "当前：" + presetLabel + " · 切换仅影响新连接，灰色预设需断开后选择"
                : "保留自定义规则、AI 设置和节点选择"
            }}</small>
          </div>
          <div class="routePresets">
            <button
              v-for="opt in presets"
              :key="opt[0]"
              :aria-pressed="routingPreset === opt[0]"
              :title="!presetAllowed(opt[0]) && running ? '断开代理后可选' : opt[2]"
              :class="{ current: routingPreset === opt[0] }"
              :disabled="!presetAllowed(opt[0])"
              @click="usePreset(opt[0])"
            >
              <b>{{ opt[1] }} <Check v-if="routingPreset === opt[0]" /></b
              ><small>{{ opt[2] }}</small>
            </button>
          </div>
          <small class="routeNote" v-if="routingPreset === 'world'">
            <Info />自定义和 AI 规则优先。不在启用名单内的境外域名和公网 IP 也会直连。如需默认代理，请选「绕过大陆」。
          </small>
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
            >{{ p.mode === "direct" ? "直连模式下暂停 · " : p.globalAI ? "已启用 · " : "" }}规则模式：境外 AI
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
            条，随下方规则包更新。独立客户端按进程补充；浏览器、Python、Node.js
            和通用编辑器只按目标地址匹配。</small
          >
        </div>
        <div class="card options rulepack">
          <div class="space">
            <h2><Globe2 />分流资源</h2>
            <div class="row">
              <button
                class="link"
                v-if="pack.rev && (!pack.builtin || pack.fallback)"
                :disabled="!!packing || !!updating"
                @click="confirm('用内置规则替换已下载的规则库？自定义规则和节点不会改变。', () => ruleAction('reset'), '恢复内置')"
              >
                恢复内置
              </button>
              <button
                class="light"
                :disabled="!!packing || !!updating"
                @click="ruleAction('update')"
              >
                <RefreshCw :class="{ spin: !!packing }" />{{
                  packing === "update" ? "更新中…" : packing === "reset" ? "恢复中…" : packing ? "读取中…" : "一键更新规则"
                }}
              </button>
            </div>
          </div>
          <div class="setting">
            <div>
              <div class="row ruleSource">
                MetaCubeX / meta-rules-dat
                <button class="link" @click="ruleLicense">许可</button>
              </div>
              <small v-if="pack.rev" :title="pack.rev">
                {{ pack.builtin ? "内置" : "本地版本" }} · {{ pack.date.slice(0, 10) }} · {{ pack.rev.slice(0, 7) }}
                <template v-if="running && stats.rulesRevision && !stats.offline">
                  · 内核版本 {{ stats.rulesRevision.slice(0, 7) }}
                </template>
              </small>
              <small v-if="pack.fallback" class="bad">缓存不可用，已回退到内置规则。</small>
              <small v-else-if="pack.incomplete">旧缓存缺少部分规则，暂用内置库补齐。请点击更新。</small>
            </div>
            <button
              class="toggle"
              role="switch"
              aria-label="国内直连规则"
              :aria-checked="p.chinaRules"
              :class="{ checked: p.chinaRules }"
              :disabled="locked"
              @click="p.chinaRules = !p.chinaRules; p.worldList = false"
            >
              <i />
            </button>
          </div>
          <div class="ruleFacts" v-if="pack.rev">
            <span>国内域名 <b>{{ pack.domains.toLocaleString() }}</b></span>
            <span>国内 IP 网段 <b>{{ pack.ips.toLocaleString() }}</b></span>
            <span>境外域名 <b>{{ pack.world.toLocaleString() }}</b></span>
          </div>
          <small role="status" v-if="packText" class="ruleResult" :class="packFailed ? 'bad' : 'blue'">{{ packText }}</small>
          <RouteResources v-if="pack.rev"
            v-model:compact="p.compactWorld" v-model:serviceIPs="p.serviceIPs" v-model:auto="p.autoRules"
            :pack="pack" :counts="running ? stats.ruleCounts : undefined" :checked="p.rulesAt"
            :active="p.chinaRules && (p.unmatched !== 'DIRECT' || p.worldList)"
            :locked="locked || !!packing" :mode="p.mode" :running="running" />
          <div class="space ruleState">
            <small>{{
              p.mode === "all" ? "全局模式下暂停国内直连规则。"
              : p.mode === "direct" ? "直连模式下暂停所有分流规则。"
              : !p.chinaRules ? "国内直连规则已关闭。"
              : running && stats.offline ? "内核暂时无响应，无法确认分流状态。"
              : running && stats.rulesRevision && stats.rulesRevision !== pack.rev ? "内核与本地版本不同，请重新更新或断开重连。"
              : worldOnly ? "国内域名和已知国内 IP 优先直连。仅命中境外名单才走主线路，未收录域名不做分流 IP 复核。"
              : p.unmatched === "DIRECT" ? "未匹配流量设为直连，境外域名库不参与匹配。"
              : "先查国内域名和已知 IP，再查境外域名；未命中时解析 IP 复核。"
            }}更新不覆盖手动规则。</small>
            <button v-if="running" class="link" @click="liveRoutes"><Activity />查看分流实况</button>
          </div>
          <div class="space lookupChoice" v-if="routingPreset === 'china'">
            <div>
              <b>未收录域名 · IP 复核</b>
              <small>{{ p.cnLookup === "proxy" ? "通过代理查询 IP，结果受代理出口和 DNS 可用性影响。" : "用系统和国内 DNS 查询，命中国内 IP 才直连。未分类域名可能被本地 DNS 看到。" }}{{ running ? "断开后可修改。" : "" }}</small>
            </div>
            <select v-model="p.cnLookup" aria-label="未收录域名的 DNS" :disabled="locked">
              <option value="local">本地复核（推荐）</option>
              <option value="proxy">代理复核</option>
            </select>
          </div>
          <template v-if="running">
            <div class="space lookupChoice">
              <small>经当前入口向百度、QQ、哔哩哔哩、百度香港、Gstatic 和 example.org 发起 HTTPS 请求。耗时为隧道建立和 TLS 握手时间。</small>
              <button class="light" @click="checkRoutes" :disabled="checkingRoutes || !!busy || stats.offline">
                <Activity />{{ checkingRoutes ? "实测中…" : "实测分流" }}
              </button>
            </div>
            <div v-if="routeSamples.length" class="routeChecks" aria-live="polite">
              <div v-for="row in routeSamples" :key="row.host">
                <span>{{ row.host }}<small v-if="row.ip">{{ row.ip }}</small></span>
                <b :class="row.exit === 'PROXY' ? 'blue' : row.exit === 'DIRECT' ? 'good' : 'bad'">{{ row.exit || '未捕获' }}</b>
                <span :title="row.match || row.rule">{{ row.rule ? matchLabel(row) : '—' }}</span>
                <span :class="{ bad: row.error }">{{ row.error || (row.ms + ' ms · HTTP ' + row.http) }}</span>
              </div>
            </div>
          </template>
        </div>
        <div class="notice">
          <Info />{{
            targetTip
          }}。仅对进入本地代理的流量生效，不接管忽略系统代理的应用。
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
              </button>
              <button :disabled="!!busy" @click="switchMode('direct')" :class="{ sel: p.mode === 'direct' }">直连</button>
            </div>
          </div>
          <div class="tools row ruleTools" v-if="p.mode === 'rule'">
            <label class="search grow"
              ><Search /><input
                v-model="ruleSearch"
                placeholder="搜索自定义规则、进程、端口或目标"
            /></label>
            <small>未匹配流量</small
            ><select v-model="p.unmatched" @change="p.worldList = false" :disabled="locked">
              <option value="NEXUS">跟随主线路</option>
              <option value="DIRECT">直接连接</option>
            </select>
          </div>
          <div v-if="p.mode === 'direct'" class="notice">
            新连接全部直连。手动、AI 和地区规则暂不生效，切回「规则」即可恢复。节点测速与策略组健康检查仍可独立使用节点。
          </div>
          <div v-else-if="p.mode === 'all'" class="notice">
            全局模式保留本机和局域网直连，若设有 AI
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
              ><span class="cut" :title="r.value">{{ r.value }}<small v-if="shadowedRules.has(i)" class="transport bad" title="前面的域名后缀已包含此条件。如需例外，请将本条上移。">被第 {{ shadowedRules.get(i) }} 条覆盖</small></span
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
            <div v-if="ruleSearch.trim() && !shownRules.length" class="hint">没有匹配的自定义规则，内置规则仍按下方顺序执行。</div>
            <div v-if="p.aiTarget || p.globalAI" class="tr rule muted">
              <span>随后</span><span>AI 分流</span
              ><span>{{
                p.globalAI ? "境外 AI / 大陆 AI" : "ChatGPT / Codex"
              }}</span
              ><span class="cut" :title="nameOf(p.aiTarget || 'NEXUS')"
                >{{ nameOf(p.aiTarget || "NEXUS") }}{{ p.globalAI ? " / 直连" : "" }}</span
              ><span>内置</span>
            </div>
            <div v-if="p.chinaRules" class="tr rule muted">
              <span>随后</span><span>国内规则</span
              ><span>中国大陆域名 / IP</span><span>直接连接</span
              ><span>MetaCubeX</span>
            </div>
            <template v-if="p.chinaRules && (p.unmatched === 'NEXUS' || worldOnly)">
              <div class="tr rule muted">
                <span>随后</span><span>境外名单</span><span>{{ p.compactWorld ? "精简域名" : "完整域名" }}{{ p.serviceIPs ? " + 服务 IP" : "" }}</span><span>跟随主线路</span><span>MetaCubeX</span>
              </div>
              <div v-if="!worldOnly" class="tr rule muted">
                <span>复核</span><span>国内 IP</span><span>未命中域名解析为国内 IP</span><span>直接连接</span><span>MetaCubeX</span>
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
            p.mode === "direct" ? "直连模式不修改保存的规则。"
              : p.mode === "all" ? "全局模式下保留本机和局域网直连，自定义规则不生效。"
              : "规则从上到下依次匹配。断开代理后可修改规则。"
          }}
        </p>
      </section>
      <section v-else-if="page === 4" class="stack">
        <div class="card space">
          <div>
            <h2><Activity />{{ running ? "正在运行" : "代理未开启" }}</h2>
            <p v-if="running && stats.count === undefined">{{ stats.offline ? "暂时无法读取连接信息" : "正在读取内核连接…" }}</p>
            <p v-else>
              当前连接 {{ stats.count || 0 }}　·　累计下载
              {{ size(stats.down || 0) }}　·　累计上传 {{ size(stats.up || 0) }}
            </p>
          </div>
          <div class="row">
            <small v-if="p.mode === 'direct'">直连模式 · 主线路待命</small>
            <small v-else-if="verified !== undefined">{{
              verified ? verified + " ms" : probeError || "检测失败"
            }}</small><button
              class="outline"
              :disabled="!running || checking || p.mode === 'direct'"
              @click="check"
            >
              <Wifi />{{ checking ? "检测中" : "验证主线路" }}
            </button>
          </div>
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
            系统代理未接管。请确认 AI 客户端使用本地代理 127.0.0.1:{{
              p.port
            }}。
          </div>
          <div class="notice" v-if="conflict || customEnv">
            <AlertCircle /><span class="grow">{{ hintText }}</span
            ><button
              class="outline"
              @click="
                settingTab = 1;
                change(6);
              "
            >
              网络设置
            </button>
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
        <div class="card table" id="liveRoutes">
          <div class="space tools">
            <h2><Activity />分流实况</h2>
            <small v-if="stats.offline" class="bad">内核无响应，以下为上次结果</small>
            <small v-else>{{ connections.length }} / {{ stats.rows?.length || 0 }} 条 · 仅显示内核当前连接，最多 500 条</small>
          </div>
          <div class="tools row ruleTools">
            <label class="search grow"><Search /><input v-model="filter"
              placeholder="搜索进程、地址、端口、命中规则或节点"
            /></label>
            <select v-model="routeScope" aria-label="筛选分流结果">
              <option value="">全部连接</option>
              <option value="direct">只看直连</option>
              <option value="proxy">只看代理</option>
              <option value="china">国内域名 / IP</option>
              <option value="world">境外名单</option>
              <option value="default">默认兜底</option>
              <option value="global">全局模式</option>
            </select>
          </div>
          <div class="tr conn thead">
            <span>应用</span><span>目的地址</span><span>命中规则</span
            ><span>线路</span><span>下载 / 上传</span>
          </div>
          <div v-for="r in connections" :key="r.id" class="tr conn">
            <span class="cut">{{ r.process || "未知" }}</span><span
              class="cut"
              :title="[r.host,r.ip,r.network].filter(Boolean).join(' · ')"
              >{{ r.host?.includes(":") && !r.host.startsWith("[") ? "[" + r.host + "]" : r.host }}:{{ r.port }}<small class="transport cut">{{r.network?.toUpperCase()}} {{r.ip!==r.host?r.ip:""}}</small></span
            ><span class="cut" :title="r.rule + ' · ' + (r.match || '')"
              >{{ matchLabel(r) }}<small class="transport cut">{{ r.match }}</small></span
            ><span class="cut" :class="{good:r.via==='DIRECT'}" :title="nameOf(r.via)">{{ r.via === "DIRECT" ? "直连 · DIRECT" : nameOf(r.via) }}</span
            ><span>{{ size(r.down) }} / {{ size(r.up) }}</span>
          </div>
          <div class="empty" v-if="!connections.length && (!running || stats.rows)">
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
        <div v-if="settingTab === 0" class="card options">
          <div class="space">
            <h2><Monitor />启动与外观</h2>
            <span v-if="startup.elevated !== undefined" class="chip">{{
              startup.elevated ? "当前：管理员权限" : "当前：普通权限"
            }}</span>
          </div>
          <div class="setting">
            <div>
              开机自启动<small
                >当前用户登录 Windows
                时打开应用，不自动连接代理。请将程序放在固定位置。</small
              >
              <small v-if="startup.other" class="blue"
                >检测到旧路径，开启可切换到当前版本。</small
              >
            </div>
            <button
              class="toggle"
              role="switch"
              aria-label="开机自启动"
              :aria-checked="!!startup.auto"
              :class="{ checked: startup.auto }"
              :disabled="launchSaving || startup.auto === undefined"
              @click="startupAction('auto', !startup.auto)"
            >
              <i />
            </button>
          </div>
          <div v-if="startup.other" class="row">
            <button
              class="link"
              :disabled="launchSaving"
              @click="startupAction('auto', false)"
            >
              移除旧版本的自启动项
            </button>
          </div>
          <div class="setting">
            <div>
              以管理员身份启动<small
                >默认开启。下次启动时请求 Windows
                授权，包括开机自启动；取消授权后以普通权限运行。关闭此项后，后续版本也会保留选择。</small
              >
            </div>
            <button
              class="toggle"
              role="switch"
              aria-label="以管理员身份启动"
              :aria-checked="!!startup.admin"
              :class="{ checked: startup.admin }"
              :disabled="launchSaving || startup.admin === undefined"
              @click="startupAction('admin', !startup.admin)"
            >
              <i />
            </button>
          </div>
          <div v-if="launchError" class="row">
            <small class="bad">{{ launchError }}</small><button
              class="link"
              @click="startupAction()"
            >
              重新读取
            </button>
          </div>
          <div class="setting">
            <div>
              后台保活<small
                >关闭窗口驻留托盘；内核退出或连续 3 次无响应时尝试恢复，2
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
              窗口与托盘<small v-if="p.keepAlive"
                >已开启保活。要彻底退出，请右键托盘图标选择「恢复网络并退出」。</small
              ><small v-else
                >代理运行或检测时关闭窗口会驻留托盘，右键托盘图标可断开或退出。</small
              >
            </div>
            <Monitor />
          </div>
        </div>
        <div v-if="settingTab === 0" class="card options">
          <h2><ShieldCheck />本地数据与版本</h2>
          <p>
            节点与订阅凭据由 Windows 当前用户加密保护。连接明细不写入本地记录。
          </p>
          <p>
            连接后由内核通过 www.gstatic.com
            验证主线路。结果仅代表此检测地址的可达性。
          </p>
          <div class="setting">
            <span>NexusProxy 0.5.19 · Windows x64</span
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
          <h2><Settings />网络连接</h2>
          <div class="setting">
            <div class="grow">
              AI 客户端代理端口<small :class="{ blue: conflict }">{{
                hintText
              }}</small>
              <small v-if="conflict"
                >也可以将客户端代理设为 http://127.0.0.1:{{
                  p.port
                }}，完全退出后重开客户端。不会自动修改系统环境变量。</small
              >
            </div>
            <div class="row">
              <button class="link" @click="readProxyHints">重新检查</button>
              <button
                v-if="compatiblePort"
                class="light"
                :disabled="locked || testing || !!inspecting"
                @click="matchPort"
              >
                改用 {{ compatiblePort }}
              </button>
            </div>
          </div>
          <div class="setting">
            <div>
              接管 Windows 系统代理<small
                >开启代理时应用，断开时恢复原设置。关闭后仅提供本地端口。</small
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
              HTTP / SOCKS5 混合端口<small>仅允许本机通过 127.0.0.1 访问</small>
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
              多地址并发拨号
              <small>默认按内核策略连接，不再因启用 IPv6 同时尝试全部 IP。若部分地址经常超时，可开启并发以加快回退，但会增加连接数。断开后可修改。</small>
            </div>
            <button class="toggle" role="switch" aria-label="多地址并发拨号"
              :aria-checked="p.tcpRace" :class="{ checked: p.tcpRace }"
              :disabled="locked" @click="p.tcpRace = !p.tcpRace"><i /></button>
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
                >{{ real ? "真延迟" : "内核延迟"
                }}<span>{{ real ? "首次 HTTPS 请求" : "统一延迟" }}</span></b
              >
              <small>{{
                real
                  ? "经指定节点新建 HTTPS 连接，计时至 204 响应，包含握手。单测另列复用请求，便于对比。"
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
            <div>
              <small>复用连接 · 三次采样</small
              ><b>{{
                active.latency.warm.length
                  ? active.latency.warm.join(" / ") + " ms"
                  : "未复用"
              }}</b>
            </div>
            <div>
              <small>稳定延迟 · 中位数</small
              ><b :class="{ good: !active.latency.fallback }">{{
                active.latency.fallback || [...active.latency.warm].sort((a,b)=>a-b)[1] + " ms"
              }}</b>
            </div>
          </div>
          <small
            >切换后清空旧延迟，保留下载速度。适用于单测、批量、快捷节点、双核对测和线路质量。目标为
            www.gstatic.com，不下载测速文件。连接验证及自动选线仍由内核检测。</small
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
            <span class="chip">GitHub · 稳定版</span>
          </div>
          <div class="setting">
            <div>
              节点处理方式<small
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
              <option value="auto">智能双核</option>
              <option value="xray">Xray 优先</option>
              <option value="mihomo">纯 Mihomo</option>
            </select>
          </div>
          <div class="releaseInfo">
            <div class="space"><b>星枢代理 · v0.5.19</b>
              <div class="row" v-if="p.updateFeed">
                <button class="outline" :disabled="!!updating" @click="kernelAction('app','check')">检查版本</button>
                <button v-if="versions.app.available" class="light" :disabled="!!updating" @click="kernelAction('app','update')">下载安装包</button>
              </div>
            </div>
            <small role="status" :class="versionError.app?'bad':'blue'">{{versionText.app}}</small>
            <small v-if="versions.app.path" style="user-select:text">{{versions.app.path}}</small>
            <details v-if="versions.app.latest"><summary>发布版本 v{{versions.app.latest}} · 更新日志</summary><pre class="releaseNotes">{{versions.app.notes}}</pre></details>
            <small v-if="!p.updateFeed">尚未配置在线发布源。手动升级请先从托盘退出，再运行新版安装包；保留节点与订阅。</small>
            <details><summary>应用发布源（可选）</summary>
              <small>填写可信的 HTTPS windows-x64.json 地址，仅接受本项目签名的版本清单，不会自动执行安装包。</small>
              <input type="password" v-model.trim.lazy="p.updateFeed" :disabled="!!updating" autocomplete="off" placeholder="https://…/windows-x64.json"/>
            </details>
          </div>
          <div class="setting">
            <div>自动检查更新<small>每 24 小时在前台空闲时检查内核和已配置的应用发布源；不自动下载。</small></div>
            <button class="toggle" role="switch" aria-label="自动检查更新" :class="{checked:p.autoCheck}" :aria-checked="p.autoCheck" @click="p.autoCheck=!p.autoCheck"><i/></button>
          </div>
          <div v-for="e in engines" :key="e.kind" class="setting kernelLine">
            <div class="grow">
              <b>{{ e.name }}　v{{ versions[e.kind].current }}</b>
              <span class="chip" v-if="stats.versions?.[e.kind]"
                >运行中 v{{ stats.versions[e.kind] }}</span
              >
              <small>{{ e.repo }} <b v-if="versions[e.kind].latest"> · 最新 v{{versions[e.kind].latest}}</b></small>
              <details v-if="versions[e.kind].notes" class="releaseInfo"><summary>查看更新日志</summary><pre class="releaseNotes">{{versions[e.kind].notes}}</pre></details>
              <button class="link" v-if="versions[e.kind].previous" :disabled="!!updating||!!busy||testing" @click="kernelAction(e.kind,'rollback')">切回上一版</button>
              <small
                :class="versionError[e.kind] ? 'bad' : 'blue'"
                v-if="versionText[e.kind]"
                >{{ versionText[e.kind] }}</small
              >
            </div>
            <div class="row">
              <button
                v-if="
                  versions[e.kind].invalid ||
                  versions[e.kind].current !== versions[e.kind].base
                "
                class="link"
                :disabled="!!updating || !!busy || testing"
                @click="kernelAction(e.kind, 'reset')"
              >
                恢复内置版
              </button>
              <button
                class="outline"
                :disabled="!!updating || !!busy || testing"
                @click="kernelAction(e.kind, 'check')"
              >
                检查更新
              </button>
              <button
                class="light"
                :disabled="!!updating || !!busy || testing"
                @click="kernelAction(e.kind, 'update')"
              >
                <LoaderCircle
                  v-if="updating === e.kind"
                  class="spin"
                /><RefreshCw v-else />一键更新
              </button>
            </div>
          </div>
          <p>
            自动检查只查询版本，不自动替换内核。下载后校验 SHA-256
            和内核版本，更新或恢复后下次启动代理生效，当前连接不会中断。
          </p>
        </div>
        <div v-if="settingTab === 4" class="card options">
          <div class="space">
            <h2><Keyboard />全局快捷键</h2>
            <div class="row">
              <button
                class="link"
                :disabled="keySaving"
                @click="keyDraft = [...defaultKeys]"
              >
                填入默认值
              </button>
              <button class="light" :disabled="keySaving" @click="applyKeys()">
                应用快捷键
              </button>
            </div>
          </div>
          <div class="keyGrid">
            <label class="setting" v-for="(label, i) in keyLabels" :key="label"
              >{{ label
              }}<input
                :value="keyDraft[i]"
                readonly
                @keydown="hotKeyInput(i, $event)"
                :disabled="keySaving"
                type="text"
                spellcheck="false"
                placeholder="未绑定"
                maxlength="36"
                title="点击后按键录入，退格或 Delete 清空"
            /></label>
          </div>
          <small v-if="keyError" class="bad">{{ keyError }}</small>
          <small
            >点击输入框，直接按单键（如 F6）或组合键，退格或 Delete
            清空，再点「应用快捷键」。全局单键会占用该键，建议用功能键。</small
          >
        </div>
      </section>
    </main>
    <div v-else class="empty">
      <h3>{{ fatal ? "配置读取失败" : "正在加载星枢代理" }}</h3>
      <p>{{ fatal }}</p>
    </div>

    <ExportDialog v-if="modal==='share'" :items="pickedRows" :port="p.port" :ipv6="p.ipv6" :mtu="p.hyMtu" :send="sendNodes" @done="doneSharing" @close="close"/>
    <div v-else-if="modal" class="overlay" @mousedown.self="close">
      <div class="dialog card" :class="{nodeEditor:modal==='node'}">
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
              autofocus
            ></textarea>
            <small v-if="pastedLinks" class="blue" role="status">{{ pastedLinks }}</small>
            <div class="space">
              <button class="outline" @click="file?.click()">
                <FileUp />选择文件</button
              ><input
                ref="file"
                type="file"
                hidden
                accept=".txt,.json,.yaml,.yml,.conf"
                @change="readFile"
              /><label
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
          <p v-if="rule.kind === 'DOMAIN' || rule.kind === 'DOMAIN-SUFFIX'">
            可粘贴网页地址，只保存域名。{{ rule.kind === 'DOMAIN-SUFFIX' ? "同时匹配该域名及其所有子域名。" : "仅匹配该域名本身。" }}
          </p>
          <p v-if="rule.kind === 'PROCESS-NAME'">
            仅匹配能识别进程且已进入代理的连接，不强制接管应用。
          </p>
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
            <Hy2Pin
              v-model="nodeDraft.pin" :cfg="editingNode.cfg" :node-id="editingNode.id"
              :host="nodeDraft.host" :port="nodeDraft.port" :ports="nodeDraft.ports"
              :sni="nodeDraft.sni" :family="nodeDraft.family" :ipv6="p.ipv6"
              :busy="!!busy" @loading="pinLoading = $event"
            />
            <small
              >IPv6 地址可带或不带方括号。使用 IP 连接时，请核对 SNI。节点 MTU
              为 0 时沿用全局设置。</small
            >
          </template>
          <small>{{
            running
              ? pinRestart ? "保存后将重启内核，现有连接会中断。新内核启动失败时尝试恢复原线路。" : editingNode.cfg.type === "hysteria2" ? "可直接编辑指纹。修改地址、端口等参数请先断开。" : "运行时可改名称。修改连接参数请先断开。"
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
          v-if="!['license', 'log', 'compare', 'hyError'].includes(modal)"
        >
          <button class="outline" :disabled="!!busy" @click="close">取消</button
          ><button
            class="primary"
            :disabled="!!busy || (modal === 'node' && pinLoading)"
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
                      : modal === "node" && pinRestart ? "保存并重连" : "保存")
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
