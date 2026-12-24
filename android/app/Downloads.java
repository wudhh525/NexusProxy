package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import java.io.*;
import java.net.*;
import java.security.MessageDigest;
import java.util.concurrent.TimeUnit;
import javax.net.ssl.SSLException;
import okhttp3.*;
import org.json.*;
final class Downloads {
 static String fault(Throwable e){
  if(e instanceof UserError)return e.getMessage();
  if(e instanceof java.io.InterruptedIOException)return "请求超时";
  if(e instanceof UnknownHostException)return "无法解析服务器域名";
  if(e instanceof SSLException)return "HTTPS 证书或握手失败";
  if(e instanceof ConnectException)return "服务器连接失败";
  if(e instanceof JSONException)return "服务器返回的 JSON 格式异常";
  if(e instanceof SecurityException)return "权限不足";
  if(e instanceof IOException)return "读写或连接中断（"+e.getClass().getSimpleName()+"）";
  return e.getClass().getSimpleName();
 }
 static String hex(byte[] data){
  StringBuilder s=new StringBuilder();for(byte b:data)s.append(Integer.toHexString(256+(b&255)).substring(1));return s.toString();
 }
 static String sha(File f)throws Exception{
  MessageDigest m=MessageDigest.getInstance("SHA-256");
  try(InputStream in=new FileInputStream(f)){byte[] b=new byte[65536];int n;while((n=in.read(b))!=-1)m.update(b,0,n);}
  return hex(m.digest());
 }
 static void stage(String step)throws Exception{emit(obj("step",step));}
 static void pipe(InputStream in,OutputStream out,long total,long limit,String phase)throws Exception{
   require(total<=limit,"文件超出大小限制");
   long last=0,size=0;int n;byte[] b=new byte[65536];
   while((n=in.read(b))!=-1){
    size+=n;require(size<=limit,"响应过大");
    out.write(b,0,n);
    if(now()-last>240){last=now();emit(obj("step",phase,"size",size,"total",total));}
   }
   require(size>0&&(total<=0||size==total),"下载文件为空或不完整");
   emit(obj("step",phase,"size",size,"total",total));
 }
 static HttpUrl https(String url)throws Exception{
  HttpUrl h=HttpUrl.parse(url);
  require(h!=null&&h.isHttps()&&h.username().isEmpty()&&h.password().isEmpty(),"需要有效的 HTTPS 地址");
  return h;
 }
 static byte[] fetch(String url,String phase,long limit,File dest)throws Exception{
   HttpUrl h=https(url);
   Core live=Tunnel.live;String err="";
   for(int attempt=0;attempt<2;attempt++){
    if(attempt>0&&live==null)Thread.sleep(500);
    boolean proxy=live!=null&&attempt==0;
    String step=phase+(proxy?" · 经当前线路":attempt==0?" · 直连":" · 直连重试");
    stage(step);
    try{
      OkHttpClient client=(proxy?live.via(null):direct).newBuilder().followRedirects(true).followSslRedirects(false)
        .connectTimeout(7,TimeUnit.SECONDS).readTimeout(24,TimeUnit.SECONDS).callTimeout(dest==null?40:1200,TimeUnit.SECONDS).build();
      try(Response r=client.newCall(Net.request(h.toString())).execute()){
        require(r.isSuccessful(),r.code()==403||r.code()==429?"HTTP "+r.code()+" · 访问受限或请求过多":"HTTP "+r.code());
        ByteArrayOutputStream mem=dest==null?new ByteArrayOutputStream():null;
        try(OutputStream out=dest==null?mem:new FileOutputStream(dest)){
         pipe(r.body().byteStream(),out,r.body().contentLength(),limit,step);
        }
        return mem==null?null:mem.toByteArray();
      }
    }catch(Exception e){if(live==null&&(e instanceof UserError||e instanceof SSLException))throw e;err+=(err.isEmpty()?"":"；")+step+"："+fault(e);}
   }
   throw new UserError(err);
 }
 static String text(String url,String label)throws Exception{return str(fetch(url,label,4<<20,null));}
}
