package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import java.io.*;
import java.util.concurrent.*;
import org.json.*;
import okhttp3.*;
class Rules {
 static final String[] names={"geosite","geoip","ai-world","ai-cn"};
 static final String[] paths={"geosite/cn","geoip/cn","geosite/category-ai-!cn","geosite/category-ai-cn"};
 static final String[] keys={"domains","ips","ai","mainland"};
 static JSONObject built()throws Exception{return obj("builtin",true,"rev","72a5474a02fc0877e3471fb9fe37c6c9ddc012cd","date","2026-12-22","domains",110177,"ips",5427,"ai",250,"mainland",140);}
 static JSONObject info()throws Exception{
  String meta=prefs().getString("rules",null);
  if(meta==null)return built();
  try{
   JSONObject m=new JSONObject(meta);
   String rev=m.getString("rev");require(rev.matches("[a-f0-9]{40}"),"版本无效");
   for(String name:names)require(file("rules-"+rev+"/"+name+".mrs").length()>0,"缺少规则");
   return m;
  }catch(Exception bad){return built().put("fallback",true);}
 }
 static String digest(byte[] body)throws Exception{
  return android.util.Base64.encodeToString(java.security.MessageDigest.getInstance("SHA-256").digest(body),android.util.Base64.NO_WRAP);
 }
 static synchronized String copy(File where,JSONObject providers)throws Exception{
   JSONObject m=info();
   try{return copySet(where,m,providers);}
   catch(Exception ex){
    if(m.optBoolean("builtin"))throw ex;
    prefs().edit().remove("rules").apply();
    Tunnel.issue="缓存规则损坏，已回退到内置规则";
    return copySet(where,built(),providers);
   }
 }
 static String copySet(File where,JSONObject m,JSONObject providers)throws Exception{
   String rev=m.getString("rev");
   java.util.HashSet<String> needed=new java.util.HashSet<>();
   if(providers!=null){
    java.util.Iterator<String> i=providers.keys();
    while(i.hasNext())needed.add(providers.getJSONObject(i.next()).optString("path"));
   }
   for(String f:names){
    String name=f+".mrs";
    if(providers!=null&&!needed.contains("./"+name)&&!needed.contains(name))continue;
    byte[] data=read(m.optBoolean("builtin")?app.getAssets().open("rules/"+name):new FileInputStream(file("rules-"+rev+"/"+name)),10<<20);
    if(m.has("sha-"+f))require(m.getString("sha-"+f).equals(digest(data)),"本地规则校验失败");
    // This is a private per-session directory. The core opens it only after all writes finish.
    try(FileOutputStream stream=new FileOutputStream(new File(where,name))){stream.write(data);}
   }
   return rev;
 }
 static boolean newer(String candidate,String current){
  String[] a=candidate.split("\\."),b=current.split("\\.");
  for(int i=0;i<Math.max(a.length,b.length);i++){
   int x=i<a.length?Integer.parseInt(a[i]):0,y=i<b.length?Integer.parseInt(b[i]):0;
   if(x!=y)return x>y;
  }
  return false;
 }
 static final String[] providers={"CN-Domain","CN-IP","AI-World","AI-CN"};
 static JSONObject counts(Core c,JSONObject requested)throws Exception{
   JSONObject result=new JSONObject();
   if(requested==null||requested.length()==0)return result;
   // The controller can accept requests before file providers have loaded.
   long deadline=now()+10000;
   int pause=25;
   while(true){
    require(c.alive(),"等待规则时内核已退出");
    JSONObject loaded=c.get("/providers/rules").getJSONObject("providers");
    String missing=null;
    for(int i=0;i<4;i++){
      String id=providers[i];if(!requested.has(id))continue;
      JSONObject item=loaded.optJSONObject(id);
      int n=item==null?0:item.optInt("ruleCount");
      if(n<(i>1?50:1000)){missing=id+" 未加载或条数异常："+n;break;}
      result.put(id,n);
    }
    if(missing==null)return result;
    require(now()<deadline,missing);
    Thread.sleep(pause);pause=Math.min(250,pause*2);
   }
 }
 static void verify(File src,JSONObject meta)throws Exception{
   JSONObject p=new JSONObject();JSONArray rules=new JSONArray();
   for(int i=0;i<4;i++){
     p.put(providers[i],obj("type","file","behavior",i==1?"ipcidr":"domain","format","mrs","path","./"+names[i]+".mrs"));
     rules.put("RULE-SET,"+providers[i]+",REJECT");
   }
   JSONObject cfg=obj("mode","rule","allow-lan",false,"bind-address","127.0.0.1","rule-providers",p,
     "proxies",new JSONArray().put(obj("type","socks5","name","n-selftest","server","127.0.0.1","port",9)),"rules",rules.put("MATCH,REJECT"));
   Core validator=new Core(obj("cfg",cfg),true,true,src);
   try{
    JSONObject stats=counts(validator,p);
    for(int i=0;i<4;i++)meta.put(keys[i],stats.getInt(providers[i]));
   }finally{validator.close();}
 }
 static void reload(Core c,JSONObject data)throws Exception{
   JSONObject p=c.plan.getJSONObject("cfg").optJSONObject("rule-providers");
   if(p==null||p.length()==0)return;
   for(int i=0;i<4;i++)if(p.has(providers[i])){
     String f=names[i]+".mrs";
     byte[] b=read(data.optBoolean("builtin")?app.getAssets().open("rules/"+f):new FileInputStream(file("rules-"+data.getString("rev")+"/"+f)),10<<20);
     require(!data.has("sha-"+names[i])||digest(b).equals(data.getString("sha-"+names[i])),"文件摘要不一致");
     write(new File(c.dir,f),b);
     c.send("PUT","/providers/rules/"+providers[i],obj());
   }
   JSONObject stats=counts(c,p);
   for(int i=0;i<4;i++)if(p.has(providers[i]))require(stats.getInt(providers[i])==data.getInt(keys[i]),providers[i]+" 数量回读不符");
   c.counts=stats;c.revision=data.getString("rev");
 }
 static void commit(JSONObject old,JSONObject m)throws Exception{
   // Serialize the short activation step with VPN startup, changes and shutdown.
   try{serial.submit(()->{commitActive(old,m);return true;}).get();}
   catch(ExecutionException e){throw new UserError(Downloads.fault(e.getCause()));}
 }
 static synchronized void commitActive(JSONObject old,JSONObject m)throws Exception{
   Core active=Tunnel.live;
   String prev=prefs().getString("rules",null);
   try{
    if(active!=null)reload(active,m);
    require(prefs().edit().putString("rules",m.optBoolean("builtin")?null:m.toString()).commit(),"存储提交失败");
   }catch(Exception e){
    prefs().edit().putString("rules",prev).apply();
    if(active!=null&&Tunnel.live==active)try{reload(active,old);}catch(Exception again){
      throw new UserError("未切换本地版本，运行中规则回滚失败，请断开重连："+Downloads.fault(again));
    }
    throw e;
   }
   if(!old.optBoolean("builtin")&&!m.getString("rev").equals(old.getString("rev")))clean(old.getString("rev"));
 }
 static void clean(String rev){
   if(!rev.matches("[a-f0-9]{40}"))return;
   File path=file("rules-"+rev);File[] files=path.listFiles();if(files!=null)for(File f:files)f.delete();path.delete();
 }
 static final Object lock=new Object();
 static JSONObject action(String op)throws Exception{
   synchronized(lock){
    JSONObject prev=info();
    if(op.equals("reset")){commit(prev,built());return built();}
    if(!op.equals("update"))return prev;
    String step="检查规则版本",rev="";
    try{
     JSONObject data=new JSONArray(Downloads.text("https://api.github.com/repos/MetaCubeX/meta-rules-dat/commits?sha=meta&per_page=1",step)).getJSONObject(0);
     rev=data.getString("sha");require(rev.matches("[a-f0-9]{40}"),"规则版本号无效");
     if(rev.equals(prev.getString("rev"))&&!prev.optBoolean("fallback")){
       boolean ok=true,legacy=false;
       JSONObject validated=new JSONObject(prev.toString());
       if(!prev.optBoolean("builtin"))for(String f:names){
         String hash=digest(read(new FileInputStream(file("rules-"+rev+"/"+f+".mrs")),10<<20));
         if(!prev.has("sha-"+f)){legacy=true;validated.put("sha-"+f,hash);}
         else if(!hash.equals(prev.optString("sha-"+f)))ok=false;
       }
       if(ok){
         if(legacy){Downloads.stage(step="验证旧版规则缓存");verify(file("rules-"+rev),validated);}
         if(legacy||Tunnel.live!=null&&!rev.equals(Tunnel.live.revision))commit(prev,validated);
         return validated;
       }
       // Avoid overwriting any active files on repair.
       throw new UserError("本地规则损坏，请先恢复内置，再重新更新");
     }
     JSONObject m=obj("rev",rev,"date",data.getJSONObject("commit").getJSONObject("committer").getString("date"),"builtin",false);
     File dir=file("rules-"+rev);
     require(dir.isDirectory()||dir.mkdirs(),"无法创建应用私有规则目录，请检查存储空间");
     require(dir.canWrite()&&dir.getUsableSpace()>20L*1024*1024,"目录不可写或剩余空间小于 20 MB");
     for(int i=0;i<4;i++){
       String name=names[i]+".mrs";
       step="下载 "+(i+1)+"/4 · "+providers[i];
       byte[] body=Downloads.fetch("https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/"+rev+"/geo/"+paths[i]+".mrs",step,10<<20,null);
       step="写入 "+name;
       require(body.length>100&&(body[0]&255)==40&&(body[1]&255)==181&&(body[2]&255)==47&&(body[3]&255)==253,"响应不是有效 MRS 压缩文件");
       m.put("sha-"+names[i],digest(body));
       File saved=new File(dir,name);
       write(saved,body);
       require(digest(read(new FileInputStream(saved),10<<20)).equals(m.getString("sha-"+names[i])),"写入回读校验失败");
     }
     Downloads.stage(step="独立内核校验四个规则集");
     verify(dir,m);
     Downloads.stage(step="应用并回读运行规则");
     commit(prev,m);
     return m;
    }catch(Exception e){
      if(!rev.equals(prev.optString("rev")))clean(rev);
      throw new UserError(step+"："+Downloads.fault(e)+" · 原版本保留");
    }
   }
 }
}
