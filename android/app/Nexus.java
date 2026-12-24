package app.nexusproxy.mobile;
import android.app.*;
import android.content.*;
import android.security.keystore.*;
import android.util.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.security.*;
import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;
import okhttp3.*;
import java.net.Proxy;
import java.net.ServerSocket;

public class Nexus extends Application {
 static Nexus app;
 static final ExecutorService pool=Executors.newFixedThreadPool(8);
 static final ExecutorService serial=Executors.newSingleThreadExecutor();
 static final OkHttpClient direct=new OkHttpClient.Builder().proxy(Proxy.NO_PROXY).connectTimeout(9,TimeUnit.SECONDS).readTimeout(16,TimeUnit.SECONDS).callTimeout(35,TimeUnit.SECONDS).followSslRedirects(false).build();
 static final String tileKey=token();
 static final ThreadLocal<java.util.function.Consumer<JSONObject>> updates=new ThreadLocal<>();
 static void emit(JSONObject row){if(updates.get()!=null)updates.get().accept(row);}
 static final String CHANNEL="vpn_service", KEY="NexusProfileV1";
 public void onCreate(){super.onCreate();app=this;serial.execute(Upgrades::recover);
   NotificationManager nm=getSystemService(NotificationManager.class);
   nm.createNotificationChannel(new NotificationChannel(CHANNEL,"代理运行状态",NotificationManager.IMPORTANCE_LOW));
 }
 static JSONObject obj(Object... a)throws Exception{JSONObject o=new JSONObject();for(int i=0;i<a.length;i+=2)o.put((String)a[i],a[i+1]);return o;}
 static byte[] bytes(String s){return s.getBytes(StandardCharsets.UTF_8);}
 static String str(byte[] b){return new String(b,StandardCharsets.UTF_8);}
 static byte[] read(InputStream input,int max)throws IOException{
   try(InputStream in=input;ByteArrayOutputStream os=new ByteArrayOutputStream()){
    byte[] b=new byte[16384];int n;while((n=in.read(b))!=-1){if(os.size()+n>max)throw new IOException("响应太大");os.write(b,0,n);}return os.toByteArray();
   }
 }
 static String asset(String f)throws Exception{return str(read(app.getAssets().open(f),12<<20));}
 static File file(String key){return new File(app.getFilesDir(),key);}
 static String lib(String name){return app.getApplicationInfo().nativeLibraryDir+"/lib"+name+".so";}
 static void write(File f,byte[] data)throws Exception{
  AtomicFile af=new AtomicFile(f);FileOutputStream s=af.startWrite();
  try{s.write(data);af.finishWrite(s);}catch(Exception e){af.failWrite(s);throw e;}
 }
 static synchronized SecretKey secret()throws Exception{
   KeyStore k=KeyStore.getInstance("AndroidKeyStore");k.load(null);
   if(k.containsAlias(KEY))return (SecretKey)k.getKey(KEY,null);
   KeyGenerator g=KeyGenerator.getInstance("AES","AndroidKeyStore");
   g.init(new KeyGenParameterSpec.Builder(KEY,KeyProperties.PURPOSE_ENCRYPT|KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());return g.generateKey();
 }
 static synchronized void save(String name,JSONObject value)throws Exception{
    Cipher c=Cipher.getInstance("AES/GCM/NoPadding");c.init(Cipher.ENCRYPT_MODE,secret());c.updateAAD(bytes(name));
    ByteArrayOutputStream b=new ByteArrayOutputStream();b.write(c.getIV());b.write(c.doFinal(bytes(value.toString())));
    if("profile".equals(name)&&file(name).exists()&&!usingBackup){
      byte[] previous=new AtomicFile(file(name)).readFully();
      if(previous.length>=28)write(file("profile.previous"),previous);
    }
    byte[] sealed=b.toByteArray();
    write(file(name),sealed);
    require(Arrays.equals(new AtomicFile(file(name)).readFully(),sealed),"配置写入回读不一致");
    if("profile".equals(name))usingBackup=false;
 }
 static boolean usingBackup;
 static synchronized JSONObject load(String name)throws Exception{
   AtomicFile primary=new AtomicFile(file(name));
   boolean fallback=name.equals("profile")&&file("profile.previous").exists();
   if(!primary.getBaseFile().exists()&&!file(name+".bak").exists()&&!fallback)return null;
   try{return decode(name,primary.readFully());}
   catch(Exception damaged){
     if(fallback)try{
       JSONObject recovered=decode(name,new AtomicFile(file("profile.previous")).readFully());
       usingBackup=true;
       Tunnel.issue="当前配置不可读，已加载上次加密备份，请核对节点与设置";
       return recovered;
     }catch(Exception ignored){}
     throw new UserError("本地配置或系统密钥不可读，已保留原文件，请勿卸载应用");
   }
 }
 static JSONObject decode(String name,byte[] b)throws Exception{
   require(b.length>=28,"加密配置不完整");
   Cipher c=Cipher.getInstance("AES/GCM/NoPadding");c.init(Cipher.DECRYPT_MODE,secret(),new GCMParameterSpec(128,b,0,12));c.updateAAD(bytes(name));
   return new JSONObject(str(c.doFinal(b,12,b.length-12)));
 }
 static String error(Throwable e){
   if(e instanceof UserError)return e.getMessage();
   if(e instanceof java.net.SocketTimeoutException)return "连接超时";
   if(e instanceof javax.net.ssl.SSLException)return "TLS 握手或证书验证失败";
   if(e instanceof java.net.UnknownHostException)return "域名解析失败";
   if(e instanceof SecurityException)return "系统未授权此操作";
   return "操作未完成 · "+e.getClass().getSimpleName();
 }
 static final class UserError extends Exception{UserError(String message){super(message);}}
 static void require(boolean ok,String msg)throws UserError{if(!ok)throw new UserError(msg);}
 static String token(){return UUID.randomUUID().toString().replace("-","");}
 static SharedPreferences prefs(){return app.getSharedPreferences("mobile",MODE_PRIVATE);}
 static Intent screen(){return new Intent(app,MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK|Intent.FLAG_ACTIVITY_SINGLE_TOP);}
 static PendingIntent open(){return PendingIntent.getActivity(app,10,screen(),PendingIntent.FLAG_IMMUTABLE);}
 static long now(){return android.os.SystemClock.elapsedRealtime();}
}

