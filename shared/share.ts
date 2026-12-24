import { stringify } from "yaml"

type Obj = Record<string, any>
export type ShareNode = { name: string; cfg: Obj }
export type Reader = (raw:string)=>{nodes:ShareNode[]}

export function encode64(s:string, url=false) {
  const bytes=new TextEncoder().encode(s)
  let raw=""
  for(let i=0;i<bytes.length;i+=8192)raw+=String.fromCharCode(...bytes.subarray(i,i+8192))
  const b=btoa(raw)
  return url ? b.replace(/\+/g,"-").replace(/\//g,"_").replace(/=+$/,"") : b
}

// Only the current node config and display name are shareable. Never include subscription or history.
function proxy(n:ShareNode) {
  return {...n.cfg,name:n.name}
}
export function shareText(items:ShareNode[]) {
  const proxies=JSON.parse(JSON.stringify(items.map(proxy)))
  return stringify({proxies},{lineWidth:0,aliasDuplicateObjects:false,defaultStringType:"QUOTE_DOUBLE",defaultKeyType:"PLAIN"})
}

function camel(k:string) {
  return k.replace(/-([a-z])/g,(_,s)=>s.toUpperCase()).replace(/^session/,"sessionID")
    .replace(/^noGrpc/,"noGRPC").replace(/^noSse/,"noSSE").replace(/^uplinkHttp/,"uplinkHTTP")
}
export function extra(x:Obj) {
  const data:Obj={}
  for(const [k,v] of Object.entries(x)){
    if(k==="reuse-settings") data.xmux=Object.fromEntries(Object.entries(v).map(([a,b])=>[camel(a),b]))
    else if(k==="download-settings"){
      const {server,port,servername,alpn,tls,fingerprint,"client-fingerprint":fp,"reality-opts":r,...opts}=v
      const security=r?"reality":tls===false?"none":tls?"tls":undefined
      const settings={serverName:servername,alpn,fingerprint:fp,publicKey:r?.["public-key"],shortId:r?.["short-id"]}
      data.downloadSettings={network:"xhttp",address:server,port,security,xhttpSettings:extra(opts),
        ...(r?{realitySettings:settings}:{tlsSettings:settings})}
    }else data[camel(k)]=v
  }
  return data
}
function standard({name,cfg:c}:ShareNode){
  const enc=encodeURIComponent
  const addr=(c.server.includes(":")?"["+c.server+"]":c.server)+":"+c.port
  const tag="#"+enc(name)
  const t=c.type, w=c["ws-opts"]||{},g=c["grpc-opts"]||{},r=c["reality-opts"]
  const host=w.headers?.Host||w.headers?.host,fp=c["client-fingerprint"]
  const alpn=Array.isArray(c.alpn)?c.alpn.join(","):c.alpn
  const net=w["v2ray-http-upgrade"]?"httpupgrade":c.network||"tcp"
  if(t==="ss")return "ss://"+encode64(c.cipher+":"+c.password,true)+"@"+addr+tag
  if(t==="vmess")return "vmess://"+encode64(JSON.stringify({v:"2",ps:name,add:c.server,port:String(c.port),id:c.uuid,
    aid:String(c.alterId||0),scy:c.cipher||"auto",net,type:"none",host,path:net==="grpc"?g["grpc-service-name"]:w.path,
    tls:c.tls?"tls":"",sni:c.servername,fp,alpn}))
  let scheme=t, auth="",q:Obj={}
  if(t==="http"||t==="socks5"){
    if(t==="http"&&c.tls)scheme="https"
    if(t==="socks5"&&!c.username?.includes(":")){
      scheme="socks"
      if(c.username||c.password)auth=encode64((c.username||"")+":"+(c.password||""),true)+"@"
    }else if(c.username||c.password)auth=enc(c.username||"")+":"+enc(c.password||"")+"@"
    q.sni=c.sni
  }else if(t==="hysteria2"){
    auth=enc(c.password)+"@"
    q={sni:c.sni,alpn,obfs:c.obfs,"obfs-password":c["obfs-password"],mport:c.ports,
       pinSHA256:c.fingerprint,"udp-mtu":c["udp-mtu"],"ip-version":c["ip-version"]}
  }else if(t==="tuic"){
    auth=enc(c.uuid)+":"+enc(c.password)+"@"
    q={sni:c.sni,alpn,congestion_control:c["congestion-controller"]}
  }else if(t==="trojan"||t==="vless"){
    auth=enc(t==="vless"?c.uuid:c.password)+"@"
    q={type:net,security:r?"reality":t==="trojan"||c.tls?"tls":"none",sni:c.servername||c.sni,alpn,fp}
    if(t==="vless")Object.assign(q,{encryption:c.encryption||"none",flow:c.flow,packetEncoding:c["packet-encoding"],
      pbk:r?.["public-key"],sid:r?.["short-id"],spx:c["spider-x"],pqv:c["mldsa65-verify"]})
    if(net==="ws"||net==="httpupgrade")Object.assign(q,{path:w.path,host})
    if(net==="grpc")Object.assign(q,{serviceName:g["grpc-service-name"],mode:g["grpc-mode"],authority:g.authority})
    if(net==="h2")Object.assign(q,{path:c["h2-opts"]?.path,host:c["h2-opts"]?.host?.[0]})
    if(net==="xhttp"){
      const {path,host,mode,...other}=c["xhttp-opts"]
      Object.assign(q,{path,host,mode})
      if(Object.keys(other).length)q.extra=JSON.stringify(extra(other))
    }
  }else throw Error()
  const query=Object.entries(q).filter(([,v])=>v!=null&&v!=="").map(([k,v])=>enc(k)+"="+enc(v)).join("&")
  return scheme+"://"+auth+addr+(query?"?"+query:"")+tag
}

export function canonical(value:any):string {
  return JSON.stringify(value,(_,v)=>v && typeof v==="object"&&!Array.isArray(v)
      ?Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])):v)
}
function normal(c:Obj){
  const v={...c}
  if(v.udp===true)delete v.udp
  if(v.type==="vless"&&!v.network)v.network="tcp"
  if(v.type==="hysteria2"&&v.servername===v.sni)delete v.servername
  if(v.type==="vmess"&&v.servername===v["ws-opts"]?.headers?.Host)delete v.servername
  if(["trojan","vmess"].includes(v.type)&&v.network==="tcp")delete v.network
  if(!v.tls)delete v.tls
  if(v.type==="trojan"||v.type==="hysteria2"||v.type==="tuic")delete v.tls
  if(v.type==="vless"&&v.network==="grpc"){
    const g={...v["grpc-opts"]}
    if(g["grpc-mode"]==="gun")delete g["grpc-mode"]
    if(!g.authority)delete g.authority
    v["grpc-opts"]=g
  }
  return canonical(v)
}
export function shareLinks(items:ShareNode[],parse:Reader) {
  let custom=0
  const lines=items.map(n=>{
    try{
      const link=standard(n)
      const back=parse(link).nodes[0]
      if(back&&back.name===n.name&&normal(back.cfg)===normal(n.cfg))return link
    }catch{}
    // Unsupported protocol extensions must survive reimport, not be silently dropped.
    const full="nexusproxy://node/"+encode64(JSON.stringify(proxy(n)),true)
    const back=parse(full).nodes[0]
    if(!back||back.name!==n.name||normal(back.cfg)!==normal(n.cfg))throw Error("部分参数无法安全转换，请改用分享文本")
    custom++
    return full
  })
  return {text:lines.join("\n"),custom}
}
