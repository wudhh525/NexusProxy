package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import java.io.*;
import java.net.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;
import okhttp3.*;
import java.net.Proxy;
import java.util.concurrent.atomic.AtomicLong;
final class Core {
 static final ThreadLocal<String[]> trial=new ThreadLocal<>();
 String mihomoVersion=M,xrayVersion=X;
 static final String M="1.19.35",X="26.11.9";
 static final MediaType JSON=MediaType.parse("application/json; charset=utf-8");
 static final Object probeLock=new Object();
 static volatile Core probe;
 static volatile boolean cancel;
 static volatile Call speedCall;
 static final AtomicLong progress=new AtomicLong();
 final JSONObject plan;
 final String secret=token(),base;
 volatile String revision="";
 volatile long routeEpoch;
 FutureTask<JSONObject> liveTest;
 long testLink,testRoute,testTime;
 void routingChanged(){
   long epoch=++routeEpoch; // select, routeMode and rule commits run on serial
   Tunnel t=Tunnel.service;
   if(t!=null&&Tunnel.live==this&&!t.lost)t.pathState="";
   pool.execute(()->{
     if(Tunnel.live==this&&routeEpoch==epoch)try{send("POST","/cache/dns/flush",obj());}catch(Exception ignored){}
   });
 }
 // The quick tile and boot service restore an encrypted, precompiled plan.
 // Only migrate the exact previous domestic tail, never user-authored rules.
 static void upgradePlan(JSONObject plan)throws Exception{
   if(!plan.optBoolean("gateGlobal"))return;
   JSONObject cfg=plan.getJSONObject("cfg"),p=cfg.optJSONObject("rule-providers");
   cfg.put("tcp-concurrent",plan.optBoolean("tcpRace",false));
   if(p!=null&&!p.has("LAN-Domain")&&plan.optBoolean("threeModes")){
     // Previously saved tile/boot plans carry a compiled copy of both route tables.
     for(JSONArray table:new JSONArray[]{cfg.getJSONArray("rules"),cfg.getJSONObject("sub-rules").getJSONArray("NX-START")}){
       for(int i=0;i<table.length();i++)if("DOMAIN-SUFFIX,lan,DIRECT".equals(table.optString(i))){
         for(int j=table.length();j>i+1;j--)table.put(j,table.get(j-1));
         table.put(i+1,"RULE-SET,LAN-Domain,DIRECT");
         p.put("LAN-Domain",obj("type","file","behavior","domain","format","mrs","path","./private.mrs"));
         cfg.getJSONObject("dns").getJSONObject("nameserver-policy").put("rule-set:LAN-Domain",new JSONArray().put("system"));
         break;
       }
     }
   }
   if(p==null||p.has("World-Extra")||p.has("World-Domain")||!p.has("CN-Domain")||!p.has("CN-IP"))return;
   JSONArray rules=cfg.getJSONArray("rules");int last=rules.length()-1;
   if(last<2||!"MATCH,NEXUS".equals(rules.optString(last))||
       !"RULE-SET,CN-IP,DIRECT,no-resolve".equals(rules.optString(last-1))||
       !"RULE-SET,CN-Domain,DIRECT".equals(rules.optString(last-2)))return;
   p.put("World-Domain",obj("type","file","behavior","domain","format","mrs","path","./world.mrs"));
   rules.put(last,"RULE-SET,World-Domain,NEXUS").put("RULE-SET,CN-IP,DIRECT").put("MATCH,NEXUS");
 }
 // Android probes the VPN DNS server for DNS-over-TLS. NX-DNS speaks plain
 // DNS only; feeding a TLS ClientHello to its length-prefixed reader hangs.
 // Limit the guard to our virtual resolver, not other DNS servers or private DNS.
 static void virtualDns(JSONObject cfg,JSONObject plan)throws Exception{
   if(!plan.optBoolean("system")||!plan.optBoolean("threeModes"))return;
   JSONObject sub=cfg.getJSONObject("sub-rules");
   for(JSONArray rules:new JSONArray[]{cfg.getJSONArray("rules"),sub.getJSONArray("NX-START"),sub.getJSONArray("NX-LOCAL")}){
     // The first two entries in the main table are indexed switches.
     int at=rules==cfg.getJSONArray("rules")?2:0;
     if(plan.optBoolean("coreDns")){
       require("IP-CIDR,172.19.0.2/32,NX-DNS,no-resolve".equals(rules.optString(at)),"虚拟 DNS 规则缺失，请重新连接");
       rules.put(at++,"AND,((DST-PORT,53),(IP-CIDR,172.19.0.2/32,no-resolve)),NX-DNS");
     }
     for(int j=rules.length();j>at;j--)rules.put(j,rules.get(j-1));
     rules.put(at,"IP-CIDR,172.19.0.2/32,REJECT,no-resolve");
   }
 }
 // Apply to the final per-run copy, including plans restored by the tile/boot service.
 // CN-IP needs a local view of unclassified CDN names. Using only remote DoH
 // here makes rule selection itself depend on the node being healthy.
 static void mainlandDns(JSONObject cfg,JSONObject plan)throws Exception{
   JSONObject providers=cfg.optJSONObject("rule-providers");
   if(providers==null||!providers.has("CN-IP")||!providers.has("CN-Domain")||!(providers.has("World-Domain")||providers.has("World-Extra")))return;
   JSONObject dns=cfg.getJSONObject("dns"),policy=dns.getJSONObject("nameserver-policy");
   String lookup=plan.optString("cnLookup","local");
   if("proxy".equals(lookup))return;
   JSONArray remote=dns.getJSONArray("nameserver"),domestic=dns.getJSONArray("direct-nameserver");
   for(String id:new String[]{"World-Domain","World-Extra","Google-Domain","GreatFire-Domain","AI-World"})
     if(providers.has(id))policy.put("rule-set:"+id,remote);
   dns.put("nameserver",domestic);
   // HTTPDNS and cached IPs can arrive without a mapped host. Only inspect
   // configured HTTP/TLS/QUIC ports and never replace the application's target.
   JSONObject sniff=cfg.optJSONObject("sniffer");
   if(sniff!=null)sniff.put("parse-pure-ip",true).put("override-destination",false);
   if(!"real".equals(lookup)||!plan.optBoolean("coreDns"))return;
   // Preserve domain identity for explicit proxy/reject decisions, even when
   // several domains share one CDN IP. The rest of the world stays on fake IPs.
   // LocalDns.verify requires a synthetic reply. The private dataset includes *.test.
   JSONArray filter=new JSONArray().put("DOMAIN,nexus.test,fake-ip"),rules=cfg.getJSONArray("rules");
   for(int i=0;i<rules.length();i++){
     String r=rules.getString(i);
     if(r.equals("RULE-SET,CN-Domain,DIRECT"))break;
     if((r.startsWith("DOMAIN,")||r.startsWith("DOMAIN-SUFFIX,")||r.startsWith("DOMAIN-KEYWORD,"))&&!r.endsWith(",DIRECT"))
       filter.put(r.substring(0,r.lastIndexOf(',')+1)+"fake-ip");
   }
   if(providers.has("AI-World"))filter.put("RULE-SET,AI-World,fake-ip");
   if(providers.has("LAN-Domain"))filter.put("RULE-SET,LAN-Domain,real-ip");
   filter.put("RULE-SET,CN-Domain,real-ip").put("MATCH,fake-ip");
   dns.put("fake-ip-filter-mode","rule").put("fake-ip-filter",filter);
 }
 volatile JSONObject counts=new JSONObject();
 final boolean real,initial;
 final File dir;
 final Set<String> ids=new HashSet<>();
 final Set<String> ipv6Nodes=new HashSet<>();
 final Set<Integer> ports=new HashSet<>();
 int port;
 Process mihomo,xray;
 static final OkHttpClient ctl=direct.newBuilder().connectTimeout(1100,TimeUnit.MILLISECONDS).readTimeout(2400,TimeUnit.MILLISECONDS).callTimeout(2800,TimeUnit.MILLISECONDS).build();
 int free()throws Exception{
  for(int i=0;i<40;i++)try(ServerSocket s=new ServerSocket(0,1,InetAddress.getByName("127.0.0.1"))){if(ports.add(s.getLocalPort()))return s.getLocalPort();}
  throw new UserError("分配端口失败");
 }
 static String abi(){
   try(DataInputStream stream=new DataInputStream(new FileInputStream(lib("mihomo")))){
     byte[] h=new byte[20];stream.readFully(h);
     switch(h[18]&255){case 183:return "arm64-v8a";case 62:return "x86_64";case 40:return "armeabi-v7a";case 3:return "x86";}
   }catch(IOException ignored){}
   return android.os.Build.SUPPORTED_ABIS[0];
 }
 static boolean hasXray(){return new File(lib("xray")).isFile();}
 static class StartupLog {
  volatile String reason="";
  Thread reader;
  void consume(String s){
   String line=s.toLowerCase(Locale.ROOT);
   // Map known failures to fixed text. Never forward raw output, URLs, UUIDs or passwords.
   if(line.contains("unknown escape character"))reason="配置转义不兼容，请检查内核与应用版本";
   else if(line.contains("address already in use"))reason="端口已占用";
   else if(!reason.isEmpty())return;
   else if(line.contains("rule provider")||line.contains("rule-provider")||line.contains(".mrs"))reason="分流规则文件加载失败，请在分流页恢复内置规则";
   else if(line.contains("yaml:"))reason="内核配置格式错误";
   else if(line.contains("permission denied")||line.contains("operation not permitted"))reason="系统禁止执行或监听端口";
   else if(line.contains("cannot link executable")||line.contains("exec format")||line.contains("wrong elf")||line.contains("illegal instruction"))reason="内核与当前系统或 CPU 不兼容";
   else if(line.contains("failed to create new os thread")||line.contains("out of memory"))reason="系统线程或内存不足";
   else if(line.contains("shortid")||line.contains("public key")||line.contains("short id"))reason="REALITY 参数异常";
   else if(line.contains("unknown transport")||line.contains("unsupported network"))reason="传输方式不支持";
   else if(line.contains("proxy ")||line.contains("failed to build"))reason="节点或传输参数未通过内核校验";
   else if(line.contains("failed to load config")||line.contains("parse config")||line.contains("invalid config"))reason="配置解析失败，请运行设置中的内核自检";
  }
 }
 final Map<Process,StartupLog> logs=new HashMap<>();
 UserError startupError(String kind,Process p,int port){
   StartupLog log=logs.get(p);
   boolean exited=!p.isAlive();
   if(exited&&log!=null)try{log.reader.join(180);}catch(InterruptedException ignored){}
   String detail=log==null?"":log.reason;
   if(detail.isEmpty())detail=exited?"启动后退出":"等待本地端口 "+port+" 超时";
   return new UserError(kind+" · "+abi()+" · "+detail+(exited?"（退出码 "+p.exitValue()+"）":""));
 }
 void waitPort(Process p,int n)throws Exception{
   long end=now()+15000;
   while(now()<end&&p.isAlive()){
    try(Socket s=new Socket()){s.connect(new InetSocketAddress("127.0.0.1",n),160);return;}catch(IOException ignored){Thread.sleep(end-now()>14700?15:55);}
   }
   throw startupError(p==xray?"Xray":"Mihomo",p,n);
 }
 Process spawn(String kind,JSONObject data)throws Exception{
    String[] override=trial.get();
    File exe=override!=null&&kind.equals(override[0])?(override[1].isEmpty()?new File(lib(kind)):Upgrades.checkSlot(kind,override[1])):Upgrades.binary(kind);
    String version=override!=null&&kind.equals(override[0])?
      (override[1].isEmpty()?Upgrades.base(kind):prefs().getString(override[1]+".ver","")):Upgrades.version(kind);
    if("mihomo".equals(kind))mihomoVersion=version;else xrayVersion=version;
    String name=kind.equals("mihomo")?"Mihomo":"Xray";
    require(exe.isFile(),name+" · "+abi()+" · 安装包缺少对应内核");
    require(exe.canExecute(),name+" · "+abi()+" · 系统未授予内核执行权限");
    ProcessBuilder pb=kind.equals("mihomo")?new ProcessBuilder(exe.getAbsolutePath(),"-d",dir.getAbsolutePath(),"-f","-"):new ProcessBuilder(exe.getAbsolutePath(),"run","-format","json","-config","stdin:");
    pb.directory(dir);pb.redirectErrorStream(true);pb.environment().put("HOME",dir.getAbsolutePath());pb.environment().put("TMPDIR",dir.getAbsolutePath());
    Process child;
    try{child=pb.start();}catch(IOException e){
     String why=String.valueOf(e.getMessage());
     throw new UserError(name+" · "+abi()+" · "+(why.contains("error=13")?"系统拒绝执行":why.contains("error=8")?"CPU 指令集不匹配":"系统无法创建内核进程，请运行内核自检"));
    }
    StartupLog log=new StartupLog();logs.put(child,log);
    log.reader=new Thread(()->{try(InputStream in=child.getInputStream()){
      byte[] block=new byte[4096];int n;long until=now()+20000;
      while((n=in.read(block))!=-1)if(now()<=until)log.consume(new String(block,0,n,java.nio.charset.StandardCharsets.UTF_8));
    }catch(IOException ignored){}});
    log.reader.setDaemon(true);log.reader.start();
    try(OutputStream out=child.getOutputStream()){
      String json=data.toString();
      out.write(bytes(kind.equals("mihomo")?MihomoJson.encode(json):json));
    }
    catch(IOException e){
      child.waitFor(220,TimeUnit.MILLISECONDS);
      if(!child.isAlive())throw startupError(name,child,0);
      child.destroyForcibly();throw new UserError(name+" · "+abi()+" · 无法传入内核配置");
    }
    return child;
 }
 static synchronized JSONArray selfTest(JSONObject routingPlan)throws Exception{
   JSONArray report=new JSONArray();
   try{hev.htproxy.TProxyService.TProxyIsRunning();report.put("VPN 转发模块 · 已加载");}
   catch(Throwable e){report.put("VPN 转发模块 · "+abi()+" · 加载失败");}
   for(boolean x:new boolean[]{false,true}){
    if(x&&!hasXray()){report.put("当前架构使用 Mihomo 单核");continue;}
    String id="n-local";
    JSONObject n=x?obj("name",id,"xray",obj("protocol","blackhole","tag",id)):obj("name",id,"type","socks5","server","127.0.0.1","port",9);
    JSONObject cfg=obj("mode","rule","allow-lan",false,"bind-address","127.0.0.1","proxies",new JSONArray().put(n),"rules",new JSONArray().put("MATCH,REJECT"));
    Core c=null;
    try{c=new Core(obj("cfg",cfg),true);require(c.ok(),"控制端口未响应");report.put((x?"Xray + Mihomo":"Mihomo")+" · 启动通过");}
    catch(Throwable e){report.put((x?"双核":"单核")+" · "+error(e));}
    finally{if(c!=null)c.close();}
   }
   // Use the real connection config generator + rule assets, with a separate
   // authenticated listener. Never call change(), which would save this plan.
   Core routing=null;
   try{
     routing=new Core(routingPlan,false,true);
     require(routing.ok()&&"rule".equals(routing.readMode()),"分流规则未就绪");
     for(String mode:new String[]{"all","direct","rule"}){
       routing.applyMode(mode);
       Net.checkDns(routing,true);
     }
     report.put("分流资源 · 已核对 "+routing.counts.length()+" 个规则集 · "+(routing.counts.has("World-Extra")?"精简名单":"完整名单"));
     report.put("连接配置 · 分流切换和 SOCKS5 → 内核 DNS 回读通过");
   }catch(Throwable e){report.put("连接配置 · "+error(e));}
   finally{if(routing!=null)routing.close();}
   return report;
 }
 Core(JSONObject plan,boolean test)throws Exception{
   this(plan,test,false);
 }
 Core(JSONObject plan,boolean test,boolean diagnostic)throws Exception{this(plan,test,diagnostic,null);}
 Core(JSONObject plan,boolean test,boolean diagnostic,File validateDir)throws Exception{
   this.plan=plan;real=plan.optBoolean("realDelay");initial=!plan.optBoolean("gateGlobal")&&"rule".equals(plan.optString("mode"));
   boolean isolated=test||diagnostic;
   port=isolated?free():plan.getInt("port");require(port>=1024&&port<=65535,"端口超出范围");ports.add(port);
   int ctlPort=free();base="http://127.0.0.1:"+ctlPort;
   dir=new File(app.getCacheDir(),"run-"+token());require(dir.mkdirs(),"无法创建内核目录");
   try{
     JSONObject cfg=new JSONObject(plan.getJSONObject("cfg").toString());
     if(!test&&plan.optBoolean("gateGlobal")){
       virtualDns(cfg,plan);
       mainlandDns(cfg,plan);
     }
     if(validateDir!=null)for(String name:Rules.names){
       File src=new File(validateDir,name+".mrs");
       write(new File(dir,src.getName()),read(new FileInputStream(src),10<<20));
     }
     JSONObject mounted=test?null:Rules.copy(dir,cfg.optJSONObject("rule-providers"));
     if(mounted!=null)revision=mounted.getString("rev");
     JSONArray arr=cfg.getJSONArray("proxies"),in=new JSONArray(),out=new JSONArray(),rules=new JSONArray(),auth=new JSONArray();
     out.put(obj("tag","reject","protocol","blackhole"));int first=0;
     for(int i=0;i<arr.length();i++){
       JSONObject n=arr.getJSONObject(i);String id=n.getString("name");require(id.matches("n-[a-zA-Z0-9-]+")&&ids.add(id),"节点 ID 异常");
       JSONObject xr=n.optJSONObject("xray"),settings=xr==null?null:xr.optJSONObject("settings");
       String host=settings==null?n.optString("server"):settings.optString("address");
       if(host.contains(":")||"ipv6".equals(n.optString("ip-version")))ipv6Nodes.add(id);
       if(isolated)auth.put(id+":"+secret);
       if(n.has("xray")){
        int p=free();if(first==0)first=p;
        String tag="in-"+id,pw=token();
        in.put(obj("tag",tag,"listen","127.0.0.1","port",p,"protocol","socks","settings",obj("auth","password","accounts",new JSONArray().put(obj("user","nexus","pass",pw)),"udp",n.optBoolean("udp"),"ip","127.0.0.1")));
        out.put(n.getJSONObject("xray"));rules.put(obj("type","field","inboundTag",new JSONArray().put(tag),"outboundTag",id));
        arr.put(i,obj("name",id,"type","socks5","server","127.0.0.1","port",p,"username","nexus","password",pw,"udp",n.optBoolean("udp")));
       }
     }
     // The DNS adapter is internal. Never expose it in the user's selector or auth list.
     if(!test&&plan.optBoolean("coreDns"))arr.put(obj("name","NX-DNS","type","dns"));
     if(first!=0){
       xray=spawn("xray",obj("log",obj("loglevel","warning","access","none"),"policy",obj("levels",obj("0",obj("connIdle",1800))),"inbounds",in,"outbounds",out,"routing",obj("domainStrategy","AsIs","rules",rules)));
       // Wait after spawning Mihomo so that the two native processes initialize in parallel.
     }
     cfg.put("mixed-port",port).put("external-controller","127.0.0.1:"+ctlPort).put("secret",secret);
     if(isolated)cfg.put("authentication",auth).put("skip-auth-prefixes",new JSONArray());
     mihomo=spawn("mihomo",cfg);if(first!=0)waitPort(xray,first);waitPort(mihomo,port);waitPort(mihomo,ctlPort);get("/version");
     if(!test&&plan.optBoolean("gateGlobal")){
       counts=Rules.counts(this,cfg.optJSONObject("rule-providers"),mounted,null);
       applyMode(plan.optString("mode"));
     }
   }catch(Throwable e){close();throw e;}
 }
 boolean alive(){return mihomo!=null&&mihomo.isAlive()&&(xray==null||xray.isAlive());}
 boolean ok()throws Exception{return alive()&&get("/version").has("version");}
 void close(){
  for(Process p:new Process[]{mihomo,xray})if(p!=null)try{p.destroyForcibly();p.waitFor(600,TimeUnit.MILLISECONDS);}catch(Exception ignored){}
  File[] files=dir.listFiles();if(files!=null)for(File f:files)f.delete();dir.delete();
 }
 Request.Builder req(String path){return new Request.Builder().url(base+path).header("Authorization","Bearer "+secret);}
 JSONObject get(String path)throws Exception{
  try(Response r=ctl.newCall(req(path).build()).execute()){
   require(r.isSuccessful(),"内核状态读取失败");return new JSONObject(str(read(r.body().byteStream(),12<<20)));
  }
 }
 void send(String method,String path,JSONObject body)throws Exception{
  try(Response r=ctl.newCall(req(path).method(method,RequestBody.create(JSON,body.toString())).build()).execute()){require(r.isSuccessful(),"内核未确认切换");}
 }
 boolean disabled(JSONArray rules,int i,String tag)throws Exception{
   JSONObject r=rules.getJSONObject(i);
   require(r.optInt("index",-1)==i&&tag.equals(r.optString("proxy")),"内核未提供模式开关");
   return r.getJSONObject("extra").getBoolean("disabled");
 }
 String readMode()throws Exception{
   JSONArray rules=get("/rules").getJSONArray("rules");
   boolean off=disabled(rules,0,"NX-START");
   if(!plan.optBoolean("threeModes"))return off!=initial?"rule":"all";
   boolean localOff=disabled(rules,1,"NX-LOCAL");
   require(off||localOff,"路由状态异常");
   return !off?"all":!localOff?"direct":"rule";
 }
 void applyMode(String v)throws Exception{
   require("all".equals(v)||"rule".equals(v)||"direct".equals(v),"模式无效");
   boolean three=plan.optBoolean("threeModes");
   require(three||!"direct".equals(v),"旧连接请先断开重连一次，再使用直连模式");
   JSONObject switches=obj("0",initial!="rule".equals(v));
   if(three)switches.put("0",!"all".equals(v)).put("1",!"direct".equals(v));
   send("PATCH","/rules/disable",switches);
   require(v.equals(readMode()),"路由开关回读失败");
 }
 void change(String op,String val)throws Exception{
   if(op.equals("select")){
    require(ids.contains(val),"节点不存在");
    require("select".equals(plan.optString("policy")),"自动策略下不能手动切换节点");
    String before=get("/proxies/NEXUS").getString("now");
    if(!val.equals(before)){
      try{
        send("PUT","/proxies/NEXUS",obj("name",val));
        require(val.equals(get("/proxies/NEXUS").getString("now")),"节点切换未生效");
      }catch(Exception failure){
        try{
          send("PUT","/proxies/NEXUS",obj("name",before));
          require(before.equals(get("/proxies/NEXUS").getString("now")),"节点回读失败");
        }catch(Exception bad){throw new UserError("无法确认当前节点，请断开后重连");}
        throw new UserError("已恢复原节点 · "+error(failure));
      }
    }
    JSONArray a=plan.getJSONObject("cfg").getJSONArray("proxy-groups").getJSONObject(0).getJSONArray("proxies");
    for(int i=0;i<a.length();i++)if(a.getString(i).equals(val)){a.put(i,a.getString(0));a.put(0,val);break;}
    plan.put("selected",val);
    Tunnel t=Tunnel.service;if(t!=null&&Tunnel.live==this)t.activeNode=val;
   }else{
    String before=readMode();
    if(!before.equals(val)){
      try{applyMode(val);}catch(Exception failure){
       try{applyMode(before);}catch(Exception bad){throw new UserError("无法确认模式，请断开后重新连接");}
       throw new UserError("已恢复原模式 · "+error(failure));
      }
    }
    if(!plan.optBoolean("gateGlobal")&&!val.equals(plan.optString("mode"))){
     JSONObject c=plan.getJSONObject("cfg"),sub=c.getJSONObject("sub-rules");JSONArray arr=c.getJSONArray("rules"),old=sub.getJSONArray("NX-START"),replacement=new JSONArray().put(arr.get(0));
     for(int i=0;i<old.length();i++)replacement.put(old.get(i));
     arr.remove(0);sub.put("NX-START",arr);c.put("rules",replacement);
    }
    plan.put("mode",val);
   }
   routingChanged();
   try{save("last",plan);}catch(Exception e){new android.util.AtomicFile(file("last")).delete();Tunnel.issue="切换已生效，但无法保存开机恢复配置";}
 }
 static String targetIp(JSONObject x,JSONObject m){
   String ip=m.optString("destinationIP");
   // On a proxy chain remoteDestination can be the node, not the website.
   return ip.isEmpty()&&"DIRECT".equals(outbound(x))?m.optString("remoteDestination"):ip;
 }
 static String outbound(JSONObject x){
   JSONArray a=x.optJSONArray("chains");
   if(a==null||a.length()==0)return "未知";
   String v=a.optString(0);return v.equals("DIRECT")||v.equals("REJECT")||v.equals("NX-DNS")?v:"PROXY";
 }
 JSONObject status(boolean details)throws Exception{
   Tunnel service=Tunnel.service;
   JSONObject vpn=service==null?new JSONObject():service.metrics();
   boolean tunStats=vpn.has("uploadBytes");
   JSONObject stats=details||!tunStats?get("/connections"):new JSONObject();
   JSONArray all=stats.optJSONArray("connections"),rows=new JSONArray(),ai=new JSONArray();
   if(details&&all!=null)for(int i=0;i<all.length()&&rows.length()<500;i++){
    JSONObject x=all.getJSONObject(i),m=x.getJSONObject("metadata");String host=m.optString("host");if(host.isEmpty())host=m.optString("destinationIP");
    JSONObject row=obj("process",m.optString("process"),"ip",targetIp(x,m),"net",m.optString("network"),"exit",outbound(x),"host",host,"port",m.optString("destinationPort"),"rule",x.optString("rule"),"match",x.optString("rulePayload"),"via",x.optJSONArray("chains")==null?"":x.getJSONArray("chains").optString(0),"down",x.optLong("download"),"up",x.optLong("upload"),"start",x.optString("start"));
    rows.put(row);if(host.matches("(?i).*(chatgpt|openai|anthropic|gemini|generativelanguage|claude|aistudio|copilot|cursor|grok|cloudcode-pa).*"))ai.put(row);
   }
   String issue=Tunnel.issue;Tunnel.issue="";
   require(Tunnel.live==this,"代理状态已变化");
   return obj("path",service==null?"":service.pathState,"link",service==null?0:service.linkEpoch,"routeEpoch",routeEpoch,"running",true,"generation",Tunnel.generation,"elapsedMs",now()-Tunnel.started,"mode",plan.optString("mode"),"error",issue,"ruleCounts",counts,"rulesRevision",revision,"system",vpn.optBoolean("active"),"vpn",vpn,"now","select".equals(plan.optString("policy"))?plan.optString("selected"):get("/proxies/NEXUS").getString("now"),"aiNow",plan.optBoolean("backup")?get("/proxies/AI-FAILOVER").optString("now"):"","versions",obj("mihomo",mihomoVersion,"xray",xray==null?"":xrayVersion),"down",vpn.optLong("downloadBytes",stats.optLong("downloadTotal")),"up",vpn.optLong("uploadBytes",stats.optLong("uploadTotal")),"count",all==null?0:all.length(),"rows",rows,"ai",ai);
 }
 OkHttpClient via(String id)throws Exception{
   OkHttpClient.Builder b=direct.newBuilder().connectionPool(new ConnectionPool(2,25,TimeUnit.SECONDS)).proxy(new Proxy(Proxy.Type.HTTP,new InetSocketAddress("127.0.0.1",port))).followRedirects(false).retryOnConnectionFailure(false);
   if(id!=null){
    require(ids.contains(id),"节点无效");
    b.proxyAuthenticator((route,response)->response.request().header("Proxy-Authorization")!=null?null:response.request().newBuilder().header("Proxy-Authorization",Credentials.basic(id,secret)).build());
   }
   return b.build();
 }

 static Core need(Core c)throws Exception{require(c!=null,"代理未运行");return c;}
 static Object call(String op,Object value)throws Exception{
  JSONObject d=value instanceof JSONObject?(JSONObject)value:new JSONObject();String s=String.valueOf(value);
  switch(op){
   case "load":{JSONObject profile=load("profile");Tunnel.onProfile(profile);return profile;}
   case "save":{
    boolean keep=d.optBoolean("keepAlive",true);
    JSONObject old=!Tunnel.active()&&file("last").exists()?load("profile"):null;
    boolean invalidate=!Tunnel.active()&&file("last").exists()&&(old==null||!resumeKey(old).equals(resumeKey(d)));
    save("profile",d);
    if(invalidate)new android.util.AtomicFile(file("last")).delete();
    Tunnel.onProfile(d);
    prefs().edit().putBoolean("keep",keep).putBoolean("resume",keep&&Tunnel.active()).putBoolean("boot",d.optBoolean("boot")&&d.optBoolean("system",true)).apply();return null;
   }
   case "running":return Tunnel.active();
   case "status":{Core c=Tunnel.live;if(c==null){String issue=Tunnel.issue;Tunnel.issue="";return obj("running",false,"error",issue);}return c.status(Boolean.TRUE.equals(value));}
   case "routeMode":case "select":need(Tunnel.live).change(op,s);return null;
   case "probe":synchronized(probeLock){if(probe!=null){probe.close();probe=null;}cancel=false;progress.set(0);probe=new Core(d,true);return null;}
   case "end":synchronized(probeLock){if(probe!=null){probe.close();probe=null;}return null;}
   case "check":{
     Core c=need(Tunnel.live);
     Tunnel t=Tunnel.service;
     require(t!=null&&!t.lost,"等待网络恢复");
     long link=t.linkEpoch,route=c.routeEpoch;
     JSONObject r=Net.checkLive(c,Boolean.TRUE.equals(value));
     require(t==Tunnel.service&&c==Tunnel.live&&!t.lost&&link==t.linkEpoch&&route==c.routeEpoch,"网络或线路已变化，请重新验证");
     if(r.optLong("ms")>0)t.pathState="";
     return r;
   }
   case "delay":return Net.delay(need(probe),s,false);
   case "singleDelay":return Net.delay(need(probe),d.getString("id"),d.optBoolean("hy2"));
   case "bandwidth":return Net.bandwidth(need(probe),d);
   case "progress":return progress.get();
   case "cancelSpeed":cancel=true;Call sc=speedCall;if(sc!=null)sc.cancel();return null;
   case "flag":return Net.geo(need(probe).via(d.getString("id")),false);
   case "probe_exit":try{
       Core e=new Core(d,true);
       try{
        String id=d.getString("selected");JSONObject data;
        try{data=Net.geo(e.via(id),d.optBoolean("extra"));}catch(Exception ex){data=obj("error",error(ex));}
        if(d.optBoolean("quality")){
          emit(data);
          JSONArray a=new JSONArray();
          for(int i=0;i<3;i++)a.put(Net.delay(e,id,false));
          data.put("samples",a);
        }
        return data;
       }finally{e.close();}
     }catch(IOException e){throw new UserError("线路检测未完成");}
   case "hy2Fingerprint":return Certificate.inspect(d);
   case "fetch":return Net.subscription(d);
   case "aiCheck":return Net.ai(need(Tunnel.live),s);
   case "apps":return AppCatalog.list(Boolean.TRUE.equals(value),d.optJSONArray("known"));
   case "closeApps":AppCatalog.clear();return null;
   case "platform":return obj("abi",abi(),"xray",hasXray(),"android",android.os.Build.VERSION.RELEASE,"sdk",android.os.Build.VERSION.SDK_INT);
   case "network":return Net.network();
   case "selfTest":return selfTest(d);
   case "kernel":try{return Upgrades.kernel(d);}catch(Throwable e){throw new UserError("更新："+Downloads.fault(e));}
   case "routeTest":return RouteTest.run(need(Tunnel.live),"douyin".equals(s));
   case "rulepack":return Rules.action(s);
   case "rulesLicense":return asset("rules/LICENSE");
   case "xlicense":return asset("xray-LICENSE.txt");
   case "license":return asset("mihomo-LICENSE.txt");
   case "trace_node":return Hops.trace(d);
   case "stopTrace":Hops.stop();return null;
   default:throw new UserError("未识别的请求");
  }
 }
 static String resumeKey(JSONObject d)throws Exception{
  JSONArray key=new JSONArray(),nodes=d.optJSONArray("nodes");
  for(String k:"system port mtu ipv6 exclude includeApps onlyApps dnsMode chinaRules cnLookup globalAI aiTarget aiBackup aiHealth mode engine rules unmatched hyMtu policy selected interval tolerance".split(" "))key.put(d.opt(k));
  if(nodes!=null)for(int i=0;i<nodes.length();i++){
   JSONObject n=nodes.getJSONObject(i);key.put(n.opt("id"));key.put(n.opt("cfg"));
  }
  // Avoid invalidating an unchanged legacy profile on its first save.
  key.put(d.optBoolean("tcpRace")).put(d.optBoolean("worldList"));
  if(d.optBoolean("onlyApps"))key.put(d.optBoolean("whiteWebProxy",true));
  return key.toString();
 }
}
