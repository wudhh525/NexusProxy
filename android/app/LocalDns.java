package app.nexusproxy.mobile;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;

/** Check the same loopback SOCKS5 listener and virtual DNS used by the VPN.
 * The test name is answered from Mihomo's private fake-IP pool, not the Internet. */
final class LocalDns {
    private static void valid(boolean ok) throws IOException {
        if (!ok) throw new IOException("Local DNS reply");
    }
    static void verify(int port, String secret) throws IOException {
        byte[] addr=query(port,secret,"nexus.test").getAddress();
        valid((addr[0]&255)==198&&(addr[1]&255)==18);
    }
    private static int word(byte[] b,int p)throws IOException {
        valid(p>=0&&p+2<=b.length);
        return ((b[p]&255)<<8)|(b[p+1]&255);
    }
    private static int skipName(byte[] b,int p)throws IOException {
        while(p<b.length){
            int n=b[p++]&255;
            if(n==0)return p;
            if((n&192)==192){valid(p<b.length);return p+1;}
            valid(n<=63&&p+n<b.length);
            p+=n;
        }
        throw new IOException("Truncated DNS name");
    }
    // Domestic real-IP answers can include CNAMEs, multiple A records and OPT.
    // Never interpret the last four bytes of an arbitrary DNS packet as an IP.
    static InetAddress firstA(byte[] b)throws IOException {
        valid(b.length>=12&&word(b,0)==0x4e58&&(word(b,2)&0x820f)==0x8000&&word(b,4)==1);
        int p=skipName(b,12)+4;
        for(int i=0;i<word(b,6);i++){
            p=skipName(b,p);
            int size=word(b,p+8);
            valid(p+10+size<=b.length);
            if(word(b,p)==1&&word(b,p+2)==1&&size==4)
                return InetAddress.getByAddress(java.util.Arrays.copyOfRange(b,p+10,p+14));
            p+=10+size;
        }
        throw new IOException("No IPv4 DNS answer");
    }
    static InetAddress query(int port,String secret,String host) throws IOException {
        try (Socket s = new Socket(Proxy.NO_PROXY)) {
            s.connect(new InetSocketAddress("127.0.0.1", port), 1000);
            s.setSoTimeout("nexus.test".equals(host)?2200:5500);
            DataInputStream in = new DataInputStream(s.getInputStream());
            DataOutputStream out = new DataOutputStream(s.getOutputStream());
            s.setTcpNoDelay(true);
            int method = secret == null ? 0 : 2;
            out.write(new byte[]{5,1,(byte)method});
            valid(in.readUnsignedByte()==5 && in.readUnsignedByte()==method);
            if (secret!=null) {
                byte[] user="n-selftest".getBytes(StandardCharsets.US_ASCII);
                byte[] pass=secret.getBytes(StandardCharsets.US_ASCII);
                out.writeByte(1); out.writeByte(user.length); out.write(user);
                out.writeByte(pass.length); out.write(pass);
                valid(in.readUnsignedShort()==256);
            }
            out.write(new byte[]{5,1,0,1,(byte)172,19,0,2,0,53});
            valid(in.readUnsignedShort()==1280 && in.readUnsignedByte()==0);
            int type=in.readUnsignedByte();
            valid(type==1 || type==4 || type==3);
            in.readFully(new byte[(type==1?4:type==4?16:in.readUnsignedByte())+2]);
            ByteArrayOutputStream q=new ByteArrayOutputStream();
            q.write(new byte[]{0x4e,0x58,1,0,0,1,0,0,0,0,0,0});
            for(String label:host.split("\\.")){
                byte[] b=label.getBytes(StandardCharsets.US_ASCII);
                valid(b.length>0&&b.length<=63);q.write(b.length);q.write(b);
            }
            q.write(new byte[]{0,0,1,0,1});
            byte[] query=q.toByteArray();
            out.writeShort(query.length); out.write(query);
            int len=in.readUnsignedShort();
            valid(len>=12&&len<=8192);
            byte[] reply=new byte[len];in.readFully(reply);
            return firstA(reply);
        }
    }
}
