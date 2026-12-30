package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import android.app.*;
import android.os.*;
import android.content.*;
import android.net.*;
import android.webkit.*;
import android.view.*;
import android.content.pm.PackageManager;
import java.io.*;
import java.util.concurrent.*;
import java.util.*;
import org.json.*;
import java.lang.ref.WeakReference;

public final class MainActivity extends Activity {
 static final String HOST="appassets.androidplatform.net";
 WebView web;
 String readJob,apkJob,coreJob,coreKind;
 static WeakReference<MainActivity> current=new WeakReference<>(null);
 String fileJob, fileBody;
 String waiting, pending;boolean ready;
 protected void onCreate(Bundle b){
   super.onCreate(b);current=new WeakReference<>(this);
   web=new WebView(this);setContentView(web);
   WebSettings s=web.getSettings();s.setJavaScriptEnabled(true);s.setDomStorageEnabled(false);
   s.setAllowFileAccess(false);s.setAllowContentAccess(false);s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
   s.setCacheMode(WebSettings.LOAD_NO_CACHE);s.setSupportMultipleWindows(false);
   web.setWebViewClient(new WebViewClient(){
    public boolean shouldOverrideUrlLoading(WebView w,WebResourceRequest r){return true;}
    public WebResourceResponse shouldInterceptRequest(WebView w,WebResourceRequest r){
     Uri u=r.getUrl();String path=u.getPath();
     if(HOST.equals(u.getHost())&&"https".equals(u.getScheme())&&path!=null&&path.matches("/[a-zA-Z0-9/_.-]+")&&!path.contains("..")){
      try{
       if(path.startsWith("/app-icon/")){
        byte[] icon=AppCatalog.icon(path.substring("/app-icon/".length()));
        if(icon!=null)return new WebResourceResponse("image/png",null,200,"OK",Collections.singletonMap("Cache-Control","no-store"),new ByteArrayInputStream(icon));
        throw new FileNotFoundException();
       }
       String ext=path.substring(path.lastIndexOf('.')+1);
       String mime=ext.equals("js")?"application/javascript":ext.equals("css")?"text/css":ext.equals("html")?"text/html":ext.equals("svg")?"image/svg+xml":"image/png";
       return new WebResourceResponse(mime,"UTF-8",getAssets().open("www"+path));
      }catch(IOException ignored){}
     }
     return new WebResourceResponse("text/plain","UTF-8",404,"Not Found",Collections.emptyMap(),new ByteArrayInputStream(new byte[0]));
    }
   });
   web.setWebChromeClient(new WebChromeClient());
   web.addJavascriptInterface(new Bridge(),"NexusMobile");
   web.loadUrl("https://"+HOST+"/index.html");
   pending=tileKey.equals(getIntent().getStringExtra("toggle"))?"toggle":null;
   if(Build.VERSION.SDK_INT>=33 && checkSelfPermission("android.permission.POST_NOTIFICATIONS")!=PackageManager.PERMISSION_GRANTED)requestPermissions(new String[]{"android.permission.POST_NOTIFICATIONS"},20);
 }
 protected void onNewIntent(Intent i){super.onNewIntent(i);if(tileKey.equals(i.getStringExtra("toggle"))){pending="toggle";handlePending();}}
 void handlePending(){if(ready&&pending!=null){pending=null;js("window.mobileToggle?.()");}}
 static void state(){MainActivity a=current.get();if(a!=null)a.js("window.mobileSync?.()");}
 void js(String code){runOnUiThread(()->{if(web!=null)web.evaluateJavascript(code,null);});}
 void resolve(String key,Object data,String err){
   if(key==null)return;
   String json=data==null?"null":data instanceof String?JSONObject.quote((String)data):data.toString();
   js("window.nexusReply("+JSONObject.quote(key)+","+JSONObject.quote(json)+","+JSONObject.quote(err)+")");
 }
 class Bridge{
 @JavascriptInterface public void minimize(){runOnUiThread(()->moveTaskToBack(true));}
 @JavascriptInterface public void request(String key,String op,String raw){
    if(!key.matches("[0-9]{1,15}"))return;
    if(op.equals("show")){runOnUiThread(()->{ready=true;handlePending();});resolve(key,null,"");return;}
    if(op.equals("pasteNodes")){
      runOnUiThread(()->{
       try{
        ClipData clip=getSystemService(ClipboardManager.class).getPrimaryClip();
        require(clip!=null,"剪贴板没有节点文本");
        StringBuilder text=new StringBuilder();
        for(int i=0;i<clip.getItemCount();i++){
          ClipData.Item item=clip.getItemAt(i);
          CharSequence value=item.getText();
          if(value==null&&item.getUri()!=null)value=item.getUri().toString();
          if(value==null||value.length()==0)continue;
          require(text.length()+value.length()<=8388608,"内容过大，请分批粘贴");
          if(text.length()>0)text.append('\n');
          text.append(value);
        }
        require(text.length()>0,"剪贴板没有节点文本");
        resolve(key,text.toString(),"");
       }catch(Exception e){resolve(key,null,e instanceof UserError?error(e):"无法读取剪贴板，请长按粘贴");}
      });return;
    }
    if(op.equals("start")){
      pool.execute(()->{try{
        JSONObject d=new JSONObject(raw);
        runOnUiThread(()->{try{
          if(waiting!=null)throw new UserError("请先完成 VPN 授权");
          Intent i=d.optBoolean("system")?android.net.VpnService.prepare(MainActivity.this):null;
          if(i!=null){waiting=key;permissionData=d;startActivityForResult(i,42);}
          else launch(key,d);
        }catch(Exception e){waiting=null;permissionData=null;resolve(key,null,error(e));}});
      }catch(Exception e){resolve(key,null,error(e));}});return;
    }
    if(op.equals("stop")){serial.execute(()->{Tunnel.disconnect();resolve(key,null,"");});return;}
    if(op.equals("appDetails")){
     runOnUiThread(()->{try{
       String pkg=(String)new JSONTokener(raw).nextValue();
       if(!AppCatalog.canShowDetails(pkg))throw new IllegalArgumentException();
       startActivity(new Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,Uri.fromParts("package",pkg,null)));
       resolve(key,null,"");
     }catch(Exception e){resolve(key,null,"无法打开应用信息，请在系统设置中选择目标应用");}});
     return;
    }
    if(op.equals("notifySettings")||op.equals("statusSettings")){
     runOnUiThread(()->{try{
       Intent i=new Intent("notifySettings".equals(op)?android.provider.Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS:android.provider.Settings.ACTION_SETTINGS);
       if("notifySettings".equals(op))i.putExtra(android.provider.Settings.EXTRA_APP_PACKAGE,getPackageName()).putExtra(android.provider.Settings.EXTRA_CHANNEL_ID,CHANNEL);
       startActivity(i);resolve(key,null,"");
     }catch(Exception e){resolve(key,null,"请在系统设置中搜索「状态栏」或「应用通知」");}});
     return;
    }
    if(op.equals("vpnSettings")){runOnUiThread(()->{try{startActivity(new Intent(android.provider.Settings.ACTION_VPN_SETTINGS));resolve(key,null,"");}catch(Exception e){resolve(key,null,"请手动打开系统 VPN 设置");}});return;}
    if(op.equals("installPermission")){
     runOnUiThread(()->{try{startActivity(new Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:"+getPackageName())));resolve(key,true,"");}
       catch(Exception e){resolve(key,null,"请在系统设置中搜索「安装未知应用」");}});
     return;
    }
    if(op.equals("pickCore")){
     runOnUiThread(()->{try{
       if(coreJob!=null){resolve(key,null,"请先完成内核文件选择");return;}
       String kind=new JSONObject(raw).getString("kind");
       CoreDownloads.release(kind);
       coreJob=key;coreKind=kind;
       startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"),46);
     }catch(Exception e){coreJob=null;resolve(key,null,error(e));}});
     return;
    }
    if(op.equals("pickApk")){
     runOnUiThread(()->{try{
       if(apkJob!=null){resolve(key,null,"请先完成安装包选择");return;}
       apkJob=key;
       startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/vnd.android.package-archive"),45);
     }catch(Exception e){apkJob=null;resolve(key,null,"无法打开文件选择器");}});
     return;
    }
    if(op.equals("openText")){
      runOnUiThread(()->{
       if(readJob!=null){resolve(key,null,"请先完成文件选择");return;}
       readJob=key;
       try{startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"),43);}
       catch(Exception e){readJob=null;resolve(key,null,"无法打开系统文件选择器");}
      });return;
    }
    if(op.equals("exportFile")||op.equals("shareText")||op.equals("copyNodes")){
     try{
      Object v=new JSONTokener(raw).nextValue();
      require(v instanceof String&&!((String)v).isEmpty(),"没有可导出的内容");
      String text=(String)v;
      require(bytes(text).length<=8388608,"内容超过 8 MB，请分批导出");
      runOnUiThread(()->export(key,op,text));
     }catch(Exception e){resolve(key,null,error(e));}
     return;
    }
    if(op.equals("copy")){runOnUiThread(()->{try{getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("本地端口",new JSONTokener(raw).nextValue().toString()));resolve(key,null,"");}catch(Exception e){resolve(key,null,"复制失败");}});return;}
    Executor ex=op.equals("save")||op.equals("load")||op.equals("routeMode")||op.equals("select")?serial:pool;
    ex.execute(()->{
      try{
        updates.set(row->js("window.nexusEvent("+JSONObject.quote(key)+","+JSONObject.quote(row.toString())+")"));
        Object x=new JSONTokener(raw).nextValue();
        resolve(key,Core.call(op,x),"");
      }catch(Throwable e){resolve(key,null,error(e));}
      finally{updates.remove();}
    });
 }}
 void export(String key,String op,String text){
  try{
   if("exportFile".equals(op)){
    if(fileJob!=null){resolve(key,null,"请先完成上次导出");return;}
    fileJob=key;fileBody=text;
    startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
      .setType("text/plain").putExtra(Intent.EXTRA_TITLE,"NexusProxy-nodes.txt"),44);
    return;
   }
   require(text.length()<=180000,"内容较大，请改用保存 TXT 或分批分享");
   if("copyNodes".equals(op)){
    ClipData clip=ClipData.newPlainText("节点分享",text);
    PersistableBundle flags=new PersistableBundle();
    flags.putBoolean("android.content.extra.IS_SENSITIVE",true);
    clip.getDescription().setExtras(flags);
    getSystemService(ClipboardManager.class).setPrimaryClip(clip);
   }else{
    Intent send=new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT,text);
    startActivity(Intent.createChooser(send,"分享所选节点"));
   }
   resolve(key,true,"");
  }catch(Exception e){
   if(key.equals(fileJob)){fileJob=null;fileBody=null;}
   resolve(key,null,e instanceof UserError?error(e):"无法完成分享，请检查系统权限或改用文件");
  }
 }
 JSONObject permissionData;
 void launch(String key,JSONObject d){
  try{
   require(!Tunnel.active()&&Tunnel.next==null,"代理已经启动或正在连接");
   Tunnel.next=new Tunnel.Pending(d,(err)->resolve(key,null,err));
   try{startForegroundService(new Intent(this,Tunnel.class).setAction("START"));}
   catch(Exception e){Tunnel.next=null;throw e;}
  }catch(Exception e){resolve(key,null,error(e));}
 }
 protected void onActivityResult(int request,int result,Intent i){
  super.onActivityResult(request,result,i);
  if(request==46&&coreJob!=null){
    String key=coreJob,kind=coreKind;coreJob=coreKind=null;
    Uri uri=i==null?null:i.getData();
    if(result!=RESULT_OK||uri==null||!"content".equals(uri.getScheme())){resolve(key,false,"");return;}
    pool.execute(()->{try{
      updates.set(row->js("window.nexusEvent("+JSONObject.quote(key)+","+JSONObject.quote(row.toString())+")"));
      CoreDownloads.local(kind,uri);resolve(key,true,"");
    }catch(Exception e){resolve(key,null,Downloads.fault(e));}finally{updates.remove();}});
    return;
  }
  if(request==45&&apkJob!=null){
    String key=apkJob;apkJob=null;
    Uri uri=i==null?null:i.getData();
    if(result!=RESULT_OK||uri==null||!"content".equals(uri.getScheme())){resolve(key,false,"");return;}
    pool.execute(()->{try{
      updates.set(row->js("window.nexusEvent("+JSONObject.quote(key)+","+JSONObject.quote(row.toString())+")"));
      Upgrades.local(uri);resolve(key,true,"");
    }catch(Exception e){resolve(key,null,Downloads.fault(e));}finally{updates.remove();}});
    return;
  }
  if(request==42){
   String k=waiting;JSONObject d=permissionData;waiting=null;permissionData=null;
   if(result==RESULT_OK&&d!=null)launch(k,d);else resolve(k,null,"未授权 Android VPN，未启动代理");
  }
  if(request==44&&fileJob!=null){
   String key=fileJob,text=fileBody;fileJob=null;fileBody=null;
   if(result!=RESULT_OK){resolve(key,false,"");return;}
   Uri u=i==null?null:i.getData();
   if(u==null||!"content".equals(u.getScheme())){resolve(key,null,"无法写入此位置");return;}
   pool.execute(()->{
    try(OutputStream out=getContentResolver().openOutputStream(u,"wt")){
     if(out==null)throw new IOException();
     out.write(bytes(text));out.flush();
    }catch(Exception e){resolve(key,null,"文件未完整写入，请检查空间和权限");return;}
    resolve(key,true,"");
   });
  }
  if(request==43&&readJob!=null){
   String key=readJob;readJob=null;
   if(result!=RESULT_OK){resolve(key,null,"");return;}
   Uri u=i==null?null:i.getData();
   if(u==null||!"content".equals(u.getScheme())){resolve(key,null,"请选择本机文本文件");return;}
   pool.execute(()->{
    try(InputStream in=getContentResolver().openInputStream(u)){
     if(in==null)throw new IOException();
     resolve(key,str(read(in,8<<20)),"");
    }catch(Exception e){resolve(key,null,"文件不可读或超过 8 MB");}
   });
  }
 }
 public void onBackPressed(){js("if(!window.mobileBack?.()) NexusMobile.minimize()");}
 public void onWindowFocusChanged(boolean focus){
   super.onWindowFocusChanged(focus);
   if(focus&&ready)js("window.mobileUpdateFocus?.()");
 }
 protected void onResume(){super.onResume();if(web!=null){web.onResume();js("window.mobileVisible?.(true)");}}
 protected void onPause(){if(web!=null){js("window.mobileVisible?.(false)");web.onPause();}super.onPause();}
 protected void onDestroy(){if(current.get()==this){current.clear();AppCatalog.clear();}fileBody=null;if(web!=null){web.removeJavascriptInterface("NexusMobile");web.stopLoading();if(web.getParent() instanceof ViewGroup)((ViewGroup)web.getParent()).removeView(web);web.destroy();web=null;}super.onDestroy();}
}
