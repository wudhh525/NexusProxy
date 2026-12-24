import { encode64, extra, shareLinks, shareText, type ShareNode } from "../shared/share"
import { parseNodes, type Obj } from "./nodes"
import { issue } from "./transports"

export function completeConfig(items:ShareNode[],port:number,ipv6:boolean,hyMtu:number){
  if(!items.length)throw Error("请先选择节点")
  const group="NexusProxy"
  const used=new Set([group,"DIRECT","REJECT","REJECT-DROP","PASS","COMPATIBLE","GLOBAL"])
  const proxies=items.map(n=>{
    const problem=issue(n.cfg)
    if(problem)throw Error("无法生成完整配置："+problem)
    const base=n.name.trim()||"节点"
    let name=base
    for(let i=2;used.has(name);i++)name=base+" ("+i+")"
    used.add(name)
    const c:Obj={...n.cfg,name}
    if(hyMtu&&c.type==="hysteria2"&&!c["udp-mtu"])c["udp-mtu"]=hyMtu
    return c
  })
  return JSON.stringify({
    "mixed-port":port,"allow-lan":false,"bind-address":"127.0.0.1",mode:"rule",ipv6,
    "log-level":"warning","unified-delay":true,"keep-alive-idle":30,"keep-alive-interval":15,
    proxies,"proxy-groups":[{name:group,type:"select",proxies:proxies.map(n=>n.name)}],
    rules:["IP-CIDR,127.0.0.0/8,DIRECT,no-resolve","IP-CIDR6,::1/128,DIRECT,no-resolve","MATCH,"+group]
  },null,2)
}
const types:Record<string,[string,number]>={
  vmess:["vmess",1],ss:["shadowsocks",3],socks5:["socks",4],vless:["vless",5],
  trojan:["trojan",6],hysteria2:["hysteria2",7],tuic:["tuic",8],http:["http",10]
}
export function innerLink(n:ShareNode) {
  const c=n.cfg, t=c.type
  const [kind,ConfigType]=types[t]
  if(c.plugin||c.smux||c.obfs&&c.obfs!=="salamander")throw Error("部分扩展参数不适用 v2rayN 内部格式，请使用完整配置或 YAML。")
  const r=c["reality-opts"], ws=c["ws-opts"], grpc=c["grpc-opts"], x=c["xhttp-opts"]
  const net=ws?.["v2ray-http-upgrade"]?"httpupgrade":c.network
  const transport:Obj={}
  if(ws)Object.assign(transport,{Host:ws.headers?.Host||ws.headers?.host,Path:ws.path})
  if(grpc)Object.assign(transport,{GrpcMode:grpc["grpc-mode"]||"gun",GrpcAuthority:grpc.authority,GrpcServiceName:grpc["grpc-service-name"]})
  if(x){
    const {host,path,mode,...rest}=x
    Object.assign(transport,{Host:host,Path:path,XhttpMode:mode||"auto"})
    if(Object.keys(rest).length)transport.XhttpExtra=JSON.stringify(extra(rest))
  }
  if(net==="h2"||net==="http")throw Error("当前 HTTP 传输请使用普通分享链接或完整配置")
  const proto:Obj={}
  if(t==="vless")Object.assign(proto,{VlessEncryption:c.encryption||"none",Flow:c.flow})
  if(t==="vmess")Object.assign(proto,{VmessSecurity:c.cipher||"auto",AlterId:String(c.alterId||0)})
  if(t==="ss")proto.SsMethod=c.cipher
  if(t==="tuic")proto.CongestionControl=c["congestion-controller"]
  if(t==="hysteria2")Object.assign(proto,{Ports:c.ports,SalamanderPass:c["obfs-password"],HopInterval:c["hop-interval"]?.toString()})
  const row={ConfigVersion:4,ConfigType,Remarks:n.name,Address:c.server,Port:Number(c.port),
    Username:t==="tuic"?c.uuid:c.username,Password:["vmess","vless"].includes(t)?c.uuid:c.password,
    Network:net||"tcp",StreamSecurity:r?"reality":c.tls||["trojan","hysteria2","tuic"].includes(t)?"tls":undefined,
    Sni:c.servername||c.sni,Alpn:Array.isArray(c.alpn)?c.alpn.join(","):c.alpn,AllowInsecure:"false",
    Fingerprint:c["client-fingerprint"],CertSha:c.fingerprint,PublicKey:r?.["public-key"],ShortId:r?.["short-id"],
    SpiderX:c["spider-x"],Mldsa65Verify:c["mldsa65-verify"],ProtoExtraObj:proto,TransportExtraObj:transport}
  return "v2rayn://"+kind+"/"+encode64(JSON.stringify(row),true)
}
export function exportData(action:string,items:ShareNode[],port:number,ipv6:boolean,mtu:number){
  if(!items.length)throw Error("请先选择节点")
  if(action==="save"||action==="config")return completeConfig(items,port,ipv6,mtu)
  if(action==="yaml")return shareText(items)
  if(action==="inner")return items.map(innerLink).join("\r\n")
  const {text,custom}=shareLinks(items,parseNodes)
  if(custom&&action!=="native")throw Error(custom+" 个节点的扩展参数无法无损转成标准链接。未复制任何内容，请改用完整配置、YAML 或无损链接。")
  const lines=text.split("\n").join("\r\n")
  return action==="base64"?encode64(lines):lines
}
