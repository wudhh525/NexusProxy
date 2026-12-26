package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import java.io.*;
import java.util.concurrent.*;
import org.json.*;
import okhttp3.*;
class Rules {
 static final String[] names={"geosite","geoip","ai-world","ai-cn","world"};
 static final String[] paths={"geosite/cn","geoip/cn","geosite/category-ai-!cn","geosite/category-ai-cn","geosite/geolocation-!cn"};
 static final String[] keys={"domains","ips","ai","mainland","world"};
 static JSONObject built()throws Exception{return obj("builtin",true,"rev","72a5474a02fc0877e3471fb9fe37c6c9ddc012cd","date","2026-12-22","domains",110177,"ips",5427,"ai",250,"mainland",140,"world",26855);}
 static synchronized JSONObject info()throws Exception{
  String meta=prefs().getString("rules",null);
  if(meta==null)return built();
  try{
   JSONObject m=new JSONObject(meta);
   String rev=m.getString("rev");require(rev.matches("[a-f0-9]{40}"),"版本无效");
   // Four-provider caches predate the world set. Do not discard their CN/AI updates.
   if(!m.has("world")&&!m.has("sha-world"))m.put("incomplete",true).put("world",built().getInt("world"));
   for(String name:names)if(!fromAssets(m,name))require(file("rules-"+rev+"/"+name+".mrs").length()>0,"缺少规则");
   return m;
  }catch(Exception bad){return built().put("fallback",true);}
 }
 static String digest(byte[] body)throws Exception{
  return android.util.Base64.encodeToString(java.security.MessageDigest.getInstance("SHA-256").digest(body),android.util.Base64.NO_WRAP);
 }
 static boolean fromAssets(JSONObject m,String f){
   return m.optBoolean("builtin")||("world".equals(f)&&m.optBoolean("incomplete"));
 }
 static byte[] source(JSONObject m,String f)throws Exception{
   String name=f+".mrs";
   byte[] b=read(fromAssets(m,f)?app.getAssets().open("rules/"+name):new FileInputStream(file("rules-"+m.getString("rev")+"/"+name)),10<<20);
   if(m.has("sha-"+f))require(m.getString("sha-"+f).equals(digest(b)),f+" 文件摘要不一致");
   return b;
 }
 static synchronized JSONObject copy(File where,JSONObject providers)throws Exception{
   JSONObject m=info();
   try{return copySet(where,m,providers);}
   catch(Exception ex){
    if(m.optBoolean("builtin"))throw ex;
    prefs().edit().remove("rules").apply();
    Tunnel.issue="缓存规则损坏，已回退到内置规则";
    return copySet(where,built(),providers);
   }
 }
 static JSONObject copySet(File where,JSONObject m,JSONObject providers)throws Exception{
   java.util.HashSet<String> needed=new java.util.HashSet<>();
   if(providers!=null){
    java.util.Iterator<String> i=providers.keys();
    while(i.hasNext())needed.add(providers.getJSONObject(i.next()).optString("path"));
   }
   for(String f:names){
    String name=f+".mrs";
    if(providers!=null&&!needed.contains("./"+name)&&!needed.contains(name))continue;
    byte[] data=source(m,f);
    // This is a private per-session directory. The core opens it only after all writes finish.
    try(FileOutputStream stream=new FileOutputStream(new File(where,name))){stream.write(data);}
   }
   return m;
 }
 static boolean newer(String candidate,String current){
  String[] a=candidate.split("\\."),b=current.split("\\.");
  for(int i=0;i<Math.max(a.length,b.length);i++){
   int x=i<a.length?Integer.parseInt(a[i]):0,y=i<b.length?Integer.parseInt(b[i]):0;
   if(x!=y)return x>y;
  }
  return false;
 }
 static final String[] providers={"CN-Domain","CN-IP","AI-World","AI-CN","World-Domain"};
 static JSONObject counts(Core c,JSONObject requested,JSONObject expected,JSONObject previous)throws Exception{
   JSONObject result=new JSONObject();
   if(requested==null||requested.length()==0)return result;
   // The controller can accept requests before file providers have loaded.
   long deadline=now()+10000;
   int pause=25;
   while(true){
    require(c.alive(),"等待规则时内核已退出");
    JSONObject loaded=c.get("/providers/rules").getJSONObject("providers");
    String missing=null;
    for(int i=0;i<names.length;i++){
      String id=providers[i];if(!requested.has(id))continue;
      JSONObject item=loaded.optJSONObject(id);
      int n=item==null?0:item.optInt("ruleCount");
      if(n<(id.startsWith("AI-")?50:1000)||n>8000000){missing=id+" 未加载或条数异常："+n;break;}
      int want=expected==null?0:expected.optInt(keys[i]);
      if(want>0&&n!=want){missing=id+" 数量回读不符：期望 "+want+"，当前 "+n;break;}
      if(previous!=null&&previous.has(id)&&previous.getString(id).equals(item.optString("updatedAt"))){
        missing=id+" 内核仍在使用旧规则";break;
      }
      result.put(id,n);
    }
    if(missing==null)return result;
    require(now()<deadline,missing);
    Thread.sleep(pause);pause=Math.min(250,pause*2);
   }
 }
 static void verify(File src,JSONObject meta)throws Exception{
   JSONObject p=new JSONObject();JSONArray rules=new JSONArray();
   for(int i=0;i<names.length;i++){
     p.put(providers[i],obj("type","file","behavior",i==1?"ipcidr":"domain","format","mrs","path","./"+names[i]+".mrs"));
     rules.put("RULE-SET,"+providers[i]+",REJECT");
   }
   JSONObject cfg=obj("mode","rule","allow-lan",false,"bind-address","127.0.0.1","rule-providers",p,
     "proxies",new JSONArray().put(obj("type","socks5","name","n-selftest","server","127.0.0.1","port",9)),"rules",rules.put("MATCH,REJECT"));
   Core validator=new Core(obj("cfg",cfg),true,true,src);
   try{
    JSONObject stats=counts(validator,p,null,null);
    for(int i=0;i<names.length;i++)meta.put(keys[i],stats.getInt(providers[i]));
   }finally{validator.close();}
 }
 static int reload(Core c,JSONObject data,boolean force)throws Exception{
   JSONObject p=c.plan.getJSONObject("cfg").optJSONObject("rule-providers");
   if(p==null||p.length()==0)return 0;
   JSONObject before=c.get("/providers/rules").getJSONObject("providers"),previous=new JSONObject();
   int changed=0;
   for(int i=0;i<names.length;i++)if(p.has(providers[i])){
     String id=providers[i];
     File dest=new File(c.dir,names[i]+".mrs");
     byte[] b=source(data,names[i]);
     JSONObject item=before.optJSONObject(id);
     if(!force&&item!=null&&item.optInt("ruleCount")==data.optInt(keys[i])&&dest.length()==b.length
        &&java.util.Arrays.equals(b,read(new FileInputStream(dest),10<<20)))continue;
     if(item!=null&&!item.optString("updatedAt").isEmpty())previous.put(id,item.getString("updatedAt"));
     write(dest,b);
     require(java.util.Arrays.equals(b,read(new FileInputStream(dest),10<<20)),id+" 运行文件回读失败");
     c.send("PUT","/providers/rules/"+id,obj());
     changed++;
   }
   JSONObject stats=counts(c,p,data,previous);
   if(changed>0)c.routingChanged();
   c.counts=stats;c.revision=data.getString("rev");
   return changed;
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
    int changed=active==null?0:reload(active,m,false);
    require(prefs().edit().putString("rules",m.optBoolean("builtin")?null:m.toString()).commit(),"存储提交失败");
    m.put("mounted",active!=null&&active.counts.length()>0).put("changed",changed);
   }catch(Exception e){
    prefs().edit().putString("rules",prev).apply();
    if(active!=null&&Tunnel.live==active)try{reload(active,old,true);}catch(Exception again){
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
 static void download(int i,String rev,File dir,JSONObject m,String step)throws Exception{
   byte[] body=Downloads.fetch("https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/"+rev+"/geo/"+paths[i]+".mrs",step,10<<20,null);
   require(body.length>100&&(body[0]&255)==40&&(body[1]&255)==181&&(body[2]&255)==47&&(body[3]&255)==253,"响应不是有效 MRS 压缩文件");
   m.put("sha-"+names[i],digest(body));
   File saved=new File(dir,names[i]+".mrs");
   Downloads.stage("写入并校验 "+providers[i]);
   write(saved,body);
   require(digest(read(new FileInputStream(saved),10<<20)).equals(m.getString("sha-"+names[i])),"写入回读校验失败");
 }
 static final Object lock=new Object();
 static JSONObject action(String op)throws Exception{
   if("info".equals(op))return info();
   synchronized(lock){
    JSONObject prev=info();
    if(op.equals("reset")){JSONObject m=built();commit(prev,m);return m;}
    if(!op.equals("update"))return prev;
    String step="检查规则版本",rev="";
    try{
     JSONObject data=new JSONArray(Downloads.text("https://api.github.com/repos/MetaCubeX/meta-rules-dat/commits?sha=meta&per_page=1",step)).getJSONObject(0);
     rev=data.getString("sha");require(rev.matches("[a-f0-9]{40}"),"规则版本号无效");
     if(rev.equals(prev.getString("rev"))&&!prev.optBoolean("fallback")){
       boolean ok=true,legacy=false;
       JSONObject validated=new JSONObject(prev.toString());
       if(!prev.optBoolean("builtin"))for(String f:names){
         if(fromAssets(prev,f))continue;
         String hash=digest(read(new FileInputStream(file("rules-"+rev+"/"+f+".mrs")),10<<20));
         if(!prev.has("sha-"+f)){legacy=true;validated.put("sha-"+f,hash);}
         else if(!hash.equals(prev.optString("sha-"+f)))ok=false;
       }
       if(ok&&prev.optBoolean("incomplete")){
         int i=names.length-1;
         download(i,rev,file("rules-"+rev),validated,step="补齐境外域名库");
         validated.remove("incomplete");legacy=true;
       }
       if(ok){
         if(legacy){Downloads.stage(step="验证旧版规则缓存");verify(file("rules-"+rev),validated);}
         if(legacy||Tunnel.live!=null)commit(prev,validated);
         return validated;
       }
       // Avoid overwriting any active files on repair.
       throw new UserError("本地规则损坏，请先恢复内置，再重新更新");
     }
     JSONObject m=obj("rev",rev,"date",data.getJSONObject("commit").getJSONObject("committer").getString("date"),"builtin",false);
     File dir=file("rules-"+rev);
     require(dir.isDirectory()||dir.mkdirs(),"无法创建应用私有规则目录，请检查存储空间");
     require(dir.canWrite()&&dir.getUsableSpace()>20L*1024*1024,"目录不可写或剩余空间小于 20 MB");
     for(int i=0;i<names.length;i++)download(i,rev,dir,m,step="下载 "+(i+1)+"/"+names.length+" · "+providers[i]);
     Downloads.stage(step="独立内核校验 "+names.length+" 个规则集");
     verify(dir,m);
     Downloads.stage(step="应用并回读运行规则");
     commit(prev,m);
     return m;
    }catch(Exception e){
      if(!rev.equals(prev.optString("rev")))clean(rev);
      String msg=Downloads.fault(e);
      throw new UserError(step+"："+msg+(msg.contains("回滚失败")?"":" · 保留原规则"));
    }
   }
 }
}
