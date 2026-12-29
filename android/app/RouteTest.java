package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import javax.net.ssl.*;
import org.json.*;

final class RouteTest {
 static JSONArray run(Core c,boolean douyin)throws Exception{
   JSONArray result=new JSONArray();
   long epoch=c.routeEpoch;
   Tunnel t=Tunnel.service;
   require(t!=null&&!t.lost,"等待网络恢复");
   long link=t.linkEpoch;
   final String image="lf1-cdn-tos.bytegoofy.com";
   String[] sites=douyin?new String[]{"aweme.snssdk.com","p3.douyinpic.com","p3-dy-ipv6.byteimg.com",image}
     :new String[]{"www.baidu.com","www.qq.com","223.5.5.5","www.cloudflare.com","www.gstatic.com","example.org"};
   for(String h:sites){
     require(Tunnel.live==c,"连接已改变，请重新诊断");
     JSONObject row=obj("host",h);
     try{
       long start=now();
       InetSocketAddress dest;
       if(h.equals("223.5.5.5")){
         dest=new InetSocketAddress(InetAddress.getByName(h),443);
         row.put("literal",true);
       }else if(c.plan.optBoolean("coreDns")){
         InetAddress a=LocalDns.query(c.port,null,h);
         row.put("dns",now()-start).put("dnsAddress",a.getHostAddress()).put("virtual",a.getHostAddress().startsWith("198.18."));
         dest=new InetSocketAddress(a,443);
       }else dest=InetSocketAddress.createUnresolved(h,443);
       try(Socket socket=new Socket(new Proxy(Proxy.Type.SOCKS,new InetSocketAddress("127.0.0.1",c.port)))){
         start=now();socket.setSoTimeout(6500);socket.connect(dest,6000);
         try(SSLSocket tls=(SSLSocket)((SSLSocketFactory)SSLSocketFactory.getDefault()).createSocket(socket,h,443,true)){
           SSLParameters opts=tls.getSSLParameters();
           opts.setEndpointIdentificationAlgorithm("HTTPS");
           tls.setSSLParameters(opts);tls.setSoTimeout(6500);
           try{tls.startHandshake();}
           catch(Exception e){
             try{observe(c,socket,row);}catch(Exception ignored){}
             throw e;
           }
           row.put("connect",now()-start);
           observe(c,socket,row);
           String method=image.equals(h)?"GET /goofy/ies/douyin_web/public/favicon.ico":"HEAD /";
           tls.getOutputStream().write((method+" HTTP/1.1\r\nHost: "+h+"\r\nConnection: close\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
           BufferedInputStream in=new BufferedInputStream(tls.getInputStream());
           StringBuilder status=new StringBuilder();
           for(int b;(b=in.read())!=-1&&b!='\n';){require(status.length()<1024,"HTTP 状态行异常");status.append((char)b);}
           String line=status.toString().trim();
           require(line!=null&&line.matches("HTTP/1\\.[01] [0-9]{3}.*"),"未收到 HTTP 响应");
           row.put("http",line.substring(9,12));
           if(image.equals(h)){
             require("200".equals(row.getString("http")),"图片请求未返回 200");
             verifyImage(in,row);
           }
         }
       }
     }catch(Exception e){row.put("error",error(e));}
     require(Tunnel.live==c&&Tunnel.service==t&&t.linkEpoch==link&&!t.lost&&epoch==c.routeEpoch,
             "网络、节点或规则已变化，请重新诊断");
     emit(row);result.put(row);
   }
   return result;
 }
 static void verifyImage(BufferedInputStream in,JSONObject row)throws Exception{
   // Public static icon only: cap headers and body. No cookies, tokens or redirects.
   ByteArrayOutputStream head=new ByteArrayOutputStream();
   int tail=0;
   while(tail!=0x0d0a0d0a){
     int b=in.read();require(b>=0&&head.size()<16384,"图片响应头异常");
     head.write(b);tail=(tail<<8)|b;
   }
   String header=head.toString("US-ASCII").toLowerCase(java.util.Locale.ROOT);
   require(header.contains("\r\ncontent-type: image/"),"返回的不是图片");
   boolean chunks=header.contains("\r\ntransfer-encoding: chunked");
   DataInputStream data=new DataInputStream(in);
   ByteArrayOutputStream bytes=new ByteArrayOutputStream();
   if(chunks){
     while(true){
       int n=0;
       for(int i=0;i<9;i++){
         int ch=data.readUnsignedByte();
         if(ch==13){require(i>0&&data.readUnsignedByte()==10,"图片分段格式异常");break;}
         int digit=Character.digit((char)ch,16);
         require(i<8&&digit>=0&&n<=4096,"图片分段过大");n=n*16+digit;
       }
       if(n==0)break;
       require(bytes.size()+n<=65536,"图片响应过大");
       byte[] block=new byte[n];data.readFully(block);bytes.write(block);
       require(data.readUnsignedShort()==0x0d0a,"图片分段中断");
     }
   }else{
     java.util.regex.Matcher m=java.util.regex.Pattern.compile("\r\ncontent-length: *([0-9]{1,8})\r\n").matcher(header);
     require(m.find(),"图片长度未知");int n=Integer.parseInt(m.group(1));
     require(n>0&&n<=65536,"图片大小异常");
     byte[] block=new byte[n];data.readFully(block);bytes.write(block);
   }
   byte[] b=bytes.toByteArray();
   require(b.length>22&&b[0]==0&&b[1]==0&&b[2]==1&&b[3]==0,"未收到有效图标");
   row.put("imageBytes",b.length);
 }
 static void observe(Core c,Socket socket,JSONObject row)throws Exception{
   JSONArray live=c.get("/connections").optJSONArray("connections");
   if(live==null)return;
   for(int i=0;i<live.length();i++){
     JSONObject x=live.getJSONObject(i),m=x.getJSONObject("metadata");
     if(m.optInt("sourcePort")!=socket.getLocalPort()||!"tcp".equals(m.optString("network"))||
        m.optInt("destinationPort")!=443)continue;
     String host=row.getString("host");
     if(!host.equalsIgnoreCase(m.optString("host"))&&!host.equals(m.optString("destinationIP"))&&
         !(row.has("dnsAddress")&&row.getString("dnsAddress").equals(m.optString("destinationIP"))))continue;
     row.put("ip",Core.targetIp(x,m)).put("exit",Core.outbound(x))
        .put("rule",x.optString("rule")+" "+x.optString("rulePayload"));
     return;
   }
 }
}
