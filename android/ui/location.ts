import type { Obj } from "./nodes";
const names = new Intl.DisplayNames(["zh-CN"], { type: "region" });
export function place(r?: Obj) {
  if (!r?.ip) return "";
  const code = String(r.code || "").toUpperCase();
  const country = /^[A-Z]{2}$/.test(code) ? names.of(code) : r.country;
  return [
    ...new Set(
      [country, r.city || r.region].filter((x) => typeof x === "string" && x),
    ),
  ].join(" · ");
}
export function country(code?: string) {
  return code && /^[A-Z]{2}$/.test(code) ? names.of(code) || code : "未知";
}
export function lineType(r?: Obj) {
  if (!r?.ip) return "待识别";
  const net = r.second?.type;
  if (net === "Residential" && (r.dc || r.second?.dc)) return "类型有分歧";
  if (net === "Hosting" || r.dc || r.second?.dc) return "机房";
  if (net === "Wireless" || r.mobile) return "移动 / 无线";
  if (net === "Residential")
    return r.proxy || r.second?.proxy ? "疑似家宽代理" : "疑似家宽";
  if (net === "Business") return "企业网络";
  return "类型未知";
}
export function registration(r?: Obj) {
  if (!r?.registry || !r.code || !/^[A-Z]{2}$/.test(r.code))
    return "登记地未知";
  if (r.second?.country && r.second.country !== r.code) return "定位有分歧";
  return r.registry === r.code ? "登记地一致" : "疑似广播 IP";
}
export function netLabel(r?: Obj) {
  if (!r?.ip || !r?.extra) return "";
  const type = lineType(r);
  return (
    (type === "类型未知" ? "" : type) +
    (registration(r) === "疑似广播 IP"
      ? (type === "类型未知" ? "" : " · ") + "疑似广播 IP"
      : "")
  );
}
