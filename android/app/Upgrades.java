package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import android.app.*;
import android.content.*;
import android.content.pm.*;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;
import okhttp3.HttpUrl;

final class Upgrades {
 static final String APP="app";
 static final Object installLock=new Object();
 static final String[] KINDS={"mihomo","xray"};
 static boolean isX(String kind){return "xray".equals(kind);}
 static String base(String kind){return isX(kind)?Core.X:Core.M;}
 static PackageManager pm(){return app.getPackageManager();}
 static PackageInfo installed(String pkg)throws Exception{return pm().getPackageInfo(pkg,PackageManager.GET_SIGNING_CERTIFICATES);}
 static byte[] signer(PackageInfo info)throws Exception{
   require(info!=null&&info.signingInfo!=null&&!info.signingInfo.hasMultipleSigners(),"无法验证安装包签名");
   return info.signingInfo.getApkContentsSigners()[0].toByteArray();
 }
 static String truncate(String s){return s.substring(0,Math.min(8000,s.length()));}
 static JSONObject updateMeta(String kind)throws Exception{
   if(APP.equals(kind)){
     String source=prefs().getString("app-feed","");
     require(!source.isEmpty(),"尚无发布地址。可选择同签名 APK，或填写 HTTPS 版本清单地址");
     JSONObject manifest=new JSONObject(Downloads.text(source,"检查应用版本"));
     JSONObject items=manifest.optJSONObject("variants");
     JSONObject pkg=items==null?manifest:items.optJSONObject(Core.abi());
     if(pkg==null&&items!=null)pkg=items.optJSONObject("universal");
     require(pkg!=null,"清单缺少当前架构");
     HttpUrl url=Downloads.https(source).resolve(pkg.getString("url"));
     require(url!=null&&url.isHttps(),"清单下载地址无效");
     String sha=pkg.getString("sha256").toLowerCase(Locale.ROOT);
     require(sha.matches("[a-f0-9]{64}"),"应用更新缺少 SHA-256");
     return obj("latest",manifest.getString("version"),"code",manifest.getLong("versionCode"),
        "notes",truncate(manifest.optString("notes")),"url",url.toString(),"sha",sha);
   }
   String repo=isX(kind)?"XTLS/Xray-core":"MetaCubeX/mihomo";
   String abi=Core.abi();
   JSONObject release=new JSONObject(Downloads.text("https://api.github.com/repos/"+repo+"/releases/latest","检查 "+kind));
   String tag=release.getString("tag_name"),ver=tag.replaceFirst("^v","");
   require(ver.matches("[0-9]{1,8}(\\.[0-9]{1,8}){1,3}"),"上游版本格式异常");
   String variant=abi.equals("x86_64")?"amd64":abi.equals("arm64-v8a")?"arm64-v8":abi.equals("armeabi-v7a")?"armv7":"386";
   String name=isX(kind)?"Xray-android-"+(abi.equals("arm64-v8a")?"arm64-v8a":"amd64")+".zip":"mihomo-android-"+variant+"-"+tag+".gz";
   JSONArray list=release.getJSONArray("assets");
   for(int i=0;i<list.length();i++){
     JSONObject f=list.getJSONObject(i);if(!name.equals(f.optString("name")))continue;
     String url="https://github.com/"+repo+"/releases/download/"+tag+"/"+name;
     require(url.equals(f.getString("browser_download_url")),"上游下载地址不匹配");
     String hash=f.optString("digest");
     require(hash.matches("sha256:[0-9a-f]{64}"),"上游未提供 SHA-256，已停止更新");
     long size=f.optLong("size");
     require(size>0&&size<=CoreDownloads.LIMIT&&"uploaded".equals(f.optString("state")),"上游内核附件尚不可用或大小异常");
     return obj("size",size,"latest",ver,"sha",hash.substring(7),"url",url,"abi",abi,"notes",truncate(release.optString("body")));
   }
   throw new UserError("上游未发布 "+abi+" 版本");
 }
 static JSONObject localInfo(String kind)throws Exception{
   JSONObject result=new JSONObject(prefs().getString("meta."+kind,"{}"));
   if(!APP.equals(kind))CoreDownloads.describe(result,kind);
   result.remove("url");result.remove("sha");
   if(APP.equals(kind)){
    PackageInfo pi=installed(app.getPackageName());
    result.put("current",pi.versionName).put("available",result.optLong("code")>pi.getLongVersionCode()).put("feed",prefs().getString("app-feed",""));
   }else{
    String current=version(kind),active=prefs().getString(kind+".slot","");
    String prev=prefs().getString(kind+".prev","");
    boolean last=prefs().contains(kind+".prev")&&!prev.equals(active);
    if(last&&!prev.isEmpty())try{installed(CorePack.pkg(prev));}catch(PackageManager.NameNotFoundException missing){last=false;}
    String before=last?(prev.isEmpty()?base(kind):prefs().getString(prev+".ver","")):"";
    String held=prefs().getString(kind+".hold","");
    boolean available=result.has("latest")&&Rules.newer(result.getString("latest"),current);
    result.put("current",current).put("base",base(kind)).put("external",!active.isEmpty())
       .put("previous",!before.isEmpty()).put("previousVersion",before).put("previousBuiltin",last&&prev.isEmpty())
       .put("previousNewer",!before.isEmpty()&&Rules.newer(before,current))
       .put("held",available&&held.equals(result.optString("latest")))
       .put("available",available).put("needsCheck",!result.has("size")||!Core.abi().equals(result.optString("abi")));
   }
   return result.put("allowed",pm().canRequestPackageInstalls()).put("status",prefs().getString("status."+kind,""));
 }
 static String version(String kind){
   String slot=prefs().getString(kind+".slot","");
   return slot.isEmpty()?base(kind):prefs().getString(slot+".ver",base(kind));
 }
 static final Map<String,String> verified=new ConcurrentHashMap<>();
 static File checkSlot(String kind,String slot)throws Exception{
   require(slot.matches((isX(kind)?"x":"m")+"[ab]"),"内核槽位无效");
   PackageInfo info=installed(CorePack.pkg(slot));
   require(Arrays.equals(signer(info),CorePack.deviceKey().getCertificate().getEncoded()),"内核包签名异常");
   File f=new File(info.applicationInfo.nativeLibraryDir,"lib"+kind+".so");
   require(f.isFile()&&f.canExecute(),"系统未授予内核执行权限");
   String marker=f.getAbsolutePath()+":"+info.lastUpdateTime+":"+f.length()+":"+prefs().getString(slot+".sha","");
   if(!marker.equals(verified.get(slot))){
     require(Downloads.sha(f).equals(prefs().getString(slot+".sha","")),"已安装内核校验失败");
     verified.put(slot,marker);
   }
   return f;
 }
 static File binary(String kind){
   String slot=prefs().getString(kind+".slot","");
   if(!slot.isEmpty())try{return checkSlot(kind,slot);}catch(Throwable e){
     prefs().edit().remove(kind+".slot").putString(kind+".hold",version(kind)).putString("status."+kind,"内核包不可用，已回退到内置版").apply();
   }
   return new File(lib(kind));
 }
 static void info(String kind,String text){
   prefs().edit().putString("status."+kind,text).apply();
   MainActivity a=MainActivity.current.get();if(a!=null)a.js("window.refreshUpdates?.()");
 }
 static JSONObject kernel(JSONObject d)throws Exception{
   String kind=d.getString("kind"),op=d.getString("action");
   require(APP.equals(kind)||kind.equals("mihomo")||isX(kind)&&Core.hasXray(),"当前架构不支持此内核");
   if(op.equals("feed")){
     require(APP.equals(kind),"更新源仅适用于应用本体");
     String url=d.optString("url").trim();if(!url.isEmpty())Downloads.https(url);
     prefs().edit().putString("app-feed",url).remove("meta.app").remove("status.app").apply();
   }
   if(op.equals("pause")&&!APP.equals(kind))CoreDownloads.pause(kind);
   if(op.equals("check")){
     JSONObject meta=updateMeta(kind);
     synchronized(installLock){
       if(!APP.equals(kind)&&!meta.getString("sha").equals(prefs().getString(kind+".archive","")))CoreDownloads.clear(kind);
       prefs().edit().putString("meta."+kind,meta.toString()).apply();
     }
   }
   if(!APP.equals(kind)&&(op.equals("prepare")||op.equals("apply"))){
     synchronized(installLock){
       require(prefs().getString("pending","").isEmpty(),"请先完成上一次系统安装或取消等待");
       JSONObject m=CoreDownloads.release(kind);
       if(op.equals("prepare"))CoreDownloads.prepare(kind,m);
       else{
         require(pm().canRequestPackageInstalls(),"请先授权系统安装应用和内核");
         File archive=CoreDownloads.cache(kind,".ready");
         Downloads.stage("复核 "+kind+" · SHA-256");
         if(!CoreDownloads.valid(archive,m)){archive.delete();throw new UserError("预下载文件缺失或校验失败，请重新下载");}
         prepareCore(kind,archive,m);
       }
     }
   }
   if(op.equals("update")){
     require(APP.equals(kind),"请先下载并校验新内核");

     synchronized(installLock){
       require(prefs().getString("pending","").isEmpty(),"请先完成上一次系统安装或取消等待");
       JSONObject m=new JSONObject(prefs().getString("meta."+kind,"{}"));
       require(localInfo(kind).optBoolean("available"),"请重新检查更新");
       File archive=new File(app.getCacheDir(),"download.apk");
       try{
        Downloads.fetch(m.getString("url"),"下载 "+kind,256L<<20,archive);
        Downloads.stage("校验下载文件 SHA-256");
        require(Downloads.sha(archive).equals(m.getString("sha")),"下载摘要不匹配，未安装");
        stageApp(archive,m.optLong("code"));
       }finally{archive.delete();}
     }
   }
   if(op.equals("reset")||op.equals("rollback")){
     require(!APP.equals(kind),"不支持降级安装应用");
     synchronized(installLock){
       require(prefs().getString("pending","").isEmpty(),"请先完成系统安装");
       if(op.equals("rollback"))require(localInfo(kind).optBoolean("previous"),"暂无可回滚版本");
       String current=version(kind);
       String target=op.equals("reset")?"":prefs().getString(kind+".prev","");
       try{activateSync(kind,target);}
       catch(Exception e){info(kind,"切换未完成 · 当前 v"+version(kind)+" · "+Downloads.fault(e));throw e;}
       if(Rules.newer(current,version(kind)))prefs().edit().putString(kind+".hold",current).apply();
       else prefs().edit().remove(kind+".hold").apply();
     }
   }
   if(op.equals("cancel")){
     synchronized(installLock){
       String pending=prefs().getString("pending","");
       if(!pending.isEmpty()){
         JSONObject pend=new JSONObject(pending);require(kind.equals(pend.getString("kind")),"其他更新正在安装");
         PackageInstaller pi=pm().getPackageInstaller();
         if(pi.getSessionInfo(pend.getInt("id"))!=null){
           try{pi.abandonSession(pend.getInt("id"));}catch(Exception ex){throw new UserError("系统正在安装，暂时无法取消");}
         }
         SharedPreferences.Editor cancel=prefs().edit().remove("pending");
         if(!APP.equals(kind)&&pend.has("ver"))cancel.putString(kind+".hold",pend.optString("ver"));
         cancel.apply();info(kind,"已取消等待，原配置保留");
       }
     }
   }
   if(op.equals("install")){
     synchronized(installLock){
       require(APP.equals(kind)&&prefs().getString("pending","").isEmpty(),"已有待处理的更新");
       stageApp(file("pending-update.apk"),0);
       install(file("pending-update.apk"),obj("kind",APP,"pkg",app.getPackageName()));
     }
   }
   JSONObject result=localInfo(kind);
   String pending=prefs().getString("pending","");
   result.put("waiting",!pending.isEmpty()&&new JSONObject(pending).optString("kind").equals(kind));
   if(APP.equals(kind)&&file("pending-update.apk").exists())result.put("prepared",prefs().getString("prepared",""));
   return result;
 }
 static void stageApp(File apk,long code)throws Exception{
   Downloads.stage("验证应用包名、签名、版本和架构");
   PackageInfo current=installed(app.getPackageName());
   PackageInfo next=pm().getPackageArchiveInfo(apk.getAbsolutePath(),PackageManager.GET_SIGNING_CERTIFICATES);
   require(next!=null&&current.packageName.equals(next.packageName),"不是当前星枢代理安装包");
   require(Arrays.equals(signer(current),signer(next)),"签名不一致，禁止覆盖");
   require(next.getLongVersionCode()>current.getLongVersionCode()&&(code==0||next.getLongVersionCode()==code),"版本号不匹配或不是新版");
   try(java.util.zip.ZipFile z=new java.util.zip.ZipFile(apk)){
     String root="lib/"+Core.abi()+"/lib";
     for(String name:new String[]{"mihomo","hev-socks5-tunnel","certprobe"})require(z.getEntry(root+name+".so")!=null,"安装包不适用当前架构");
   }
   File staged=file("pending-update.apk");
   if(!apk.equals(staged))java.nio.file.Files.move(apk.toPath(),staged.toPath(),java.nio.file.StandardCopyOption.REPLACE_EXISTING);
   prefs().edit().putString("prepared",next.versionName).putLong("preparedCode",next.getLongVersionCode()).apply();
   info(APP,"已校验 v"+next.versionName+"，请确认安装");
 }
 static void local(Uri uri)throws Exception{
   synchronized(installLock){
     File f=new File(app.getCacheDir(),"selected.apk");
     try(InputStream in=app.getContentResolver().openInputStream(uri);OutputStream out=new FileOutputStream(f)){
       require(in!=null,"无法读取所选文件");
       Downloads.pipe(in,out,-1,256L<<20,"读取本地 APK");
     }catch(Exception e){f.delete();throw e;}
     try{stageApp(f,0);}finally{f.delete();}
   }
 }
 static void prepareCore(String kind,File archive,JSONObject meta)throws Exception{
   String active=prefs().getString(kind+".slot","");
   // Do not overwrite the last working external slot after a return to built-in.
   String protect=active.isEmpty()?prefs().getString(kind+".prev",""):active;
   String slot=(isX(kind)?"x":"m")+(protect.endsWith("a")?"b":"a");
   require(app.getCacheDir().getUsableSpace()>(240L<<20),"解压和安装内核至少需要 240 MB 可用空间");
   File dir=app.getCacheDir(),bin=new File(dir,"core.bin"),temp=new File(dir,"slot-raw.apk"),apk=new File(dir,"slot-signed.apk");
   try{
     Downloads.stage("解压并核对 Android 架构");
     CorePack.extract(archive,bin,kind,Core.abi());
     Downloads.stage("生成仅包含官方内核的独立安装包");
     try{CorePack.build(app.getAssets().open("cores/"+slot+".bin"),Core.abi(),kind,bin,temp,apk,CorePack.deviceKey());}
     catch(Exception ex){throw new UserError("内核包生成或设备签名失败 · "+Downloads.fault(ex));}
     install(apk,obj("kind",kind,"pkg",CorePack.pkg(slot),"slot",slot,"sha",Downloads.sha(bin),"ver",meta.getString("latest")));
   }finally{bin.delete();temp.delete();apk.delete();}
 }
 static void install(File apk,JSONObject job)throws Exception{
   String kind=job.getString("kind");
   require(pm().canRequestPackageInstalls(),"请先允许星枢代理安装应用");
   MainActivity a=MainActivity.current.get();
   require(a!=null&&!a.isFinishing()&&a.hasWindowFocus(),"请在应用前台重试安装");
   PackageInstaller installer=pm().getPackageInstaller();
   PackageInstaller.SessionParams params=new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
   params.setAppPackageName(job.getString("pkg"));params.setSize(apk.length());
   if(Build.VERSION.SDK_INT>=31)params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED);
   int id=installer.createSession(params);
   try(PackageInstaller.Session session=installer.openSession(id)){
     try(InputStream in=new FileInputStream(apk);OutputStream out=session.openWrite("base.apk",0,apk.length())){
       Downloads.pipe(in,out,apk.length(),256L<<20,"写入系统安装器");session.fsync(out);
     }
     String nonce=token();job.put("id",id).put("nonce",nonce);
     Intent intent=new Intent(app,InstallResult.class).setAction(nonce);
     PendingIntent result=PendingIntent.getBroadcast(app,id,intent,PendingIntent.FLAG_UPDATE_CURRENT|(Build.VERSION.SDK_INT>=31?PendingIntent.FLAG_MUTABLE:0));
     require(prefs().edit().putString("pending",job.toString()).putString("status."+kind,"等待系统安装确认").commit(),"安装记录保存失败");
     session.commit(result.getIntentSender());
   }catch(Exception e){
     prefs().edit().remove("pending").remove("status."+kind).apply();
     try{installer.abandonSession(id);}catch(Exception ignored){}
     throw e;
   }
 }
 static void complete(JSONObject job,boolean ok,String error){
   String kind=job.optString("kind");
   try{if(!job.getString("nonce").equals(new JSONObject(prefs().getString("pending","{}")).optString("nonce")))return;}catch(Exception ignored){return;}
   try{
     if(!ok)throw new UserError(error);
     if(!kind.equals(APP)){
       String slot=job.getString("slot");
       verified.remove(slot);
       SharedPreferences.Editor metadata=prefs().edit().putString(slot+".ver",job.getString("ver")).putString(slot+".sha",job.getString("sha"));
       if(slot.equals(prefs().getString(kind+".prev","")))metadata.putString(kind+".prev","");
       require(metadata.commit(),"保存内核版本失败");
       activate(kind,slot);
       prefs().edit().remove(kind+".hold").apply();
       CoreDownloads.clear(kind);
     }else{
       file("pending-update.apk").delete();
       info(APP,"应用更新完成");
     }
   }catch(Throwable e){
     if(!APP.equals(kind)&&job.has("ver"))prefs().edit().putString(kind+".hold",job.optString("ver")).apply();
     info(kind,"更新未启用，已保留原版本 · "+Downloads.fault(e));
   }
   finally{prefs().edit().remove("pending").apply();MainActivity a=MainActivity.current.get();if(a!=null)a.js("window.refreshUpdates?.()");}
 }
 static void recover(){
   try{
     String pending=prefs().getString("pending","");
     if(pending.isEmpty()){
       if(file("pending-update.apk").exists()&&installed(app.getPackageName()).getLongVersionCode()>=prefs().getLong("preparedCode",Long.MAX_VALUE)){
         file("pending-update.apk").delete();
         prefs().edit().remove("prepared").remove("preparedCode").apply();
       }
       return;
     }
     JSONObject job=new JSONObject(pending);
     if(job.getString("kind").equals(APP)&&installed(app.getPackageName()).getLongVersionCode()>=prefs().getLong("preparedCode",Long.MAX_VALUE)){
       complete(job,true,"");return;
     }
     if(pm().getPackageInstaller().getSessionInfo(job.getInt("id"))!=null)return;
     if(!job.optString("slot").isEmpty()){
       try{
         File f=new File(installed(job.getString("pkg")).applicationInfo.nativeLibraryDir,"lib"+job.getString("kind")+".so");
         if(Downloads.sha(f).equals(job.getString("sha"))){complete(job,true,"");return;}
       }catch(Exception ignored){}
     }
     complete(job,false,"安装中断");
   }catch(Exception ignored){}
 }
 static void activateSync(String kind,String slot)throws Exception{
   try{serial.submit(()->{activate(kind,slot);return true;}).get();}
   catch(ExecutionException e){throw new UserError(Downloads.fault(e.getCause()));}
 }
 static void activate(String kind,String slot)throws Exception{
   String old=prefs().getString(kind+".slot","");
   if(slot.equals(old))return;
   if(!slot.isEmpty())checkSlot(kind,slot);
   info(kind,"正在验证目标内核和当前配置");
   Core.trial.set(new String[]{kind,slot});
   try{
     String id="n-trial";
     JSONObject node=isX(kind)?obj("name",id,"xray",obj("protocol","blackhole","tag",id)):obj("name",id,"type","socks5","server","127.0.0.1","port",9);
     JSONObject cfg=obj("mode","rule","allow-lan",false,"bind-address","127.0.0.1","proxies",new JSONArray().put(node),"rules",new JSONArray().put("MATCH,REJECT"));
     Core c=new Core(obj("cfg",cfg),true);
     try{
       require(c.ok()&&(!isX(kind)||c.xray!=null&&c.xray.isAlive()),"新内核未就绪");
       if(!isX(kind)){
         String actual=c.get("/version").optString("version").replaceFirst("^v","");
         require(actual.equals(c.mihomoVersion),"内核实际版本不符，请重新检查");
       }
     }
     finally{c.close();}
     Core live=Tunnel.live;
     if(live!=null){
       Core test=new Core(new JSONObject(live.plan.toString()),false,true);
       try{require(test.ok(),"当前配置校验失败");}finally{test.close();}
     }
   }finally{Core.trial.remove();}
   Tunnel service=Tunnel.service;
   boolean running=service!=null&&Tunnel.active();
   String prior=prefs().getString(kind+".prev",null);
   if(!prefs().edit().putString(kind+".slot",slot).putString(kind+".prev",old).commit()){
     prefs().edit().putString(kind+".slot",old).putString(kind+".prev",prior).apply();
     throw new UserError("内核选择保存失败");
   }
   try{
     if(running&&(!isX(kind)||Tunnel.live.xray!=null)){
       service.release();service.connect();
     }
   }catch(Throwable e){
     prefs().edit().putString(kind+".slot",old).putString(kind+".prev",prior).commit();
     try{service.release();service.connect();}catch(Throwable bad){service.finish();throw new UserError("已还原旧内核，自动重新连接失败");}
     throw new UserError("启动失败，已恢复旧内核和连接："+Downloads.fault(e));
   }
   info(kind,"已启用 v"+version(kind)+(running&&(!isX(kind)||Tunnel.live.xray!=null)?" · 已重新连接":" · 启动校验通过"));
 }
}
