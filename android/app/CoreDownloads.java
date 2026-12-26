package app.nexusproxy.mobile;

import static app.nexusproxy.mobile.Nexus.*;
import android.net.Uri;
import java.io.*;
import java.nio.file.*;
import java.util.concurrent.TimeUnit;
import java.util.regex.*;
import okhttp3.*;
import org.json.*;

// Only accept archives matching an authenticated GitHub release for this ABI.
// Files in cache are never executed. A partial and a verified archive are distinct.
final class CoreDownloads {
 static final long LIMIT=96L<<20;
 static final Pattern RANGE=Pattern.compile("bytes (\\d+)-(\\d+)/(\\d+)");
 static volatile Call active;
 static volatile String downloading="";
 static volatile boolean paused;
 static File cache(String kind,String suffix){return new File(app.getCacheDir(),"update-"+kind+suffix);}
 static void clear(String kind){
   for(String suffix:new String[]{".part",".ready",".local"})cache(kind,suffix).delete();
   prefs().edit().remove(kind+".archive").remove(kind+".paused").apply();
 }
 static void describe(JSONObject result,String kind)throws Exception{
   String hash=result.optString("sha");
   if(hash.isEmpty()||!hash.equals(prefs().getString(kind+".archive","")))return;
   File f=cache(kind,".ready");
   if(f.isFile()&&f.length()==result.optLong("size"))result.put("staged",true);
   else result.put("partial",cache(kind,".part").length()).put("paused",prefs().getBoolean(kind+".paused",false));
 }
 static JSONObject release(String kind)throws Exception{
   require("mihomo".equals(kind)||"xray".equals(kind)&&Core.hasXray(),"不支持的内核");
   JSONObject m=new JSONObject(prefs().getString("meta."+kind,"{}"));
   require(m.optString("sha").matches("[a-f0-9]{64}")&&Core.abi().equals(m.optString("abi"))
     &&m.optLong("size")>0&&m.optLong("size")<=LIMIT,"请先检查此内核版本以获取官方校验信息");
   require(Rules.newer(m.getString("latest"),Upgrades.version(kind)),"已是当前版本，无需更新");
   return m;
 }
 static void init(String kind,JSONObject m)throws Exception{
   if(!m.getString("sha").equals(prefs().getString(kind+".archive",""))){
     clear(kind);
     require(prefs().edit().putString(kind+".archive",m.getString("sha")).commit(),"无法保存下载记录");
   }
 }
 static boolean valid(File f,JSONObject m)throws Exception{
   return f.isFile()&&f.length()==m.getLong("size")&&Downloads.sha(f).equals(m.getString("sha"));
 }
 static void finish(String kind,File f,JSONObject m)throws Exception{
   Downloads.stage("校验 "+kind+" · SHA-256");
   if(!valid(f,m)){f.delete();throw new UserError("文件与官方 "+Core.abi()+" v"+m.getString("latest")+" 不匹配，未安装");}
   Files.move(f.toPath(),cache(kind,".ready").toPath(),StandardCopyOption.REPLACE_EXISTING);
   prefs().edit().remove(kind+".paused").apply();
 }
 static void local(String kind,Uri uri)throws Exception{
   synchronized(Upgrades.installLock){
     require(prefs().getString("pending","").isEmpty(),"请先完成上一次安装");
     JSONObject m=release(kind);
     init(kind,m);
     File f=cache(kind,".local");
     try{
       try(InputStream in=app.getContentResolver().openInputStream(uri);OutputStream out=new FileOutputStream(f)){
         require(in!=null,"无法打开压缩包");
         try{Downloads.pipe(in,out,m.getLong("size"),m.getLong("size"),"读取本地 "+kind);}
         catch(UserError e){throw new UserError("压缩包大小不匹配，请选择 "+kind+" "+Core.abi()+" v"+m.getString("latest")+" 的官方原包");}
       }
       finish(kind,f,m);
       cache(kind,".part").delete();
     }finally{f.delete();}
   }
 }
 static void pause(String kind){
   if(!kind.equals(downloading))return;
   paused=true;
   prefs().edit().putBoolean(kind+".paused",true).apply();
   Call call=active;if(call!=null)call.cancel();
 }
 static void prepare(String kind,JSONObject m)throws Exception{
   init(kind,m);
   File ready=cache(kind,".ready"),part=cache(kind,".part");
   if(valid(ready,m))return;
   ready.delete();
   long total=m.getLong("size");
   if(part.length()>total)part.delete();
   if(part.length()==total){finish(kind,part,m);return;}
   require(part.getParentFile().getUsableSpace()>total-part.length()+(8L<<20),"下载空间不足，请清理存储");
   prefs().edit().remove(kind+".paused").apply();
   paused=false;downloading=kind;
   String reason="";
   try{
     for(int i=0;i<3;i++){
       if(paused)break;
       Core live=Tunnel.live;
       boolean via=live!=null&&i!=1;
       String phase=kind+" · "+(via?"当前线路":"直连")+(i>0?" · 重试 "+i+"/2":"");
       try{
         transfer(via?live.via(null):direct,m,part,total,phase);
         if(paused)break;
         finish(kind,part,m);
         return;
       }catch(Exception e){
         if(paused)break;
         reason=phase+"："+Downloads.fault(e);
         if(i<2){Downloads.stage(reason+"，准备重试");Thread.sleep(650L*(i+1));}
       }finally{active=null;}
     }
     throw new UserError((paused?"已暂停":reason)+(part.length()>0?" · 已保留断点":""));
   }finally{active=null;downloading="";}
 }
 static void transfer(OkHttpClient client,JSONObject m,File dst,long total,String phase)throws Exception{
   long pos=dst.length();
   if(pos==total)return;
   String step=(pos>0?"续传 ":"下载 ")+phase;
   emit(obj("step",step,"size",pos,"total",total));
   Request.Builder b=Net.request(Downloads.https(m.getString("url")).toString()).newBuilder().header("Accept-Encoding","identity");
   if(pos>0)b.header("Range","bytes="+pos+"-");
   Call call=client.newBuilder().followRedirects(true).followSslRedirects(false)
     .connectTimeout(10,TimeUnit.SECONDS).readTimeout(28,TimeUnit.SECONDS).callTimeout(1200,TimeUnit.SECONDS).build().newCall(b.build());
   active=call;
   if(paused)return;
   try(Response r=call.execute()){
     require(r.request().isHttps(),"下载被重定向到非 HTTPS 地址");
     if(r.code()==206){
       Matcher range=RANGE.matcher(r.header("Content-Range",""));
       if(!range.matches()||Long.parseLong(range.group(1))!=pos||Long.parseLong(range.group(2))!=total-1||Long.parseLong(range.group(3))!=total){
         dst.delete();throw new UserError("断点响应范围不匹配");
       }
     }else if(r.code()==200){
       if(pos>0)step="服务器不支持续传，重新下载 "+phase;
       pos=0;
     }else{
       if(r.code()==416)dst.delete();
       throw new UserError("HTTP "+r.code());
     }
     long len=r.body().contentLength();
     require(len==-1||len==total-pos,"下载大小与官方发布信息不一致");
     try(InputStream in=r.body().byteStream();OutputStream out=new FileOutputStream(dst,pos>0)){
       byte[] bfr=new byte[65536];int n;long last=0;
       while(!paused&&(n=in.read(bfr))!=-1){
         require(pos+n<=total,"下载内容超出声明长度");
         out.write(bfr,0,n);pos+=n;
         if(now()-last>250||pos==total){last=now();emit(obj("step",step,"size",pos,"total",total));}
       }
       if(!paused)require(pos==total,"下载中断");
     }
   }
 }
}
