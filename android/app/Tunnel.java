package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import android.app.*;
import android.content.*;
import android.net.*;
import android.os.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;
import hev.htproxy.TProxyService;

public final class Tunnel extends VpnService {
 static volatile Tunnel service;
 static volatile Core live;
 static volatile long generation,started;
 static volatile String issue="";
 static volatile Pending next;
 interface Done{void accept(String err);}
 static class Pending{JSONObject data; Done callback;Pending(JSONObject d,Done cb){data=d;callback=cb;}}
 ParcelFileDescriptor tun;
 JSONObject plan;
 volatile boolean forwarding,closing,starting;
 volatile String dnsMode="";
 JSONObject metrics()throws Exception{
   boolean up=forwarding&&tun!=null&&TProxyService.TProxyIsRunning();
   JSONObject result=obj("active",up,"dns",dnsMode);
   if(up){
     long[] s=TProxyService.TProxyGetStats();
     if(s!=null&&s.length>=4){
       result.put("sent",Math.max(0,s[0]));
       result.put("received",Math.max(0,s[2]));
       result.put("uploadBytes",Math.max(0,s[1])).put("downloadBytes",Math.max(0,s[3]));
     }
   }
   return result;
 }
 int failures;
 final ArrayDeque<Long> restarts=new ArrayDeque<>();
 ScheduledExecutorService monitor=Executors.newSingleThreadScheduledExecutor();
 volatile String pathState="";
 volatile long linkEpoch;
 volatile Network underlying;
 volatile boolean lost;
 volatile boolean registered;
 boolean bestOnly;
 final java.util.concurrent.atomic.AtomicBoolean queued=new java.util.concurrent.atomic.AtomicBoolean();
 // Callbacks are serialized on the main looper. Tracking the default
 // network can track our own VPN even when the core UID bypasses tun0.
 final Map<Network,NetworkCapabilities> links=new LinkedHashMap<>();
 void chooseLink(){
   if(closing||service!=this)return;
   Network next=null;int best=-1;
   for(Map.Entry<Network,NetworkCapabilities> item:links.entrySet()){
     NetworkCapabilities caps=item.getValue();
     int score=(caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)?8:0)
       +(caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)?4:
         caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)?2:0)
       +(item.getKey().equals(underlying)?1:0);
     if(score>best){best=score;next=item.getKey();}
   }
   if(Objects.equals(next,underlying)&&lost==(next==null))return;
   boolean initial=underlying==null&&!lost&&next!=null;
   underlying=next;lost=next==null;
   if(!initial)networkChanged(!lost);
 }
 final ConnectivityManager.NetworkCallback networks=new ConnectivityManager.NetworkCallback(){
   @Override public void onAvailable(Network n){
     if(bestOnly)links.clear();
   }
   @Override public void onCapabilitiesChanged(Network n,NetworkCapabilities caps){
     if(!caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN))return;
     if(caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_SUSPENDED))links.put(n,caps);
     else links.remove(n);
     chooseLink();
   }
   @Override public void onLost(Network n){
     links.remove(n);chooseLink();
   }
 };
 void networkChanged(boolean online){
   long epoch=++linkEpoch;
   pathState=online?"切换网络，正在复核":"等待网络恢复";
   MainActivity.state();
   if(!online)return;
   try{monitor.schedule(()->{
      if(epoch!=linkEpoch||closing||service!=this)return;
      Core c=live;
      if(c==null)return;
      try{c.send("POST","/cache/dns/flush",obj());}catch(Exception ignored){}
      verifyPath(c,epoch,true);
   },1500,TimeUnit.MILLISECONDS);}catch(RejectedExecutionException ignored){}
 }
 long lastPathTest,priorDown,priorUp;
 int stalled;
 void verifyPath(Core c,long epoch,boolean handover){
   lastPathTest=now();
   final long route=c.routeEpoch;
   pool.execute(()->{
     String nextState="";
     try{
       if(Net.checkLive(c,false).optInt("ms")<=0){
         if(handover&&prefs().getBoolean("keep",true)&&!lost&&epoch==linkEpoch&&c==live){
           Thread.sleep(1200);
           if(c!=live||lost||epoch!=linkEpoch||route!=c.routeEpoch)return;
           if(Net.checkLive(c,false).optInt("ms")<=0)nextState="线路未响应，请检查节点";
         }else nextState="线路未响应，请检查节点";
       }
     }catch(Exception e){nextState="线路复核失败，请重试";}
     if(service!=this||c!=live||epoch!=linkEpoch||lost||route!=c.routeEpoch)return;
     pathState=nextState;
     MainActivity.state();
   });
 }
 void tick(){
   if(closing||service!=this)return;
   updateNotification();
   if(now()-lastHealth>=12000&&queued.compareAndSet(false,true)){
     lastHealth=now();
     serial.execute(()->{try{if(service==this&&!closing)check();}finally{queued.set(false);}});
   }
   long seconds=getSystemService(PowerManager.class).isInteractive()?2:20;
   try{monitor.schedule(this::tick,seconds,TimeUnit.SECONDS);}catch(RejectedExecutionException ignored){}
 }
 long lastHealth;
 static boolean active(){return live!=null;}
 static void disconnect(){Tunnel s=service;if(s!=null)s.finish();}
 public void onCreate(){
   super.onCreate();service=this;
   ConnectivityManager cm=getSystemService(ConnectivityManager.class);
   NetworkRequest req=new NetworkRequest.Builder()
     .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
     .addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build();
   Handler handler=new Handler(Looper.getMainLooper());
   if(Build.VERSION.SDK_INT>=31)try{
     cm.registerBestMatchingNetworkCallback(req,networks,handler);registered=true;bestOnly=true;
   }catch(RuntimeException ignored){} // Some ROMs implement only the passive listener.
   if(!registered)try{
     cm.registerNetworkCallback(req,networks,handler);registered=true;
   }catch(RuntimeException ignored){}
   if(registered)handler.postDelayed(()->{if(links.isEmpty())chooseLink();},1000);
 }
 static volatile Map<String,String> cachedNames=Collections.emptyMap();
 static volatile Map<String,String> cachedCountries;
 volatile Map<String,String> countries=Collections.emptyMap();
 volatile String activeNode="";
 long lastBytesTime,lastDown,lastUp,lastNote,lookupTime;
 String lastText="";
 static Map<String,String> countries(JSONObject profile){
   Map<String,String> codes=new HashMap<>();
   JSONArray nodes=profile==null?null:profile.optJSONArray("nodes");
   if(nodes!=null)for(int i=0;i<nodes.length();i++){
     JSONObject n=nodes.optJSONObject(i);
     if(n!=null && n.optString("regionCode").matches("[A-Za-z]{2}"))
       codes.put(n.optString("id"),n.optString("regionCode").toUpperCase(Locale.ROOT));
   }
   return codes;
 }
 static void onProfile(JSONObject profile){
   Map<String,String> labels=new HashMap<>();
   JSONArray ns=profile==null?null:profile.optJSONArray("nodes");
   if(ns!=null)for(int i=0;i<ns.length();i++){
     JSONObject n=ns.optJSONObject(i);
     if(n!=null)labels.put(n.optString("id"),n.optString("name").replaceAll("[\\p{Cntrl}]"," "));
   }
   cachedNames=labels;
   cachedCountries=countries(profile);
   Tunnel t=service;if(t!=null)t.countries=cachedCountries;
 }
 String flag(){
   String code=countries.get(activeNode);
   if(code==null)return "🌐";
   return new String(Character.toChars(0x1f1e6+code.charAt(0)-65))+new String(Character.toChars(0x1f1e6+code.charAt(1)-65));
 }
 static String units(long n){
   if(n<1024)return n+" B";
   int k=0;double v=n;
   while(v>=1024&&k<3){v/=1024;k++;}
   return String.format(Locale.US,v<10?"%.1f %s":"%.0f %s",v,new String[]{"B","KB","MB","GB"}[k]);
 }
 void updateNotification(){
  Core c=live;if(c==null||closing||starting||service!=this)return;
  try{
   long t=now();
   boolean screen=getSystemService(PowerManager.class).isInteractive();
   if(!screen&&t-lastNote<15000)return;
   if(!forwarding&&t-lastNote<5000)return;
   if(!"select".equals(c.plan.optString("policy"))&&t-lookupTime>=5000){
     activeNode=c.get("/proxies/NEXUS").getString("now");lookupTime=t;
   }
   long down,up;
   if(forwarding){
     long[] a=TProxyService.TProxyGetStats();if(a==null||a.length<4)return;
     up=a[1];down=a[3];
   }else{
     JSONObject x=c.get("/connections");up=x.optLong("uploadTotal");down=x.optLong("downloadTotal");
   }
   long dt=Math.max(1,t-lastBytesTime);
   String title="direct".equals(plan.optString("mode"))?"全部直连":flag()+"  "+cachedNames.getOrDefault(activeNode,"NexusProxy");
   String line="↓ "+units(Math.max(0,down-lastDown)*1000/dt)+"/s    ↑ "+units(Math.max(0,up-lastUp)*1000/dt)+"/s";
   String total="累计下载 "+units(down)+"    上传 "+units(up);
   if(!pathState.isEmpty())line=pathState+" · "+line;
   lastBytesTime=t;lastDown=down;lastUp=up;lastNote=t;
   if(lastText.equals(title+line+total))return;
   Notification note=notice(title,line,total);
   synchronized(this){
     if(c!=live||closing||service!=this)return;
     getSystemService(NotificationManager.class).notify(51,note);
     lastText=title+line+total;
   }
  }catch(Exception ignored){} // A failed status read must not stop VPN forwarding.
 }
 Notification notice(String title,String text,String total){
  Intent stop=new Intent(this,Tunnel.class).setAction("STOP");
  return new Notification.Builder(this,CHANNEL).setContentTitle(title).setContentText(text)
   .setStyle(new Notification.BigTextStyle().bigText(total.isEmpty()?text:text+"\n"+total))
   .setShowWhen(false).setVisibility(Notification.VISIBILITY_PRIVATE).setSmallIcon(R.drawable.tile).setContentIntent(open()).setOngoing(true).setOnlyAlertOnce(true)
   .addAction(new Notification.Action.Builder(null,"断开代理",PendingIntent.getService(this,8,stop,PendingIntent.FLAG_IMMUTABLE)).build()).build();
 }
 public int onStartCommand(Intent intent,int flags,int id){
   String action=intent==null?"RESTORE":intent.getAction();
   if("STOP".equals(action)){serial.execute(this::finish);return START_NOT_STICKY;}
   if(live==null)startForeground(51,notice("NexusProxy","正在建立连接…",""));
   Pending pending=next;next=null;
   serial.execute(()->{
    String msg="";
     if(closing||starting||live!=null){
      if(pending!=null)pending.callback.accept("请等待上次操作结束");
      return;
    }
     try{
     starting=true;
     if(pending==null){
      require("BOOT".equals(action)?prefs().getBoolean("boot",false):prefs().getBoolean("resume",false),"未开启自动启动");
      plan=load("last");
     }else plan=pending.data;
     require(plan!=null&&(!"BOOT".equals(action)||plan.optBoolean("system")),"请先在应用中连接一次");
     if(pending==null)Core.upgradePlan(plan);
     issue=registered?"":"系统未允许监听网络切换，请在切换后手动验证线路";
     try{if(cachedCountries==null)onProfile(load("profile"));countries=cachedCountries;}catch(Exception ignored){}
     connect();
     prefs().edit().putBoolean("resume",prefs().getBoolean("keep",plan.optBoolean("keepAlive",true))).apply();
     try{save("last",plan);}catch(Exception e){new android.util.AtomicFile(file("last")).delete();prefs().edit().putBoolean("resume",false).apply();issue="已连接，但恢复配置保存失败，请检查存储空间";}
     lastHealth=now();
     monitor.schedule(this::tick,1,TimeUnit.SECONDS);
    }catch(Throwable e){msg=error(e);issue=msg;finish();}
    finally{starting=false;if(pending!=null)pending.callback.accept(msg);MainActivity.state();}
   });
   return START_STICKY;
 }
 void connect()throws Exception{
  Core c=new Core(plan,false);
  try{
    if(plan.optBoolean("system")){
      require(prepare(this)==null,"请重新授权 VPN");
      int mtu=plan.optInt("mtu",1400);if(mtu<1280||mtu>1500)mtu=1400;
      boolean v6=plan.optBoolean("ipv6",true);
      boolean coreDns=plan.optBoolean("coreDns");
      if(coreDns){
        try{Net.checkDns(c,false);}
        catch(Exception badDns){throw new UserError("内核 DNS 自检失败，未接管手机流量。请在网络设置中切换到兼容 DNS 再连接");}
      }
      dnsMode=coreDns?"core":"mapped";
      Builder builder=new Builder().setSession("NexusProxy").setMtu(mtu).setMetered(false)
       .addAddress("172.19.0.1",30).addRoute("0.0.0.0",0).addDnsServer("172.19.0.2")
       .setConfigureIntent(open()).setBlocking(false);
      boolean only=plan.optBoolean("onlyApps");int count=0,missingApps=0;if(!only)builder.addDisallowedApplication(getPackageName());
      if(v6)builder.addAddress("fdfe:dcba:9876::1",126).addRoute("::",0);
      JSONArray excluded=plan.optJSONArray("exclude");
      if(excluded!=null)for(int i=0;i<excluded.length();i++){
         String name=excluded.optString(i);
         require(name.matches("[a-zA-Z0-9_.]+")&&!name.equals(getPackageName()),"应用包名无效");
         try{if(only)builder.addAllowedApplication(name);else builder.addDisallowedApplication(name);count++;}
         catch(android.content.pm.PackageManager.NameNotFoundException missing){missingApps++;}
      }
      require(!only||count>0,"白名单没有可用应用，未接管任何流量，请重新选择");
      if(missingApps>0)issue="有 "+missingApps+" 个包名不可用，已保留名单，请核对应用分流";
      tun=builder.establish();require(tun!=null,"未获得 VPN 授权");
      String conf="tunnel:\n  mtu: "+mtu+"\n  ipv4: 172.19.0.1\n"+(v6?"  ipv6: 'fdfe:dcba:9876::1'\n":"")+
      "socks5:\n  port: "+c.port+"\n  address: 127.0.0.1\n  udp: 'udp'\n"+
      (coreDns?"":"mapdns:\n  address: 172.19.0.2\n  port: 53\n  network: 100.64.0.0\n  netmask: 255.192.0.0\n  cache-size: 8192\n")+
      "misc:\n  task-stack-size: 86016\n  log-level: warn\n";
      File f=file("tunnel.yml");write(f,bytes(conf));
      forwarding=TProxyService.TProxyStartService(f.getAbsolutePath(),tun.getFd());
      long deadline=now()+1200;
      while(forwarding&&!TProxyService.TProxyIsRunning()&&now()<deadline)Thread.sleep(15);
      require(forwarding&&TProxyService.TProxyIsRunning(),"VPN 转发模块启动失败");
    }
    activeNode=plan.optString("selected");
    lastText="";lastBytesTime=now();lastDown=lastUp=lastNote=lookupTime=0;
    generation++;started=now();live=c;failures=0;
    stalled=0;priorDown=priorUp=0;lastPathTest=now();pathState=lost?"等待网络恢复":"";
    startForeground(51,notice("direct".equals(plan.optString("mode"))?"全部直连":"NexusProxy  "+flag(),"↓ 0 B/s    ↑ 0 B/s","累计下载 0 B    上传 0 B"));
    Quick.refresh();
  }catch(Throwable e){c.close();release();throw e;}
 }
 void check(){
  if(live==null||closing)return;
  try{
    if(live.ok()&&(!forwarding||TProxyService.TProxyIsRunning())){
      failures=0;
      if(forwarding&&!lost&&!"direct".equals(plan.optString("mode"))){
        long[] a=TProxyService.TProxyGetStats();
        if(a!=null&&a.length>=4){
          stalled=a[1]>priorUp&&a[3]==priorDown?stalled+1:0;
          priorUp=a[1];priorDown=a[3];
          if(stalled>=2&&now()-lastPathTest>90000&&getSystemService(PowerManager.class).isInteractive()){
            verifyPath(live,linkEpoch,false);
          }
        }
      }
      return;
    }
  }catch(Throwable ignored){}
  if(++failures<3&&live.alive())return;
  while(!restarts.isEmpty()&&now()-restarts.peek()>120000)restarts.remove();
  if(!prefs().getBoolean("keep",true)||restarts.size()>=3){issue="连接异常，请重新连接";finish();return;}
  restarts.add(now());
  try{release();connect();issue="已恢复代理服务";MainActivity.state();}catch(Throwable e){issue=error(e);finish();}
 }
 void release(){
   Core c=live;live=null;
   if(forwarding){forwarding=false;TProxyService.TProxyStopService();}
   dnsMode="";
   if(tun!=null){try{tun.close();}catch(Exception ignored){}tun=null;}
   if(c!=null)c.close();
 }
 synchronized void finish(){
  if(closing)return;closing=true;
  prefs().edit().putBoolean("resume",false).apply();
  monitor.shutdownNow();release();stopForeground(STOP_FOREGROUND_REMOVE);stopSelf();Quick.refresh();MainActivity.state();
 }
 public void onRevoke(){serial.execute(this::finish);}
 public void onDestroy(){
   if(registered)try{getSystemService(ConnectivityManager.class).unregisterNetworkCallback(networks);}catch(RuntimeException ignored){}
   monitor.shutdownNow();
   if(service==this){
     service=null;Core owned=live;
     serial.execute(()->{if(!closing){closing=true;if(owned==live||service==null)release();}});
   }
   super.onDestroy();
 }
}
