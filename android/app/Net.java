package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import okhttp3.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;

import org.json.*;
class Net {
 static final String PING="https://www.gstatic.com/generate_204";
 static Request request(String url){return new Request.Builder().url(url).header("User-Agent","NexusProxy/0.7.10 Android").header("Cache-Control","no-cache").build();}
 static JSONObject subscription(JSONObject d)throws Exception{
  String url=d.getString("url"),tag=d.optString("etag");
  HttpUrl u=HttpUrl.parse(url);require(u!=null&&u.isHttps()&&u.username().isEmpty()&&u.password().isEmpty(),"订阅仅允许 HTTPS 链接");
  Request.Builder b=request(url).newBuilder();
  boolean cached=!tag.isEmpty()&&tag.length()<=512&&tag.matches("[ -~]+");
  if(cached)b.header("If-None-Match",tag);
  try(Response r=direct.newCall(b.build()).execute()){
   String usage=r.header("subscription-userinfo","");
   if(cached&&r.code()==304)return obj("unchanged",true,"usage",usage);
   require(r.isSuccessful(),"订阅返回 HTTP "+r.code());
   return obj("body",str(read(r.body().byteStream(),8<<20)),"usage",usage,"etag",r.header("ETag",""));
  }
 }
 static JSONObject json(OkHttpClient c,String url)throws Exception{
   try(Response r=c.newCall(request(url)).execute()){
     require(r.isSuccessful(),"HTTP "+r.code());
     return new JSONObject(str(read(r.body().byteStream(),2<<20)));
   }
 }
 static JSONObject network()throws Exception{
  JSONObject status=obj("kind","当前网络","known",false);
  try{
   android.net.ConnectivityManager cm=app.getSystemService(android.net.ConnectivityManager.class);
   Tunnel t=Tunnel.service;
   android.net.Network net=t==null?null:t.underlying;
   if(net==null&&(t==null||!t.lost))net=cm.getActiveNetwork();
   if(net==null)return status.put("kind","无可用网络");
   android.net.NetworkCapabilities caps=cm.getNetworkCapabilities(net);
   android.net.LinkProperties props=cm.getLinkProperties(net);
   if(caps==null||props==null||caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_VPN))return status;
   boolean addr=false,route=false;
   for(android.net.LinkAddress a:props.getLinkAddresses()){
     java.net.InetAddress ip=a.getAddress();
     if(ip instanceof java.net.Inet6Address&&!ip.isLinkLocalAddress()&&!ip.isLoopbackAddress()&&!ip.isAnyLocalAddress())addr=true;
   }
   for(android.net.RouteInfo r:props.getRoutes())
    if(r.isDefaultRoute()&&r.getDestination().getAddress() instanceof java.net.Inet6Address)route=true;
   return obj("metered",!caps.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_NOT_METERED),"kind",caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI)?"Wi-Fi":caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_CELLULAR)?"移动数据":"当前网络","known",true,"v6",addr&&route,
     "httpProxy",props.getHttpProxy()!=null||cm.getDefaultProxy()!=null,"privateDns",props.getPrivateDnsServerName()!=null);
  }catch(RuntimeException ignored){return status;}
 }
 static String failure(Core c,String id,Exception e)throws Exception{
  if(c.ipv6Nodes.contains(id)&&!network().optBoolean("v6",true))return "当前网络未发现 IPv6 默认路由";
  if(e instanceof java.net.ConnectException)return "无法建立连接";
  if(e instanceof java.io.InterruptedIOException)return "连接超时";
  return error(e);
 }
 static void checkDns(Core c,boolean isolated)throws Exception{
  LocalDns.verify(c.port,isolated?c.secret:null);
 }
 // Coalesce overlapping foreground / handover checks on the same path.
 // Only an automatic UI refresh can reuse a just completed successful check.
 static JSONObject checkLive(Core c,boolean automatic)throws Exception{
   Tunnel t=Tunnel.service;
   require(t!=null&&Tunnel.live==c&&!t.lost,"网络或线路已变化");
   long link=t.linkEpoch,route=c.routeEpoch;
   FutureTask<JSONObject> job;
   synchronized(c){
     job=c.liveTest;
     if(job==null||link!=c.testLink||route!=c.testRoute||
        (job.isDone()&&(!automatic||now()-c.testTime>5000))){
       c.testLink=link;c.testRoute=route;c.testTime=0;
       job=c.liveTest=new FutureTask<>(()->probeLive(c));
     }
   }
   job.run(); // FutureTask permits only one caller to execute the probe.
   JSONObject result;
   try{result=job.get();}
   catch(ExecutionException ex){
     synchronized(c){if(c.liveTest==job)c.liveTest=null;}
     if(ex.getCause() instanceof Exception)throw (Exception)ex.getCause();
     throw ex;
   }finally{
     synchronized(c){if(job==c.liveTest&&c.testTime==0)c.testTime=now();}
   }
   require(t==Tunnel.service&&c==Tunnel.live&&!t.lost&&link==t.linkEpoch&&route==c.routeEpoch,"线路已变化");
   if(result.optLong("ms")==0)synchronized(c){if(c.liveTest==job)c.liveTest=null;}
   return result;
 }
 // Probe the live SOCKS inbound. Never write this
 // result to the offline node measurements: routing and targets may differ.
 static JSONObject probeLive(Core c)throws Exception{
  String id=c.get("/proxies/NEXUS").getString("now");
  if(c.plan.optBoolean("coreDns")){
    try{checkDns(c,false);}catch(Exception bad){return obj("ms",0,"id",id,"reason","VPN 内核 DNS 未响应");}
  }
  JSONArray table=c.plan.getJSONObject("cfg").getJSONArray("rules");
  if("rule".equals(c.plan.optString("mode"))&&"MATCH,DIRECT".equals(table.optString(table.length()-1))){
    // Public test URLs may be DIRECT in allow-list mode. Verify the actual
    // selected proxy, not the phone's own Internet connection.
    try{return kernelDelay(c,id,PING).put("id",id);}
    catch(Exception first){
      require(c==Tunnel.live,"线路已变更");
      try{return kernelDelay(c,id,"https://cp.cloudflare.com/generate_204").put("id",id).put("alternate",true);}
      catch(Exception second){return obj("ms",0,"id",id,"reason",failure(c,id,first));}
    }
  }
  OkHttpClient client=direct.newBuilder().connectionPool(new ConnectionPool(0,1,TimeUnit.SECONDS))
    .proxy(new java.net.Proxy(java.net.Proxy.Type.SOCKS,new java.net.InetSocketAddress("127.0.0.1",c.port)))
    .retryOnConnectionFailure(false).followRedirects(false).callTimeout(8,TimeUnit.SECONDS).build();
  if("direct".equals(c.plan.optString("mode"))){
    long before=now();
    try(Response r=client.newCall(request("https://www.baidu.com/").newBuilder().head().build()).execute()){
      require(r.code()>=200&&r.code()<400,"直连验证站返回 HTTP "+r.code());
      return obj("ms",Math.max(1,now()-before),"id",id,"direct",true);
    }finally{client.connectionPool().evictAll();}
  }
  // Avoid two serial timeouts on mobile networks. Only race the backup
  // after a slow or failed primary; both go through the same SOCKS listener.
  BlockingQueue<ProbeResult> replies=new LinkedBlockingQueue<>();
  Call first=client.newCall(request(PING));
  Call backup=client.newCall(request("https://cp.cloudflare.com/generate_204"));
  try{
   if(Tunnel.live!=c)throw new UserError("线路已变更");
   first.enqueue(new ProbeCallback(replies,false));
   ProbeResult best=replies.poll(1100,TimeUnit.MILLISECONDS);
   if(best==null||best.error!=null){
    if(Tunnel.live!=c)throw new UserError("线路已变更");
    backup.enqueue(new ProbeCallback(replies,true));
    int outstanding=best==null?2:1;
    long deadline=now()+8300;
    while(outstanding-->0){
     ProbeResult v=replies.poll(Math.max(1,deadline-now()),TimeUnit.MILLISECONDS);
     if(v==null)break;
     best=v;
     if(v.error==null)break;
    }
   }
   if(Tunnel.live!=c)throw new UserError("线路已变更");
   if(best!=null&&best.error==null)return obj("ms",best.ms,"id",id,"alternate",best.alternate);
   return obj("ms",0,"id",id,"reason",failure(c,id,best==null?new java.net.SocketTimeoutException():best.error));
  }finally{first.cancel();backup.cancel();client.connectionPool().evictAll();}
 }
 static final class ProbeResult {
  final long ms;final boolean alternate;final Exception error;
  ProbeResult(long ms,boolean alt,Exception e){this.ms=ms;alternate=alt;error=e;}
 }
 static final class ProbeCallback implements Callback{
  final BlockingQueue<ProbeResult> q;final boolean alt;final long start=now();
  ProbeCallback(BlockingQueue<ProbeResult> q,boolean alt){this.q=q;this.alt=alt;}
  public void onResponse(Call call,Response r){
   try{q.offer(new ProbeResult(Math.max(1,now()-start),alt,r.code()==204?null:new UserError("验证站返回 HTTP "+r.code())));}
   finally{r.close();}
  }
  public void onFailure(Call call,IOException e){q.offer(new ProbeResult(0,alt,e));}
 }
 static JSONObject delay(Core core,String id,boolean hy2)throws Exception{
  require(core.ids.contains(id),"节点已更改");
  Exception first=null;
  for(String target:new String[]{PING,"https://cp.cloudflare.com/generate_204"}){
   try{
    JSONObject result=core.real?timed(core.via(id),target):kernelDelay(core,id,target);
    return result.put("alternate",!PING.equals(target)).put("method",core.real?"https":"kernel");
   }catch(Exception e){
    if(first==null)first=e;
    if(core.ipv6Nodes.contains(id)&&!network().optBoolean("v6",true))break;
   }
  }
  return obj("ms",0,"reason",failure(core,id,first));
 }
 static JSONObject kernelDelay(Core core,String id,String target)throws Exception{
   HttpUrl url=HttpUrl.parse(core.base+"/proxies/"+id+"/delay").newBuilder().addQueryParameter("timeout","8000").addQueryParameter("expected","204").addQueryParameter("url",target).build();
   try(Response resp=direct.newCall(core.req("/").url(url).build()).execute()){
    require(resp.isSuccessful(),resp.code()==504?"内核测速超时":"内核测速 HTTP "+resp.code());
    int ms=new JSONObject(resp.body().string()).optInt("delay");require(ms>0,"内核未收到响应");return obj("ms",ms);
   }
 }
 static JSONObject timed(OkHttpClient source,String target)throws Exception{
   OkHttpClient c=source.newBuilder().connectionPool(new ConnectionPool(0,1,TimeUnit.SECONDS))
    .cache(null).followRedirects(false).retryOnConnectionFailure(false).callTimeout(10,TimeUnit.SECONDS).build();
   Request req=request(target+"?nx="+token()).newBuilder().header("Cache-Control","no-cache, no-store").get().build();
   long start=System.nanoTime();
   try(Response response=c.newCall(req).execute()){
    require(response.code()==204,"目标返回 HTTP "+response.code());
    read(response.body().byteStream(),1024);
    long elapsed=Math.max(1,Math.round((System.nanoTime()-start)/1e6));
    return obj("ms",elapsed,"cold",elapsed);
   }finally{c.connectionPool().evictAll();}
 }
 static long bandwidth(Core core,JSONObject d)throws Exception{
  int mb=d.optInt("mb");require(mb>=1&&mb<=500,"请选择 1–500 MB");
  OkHttpClient c=core.via(d.getString("id")).newBuilder().callTimeout(90,TimeUnit.SECONDS).build();
  byte[] buf=new byte[65536];long total=mb*1000000L,got=0,start=0,first=0;Core.progress.set(0);
  try{
   while(got<total){
    require(!Core.cancel,"已取消");int limit=(int)Math.min(8000000,total-got);
    Call call=c.newCall(request("https://speed.cloudflare.com/__down?bytes="+limit).newBuilder().header("Accept-Encoding","identity").build());
    Core.speedCall=call;
    try(Response r=call.execute()){
     String type=r.header("Content-Type");long length=r.body().contentLength();
     require(r.code()==200&&(type==null||!type.contains("html")&&!type.contains("json"))&&(length<0||length==limit),"测速站返回异常");
     InputStream in=r.body().byteStream();long end=got+limit;
     while(got<end){
       require(!Core.cancel,"已取消");int n=in.read(buf,0,(int)Math.min(buf.length,end-got));require(n>0,"测速中断");got+=n;Core.progress.set(got);
       if(start==0){first=got;start=now();}
     }
    }
   }
   return (got-first)*1000/Math.max(1,now()-start);
  }finally{Core.speedCall=null;c.connectionPool().evictAll();}
 }
 static JSONObject ipData(JSONObject d)throws Exception{
   JSONObject n=d.getJSONObject("isp"),l=d.getJSONObject("location"),r=d.optJSONObject("risk");if(r==null)r=new JSONObject();
   return obj("source","IPQuery","ip",d.getString("ip"),"org",n.opt("org"),"isp",n.opt("isp"),"asn",n.opt("asn"),"country",l.opt("country"),"region",l.opt("state"),"city",l.opt("city"),"code",l.opt("country_code"),"vpn",r.opt("is_vpn"),"proxy",r.opt("is_proxy"),"risk",r.opt("risk_score"),"dc",r.opt("is_datacenter"),"tor",r.opt("is_tor"),"mobile",r.opt("is_mobile"));
 }
 static JSONObject geo(OkHttpClient c,boolean extra)throws Exception{
  JSONObject out;
  try{out=ipData(json(c,"https://api.ipquery.io/?format=json"));}
  catch(Exception ex){
    JSONObject d=json(c,"https://ipwho.is/"),n=d.getJSONObject("connection");
    out=obj("source","IPwho.is","ip",d.getString("ip"),"org",n.opt("org"),"isp",n.opt("isp"),"asn",n.opt("asn"),"country",d.opt("country"),"city",d.opt("city"),"code",d.opt("country_code"));
  }
  String ip=out.getString("ip");require(ip.matches("[a-fA-F0-9:.]+"),"没有有效的出口地址");
  if(extra){
    try{
      JSONObject item=json(c,"https://proxycheck.io/v3/"+ip).getJSONObject(ip),det=item.getJSONObject("detections");
      out.put("second",obj("type",item.getJSONObject("network").opt("type"),"risk",det.opt("risk"),"vpn",det.opt("vpn"),"proxy",det.opt("proxy"),"tor",det.opt("tor"),"mobile",det.opt("mobile"),"dc",det.opt("hosting"),"anonymous",det.opt("anonymous")));
    }catch(Exception e){out.put("secondError","复核未完成");}
    try{
      JSONArray a=json(c,"https://stat.ripe.net/data/rir/data.json?resource="+ip+"&lod=2").getJSONObject("data").getJSONArray("rirs");
      Set<String> codes=new HashSet<>();for(int i=0;i<a.length();i++){String cc=a.getJSONObject(i).optString("country");if(cc.matches("[A-Z]{2}")&&!cc.matches("EU|ZZ|AP|XX"))codes.add(cc);}
      if(codes.size()==1)out.put("registry",codes.iterator().next());
    }catch(Exception e){out.put("registryError","没有登记地信息");}
  }
  return out;
 }
 static JSONObject check(OkHttpClient c,String name,String host,boolean ws)throws Exception{
    long start=now();String path=host.equals("api.openai.com")?"/v1/models":host.equals("generativelanguage.googleapis.com")?"/v1beta/models":"/";
    String url="https://"+host+path;int status=0,tries=0;String note="未收到响应";boolean ok=false;
    while(tries++<2){
      if(ws){
        CountDownLatch done=new CountDownLatch(1);int[] code={0};
        WebSocket s=c.newWebSocket(request(url),new WebSocketListener(){
         public void onOpen(WebSocket w,Response r){code[0]=101;done.countDown();w.close(1000,"");}
         public void onFailure(WebSocket w,Throwable t,Response r){if(r!=null&&r.code()!=101)code[0]=r.code();done.countDown();}
        });
        done.await(14,TimeUnit.SECONDS);s.cancel();status=code[0];ok=status==101;note=ok?"握手通过":"未确认升级";break;
      }
      try(Response r=c.newCall(request(url)).execute()){status=r.code();ok=r.isSuccessful();note=ok?"入口可达":status==429?"限流":status==401||status==403?"需要授权或被拒绝":"已响应，未验证";break;}
      catch(Exception e){note=error(e);if(tries>=2)break;}
    }
    return obj("kind",ws?"WebSocket":"HTTPS","name",name,"host",host,"ms",now()-start,"passed",ok,"status",status,"note",note,"tries",tries);
 }
 static JSONArray ai(Core core,String choice)throws Exception{
   JSONArray sites=new JSONArray(asset("aiSites.json")),res=new JSONArray();List<Future<JSONObject>> jobs=new ArrayList<>();
   ExecutorService pool=Executors.newFixedThreadPool(3);OkHttpClient c=core.via(null);
   try{
    for(int i=0;i<sites.length();i++){
     JSONArray row=sites.getJSONArray(i);String name=row.getString(0),host=row.getString(1);
     if(!choice.equals("all")&&!choice.equals(host))continue;
     jobs.add(pool.submit(()->check(c,name,host,false)));
     if(host.equals("chatgpt.com")){
      jobs.add(pool.submit(()->check(c,"Codex","chatgpt.com",true)));
      jobs.add(pool.submit(()->check(c,"ChatGPT","ws.chatgpt.com",true)));
      if(!choice.equals("all"))jobs.add(pool.submit(()->check(c,"OpenAI API","api.openai.com",false)));
     }
     if(host.equals("gemini.google.com")){
      jobs.add(pool.submit(()->check(c,"Gemini API","generativelanguage.googleapis.com",false)));
      jobs.add(pool.submit(()->check(c,"Gemini Code Assist","cloudcode-pa.googleapis.com",false)));
     }
    }
    for(Future<JSONObject> f:jobs){require(Tunnel.live==core,"线路已切换");res.put(f.get());}
    return res;
   }finally{pool.shutdownNow();c.connectionPool().evictAll();}
 }
}
