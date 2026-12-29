import type {Obj} from "./nodes"
import dest from "./destinations.json"
import sites from "./aiSites.json"
import catalog from "../../shared/routeSets.json"
function secure(n:Obj){
 const r=n["reality-opts"],fingerprint=n["client-fingerprint"]
 if(r)return {security:"reality",realitySettings:{serverName:n.servername,fingerprint:fingerprint||"chrome",password:r["public-key"],shortId:r["short-id"]||"",spiderX:n["spider-x"],mldsa65Verify:n["mldsa65-verify"]}}
 if(n.tls)return {security:"tls",tlsSettings:{serverName:n.servername,fingerprint,alpn:n.alpn}}
 return {security:"none"}
}
function camel(k:string){return k.replace(/-([a-z])/g,(_,v)=>v.toUpperCase()).replace("session","sessionID").replace("noGrpc","noGRPC").replace("noSse","noSSE").replace("uplinkHttp","uplinkHTTP")}
function http(x:Obj){
 const result:Obj={}
 for(const key of "path host mode headers no-grpc-header no-sse-header x-padding-bytes x-padding-obfs-mode x-padding-key x-padding-header x-padding-placement x-padding-method uplink-http-method session-placement session-key session-table session-length seq-placement seq-key uplink-data-placement uplink-data-key uplink-chunk-size sc-max-each-post-bytes sc-min-posts-interval-ms sc-max-buffered-posts sc-stream-up-server-secs".split(" "))if(x[key]!=null)result[camel(key)]=x[key]
 if(result.headers){result.headers={...result.headers};for(const k of Object.keys(result.headers))if(k.toLowerCase()==='host'){result.host ||=result.headers[k];delete result.headers[k]}}
 if(x['reuse-settings']){
  const xmux:Obj={}
  for(const k of 'max-concurrency max-connections c-max-reuse-times h-max-request-times h-max-reusable-secs h-keep-alive-period'.split(' ')) if(x['reuse-settings'][k]!=null)xmux[camel(k)]=x['reuse-settings'][k]
  result.xmux=xmux
 }
 return result
}
function outbound(n:Obj,ipv6:boolean){
 const w=n['ws-opts']||{},g=n['grpc-opts']||{}
 const network=n.network==='ws'&&w['v2ray-http-upgrade']?'httpupgrade':(!n.network||n.network==='tcp'?'raw':n.network)
 const sockopt={tcpKeepAliveIdle:30,tcpKeepAliveInterval:15,domainStrategy:ipv6?undefined:'ForceIPv4'}
 const st:Obj={network,sockopt,...secure(n)}
 if(network==='xhttp'){
  let x=n['xhttp-opts']||{},d=x['download-settings'],o=http(x)
  if(d){const merged={...n,...d};if(d.tls===false)delete merged["reality-opts"]
   const sub=http(d);for(const k of ['host','path','headers','xmux'])sub[k]??=o[k]
   o.downloadSettings={network,address:merged.server,port:merged.port,xhttpSettings:sub,sockopt,...secure(merged)}
  }
  st.xhttpSettings=o
 }else if(network==='grpc')st.grpcSettings={serviceName:g['grpc-service-name'],multiMode:g['grpc-mode']==='multi',authority:g.authority}
 else if(network==='ws'||network==='httpupgrade'){
  const headers={...w.headers},host=headers.Host||headers.host;delete headers.Host;delete headers.host
  st[network+'Settings']={path:w.path,host,headers}
 }else if(network!=='raw')throw Error("Xray 不支持此传输")
 return {tag:n.name,protocol:"vless",settings:{address:n.server,port:n.port,id:n.uuid,encryption:n.encryption||"none",flow:n.flow||""},streamSettings:st}
}
export function diagnosticPlan(compactWorld=false){
 const selected="n-selftest"
 return plan({
   nodes:[{name:selected,type:"socks5",server:"127.0.0.1",port:9}],
   selected,policy:"select",mode:"rule",system:true,ipv6:true,chinaRules:true,
   globalAI:true,aiTarget:"NEXUS",rules:[],unmatched:"NEXUS",compactWorld,serviceIPs:true,cnLookup:"real",
 },false)
}
export function plan(d:Obj,probe:boolean){
 const ids:string[]=d.nodes.map((n:Obj)=>n.name)
 if(!ids.includes(d.selected)||ids.length>3000||ids.some(t=>!/^n-[a-z0-9-]+$/i.test(t)))throw Error("节点选择无效")
 const proxies=d.nodes.map((item:Obj)=>{
   const n={...item}
   if(n.type==="hysteria2" && n.fingerprint) {
     const pins=String(n.fingerprint).split(",");
     if(!pins.every(v=>/^[a-f0-9]{64}$/i.test(v)))throw Error("HY2 证书指纹待核对");
     n.fingerprint=pins.includes(n.matchedPin)?n.matchedPin:pins[0];
   }
   delete n.matchedPin;
   const use=n['use-xray']
   for(const k of ['use-xray','skip-cert-verify','dialer-proxy','interface-name','routing-mark','certificate','private-key','ca','ca-str'])delete n[k]
   if(!d.ipv6)n["ip-version"]="ipv4"
   else if(n.type==='hysteria2'){
     // A literal endpoint has only one possible address family.
     if(n.server.includes(':'))n['ip-version']='ipv6'
     else if(/^\d{1,3}(\.\d{1,3}){3}$/.test(n.server))n['ip-version']='ipv4'
   }
   if(use&&n.type==='vless')return {name:n.name,udp:n.udp===true,xray:outbound(n,d.ipv6)}
   delete n['spider-x'];delete n['mldsa65-verify']
   return n
 })
 const url='https://www.gstatic.com/generate_204'
 const group:Obj={name:'NEXUS',type:probe?'select':d.policy,proxies:[d.selected,...ids.filter(i=>i!==d.selected)]}
 if(group.type!=='select')Object.assign(group,{url,interval:d.interval,tolerance:d.tolerance,timeout:8000,lazy:true,'expected-status':'204'})
 const groups=[group],providers:Obj={}
 const coreDns = !probe && d.system === true && d.dnsMode !== "mapped"
 function provider(name:string){
   const s=catalog.sets.find(s=>s.id===name)
   if(!s)throw Error("缺少分流资源："+name)
   providers[name]={type:'file',behavior:s.path.startsWith("geoip/")?'ipcidr':'domain',format:'mrs',path:'./'+s.file+'.mrs'}
 }
 const ai=d.aiBackup?'AI-FAILOVER':d.aiTarget||'NEXUS'
 if(!probe&&d.aiBackup){
  if(!ids.includes(d.aiTarget)||!ids.includes(d.aiBackup)||!sites.some(s=>s[1]===d.aiHealth))throw Error('请重新选择 AI 主备线路')
  groups.push({name:ai,type:'fallback',proxies:[d.aiTarget,d.aiBackup],url:'https://'+d.aiHealth+'/',interval:120,'expected-status':'200-399',timeout:8000,lazy:false})
 }
 function table(normal:boolean){
   const list=['IP-CIDR,127.0.0.0/8,DIRECT,no-resolve','IP-CIDR6,::1/128,DIRECT,no-resolve']
   // Both sides of NX-START must intercept the virtual DNS server before LAN rules.
   if(coreDns)list.unshift('IP-CIDR,172.19.0.2/32,NX-DNS,no-resolve')
   {
    for(const ip of ['10.0.0.0/8','192.168.0.0/16','172.16.0.0/12','169.254.0.0/16','100.64.0.0/10','224.0.0.0/4','255.255.255.255/32','fc00::/7','fe80::/10','ff00::/8'])list.push((ip.includes(':')?'IP-CIDR6,':'IP-CIDR,')+ip+',DIRECT,no-resolve')
    list.push('DOMAIN-SUFFIX,local,DIRECT')
    provider('LAN-Domain')
    list.push('DOMAIN-SUFFIX,localhost,DIRECT','DOMAIN-SUFFIX,lan,DIRECT','RULE-SET,LAN-Domain,DIRECT')
   }
   if(normal){
    for(const r of d.rules){
      if(r.enabled===false)continue
      if(!['DOMAIN','DOMAIN-SUFFIX','DOMAIN-KEYWORD','IP-CIDR','DST-PORT','NETWORK'].includes(r.kind)||/[\r\n,]/.test(r.value)||!['DIRECT','REJECT','NEXUS',...ids].includes(r.target))throw Error("请检查自定义规则")
      const kind=r.kind==='IP-CIDR'&&r.value.includes(':')?'IP-CIDR6':r.kind
      list.push([kind,r.value,r.target].join(','))
    }
   }
   if(d.aiTarget)for(const s of ['chatgpt.com','openai.com','oaistatic.com','oaiusercontent.com','chat.com'])list.push('DOMAIN-SUFFIX,'+s+','+ai)
   if(d.globalAI){
    if(normal){provider('AI-CN');for(const s of dest.cn)list.push('DOMAIN-SUFFIX,'+s+',DIRECT');list.push('RULE-SET,AI-CN,DIRECT')}
    provider('AI-World');list.push('RULE-SET,AI-World,'+ai)
    for(const s of dest.world)list.push('DOMAIN-SUFFIX,'+s+','+ai)
   }
   if(normal&&d.chinaRules){
    provider('CN-Domain');provider('CN-IP')
    list.push('RULE-SET,CN-Domain,DIRECT','RULE-SET,CN-IP,DIRECT,no-resolve')
    // A fake IP becomes a hostname before rule evaluation. Only resolve it
    // for the IP fallback when neither domain set has decided its route.
    // The opt-in world list never requires a DNS round trip to decide the default.
    if(d.unmatched!=='DIRECT'||d.worldList===true){
      if(d.serviceIPs)for(const id of ['Telegram-IP','Google-IP','Meta-IP','X-IP','Netflix-IP']){
        provider(id); list.push('RULE-SET,'+id+',NEXUS,no-resolve')
      }
      for(const id of d.compactWorld?['Google-Domain','GreatFire-Domain','World-Extra']:['World-Domain']){
        provider(id); list.push('RULE-SET,'+id+',NEXUS')
      }
      if(d.unmatched!=='DIRECT')list.push('RULE-SET,CN-IP,DIRECT')
    }
   }
   list.push('MATCH,'+(normal&&d.unmatched==='DIRECT'?'DIRECT':'NEXUS'))
   return list
 }

 const cfg:Obj={mode:'rule','allow-lan':false,'bind-address':'127.0.0.1',ipv6:d.ipv6,'log-level':'warning','unified-delay':true,'tcp-concurrent':!probe&&d.tcpRace===true,proxies,'proxy-groups':groups,'find-process-mode':'off',profile:{'store-selected':false},'keep-alive-idle':30,'keep-alive-interval':15,'disable-keep-alive':false,
  dns:{enable:true,'enhanced-mode':'redir-host',ipv6:d.ipv6,nameserver:['223.5.5.5','119.29.29.29','1.1.1.1'],'proxy-server-nameserver':['223.5.5.5','119.29.29.29']}}
 if(coreDns){
  Object.assign(cfg.dns,{'enhanced-mode':'fake-ip','fake-ip-range':'198.18.0.1/16'})
 }
 if(!probe){
  // Flat domestic policy: /connections now identifies the actual matching provider.
  // Gate 0 is a global override, disabled in rule mode before VPN establishment.
  cfg['sub-rules']={'NX-START':table(false),'NX-LOCAL':[
    ...(coreDns?['IP-CIDR,172.19.0.2/32,NX-DNS,no-resolve']:[]),'MATCH,DIRECT']}
  cfg.rules=['SUB-RULE,(OR,((NETWORK,tcp),(NETWORK,udp))),NX-START',
   'SUB-RULE,(OR,((NETWORK,tcp),(NETWORK,udp))),NX-LOCAL',...table(true)]
  cfg['rule-providers']=providers
  const domestic=['system','223.5.5.5','119.29.29.29']
  Object.assign(cfg.dns,{
    'proxy-server-nameserver':domestic,
    'direct-nameserver':domestic,'direct-nameserver-follow-policy':false,
    nameserver:['https://1.1.1.1/dns-query#NEXUS','https://8.8.8.8/dns-query#NEXUS'],
    'nameserver-policy':{'+.local': ['system'], '+.lan':['system'],'rule-set:LAN-Domain':['system'],
      ...(d.chinaRules?{'rule-set:CN-Domain':domestic}:{})}
  })
  if(coreDns&&d.ipv6)cfg.dns['fake-ip-range6']='fd77:6e78:7072::1/64'
  cfg.sniffer={enable:true,'force-dns-mapping':false,'parse-pure-ip':false,'override-destination':false,sniff:{HTTP:{ports:[80,'8080-8880']},TLS:{ports:[443,8443]},QUIC:{ports:[443,8443]}}}
 }else cfg.rules=ids.map(id=>'IN-USER,'+id+','+id).concat('MATCH,REJECT')
 return {cfg,cnLookup:d.unmatched==='DIRECT'?'local':d.cnLookup||"local",tcpRace:d.tcpRace===true,threeModes:!probe,gateGlobal:!probe,coreDns,policy:d.policy,ipv6:d.ipv6,system:d.system,port:d.port,mode:d.mode,keepAlive:d.keepAlive,backup:!!d.aiBackup,mtu:d.mtu,appScope:!probe&&d.system?d.appScope:undefined,realDelay:d.realDelay,selected:d.selected,quality:d.quality,extra:d.extra}
}
