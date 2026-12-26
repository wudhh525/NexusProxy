package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import javax.net.ssl.*;
import org.json.*;

final class RouteTest {
 static JSONArray run(Core c)throws Exception{
   JSONArray result=new JSONArray();
   long epoch=c.routeEpoch;
   Tunnel t=Tunnel.service;
   require(t!=null&&!t.lost,"等待网络恢复");
   long link=t.linkEpoch;
   for(String h:new String[]{"www.baidu.com","www.qq.com","223.5.5.5","www.cloudflare.com"}){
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
         row.put("dns",now()-start).put("fake",a.getHostAddress());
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
           tls.getOutputStream().write(("HEAD / HTTP/1.1\r\nHost: "+h+"\r\nConnection: close\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
           String line=new BufferedReader(new InputStreamReader(tls.getInputStream(),StandardCharsets.US_ASCII)).readLine();
           require(line!=null&&line.matches("HTTP/1\\.[01] [0-9]{3}.*"),"未收到 HTTP 响应");
           row.put("http",line.substring(9,12));
         }
       }
     }catch(Exception e){row.put("error",error(e));}
     require(Tunnel.live==c&&Tunnel.service==t&&t.linkEpoch==link&&!t.lost&&epoch==c.routeEpoch,
             "网络、节点或规则已变化，请重新诊断");
     emit(row);result.put(row);
   }
   return result;
 }
 static void observe(Core c,Socket socket,JSONObject row)throws Exception{
   JSONArray live=c.get("/connections").optJSONArray("connections");
   if(live==null)return;
   for(int i=0;i<live.length();i++){
     JSONObject x=live.getJSONObject(i),m=x.getJSONObject("metadata");
     if(m.optInt("sourcePort")!=socket.getLocalPort()||!"tcp".equals(m.optString("network"))||
        m.optInt("destinationPort")!=443)continue;
     String host=row.getString("host");
     if(!host.equalsIgnoreCase(m.optString("host"))&&!host.equals(m.optString("destinationIP")))continue;
     row.put("ip",Core.targetIp(x,m)).put("exit",Core.outbound(x))
        .put("rule",x.optString("rule")+" "+x.optString("rulePayload"));
     return;
   }
 }
}
