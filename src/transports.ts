import type { Obj, NodeInfo } from "./nodes";

function map(x: unknown): Obj {
  return x && typeof x === "object" && !Array.isArray(x) ? (x as Obj) : {};
}
function str(x: unknown) {
  return String(x ?? "").trim();
}
export function flag(x: unknown) {
  return /^(1|true|yes|on)$/i.test(str(x));
}
function alias(x: Obj, ...keys: string[]) {
  for (const k of keys) if (x[k] != null && x[k] !== "") return x[k];
}
export function unverified(x: Obj) {
  return [
    "skip-cert-verify",
    "skipCertVerify",
    "allowInsecure",
    "insecure",
    "allow-insecure",
  ].some((k) => flag(x[k]));
}
function reality(x: Obj) {
  const a = map(x["reality-opts"] ?? x.realitySettings ?? x.reality);
  const pub = str(
    alias(a, "public-key", "publicKey", "pbk", "password") ??
      alias(x, "pbk", "public-key", "publicKey"),
  )
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");
  const rawSid =
    alias(a, "short-id", "shortId", "shortID", "sid") ??
    alias(x, "sid", "short-id", "shortId");
  const sid = str(rawSid);
  const opts: Obj = { "public-key": pub, "short-id": sid };
  if (flag(a["support-x25519mlkem768"])) opts["support-x25519mlkem768"] = true;
  return opts;
}
const xfields =
  "path host mode headers no-grpc-header no-sse-header sc-max-buffered-posts sc-stream-up-server-secs x-padding-bytes x-padding-obfs-mode x-padding-key x-padding-header x-padding-placement x-padding-method uplink-http-method session-placement session-key session-table session-length seq-placement seq-key uplink-data-placement uplink-data-key uplink-chunk-size sc-max-each-post-bytes sc-min-posts-interval-ms max-receive-buffer-per-stream reuse-settings download-settings".split(
    " ",
  );
const reuse =
  "max-concurrency max-connections c-max-reuse-times h-max-request-times h-max-reusable-secs h-keep-alive-period".split(
    " ",
  );
function pick(input: Obj, fields: string[]) {
  const names = new Map(fields.map((k) => [k.replaceAll("-", ""), k]));
  const out: Obj = {};
  for (const [k, val] of Object.entries(input)) {
    const key =
      names.get(
        k
          .toLowerCase()
          .replace(/[-_]/g, "")
          .replace(/^sessionid/, "session"),
      ) || (k.toLowerCase() === "xmux" ? "reuse-settings" : "");
    if (key && val != null) out[key] = val;
  }
  return out;
}
function decodeExtra(x: any): Obj {
  if (!x) return {};
  if (typeof x === "string") {
    try {
      return map(JSON.parse(x));
    } catch {
      try {
        return map(JSON.parse(decodeURIComponent(x)));
      } catch {
        throw Error("XHTTP extra 不是有效 JSON");
      }
    }
  }
  return map(x);
}
function xhttp(raw: Obj, down = false): Obj {
  const input = { ...raw, ...decodeExtra(raw.extra) };
  const out = pick(
    input,
    down
      ? [
          "path",
          "host",
          "headers",
          "max-receive-buffer-per-stream",
          "reuse-settings",
        ]
      : xfields,
  );
  if (out["reuse-settings"])
    out["reuse-settings"] = pick(map(out["reuse-settings"]), reuse);
  if (out["download-settings"]) {
    const d = map(out["download-settings"]),
      o = map(d.xhttpSettings ?? d.splithttpSettings ?? d["xhttp-opts"]);
    const sec = map(d.realitySettings ?? d.tlsSettings);
    const opts = xhttp({ ...d, ...o }, true);
    const server = str(d.server || d.address).replace(/^\[|\]$/g, "");
    if (server) opts.server = server;
    if (d.port) opts.port = Number(d.port);
    if (d.tls != null || d.security != null)
      opts.tls = flag(d.tls) || ["tls", "reality"].includes(d.security);
    const sni = str(d.servername || d.serverName || d.sni || sec.serverName);
    if (sni) opts.servername = sni;
    if (d.alpn || sec.alpn) opts.alpn = d.alpn || sec.alpn;
    if (d.fingerprint) opts.fingerprint = d.fingerprint;
    if (d["client-fingerprint"] || sec.fingerprint)
      opts["client-fingerprint"] = d["client-fingerprint"] || sec.fingerprint;
    if (d["reality-opts"] || d.realitySettings || d.security === "reality") {
      opts["reality-opts"] = reality(d);
      opts.tls = true;
      opts["client-fingerprint"] ||= "chrome";
    }
    out["download-settings"] = opts;
  }
  if (!down) {
    out.path ||= "/";
    out.mode = str(out.mode || "auto").toLowerCase();
  }
  return out;
}
export function vless(n: Obj): Obj {
  const x = { ...n },
    sec = str(n.security).toLowerCase();
  const network = str(n.network || n.transport?.type || "tcp").toLowerCase();
  const net: string =
    (
      {
        raw: "tcp",
        none: "tcp",
        splithttp: "xhttp",
        "split-http": "xhttp",
        websocket: "ws",
        http2: "h2",
      } as Obj
    )[network] || network;
  x.network = net;
  const r = map(n.realitySettings ?? n["reality-opts"] ?? n.reality);
  if (
    sec === "reality" ||
    n["reality-opts"] ||
    n.realitySettings ||
    n.pbk ||
    r.publicKey ||
    n.publicKey
  ) {
    x["reality-opts"] = reality(n);
    x["spider-x"] = n["spider-x"] || r.spiderX || r["spider-x"];
    x["mldsa65-verify"] =
      n["mldsa65-verify"] || r.mldsa65Verify || r["mldsa65-verify"];
    x.tls = true;
    x["client-fingerprint"] = str(
      n["client-fingerprint"] || n.fp || r.fingerprint || "chrome",
    ).toLowerCase();
  }
  if (sec === "tls") x.tls = true;
  x.servername = str(
    n.servername ||
      n.serverName ||
      n.sni ||
      r.serverName ||
      n.tlsSettings?.serverName,
  );
  if (n.flow === "none") delete x.flow;
  if (x.encryption === "none") delete x.encryption;
  if (typeof n.alpn === "string")
    x.alpn = n.alpn
      .split(",")
      .map((v: string) => v.trim())
      .filter(Boolean);
  if (net === "xhttp") {
    const opts = map(
      n["xhttp-opts"] ??
        n["splithttp-opts"] ??
        n.xhttpSettings ??
        n.splithttpSettings ??
        n.transport,
    );
    x["xhttp-opts"] = xhttp({
      path: n.path,
      host: n.host,
      mode: n.mode,
      extra: n.extra,
      ...opts,
    });
    const d = map(x["xhttp-opts"]["download-settings"]);
    const original = map(
      opts["download-settings"] ??
        opts.downloadSettings ??
        decodeExtra(n.extra || opts.extra).downloadSettings,
    );
    if (unverified(original) || unverified(map(original.tlsSettings)))
      x.insecure = true;
    if (d["reality-opts"] && !d["reality-opts"]["public-key"])
      throw Error("下载线路缺少 REALITY 公钥");
  }
  if (net === "httpupgrade") {
    x.network = "ws";
    x["ws-opts"] = {
      path: n.path || "/",
      ...(n.host ? { headers: { Host: n.host } } : {}),
      ...n["ws-opts"],
      "v2ray-http-upgrade": true,
    };
  }
  if (net === "h2" && !n["h2-opts"])
    x["h2-opts"] = {
      path: n.path || "/",
      ...(n.host ? { host: [n.host] } : {}),
    };
  if (net === "http" && !n["http-opts"])
    x["http-opts"] = {
      path: [n.path || "/"],
      ...(n.host ? { headers: { Host: [n.host] } } : {}),
    };
  return x;
}
export function issue(cfg: Obj): string {
  if(cfg.type==="hysteria2"&&cfg.fingerprint){
    const pin=String(cfg.fingerprint);
    if(pin.includes(","))return "多枚证书指纹，请编辑节点并获取当前指纹后选用";
    if(!/^[0-9a-f]{64}$/i.test(pin.replaceAll(":","")))return "指纹格式不正确，请编辑节点并核对证书";
  }
  if (cfg.type !== "vless") return "";
  if (
    cfg.network &&
    !["ws", "grpc", "http", "h2", "xhttp", "tcp"].includes(cfg.network)
  )
    return "内核不支持此传输方式";
  if (cfg.network === "xhttp" && !cfg["xhttp-opts"])
    return "旧版未保留 XHTTP 参数，请更新订阅或重新导入";
  for (const c of [cfg, cfg["xhttp-opts"]?.["download-settings"]]) {
    const r = c?.["reality-opts"];
    if (!r) continue;
    if (!/^[\w-]{43}$/.test(r["public-key"] || ""))
      return "REALITY 公钥缺失或格式有误";
    if (!/^(?:[0-9a-f]{2}){0,8}$/i.test(String(r["short-id"] ?? "")))
      return "REALITY Short ID 格式有误";
  }
  return "";
}
export function protocol(n: NodeInfo) {
  return n.cfg.type.toUpperCase() + (n.cfg["reality-opts"] ? " + REALITY" : "");
}
export function transportName(n: NodeInfo) {
  const c = n.cfg;
  if (c.type !== "vless") return c.network?.toUpperCase?.() || "";
  return c["ws-opts"]?.["v2ray-http-upgrade"]
    ? "HTTPUpgrade"
    : String(c.network || "tcp").toUpperCase();
}
export function isV6(c: Obj) {
  return [c.server, c["xhttp-opts"]?.["download-settings"]?.server].some(
    (s) => typeof s === "string" && s.includes(":"),
  );
}
export function endpoint(c: Obj) {
  return (
    (String(c.server).includes(":") ? "[" + c.server + "]" : c.server) +
    ":" +
    c.port
  );
}
export function eligible(n: NodeInfo) {
  const c = n.cfg;
  if (
    c.type !== "vless" ||
    c.fingerprint ||
    c["xhttp-opts"]?.["download-settings"]?.fingerprint
  )
    return false;
  return [
    "tcp",
    "grpc",
    "xhttp",
    ...(c["reality-opts"] ? [] : ["ws"]),
  ].includes(c.network || "tcp");
}
export function engineFor(n: NodeInfo, mode: string) {
  return eligible(n) &&
    (mode === "xray" || (mode === "auto" && n.cfg.network === "xhttp"))
    ? "xray"
    : "mihomo";
}
