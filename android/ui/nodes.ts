import { canonical } from "../../shared/share";
import { parseDocument, visit, isScalar } from "yaml";
import { vless, unverified, endpoint } from "./transports";
export type Obj = Record<string, any>;
export type NodeInfo = {
  id: string;
  name: string;
  source: string;
  cfg: Obj;
  key: string;
  star: boolean;
  ping?: number;
  latency?: { cold: number };
  time?: number;
  certNotice?: boolean;
  speed?: number;
  speedTime?: number;
  regionCode?: string;
  regionTime?: number;
  matchedPin?: string;
  speedMB?: number;
  alternate?: boolean;
  origin?: { name: string; cfg: Obj };
  speedError?: string;
  failure?: string;
  testedWith?: string;
};
export type Sub = {
  id: string;
  name: string;
  url: string;
  time: number;
  usage: string;
  etag?:string;
  count?:number;
};
export type Route = {
  kind: string;
  value: string;
  target: string;
  enabled?: boolean;
};
export type Prefs = {
  mtu:number;boot:boolean;exclude:string;includeApps:string;onlyApps:boolean;whiteWebProxy:boolean;dnsMode:"core"|"mapped";
  nodes: NodeInfo[];
  subs: Sub[];
  rules: Route[];
  selected: string;
  mode: string;
  policy: string;
  system: boolean;
  port: number;
  dark: boolean;
  ipv6: boolean;
  autoLocation: boolean;
  aiTarget: string;
  aiBackup: string;
  aiHealth: string;
  globalAI: boolean;
  chinaRules: boolean;
  worldList: boolean;
  compactWorld: boolean;
  serviceIPs: boolean;
  tcpRace: boolean;
  cnLookup:"local"|"proxy"|"real";
  autoCheck:boolean;autoCore:boolean;checkedAt:number;
  autoRules:boolean;autoSubs:boolean;rulesAt:number;subsAt:number;
  hotkeys: string[];
  extraLookup: boolean;
  keepAlive: boolean;
  realDelay: boolean;
  latencyVersion: number;
  downloadMB: number;
  hyMtu: number;
  interval: number;
  tolerance: number;
  unmatched: string;
  engine: string;
};
export const id = () =>
  "n-" +
  Array.from(crypto.getRandomValues(new Uint32Array(3)), (x) =>
    x.toString(16),
  ).join("-");
const decode = (v: string) => decodeURIComponent(v || "");
function b64(v: string) {
  return new TextDecoder("utf-8", { fatal: true }).decode(
    Uint8Array.from(
      atob(v.replace(/-/g, "+").replace(/_/g, "/").replace(/\s/g, "")),
      (c) => c.charCodeAt(0),
    ),
  );
}
const fields = new Set(
  "type server port username password cipher uuid alterId udp udp-mtu tls network xhttp-opts spider-x mldsa65-verify encryption ws-opts grpc-opts alpn flow servername sni fingerprint client-fingerprint reality-opts tfo congestion-controller udp-relay-mode reduce-rtt disable-sni heartbeat-interval up down obfs obfs-password ports hop-interval packet-encoding plugin plugin-opts http-opts h2-opts smux ip-version authenticated-length".split(
    " ",
  ),
);
function clean(n: Obj): Obj {
  const cfg: Obj = {};
  for (const k of Object.keys(n).sort()) {
    if (!fields.has(k) || n[k] == null || n[k] === "") continue;
    cfg[k] = n[k];
  }

  cfg.type = String(n.type).toLowerCase();
  if (cfg.type === "https") {
    cfg.type = "http";
    cfg.tls = true;
  }
  if (cfg.type === "hy2") cfg.type = "hysteria2";
  if (cfg.type === "socks") cfg.type = "socks5";
  if (
    ![
      "ss",
      "socks5",
      "http",
      "vless",
      "vmess",
      "trojan",
      "hysteria2",
      "tuic",
    ].includes(cfg.type)
  )
    throw Error();
  cfg.server = String(n.server ?? "")
    .trim()
    .replace(/^\[|\]$/g, "");
  cfg.port = Number(n.port);
  if (cfg.type === "hysteria2") {
    cfg.server = serverHost(cfg.server);
    if (!cfg.sni && cfg.servername) cfg.sni = cfg.servername;
    if (cfg.ports) {
      cfg.ports = portList(String(cfg.ports));
      if (!n.port) cfg.port = Number(cfg.ports.split(/[,-]/)[0]);
    } else if (n.port == null) cfg.port = 443;
    if (cfg["udp-mtu"] != null) {
      const mtu = Number(cfg["udp-mtu"]);
      if (!mtu) delete cfg["udp-mtu"];
      else if (Number.isInteger(mtu) && mtu >= 512 && mtu <= 9000)
        cfg["udp-mtu"] = mtu;
      else throw Error();
    }
    const pin = n.pinSHA256 || n["pin-sha256"] || n.pinsha256 || n.fingerprint;
    if (pin) {
      const raw = String(pin).trim();
      try { cfg.fingerprint = shaPin(raw); }
      catch { cfg.fingerprint = raw || "invalid"; } // retain the source constraint, blocked until repaired
    }
  }
  if (
    !cfg.server ||
    /[\s/@?#\\]/.test(cfg.server) ||
    !Number.isInteger(cfg.port) ||
    cfg.port < 1 ||
    cfg.port > 65535
  )
    throw Error();
  for (const k of [
    "username",
    "password",
    "uuid",
    "cipher",
    "servername",
    "sni",
  ])
    if (cfg[k] != null) cfg[k] = String(cfg[k]);
  if (["vless", "vmess", "tuic"].includes(cfg.type) && !cfg.uuid) throw Error();
  if (["ss", "trojan", "hysteria2", "tuic"].includes(cfg.type) && !cfg.password)
    throw Error();
  if (cfg.type === "ss" && !cfg.cipher) throw Error();
  if (cfg.type === "vmess") {
    cfg.alterId = Number(cfg.alterId || 0);
    cfg.cipher ||= "auto";
  }
  if (cfg.plugin && !["obfs", "v2ray-plugin"].includes(cfg.plugin))
    throw Error();
  return cfg;
}
function transport(
  n: Obj,
  net: string,
  host: string,
  path: string,
  service: string,
) {
  if (net && net !== "tcp" && net !== "none") n.network = net;
  if (net === "ws")
    n["ws-opts"] = {
      path: path || "/",
      ...(host ? { headers: { Host: host } } : {}),
    };
  if (net === "grpc")
    n["grpc-opts"] = { "grpc-service-name": service || path || "" };
  return n;
}
export function serverHost(raw: string) {
  const s = raw.trim().replace(/^\[(\d+(?:\.\d+){3})\]$/, "$1");
  if (/^\d+(?:\.\d+){3}$/.test(s)) {
    if (s.split(".").some(part => part.length > 3 || Number(part)>255)) throw Error("IPv4 地址有误");
    return s.split(".").map(Number).join(".");
  }
  if (!s || /[\s/@?#\\%]/.test(s))
    throw Error("服务器只填域名或 IP，端口单独填写");
  try {
    if (s.includes(":")) {
      const addr = s.startsWith("[") && s.endsWith("]") ? s.slice(1, -1) : s;
      const u = new URL("http://[" + addr + "]/");
      return u.hostname.slice(1, -1);
    }
    const host = new URL("https://" + s + "/").hostname;
    if (
      host.length > 253 ||
      host
        .replace(/\.$/, "")
        .split(".")
        .some(
          (v) => !/^([a-z0-9_]|[a-z0-9_][a-z0-9_-]{0,61}[a-z0-9_])$/i.test(v),
        )
    )
      throw Error();
    return host;
  } catch {
    throw Error("服务器地址格式不正确，IPv6 可带或不带方括号");
  }
}
export function portList(raw: string) {
  const s = raw.replace(/\s/g, "");
  if (
    !s ||
    s.length > 256 ||
    !s.split(",").every((part) => {
      if (!/^\d{1,5}(-\d{1,5})?$/.test(part)) return false;
      const [lo, hi = lo] = part.split("-").map(Number);
      return lo >= 1 && lo <= hi && hi <= 65535;
    })
  )
    throw Error("端口应为 1–65535，跳端口示例：443,5000-5010");
  return s;
}
export function shaPin(s: string) {
  const items = s.replace(/%2c/ig,",").split(/[,，;；\n]/);
  if(items.length>32)throw Error("证书指纹最多 32 枚");
  return [...new Set(items.map(onePin))].join(",");
}
function onePin(s: string) {
  const raw = s.trim().replace(/^sha-?256[:/]/i,"");
  const pin = raw.replace(/:/g, "").toLowerCase();
  if (/^[a-zA-Z0-9+/_-]{43}=?$/.test(raw)) {
    const data = atob(raw.replace(/-/g,"+").replace(/_/g,"/"));
    if (data.length === 32) return Array.from(data,c=>c.charCodeAt(0).toString(16).padStart(2,"0")).join("");
  }
  if (!/^[0-9a-f]{64}$/.test(pin))
    throw Error("请输入证书的 SHA-256 指纹（64 位十六进制，可带冒号）");
  return pin;
}
function hy2Line(body: string, name: string) {
  const split = body.slice(body.indexOf("://") + 3).split("?");
  const authority = split.shift()!.replace(/\/$/, "");
  const q = new URLSearchParams(split.join("?").replace(/&amp;/gi,"&"));
  const get = (...names: string[]) =>
    names.map((key) => q.get(key)).find(Boolean) || "";
  const at = authority.lastIndexOf("@");
  const password = at < 0 ? get("auth","password") : decode(authority.slice(0, at));
  if (!password) throw Error("缺少认证信息");
  const addr = decode(authority.slice(at + 1));
  const m = addr.match(/^(\[[^\]]+\]|[^:]+)(?::([\d,;-]+))?$/);
  if (!m) throw Error("地址或端口有误");
  const ports = portList((get("mport", "ports") || m[2] || "443").replace(/;/g,","));
  const pin = [...q.entries()].filter(([k,v])=>/^(pin-?sha256|fingerprint)$/i.test(k)&&v.trim())
    .map(([,v])=>v.trim().replace(/ *, */g,",").replace(/ /g,"+")).join(",");
  const n: Obj = {
    type: "hysteria2",
    server: serverHost(m[1]),
    name,
    password,
    port: Number(ports.split(/[,-]/)[0]),
    udp: true,
    sni: get("sni", "peer", "serverName", "servername"),
    obfs: get("obfs"),
    "obfs-password": get("obfs-password", "obfsPassword"),
    insecure: unverified(Object.fromEntries(q)),
  };
  if (pin) n.fingerprint = pin;
  if (/[,-]/.test(ports)) n.ports = ports;
  if (get("alpn")) n.alpn = get("alpn").split(",");
  if (get("udp-mtu")) n["udp-mtu"] = Number(get("udp-mtu"));
  if (get("ip-version")) n["ip-version"] = get("ip-version");
  return n;
}
export function originOf(n: NodeInfo) {
  return n.origin ?? { name: n.name, cfg: n.cfg };
}
export function keepCustom(old: NodeInfo, fresh: NodeInfo): NodeInfo {
  const next = { ...fresh, id: old.id, star: old.star };
  if (old.matchedPin && fresh.cfg.fingerprint===old.cfg.fingerprint &&
      fresh.cfg.server===old.cfg.server && fresh.cfg.port===old.cfg.port && fresh.cfg.sni===old.cfg.sni)
    next.matchedPin=old.matchedPin;
  if (!old.origin) return next;
  next.origin = { name: fresh.name, cfg: fresh.cfg };
  next.cfg = { ...fresh.cfg };
  if (old.origin.name !== old.name) next.name = old.name;
  for (const k of [
    "server",
    "port",
    "ports",
    "udp-mtu",
    "ip-version",
    "sni",
    "fingerprint",
  ]) {
    if (old.cfg[k] === old.origin.cfg[k]) continue;
    if (old.cfg[k] == null) delete next.cfg[k];
    else next.cfg[k] = old.cfg[k];
  }
  return next;
}

// Non-HTTP schemes can be opaque URLs in WebView. Read the VLESS authority
// explicitly, including the port (even 443), and decode query parameters once.
function vlessLink(body: string) {
  const match = /^vless:\/\/([^@/?#\s]+)@(\[[^\]]+\]|[^:@/?#\s]+):(\d{1,5})\/?(?:\?(.*))?$/i.exec(body);
  if (!match) throw Error();
  return {
    protocol: "vless:", username: match[1], password: "", pathname: "",
    hostname: serverHost(match[2]), port: match[3],
    searchParams: new URLSearchParams(match[4] || ""),
  };
}
function line(raw: string, plain: string): Obj {
  if (raw.startsWith("nexusproxy://node/")) {
    const payload = raw.slice("nexusproxy://node/".length);
    if (!/^[a-zA-Z0-9_-]+$/.test(payload)) throw Error();
    const n = JSON.parse(b64(payload));
    if (!n || typeof n.name !== "string" || typeof n.type !== "string") throw Error();
    return n;
  }
  const hash = raw.indexOf("#");
  const body = hash < 0 ? raw : raw.slice(0, hash);
  const tag = hash < 0 ? "" : raw.slice(hash + 1);
  let name = tag;
  // A literal % in a remark must not invalidate the endpoint or its credentials.
  try { name = decode(tag); } catch { /* keep the original remark */ }
  if (/^(hy2|hysteria2):\/\//i.test(body)) return hy2Line(body, name);
  if (body.startsWith("vmess://")) {
    const s = JSON.parse(b64(body.slice(8)));
    return transport(
      {
        name: name || s.ps,
        type: "vmess",
        server: s.add,
        port: s.port,
        uuid: s.id,
        alterId: s.aid,
        cipher: s.scy,
        tls: s.tls === "tls",
        servername: s.sni || s.host,
        "client-fingerprint": s.fp,
        alpn: typeof s.alpn === "string" ? s.alpn.split(",").filter(Boolean) : s.alpn,
        insecure: s.allowInsecure || s.insecure,
      },
      s.net,
      s.host,
      s.path,
      s.path,
    );
  }
  if (body.startsWith("ss://")) {
    let x = body.slice(5).split("?")[0].replace(/\/$/, "");
    if (!x.includes("@")) x = b64(x);
    const cut = x.lastIndexOf("@"),
      user = decode(x.slice(0, cut)),
      auth = user.includes(":") ? user : b64(user);
    const a = new URL("ss://" + x.slice(cut + 1)),
      i = auth.indexOf(":");
    if (i <= 0 || body.includes("plugin=")) throw Error();
    return {
      name,
      type: "ss",
      server: a.hostname,
      port: a.port,
      cipher: auth.slice(0, i),
      password: auth.slice(i + 1),
      udp: true,
    };
  }
  if (!body.includes("://") && !body.includes("@")) {
    const match = body.match(/^(\[[^\]]+\]|[^:]+):(\d+)(?::([^:]*):(.*))?$/);
    if (!match) throw Error();
    return {
      name,
      type: plain,
      server: match[1],
      port: match[2],
      username: match[3],
      password: match[4],
    };
  }
  const u = /^vless:\/\//i.test(body)
    ? vlessLink(body)
    : new URL(body.includes("://") ? body : plain + "://" + body);
  const t = u.protocol.slice(0, -1),
    q = (k: string) => u.searchParams.get(k) || "";
  const query: Obj = Object.fromEntries(u.searchParams);
  const arg = (...ks: string[]) => ks.map(q).find(Boolean) || "";
  const n: Obj = {
    name,
    type: t,
    insecure: unverified(query),
    server: u.hostname,
    port: u.port || (t === "http" ? 80 : t === "https" ? 443 : 0),
  };
  const user = decode(u.username),
    pass = decode(u.password);
  if (["socks", "socks5", "http", "https"].includes(t)) {
    if (
      (u.pathname && u.pathname !== "/") ||
      [...u.searchParams.keys()].some(
        (k) =>
          !["allowInsecure", "insecure", "skip-cert-verify", "sni"].includes(k),
      )
    )
      throw Error();
    if (q("sni")) n.sni = q("sni");
    n.username = user;
    n.password = pass;
    if(t==="socks"&&user&&!pass&&!u.username.includes("%")){
      try{
        const auth=b64(user),sep=auth.indexOf(":");
        if(sep>=0){n.username=auth.slice(0,sep);n.password=auth.slice(sep+1)}
      }catch{ /* unencoded username */ }
    }
    return n;
  }
  if (t === "tuic" || t === "vless") n.uuid = user;
  if (t !== "vless") n.password = t === "tuic" ? pass : user;
  if (t === "vless" || t === "trojan") {
    n.tls = t === "trojan" || ["tls", "reality"].includes(q("security"));
    if (t === "vless") {
      n.flow = q("flow");
      n.security = q("security");
      n.servername = arg("sni", "serverName", "servername");
      n.pbk = arg("pbk", "publicKey", "public-key");
      n.sid = arg("sid", "shortId", "short-id");
      n["spider-x"] = arg("spx", "spiderX", "spider-x");
      n["mldsa65-verify"] = arg("pqv", "mldsa65Verify", "mldsa65-verify");
      n.path = q("path");
      n.host = q("host");
      n.mode = q("mode");
      n.extra = q("extra");
      n.encryption = q("encryption");
      n["packet-encoding"] = arg("packetEncoding", "packet-encoding");
      if (q("headerType") === "http" && ["tcp", "raw", ""].includes(q("type")))
        n.network = "http";
    } else n.sni = q("sni");
    n["client-fingerprint"] = arg(
      "fp",
      "client-fingerprint",
      "clientFingerprint",
    );
    transport(
      n,
      arg("type", "network").toLowerCase(),
      q("host"),
      q("path"),
      arg("serviceName", "service-name"),
    );
    if (t === "vless" && n.network === "grpc") {
      n["grpc-opts"]["grpc-mode"] = q("mode") || "gun";
      n["grpc-opts"].authority = q("authority");
    }
  } else {
    n.sni = q("sni") || q("peer");
    n.obfs = q("obfs");
    n["obfs-password"] = q("obfs-password");
    n["congestion-controller"] = q("congestion_control");
  }
  if (q("alpn")) n.alpn = q("alpn").split(",");
  n.udp = true;
  return n;
}
export function protocolCounts(nodes: NodeInfo[]) {
  const counts = new Map<string, number>();
  for (const {cfg} of nodes) counts.set(cfg.type, (counts.get(cfg.type) || 0) + 1);
  return [...counts].sort(([a], [b]) => Number(b === "vless") - Number(a === "vless"));
}
export function typeName(type: string) {
  return type === "hysteria2" ? "HY2" : type.toUpperCase();
}
// Split the original text, never the decoded path, XHTTP extra or display name.
// Clipboard bridges may fold CRLF into a space, a formatting mark or nothing.
const edge = /[\s\u200b\u200e\u200f\u2060]/;
function trimEdges(s: string) {
  let a = 0, b = s.length;
  while (a < b && edge.test(s[a])) a++;
  while (b > a && edge.test(s[b - 1])) b--;
  return s.slice(a, b);
}
function linkRows(s: string) {
  const rows: string[] = [];
  const scheme = /(?:vless|hysteria2|hy2|trojan|tuic|vmess|socks5?|ss|nexusproxy|https?):\/\//gi;
  for (const raw of s.split(/[\r\n\u0085\u2028\u2029]+/)) {
    let row = trimEdges(raw).replace(/^(?:[-*•]|\d+[.、)])\s*(?=[a-z0-9]+(?::|%3a))/i,"");
    if (/^[a-z0-9]+%3a%2f%2f/i.test(row)) {
      try { row = decode(row); } catch { /* report this row separately */ }
    }
    // Only normalize wrappers around known share schemes, never rewrite auth fields.
    row = row.replace(/(hysteria2|hy2|trojan|vless|vmess|ss|socks5?|tuic|nexusproxy):\\\/\\\//gi,"$1://")
      .replace(/^(?:HY2|Hysteria2|Trojan|VLESS)\s*[:：]\s*(?=(?:hy2|hysteria2|trojan|vless):\/\/)/i,"")
      .replace(/^<([a-z0-9]+:\/\/[^<>\s]+)>$/i,"$1")
      .replace(/^(?:\[[^\]]*\]\()([a-z0-9]+:\/\/\S+)\)$/i,"$1")
      .replace(/(hysteria2|hy2|trojan|vless):[\u200b\u2060]*\/[\u200b\u2060]*\/[\u200b\u2060]*/gi,"$1://");
    if (!row || row.startsWith("#")) continue;
    let start = 0, hash = row.indexOf("#");
    scheme.lastIndex = 0;
    for (let found; (found = scheme.exec(row));) {
      const pos = found.index;
      if (!pos) continue;
      if (!start && !/^[a-z0-9]+:\/\//i.test(row)) break;
      const separated = edge.test(row[pos - 1]);
      // A bare HTTP URL might be part of a path or remark, not another node.
      if (/^http/i.test(found[0]) && (!separated || !/^[^/?#\s]+:\d{1,5}(?:[/?#\s]|$)/.test(row.slice(scheme.lastIndex)))) continue;
      if (!separated) {
        // PC exports end with # followed by a percent-encoded tag. A second
        // literal scheme after that tag cannot be part of the encoded tag.
        if (hash < 0 || hash >= pos) {
          // Also handle a removed line break after an untagged host:port.
          const prefix=row.slice(start,pos);
          if (!/(?:\\[rn]|:\d{1,5}\/?|[;,，；])$/.test(prefix) ||
              !/^[^?#\s]*@(?:\[[^\]]+\]|[^:?#\s]+)(?::\d|[/?#]|$)/.test(row.slice(scheme.lastIndex))) continue;
        }
      }
      const prev = trimEdges(row.slice(start, pos)).replace(/(?:\\r\\n|\\n|\\r)$/, "");
      if (prev) rows.push(separated ? prev : prev.replace(/[,;，；]$/,""));
      start = pos;
      if (hash>=0 && hash<start) hash = row.indexOf("#", start);
    }
    rows.push(row.slice(start));
  }
  return rows;
}
export function addressType(n: NodeInfo) {
  const host=String(n.cfg.server);
  return host.includes(":") ? "IPv6" : /^\d+(?:\.\d+){3}$/.test(host) ? "IPv4" : "域名";
}
// An old release could save a folded link, including its credentials, as a remark.
export function restoredName(n: Pick<NodeInfo, "name" | "cfg">) {
  const i = n.name.search(/(?:vless|hy2|hysteria2|trojan|tuic):\/\/[^\s/#?]+@/i);
  return i < 0 ? n.name : trimEdges(n.name.slice(0, i)) || endpoint(n.cfg);
}
// Only return fixed messages. URL and decoder exceptions can contain credentials.
function vlessFailure(input: Obj | undefined, e: unknown) {
  if (!input) return "请检查链接、IPv6 方括号和编码";
  if (!input.uuid) return "缺少 UUID";
  if (!input.server || !["string", "number"].includes(typeof input.port) ||
      !Number.isInteger(+input.port) || +input.port < 1 || +input.port > 65535)
    return "服务器或端口有误";
  if (e instanceof Error && ["XHTTP extra 不是有效 JSON", "下载线路缺少 REALITY 公钥"].includes(e.message))
    return e.message;
  return "请检查地址和传输参数";
}
export function parseNodes(raw: string, source = "", plain = "socks5") {
  let s = trimEdges(raw),
    bad = 0,
    dupes = 0,
    unsafe = 0;
  if (!s || s.length > 8 * 1024 * 1024)
    throw Error("请输入节点，文件大小不能超过 8 MB");
  if (/^[\w+\/=\s-]+$/.test(s)) {
    try {
      s = b64(s).trim();
    } catch {}
  }
  let list: any[];
  if (/^(?:\{|\[["{\s]|---)|^proxies\s*:|^-\s+(?:\{|[\w-]+\s*:(?!\/\/|\\\/))/m.test(s) && !s.startsWith("[::")) {
    const doc = parseDocument(s, { merge: false, uniqueKeys: true });
    if (doc.errors.length) throw Error("YAML 解析失败");
    // YAML 的纯数字 short-id 需要保留前导零。
    visit(doc, {
      Pair(_, pair) {
        if (
          isScalar(pair.key) &&
          ["short-id", "shortId", "sid", "password", "uuid"].includes(
            String(pair.key.value),
          ) &&
          isScalar(pair.value) &&
          typeof pair.value.value === "number"
        )
          pair.value.value = pair.value.source;
      },
    });
    const y = doc.toJS({ maxAliasCount: 10 });
    list = Array.isArray(y) ? y : Array.isArray(y?.proxies) ? y.proxies : [y];
  } else list = linkRows(s);
  const seen = new Set<string>(),
    nodes: NodeInfo[] = [];
  let rejectedHy2=0, duplicateHy2=0, firstHy2Error="";
  let rejectedVless = 0, firstVlessError = "";
  for (const [i, x] of list.entries()) {
    let input: Obj | undefined;
    try {
      input = typeof x === "string" ? line(x, plain) : x;
      if (!input) throw Error();
      const n =
        String(input.type).toLowerCase() === "vless" ? vless(input) : input;
      const certNotice = unverified(n);
      const cfg = clean(n),
        key = JSON.stringify(cfg);
      const identity = canonical(cfg);
      if (seen.has(identity)) {
        if (cfg.type==="hysteria2") duplicateHy2++;
        dupes++;
        continue;
      }
      seen.add(identity);
      if (certNotice) unsafe++;
      nodes.push({
        id: id(),
        source,
        cfg,
        key,
        certNotice,
        name: String(n.name || endpoint(cfg)).slice(0, 120),
        star: false,
      });
    } catch (e) {
      bad++;
      if (/^(?:hy2|hysteria2)(?::|%3a)/i.test(typeof x==="string"?x:"") ||
          /^(?:hy2|hysteria2)$/i.test(String(input?.type))) {
        rejectedHy2++;
        const msg=e instanceof Error?e.message:"";
        const reason=msg.includes("SHA-256")?"证书指纹格式有误":
          msg==="缺少认证信息" || (input && !input.password)?"缺少认证信息":
          e instanceof URIError?"链接编码有误":"检查地址、端口或 MTU";
        if (!firstHy2Error) firstHy2Error="第 "+(i+1)+" 项："+reason;
      }
      if (/^vless:\/\//i.test(typeof x === "string" ? x : "") ||
          (typeof input?.type === "string" && input.type.toLowerCase() === "vless")) {
        rejectedVless++;
        if (!firstVlessError) firstVlessError = "第 " + (i + 1) + " 项：" + vlessFailure(input, e);
      }
    }
  }
  const skipped = [
    rejectedVless ? "跳过 VLESS " + rejectedVless + " 个（" + firstVlessError + "）" : "",
    rejectedHy2 ? "跳过 HY2 " + rejectedHy2 + " 个（" + firstHy2Error + "）" : "",
    bad > rejectedVless+rejectedHy2 ? (bad - rejectedVless-rejectedHy2) + " 项格式或参数不支持" : "",
  ].filter(Boolean).join(" · ");
  return { nodes, bad, dupes, unsafe, skipped, rejectedVless, rejectedHy2, duplicateHy2 };
}
export function size(n: number) {
  let i = 0;
  while (n >= 1024 && i < 4) {
    n /= 1024;
    i++;
  }
  return (
    (i ? n.toFixed(n < 100 ? 1 : 0) : Math.round(n)) +
    " " +
    ["B", "KB", "MB", "GB", "TB"][i]
  );
}
export function quota(usage: string) {
  const stats = Object.fromEntries(
    usage.split(";").map((s) => s.trim().split("=")),
  );
  const exp = Number(stats.expire),
    total = Number(stats.total);
  return (
    (total
      ? size((Number(stats.upload) || 0) + (Number(stats.download) || 0)) +
        " / " +
        size(total)
      : "未提供额度") +
    (exp ? " · " + new Date(exp * 1000).toLocaleDateString() + " 到期" : "")
  );
}
