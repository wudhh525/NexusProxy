package app.nexusproxy.mobile;

import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.net.VpnService;
import java.util.*;
import org.json.*;
import static app.nexusproxy.mobile.Nexus.*;

/** A single, immutable choice of per-app VPN policy for one TUN session. */
final class AppScope {
 private final boolean only,webProxy;
 private final LinkedHashSet<String> packages=new LinkedHashSet<>();
 private static final String INVALID="应用分流配置不完整，请重新保存名单后连接";

 private AppScope(boolean only,boolean webProxy){this.only=only;this.webProxy=only&&webProxy;}
 private void add(String name)throws Exception{
   require(name.matches("[a-zA-Z0-9_.]+")&&!name.equals(app.getPackageName()),"应用分流包名无效，请重新选择应用");
   packages.add(name);
 }
 static AppScope read(JSONObject plan)throws Exception{
   JSONObject scope=plan.optJSONObject("appScope");
   boolean only;
   JSONArray list;
   if(scope!=null){
     String mode=scope.optString("mode");
     require("allow".equals(mode)||"bypass".equals(mode),INVALID);
     only="allow".equals(mode);
     list=scope.optJSONArray("packages");
   }else{
     // Before 0.7.7 compiled plans stored the active list as "exclude" in BOTH modes.
     require(!plan.has("appScope")&&plan.opt("onlyApps") instanceof Boolean,INVALID);
     only=plan.getBoolean("onlyApps");
     list=plan.optJSONArray("exclude");
   }
   require(list!=null,INVALID);
   AppScope policy=new AppScope(only,scope==null||scope.optBoolean("webProxy",true));
   for(int i=0;i<list.length();i++){
     require(list.opt(i) instanceof String,INVALID);
     policy.add(list.getString(i));
   }
   require(!only||!policy.packages.isEmpty(),"应用分流白名单为空，请先选择应用");
   return policy;
 }
 void checkRestore(JSONObject profile)throws Exception{
   require(profile!=null&&profile.optBoolean("system")&&profile.opt("onlyApps") instanceof Boolean,INVALID);
   boolean allow=profile.getBoolean("onlyApps");
   Object saved=profile.opt(allow&&profile.has("includeApps")?"includeApps":"exclude");
   require(saved instanceof String,INVALID);
   Set<String> names=new HashSet<>(Arrays.asList(((String)saved).split("[\\s\\p{Z}\\uFEFF,，;；]+")));
   names.remove("");
   require(allow==only&&packages.equals(names)&&(!only||webProxy==profile.optBoolean("whiteWebProxy",true)),
       "应用分流设置已变更，已停止恢复旧连接，请打开应用重新连接");
 }
 // Hint only on the allow-listed VPN network, never on the underlying
 // Wi-Fi or cellular network. Non-HTTP traffic still uses the original TUN.
 void configureWebProxy(VpnService.Builder builder,int port,JSONObject scope)throws Exception{
   if(!webProxy)return;
   try{
     android.net.ConnectivityManager cm=app.getSystemService(android.net.ConnectivityManager.class);
     if(cm.getDefaultProxy()!=null){
       scope.put("webProxy","existing");
       return;
     }
     builder.setHttpProxy(android.net.ProxyInfo.buildDirectProxy("127.0.0.1",port,
         Arrays.asList("localhost","127.0.0.1","*.local","*.lan")));
     scope.put("webProxy","configured");
   }catch(IllegalArgumentException|SecurityException|UnsupportedOperationException e){
     // A ROM can reject the optional hint. Do not change the list or bypass VPN.
     scope.put("webProxy","unsupported");
   }
 }
 // Launcher activities can be visible even when the package cannot be used
 // by this Android user. Recheck at establish time even after picker validation.
 static ApplicationInfo resolve(PackageManager pm,String name){
   try{
     ApplicationInfo info=pm.getApplicationInfo(name,0);
     return info.enabled&&name.equals(info.packageName)&&info.uid!=app.getApplicationInfo().uid?info:null;
   }catch(PackageManager.NameNotFoundException|SecurityException e){return null;}
 }
 JSONObject apply(VpnService.Builder builder)throws Exception{
   PackageManager pm=app.getPackageManager();
   Set<Integer> uids=new HashSet<>();
   List<String> missing=new ArrayList<>();
   // With an allow list the VPN process is already outside. Never mix Builder modes.
   if(!only)builder.addDisallowedApplication(app.getPackageName());
   for(String name:packages){
     try{
       ApplicationInfo info=resolve(pm,name);
       if(info==null){missing.add(name);continue;}
       if(only)builder.addAllowedApplication(name);
       else builder.addDisallowedApplication(name);
       uids.add(info.uid);
     }catch(PackageManager.NameNotFoundException e){missing.add(name);}
   }
   // Never establish a partly applied list. In particular, an empty exclusion
   // after skipping unavailable packages would silently include every other app.
   if(!missing.isEmpty())throw new UserError("应用分流："+(only?"白名单":"黑名单")+"中 "+missing.size()+
       " 项不可用（"+missing.get(0)+"）。未启动 VPN，请核对安装状态、用户空间或重新选择应用");
   return obj("only",only,"count",packages.size(),"uids",uids.size());
 }
}
