<script setup lang="ts">
import { computed, ref, watch, onBeforeUnmount } from "vue";
import { Channel, invoke } from "./bridge";
import { api } from "./bridge";
import {
  ShieldCheck,
  Activity,
  MapPin,
  ScanLine,
  Eye,
  EyeOff,
  LoaderCircle,
  Globe2,
} from "lucide-vue-next";
import type { NodeInfo, Obj } from "./nodes";
import Flag from "./Flag.vue";
import { country, lineType, registration, place } from "./location";
const props = defineProps<{
  nodes: NodeInfo[];
  reports: Obj;
  checking: string;
  active: string;
  locked: boolean;
  extra: boolean;
}>();
defineEmits<{ inspect: [node: NodeInfo] }>();
const chosen = ref(props.active || props.nodes[0]?.id || ""),
  reveal = ref(false);
const node = computed(() => props.nodes.find((n) => n.id === chosen.value));
const tracing = ref(false),
  lookup = ref(false),
  showHops = ref(false),
  stopping = ref(false);
const traceStatus = ref(""),
  traceError = ref(""),
  rows = ref<Obj[]>([]),
  queried = ref(false);
const carriers: Record<string, string> = {
  "4134": "中国电信 · 163",
  "4809": "中国电信 · CN2",
  "23764": "中国电信 · CTGNet",
  "4837": "中国联通 · 169",
  "9929": "中国联通 · 9929",
  "10099": "中国联通 · CUG",
  "9808": "中国移动 · CMNET",
  "58453": "中国移动 · CMI",
  "58807": "中国移动 · CMIN2",
};
function asn(g: Obj) {
  const n = String(g?.asn ?? "")
    .trim()
    .replace(/^AS/i, "");
  return /^\d+$/.test(n) ? n : "";
}
function provider(g: Obj) {
  if (!g) return "";
  const id = asn(g);
  if (carriers[id]) return carriers[id];
  const org = [g.org, g.isp].filter(Boolean).join(" ");
  if (/china[ -]*telecom|chinanet|中国电信/i.test(org)) return "中国电信";
  if (/china[ -]*unicom|china169|中国联通/i.test(org)) return "中国联通";
  if (/china[ -]*mobile|cmnet|中国移动/i.test(org)) return "中国移动";
  return g.org || g.isp || "";
}
const networks = computed(() =>
  Array.from(
    new Set(
      rows.value
        .map((r) => provider(r.geo))
        .filter((x) => /^中国(电信|移动|联通)/.test(x)),
    ),
  ),
);
function stopTrace() {
  if (!tracing.value || stopping.value) return;
  stopping.value = true;
  void api("stopTrace").catch(() => {
    stopping.value = false;
  });
}
onBeforeUnmount(stopTrace);
watch([chosen, () => node.value?.cfg.server], () => {
  stopTrace();
  rows.value = [];
  traceStatus.value = "";
  traceError.value = "";
  showHops.value = false;
});
async function runTrace() {
  if (!node.value || tracing.value || props.locked) return;
  const id = chosen.value,
    server = node.value.cfg.server;
  const current = () =>
    id === chosen.value && server === node.value?.cfg.server;
  rows.value = [];
  traceStatus.value = "正在追踪入口…";
  traceError.value = "";
  showHops.value = false;
  tracing.value = true;
  queried.value = lookup.value;
  stopping.value = false;
  const sink = new Channel<Obj>();
  sink.onmessage = (r) => {
    if (!current() || !tracing.value) return;
    const index = rows.value.findIndex((x) => x.index === r.index);
    if (index < 0) rows.value.push(r);
    else {
      rows.value[index] = r;
      traceStatus.value = "正在查询运营商…";
    }
  };
  try {
    const trace = await invoke<Obj>("trace_node", {
      id,
      lookup: queried.value,
      sink,
    });
    if (!current()) return;
    rows.value = trace.rows;
    traceStatus.value =
      (trace.v6 ? "IPv6" : "IPv4") +
      " · " +
      rows.value.length +
      " 跳 · " +
      (trace.stopped
        ? "已停止"
        : trace.reached
          ? "入口已响应"
          : "未收到终点响应");
  } catch (e) {
    if (current()) {
      traceStatus.value = "";
      traceError.value = String(e);
    }
  } finally {
    tracing.value = false;
    stopping.value = false;
  }
}
const report = computed<Obj>(() => props.reports[chosen.value] || {});
const samples = computed<Obj[]>(() => report.value.samples || []);
const good = computed<number[]>(() =>
  samples.value.map((x) => x.ms).filter((ms) => ms > 0),
);
const avg = computed(() =>
  good.value.length
    ? Math.round(good.value.reduce((a, b) => a + b, 0) / good.value.length) +
      " ms"
    : "—",
);
const diff = computed(() =>
  good.value.length >= 2
    ? Math.max(...good.value) - Math.min(...good.value) + " ms"
    : "—",
);
const flags = [
  ["dc", "数据中心"],
  ["vpn", "VPN 标记"],
  ["proxy", "代理标记"],
  ["tor", "Tor 标记"],
  ["mobile", "移动网络"],
];
function signal(key: string) {
  const a = report.value[key],
    b = report.value.second?.[key];
  if (a != null && b != null && a !== b) return "有分歧";
  if (a == null && b == null) return "未知";
  return a || b ? "是" : "否";
}
const title = computed(() => {
  const r = report.value;
  if (!r.ip) return r.error ? "出口查询失败" : "待检测";
  if (
    ["vpn", "proxy", "tor"].some((k) => r[k] || r.second?.[k]) ||
    r.second?.anonymous
  )
    return "发现匿名网络标记";
  if (r.risk == null && r.second?.risk == null) return "暂无风险评分";
  return r.risk || r.second?.risk ? "存在风险信号" : "已返回的风险分为 0";
});
const sameIP = computed(() =>
  report.value.ip
    ? props.nodes.filter(
        (n) =>
          n.id !== chosen.value && props.reports[n.id]?.ip === report.value.ip,
      ).length
    : 0,
);
watch([chosen, () => report.value.ip], () => (reveal.value = false));
watch(
  () => props.nodes,
  () => {
    if (!node.value) chosen.value = props.active || props.nodes[0]?.id || "";
  },
);
const qualityText = computed(() => {
  if (!samples.value.length) return "待检测";
  if (!good.value.length) return "本次请求均失败";
  return good.value.length === samples.value.length
    ? "全部请求成功"
    : "部分请求失败";
});
</script>
<template>
  <section class="stack linecheck">
    <div class="card space">
      <div class="row grow">
        <span class="square"><ScanLine /></span>
        <div class="grow">
          <h2>节点纯净度与线路质量</h2>
          <small>独立检测，不切换当前代理</small>
        </div>
      </div>
      <div class="row">
        <select
          v-model="chosen"
          :disabled="!!checking || tracing || !nodes.length"
        >
          <option v-if="!nodes.length" value="">请先导入节点</option>
          <option v-for="n in nodes" :key="n.id" :value="n.id">
            {{ n.name }}{{ n.id === active ? " · 当前选择" : "" }}
          </option>
        </select>
        <button
          class="primary"
          :disabled="!node || !!checking || locked || tracing"
          @click="node && $emit('inspect', node)"
        >
          <LoaderCircle class="spin" v-if="checking" /><Activity v-else />{{
            checking ? "检测中…" : samples.length ? "重新检测" : "开始检测"
          }}
        </button>
      </div>
    </div>
    <div class="card review">
      <div class="space">
        <h2><ShieldCheck />出口 IP 评估</h2>
        <small>{{
          report.time
            ? "上次查询 " + new Date(report.time).toLocaleString()
            : "IPQuery · 实时查询"
        }}</small>
      </div>
      <div class="report-grid">
        <div class="rating">
          <small>风险分 · 0–100，越低越好</small>
          <div class="dualScore">
            <div>
              <strong>{{ report.risk ?? "—" }}</strong><small>IPQuery</small>
            </div>
            <div v-if="extra">
              <strong>{{ report.second?.risk ?? "—" }}</strong><small
                >ProxyCheck</small
              >
            </div>
          </div>
          <b>{{ title }}</b><small>0 不代表绝对纯净，— 表示未知</small>
        </div>
        <div class="details">
          <div class="setting">
            <span><Flag :code="report.code" />出口位置</span
            ><b class="cut">{{ place(report) || "—" }}</b>
          </div>
          <div class="setting">
            <span><Globe2 />出口 IP</span
            ><button
              class="link mono"
              :disabled="!report.ip"
              @click="reveal = !reveal"
            >
              {{
                !report.ip
                  ? "—"
                  : reveal
                    ? report.ip
                    : report.ip.includes(":")
                      ? "IPv6 · 已隐藏"
                      : "IPv4 · 已隐藏"
              }}<EyeOff v-if="reveal" /><Eye v-else />
            </button>
          </div>
          <div class="setting">
            <span>运营商</span
            ><b class="cut" :title="report.org || report.isp">{{
              report.org || report.isp || "—"
            }}</b>
          </div>
          <div class="setting">
            <span>自治系统</span><b>{{ report.asn || "—" }}</b>
          </div>
        </div>
      </div>
      <div class="flags metrics3">
        <div>
          <small>网络类型</small><b>{{ lineType(report) }}</b>
        </div>
        <div>
          <small>IP 登记地 · RIPEstat</small
          ><b>{{ country(report.registry) }}</b>
        </div>
        <div>
          <small>登记地与出口地区对比</small><b>{{ registration(report) }}</b>
        </div>
      </div>
      <small v-if="report.ip" class="reportNote"
        >定位来源：{{ report.source }} ·
        {{
          sameIP
            ? "另有 " + sameIP + " 个节点上次检测到相同出口 IP"
            : "未发现与已测节点相同的出口 IP"
        }}<template v-if="report.secondError">
          · ProxyCheck：{{ report.secondError }}</template
        ><template v-if="report.registryError">
          · RIPEstat：{{ report.registryError }}</template
        ></small
      >
      <div v-if="report.error" class="notice bad">
        {{ report.error }}，未获取到的指标均为未知。
      </div>
      <div class="flags">
        <div v-for="[key, label] of flags" :key="key">
          <small>{{ label }}</small><b
            :class="{ blue: signal(key) === '是' }"
            >{{ signal(key) }}</b
          >
        </div>
      </div>
    </div>
    <div class="card review">
      <div class="space">
        <h2><Activity />线路质量</h2>
        <div class="row">
          <small>{{
            report.sampleTime
              ? (report.sampleMode || "内核延迟") +
                " · " +
                new Date(report.sampleTime).toLocaleString()
              : "3 次 HTTPS 延迟检测"
          }}</small><span class="chip">{{ qualityText }}</span>
        </div>
      </div>
      <div class="flags metrics3">
        <div>
          <small>{{
            report.cold ? "复用请求平均延迟" : "平均延迟"
          }}</small><b>{{ avg }}</b>
        </div>
        <div>
          <small>波动范围（最高 − 最低）</small><b>{{ diff }}</b>
        </div>
        <div>
          <small>请求成功</small
          ><b>{{
            samples.length ? good.length + " / " + samples.length : "—"
          }}</b>
        </div>
      </div>
      <small v-if="report.cold"
        >首次 HTTPS · {{ report.cold }} ms（含握手，不计入复用平均值）</small
      >
      <div v-if="samples.length" class="row">
        <small v-for="(s, i) in samples" :key="i" :class="s.ms ? 'good' : 'bad'"
          >第 {{ i + 1 }} 次 · {{ s.ms ? s.ms + " ms" : s.reason }}</small
        >
      </div>
    </div>
    <div class="card review">
      <div class="space">
        <h2><MapPin />逐跳线路 · 本机到节点入口</h2>
        <div class="row">
          <small>{{ traceStatus }}</small>
          <button class="link" v-if="rows.length" @click="showHops = !showHops">
            {{ showHops ? "隐藏 IP" : "显示 IP" }}
          </button>
          <button
            class="outline"
            v-if="tracing"
            :disabled="stopping"
            @click="stopTrace"
          >
            <LoaderCircle class="spin" />{{ stopping ? "停止中" : "停止追踪" }}
          </button>
          <button
            class="light"
            v-else
            :disabled="!node || !!checking || locked"
            @click="runTrace"
          >
            <ScanLine />{{ rows.length ? "重新追踪" : "开始追踪" }}
          </button>
        </div>
      </div>
      <label class="traceOpt"
        ><input
          type="checkbox"
          v-model="lookup"
          :disabled="tracing"
        />查询运营商与位置<small
          >勾选后直连 IPQuery 查询公网跳点
          IP（含可见节点入口），不提交内网地址或节点凭据。</small
        ></label
      >
      <div class="notice" v-if="traceError">{{ traceError }}</div>
      <div v-if="rows.length && queried" class="row traceSummary">
        <b>已识别国内网络</b>
        <span class="chip" v-for="name in networks" :key="name">{{
          name
        }}</span>
        <small v-if="!networks.length">{{
          tracing ? "等待查询" : "未识别到国内三网，不能据此排除经过这些线路"
        }}</small>
      </div>
      <div v-if="rows.length" class="traceTable">
        <div class="hop titles">
          <span>跳数</span><span>地址</span><span>耗时 · ms</span
          ><span>运营商 / ASN</span><span>估算位置</span>
        </div>
        <div class="hop" v-for="r in rows" :key="r.index">
          <b>{{ r.index }}</b>
          <span>{{
            !r.ip
              ? "未响应"
              : showHops
                ? r.ip
                : r.public
                  ? "公网 IP"
                  : "内网 / 保留"
          }}</span>
          <span>{{
            r.times
              .map((v: number | null) => (v == null ? "*" : v === 0 ? "<1" : v))
              .join(" / ") || "—"
          }}</span>
          <span
            >{{
              provider(r.geo) ||
              (r.public ? (queried ? "未知" : "未查询") : "—")
            }}<small v-if="asn(r.geo)">AS{{ asn(r.geo) }}</small></span
          >
          <span>{{
            r.geo ? place({ ...r.geo, ip: r.ip }) || "未知" : "—"
          }}</span>
        </div>
      </div>
      <small
        >Android 系统 ping 追踪，每跳一次，耗时可能包含进程启动开销，受设备权限影响，最多 30
        跳。星号表示该次无响应，不等于业务丢包。仅显示本机去程；域名取一次解析结果，实际代理可能走不同地址或路径。运营商按响应
        IP 归属推测，不代表完整路由、回程或出口之后的线路。</small
      >
    </div>
    <p>
      经节点访问 IPQuery（备用 IPwho.is）和 www.gstatic.com。{{
        extra
          ? "将出口 IP 交由 ProxyCheck 评估网络类型和风险、RIPEstat 查询登记地。两家风险分各自独立，不合并。"
          : "扩展查询已关闭。"
      }}家宽为网络类型推断，不代表独享；登记地不同仅提示疑似广播
      IP，不能证明实际路由。结果仅在本次运行中保留。
    </p>
  </section>
</template>
<style scoped>
.traceOpt {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  cursor: pointer;
}
.traceOpt input {
  appearance: auto;
  accent-color: var(--brand);
  width: 16px;
  height: 16px;
}
.traceOpt small {
  flex: 1;
  min-width: 230px;
}
.traceTable {
  max-height: 390px;
  overflow: auto;
}
.hop {
  display: grid;
  grid-template-columns: 40px 1.1fr 1fr 1.3fr 1fr;
  gap: 10px;
  padding: 11px;
  align-items: center;
  border-top: 1px solid var(--border);
  font-size: 13px;
  overflow-wrap: anywhere;
}
.hop.titles {
  position: sticky;
  top: 0;
  background: var(--fade);
  color: var(--sub);
}
.hop small {
  display: block;
}
.traceSummary {
  flex-wrap: wrap;
}

.rating {
  padding: 10px;
  text-align: center;
}
.linecheck select {
  min-width: 150px;
  max-width: 232px;
}
.review {
  display: grid;
  gap: 16px;
}
.reportNote {
  line-height: 1.6;
}
.dualScore {
  display: flex;
  gap: 16px;
}
.dualScore > div {
  display: grid;
}
.report-grid {
  display: grid;
  grid-template-columns: minmax(222px, 1fr) minmax(0, 1.7fr);
  gap: 25px;
}
.rating {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  background: linear-gradient(135deg, var(--light), var(--fade));
  border-radius: 14px;
}
.rating strong {
  font-size: 44px;
  color: var(--brand);
}
.details {
  min-width: 0;
}
.details .setting span {
  flex: none;
}
.details .mono {
  white-space: normal;
  word-break: break-all;
}
.flags {
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 10px;
}
.flags > div {
  display: grid;
  gap: 6px;
  background: var(--fade);
  padding: 13px 16px;
  border-radius: 10px;
}
.metrics3 {
  grid-template-columns: 1fr 1.25fr 1fr;
}
.metrics3 b {
  font-size: 16px;
}
</style>
