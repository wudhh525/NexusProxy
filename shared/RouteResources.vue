<script setup lang="ts">
import { computed } from "vue";
import { ChevronDown, Database } from "lucide-vue-next";
import catalog from "./routeSets.json";
const props = defineProps<{
  pack: Record<string, any>;
  counts?: Record<string, number>;
  active: boolean;
  running: boolean;
  locked: boolean;
  mode: string;
  checked: number;
}>();
const compact = defineModel<boolean>("compact", { required:true });
const serviceIPs = defineModel<boolean>("serviceIPs", { required:true });
const auto = defineModel<boolean>("auto", { required:true });
const loaded = computed(() => Object.keys(props.counts || {}).length);
const pretty = (n?: number) => n == null ? "—" : n.toLocaleString("zh-CN");
const humanSize = (n?:number) => !n ? "—" : n<1024 ? n+" B" : (n/1024).toFixed(1)+" KiB";
const checkTime = computed(() => props.checked ? new Date(props.checked).toLocaleString("zh-CN", {hour12:false}) : "");
</script>
<template>
  <div class="resourcePolicy">
    <div class="resourceOption">
      <div><b>境外域名范围</b>
        <small>{{ compact ? "精简：Google、GFW 和 GreatFire。未命中仍按当前预设处理。" : "完整：使用 GeoSite 境外域名库，覆盖面更广。" }}</small>
      </div>
      <select v-model="compact" :disabled="locked" aria-label="境外域名范围">
        <option :value="false">完整名单</option><option :value="true">精简名单</option>
      </select>
    </div>
    <div class="resourceOption">
      <div><b>境外服务 IP 走代理</b>
        <small>补充 Telegram、Google、Meta、X 和 Netflix 的已知 IP 段。国内命中优先，不额外查 DNS。</small>
      </div>
      <button class="toggle" :class="{checked:serviceIPs}" role="switch" aria-label="境外服务 IP 走代理"
        :disabled="locked" :aria-checked="serviceIPs" @click="serviceIPs=!serviceIPs"><i/></button>
    </div>
    <small class="policyHint" v-if="mode!=='rule' || !active || running">{{
      mode!=='rule' || !active ? "以上两项仅在「绕过大陆」和「境外名单」生效。" : "修改名单范围或 IP 选项前请断开。更新资源无需断开。"
    }}</small>
    <div class="resourceOption">
      <div><b>自动更新规则</b><small>在前台空闲时每天检查一次，失败保留原规则。{{checkTime ? "上次成功："+checkTime : ""}}</small></div>
      <button class="toggle" :class="{checked:auto}" role="switch" aria-label="自动更新规则"
        :aria-checked="auto" @click="auto=!auto"><i/></button>
    </div>
    <details>
      <summary><Database :size="16"/>资源详情 <span>{{ running ? (counts ? "内核已加载 "+loaded+" / "+catalog.sets.length : "等待读取内核") : catalog.sets.length+" 个资源" }}</span><ChevronDown :size="16"/></summary>
      <div class="listHead"><span>资源</span><span>本地条数</span><span>内核回读</span></div>
      <div v-for="s in catalog.sets" :key="s.id" class="resourceLine">
        <span :title="s.path">{{s.title}}<small>{{humanSize(pack.sizes?.[s.id])}}</small></span><span>{{pretty(pack[s.key])}}</span>
        <span :class="counts?.[s.id] ? counts[s.id]===pack[s.key]?'good':'bad' : ''">{{pretty(counts?.[s.id])}}</span>
      </div>
      <small>只加载所需资源。「—」表示未加载或未取得回读；已加载不代表当前流量命中。网段数不是 IP 总数。</small>
    </details>
  </div>
</template>
<style scoped>
.resourcePolicy{margin:12px 0;border-top:1px solid var(--border)}
.resourceOption{display:flex;align-items:center;justify-content:space-between;gap:16px;padding:13px 0}
.resourceOption+.resourceOption{border-top:1px solid var(--border)}
.resourceOption b{font-size:14px}
.resourceOption select,.resourceOption button{flex-shrink:0;width:auto}
.resourceOption button.toggle{width:38px}
.resourceOption select{min-width:102px;font-size:13px}
.resourcePolicy small{display:block;line-height:1.6;margin-top:3px;font-size:12px;color:var(--sub)}
.resourcePolicy .policyHint{color:var(--brand);margin:0 0 5px}
details{border-radius:11px;background:var(--fade);padding:0 13px}
details[open]{padding-bottom:12px}
summary{display:flex;align-items:center;gap:7px;font-size:14px;font-weight:600;padding:12px 0;cursor:pointer}
summary span{margin-left:auto;font-size:12px;color:var(--sub);font-weight:400}
summary svg{color:var(--brand);flex:none}
details[open] summary svg:last-child{transform:rotate(180deg)}
.listHead,.resourceLine{display:grid;grid-template-columns:1.45fr 1fr 1fr;gap:5px;padding:7px 0;font-variant-numeric:tabular-nums;font-size:13px}
.listHead{color:var(--sub);font-size:12px}
.resourceLine{border-top:1px solid var(--border);align-items:center}
.resourceLine small{font-size:11px;margin-top:1px}
.resourceLine span:not(:first-child),.listHead span:not(:first-child){text-align:right}
@media(max-width:520px){.resourceOption{gap:9px}.resourceOption select{max-width:110px}details{padding:0 9px}.resourceLine{font-size:12px}}
</style>
