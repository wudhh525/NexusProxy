package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import java.io.*;
import java.util.*;
import java.util.regex.*;
import java.util.concurrent.*;
import java.net.*;
import org.json.*;
class Hops {
 static volatile boolean cancelled;
 static volatile Process child;
 static void stop(){cancelled=true;Process p=child;if(p!=null)p.destroyForcibly();}
 static boolean publicIP(InetAddress ip){
   if(ip.isAnyLocalAddress()||ip.isLoopbackAddress()||ip.isLinkLocalAddress()||ip.isMulticastAddress()||ip.isSiteLocalAddress())return false;
   byte[] b=ip.getAddress();int a=b[0]&255,c=b[1]&255,t=b[2]&255;
   if(b.length==16)return a>=32&&a<=63&&!(a==32&&c==1&&(t<2||t==13&&(b[3]&255)==184))&&!(a==32&&c==2)&&!(a==63&&c==255);
   return a>0&&a<224&&!(a==100&&c>=64&&c<=127)&&!(a==198&&(c==18||c==19||c==51&&t==100))&&!(a==192&&c==0&&(t==0||t==2))&&!(a==203&&c==0&&t==113);
 }
 static synchronized JSONObject trace(JSONObject d)throws Exception{
   cancelled=false;JSONObject p=load("profile");require(p!=null,"请先保存节点");JSONArray nodes=p.getJSONArray("nodes");String host=null;
   for(int i=0;i<nodes.length();i++){JSONObject n=nodes.getJSONObject(i);if(n.optString("id").equals(d.optString("id")))host=n.getJSONObject("cfg").getString("server");}
   require(host!=null&&!host.isEmpty(),"找不到入口");InetAddress ip=null;
   for(InetAddress a:InetAddress.getAllByName(host))if(p.optBoolean("ipv6",true)||a instanceof Inet4Address){ip=a;break;}
   require(ip!=null&&!ip.isMulticastAddress()&&!ip.isAnyLocalAddress(),"入口地址不可用");boolean v6=ip instanceof Inet6Address;
   String prog=v6&&new File("/system/bin/ping6").exists()?"/system/bin/ping6":"/system/bin/ping";
   require(new File(prog).canExecute(),"此系统未开放 ping，不能逐跳追踪");
   JSONArray rows=new JSONArray();boolean reached=false;int misses=0;
   for(int ttl=1;ttl<=30&&!cancelled;ttl++){
     long begin=now();
     child=new ProcessBuilder(prog,"-n","-c","1","-W","1","-t",String.valueOf(ttl),ip.getHostAddress()).redirectErrorStream(true).start();
     String text="";
     try{if(child.waitFor(1600,TimeUnit.MILLISECONDS))text=str(read(child.getInputStream(),12000));}finally{child.destroyForcibly();child=null;}
     require(!text.matches("(?is).*(permission denied|operation not permitted|invalid option|usage:).*"),"系统限制 ICMP 追踪");
     Matcher m=Pattern.compile("(?i)(?:bytes from|from)\\s+([0-9a-f:.]+)").matcher(text);InetAddress hop=null;
     if(m.find())try{hop=android.net.InetAddresses.parseNumericAddress(m.group(1).replaceFirst(":$",""));}catch(Exception ignored){}
     Matcher timing=Pattern.compile("time[=<]([0-9.]+)").matcher(text);
     Object ms=hop==null?JSONObject.NULL:timing.find()?Math.round(Double.parseDouble(timing.group(1))):now()-begin;
     rows.put(obj("index",ttl,"ip",hop==null?JSONObject.NULL:hop.getHostAddress(),"public",hop!=null&&publicIP(hop),"times",new JSONArray().put(ms)));
     emit(rows.getJSONObject(rows.length()-1));
     if(ip.equals(hop)&&text.contains("bytes from")){reached=true;break;}
     if(hop==null)misses++;else misses=0;
   }
   if(d.optBoolean("lookup")){
    int failures=0;
    for(int i=0;i<rows.length()&&!cancelled&&failures<3;i++){
      JSONObject row=rows.getJSONObject(i);if(!row.optBoolean("public"))continue;
      try{String address=row.getString("ip");JSONObject data=Net.ipData(Net.json(direct,"https://api.ipquery.io/"+address+"?format=json"));
       if(android.net.InetAddresses.parseNumericAddress(address).equals(android.net.InetAddresses.parseNumericAddress(data.getString("ip")))){row.put("geo",data);emit(row);}
      }catch(Exception e){failures++;}
    }
   }
   return obj("rows",rows,"v6",v6,"reached",reached,"stopped",cancelled);
 }
}
