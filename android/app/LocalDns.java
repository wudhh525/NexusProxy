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
        query(port,secret,"nexus.test");
    }
    static InetAddress query(int port,String secret,String host) throws IOException {
        try (Socket s = new Socket(Proxy.NO_PROXY)) {
            s.connect(new InetSocketAddress("127.0.0.1", port), 1000);
            s.setSoTimeout(2200);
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
            valid(len>=query.length+16 && len<=4096);
            byte[] reply=new byte[len];in.readFully(reply);
            valid(reply[0]==0x4e && reply[1]==0x58 && (reply[2]&128)!=0 &&
                  (reply[3]&15)==0 && reply[7]!=0 &&
                  (reply[len-4]&255)==198 && (reply[len-3]&255)==18);
            return InetAddress.getByAddress(java.util.Arrays.copyOfRange(reply,len-4,len));
        }
    }
}
