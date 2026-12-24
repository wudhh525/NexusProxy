package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import java.io.*;
import java.net.*;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

final class Certificate {
 static final Semaphore slots=new Semaphore(2);
 static JSONObject inspect(JSONObject d)throws Exception{
   String host=d.optString("host"),name=d.optString("sni").trim();
   if(name.isEmpty())name=host;
   require(!host.isEmpty()&&host.length()<=253&&name.length()<=253,"请检查服务器和 SNI");
   String mode=d.optString("obfs"),key=d.optString("key");
   require(mode.isEmpty()||mode.equalsIgnoreCase("salamander"),"仅支持普通 HY2 或 Salamander 混淆");
   require(mode.isEmpty()||!key.isEmpty(),"缺少混淆密码");
   String family=d.optString("family");
   LinkedHashSet<Integer> ports=new LinkedHashSet<>();
   for(String range:d.getString("ports").split(",")){
     require(range.matches("[0-9]{1,5}(-[0-9]{1,5})?"),"跳端口格式有误");
     for(String v:range.split("-")){
       int p=Integer.parseInt(v);require(p>0&&p<=65535,"端口无效");if(ports.size()<2)ports.add(p);
     }
   }
   JSONArray ips=new JSONArray();boolean v4=false,v6=false;
   for(InetAddress addr:InetAddress.getAllByName(host)){
     if(addr.isAnyLocalAddress()||addr.isMulticastAddress()||addr.isLinkLocalAddress())continue;
     if(addr instanceof Inet6Address){if(v6||family.equals("ipv4"))continue;v6=true;}
     else {if(v4||family.equals("ipv6"))continue;v4=true;}
     ips.put(addr.getHostAddress());
   }
   require(ips.length()>0,"所选 IP 协议没有可用地址");
   JSONObject data=obj("IPs",ips,"Ports",new JSONArray(ports),"SNI",name,"ALPN",d.optJSONArray("alpn"),"ObfsKey",mode.isEmpty()?"":key);
   byte[] input=bytes(data.toString());
   require(input.length<=16384,"证书查询参数过长");
   slots.acquire();
   try{
    Process child=new ProcessBuilder(lib("certprobe")).redirectError(ProcessBuilder.Redirect.to(new File("/dev/null"))).start();
    try{
     try(OutputStream out=child.getOutputStream()){out.write(input);}
     require(child.waitFor(8,TimeUnit.SECONDS),"QUIC 超时，请检查 UDP 端口");
     require(child.exitValue()==0,"当前设备证书查询模块启动失败");
     JSONObject reply=new JSONObject(str(read(child.getInputStream(),4096)));
     require(reply.optString("pin").matches("[a-f0-9]{64}"),"未收到 HY2 证书，请检查网络、UDP 端口、SNI 和混淆");
     return reply;
    }finally{child.destroyForcibly();}
   }finally{slots.release();}
 }
}
