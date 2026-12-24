package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import java.io.*;
import java.util.*;
import java.util.zip.*;
import java.security.*;
import java.security.cert.X509Certificate;
import android.security.keystore.*;
import com.android.apksig.ApkSigner;

// A permissionless resource APK, with no DEX or components, installed by PackageInstaller.
// Never place an executable into the application's writable directory and launch it there.
final class CorePack {
 static final String KEY_ALIAS="NexusProxy.CoreSlots.v1";
 static synchronized KeyStore.PrivateKeyEntry deviceKey()throws Exception{
  KeyStore ks=KeyStore.getInstance("AndroidKeyStore");ks.load(null);
  if(!ks.containsAlias(KEY_ALIAS)){
    KeyPairGenerator g=KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_RSA,"AndroidKeyStore");
    g.initialize(new KeyGenParameterSpec.Builder(KEY_ALIAS,KeyProperties.PURPOSE_SIGN|KeyProperties.PURPOSE_VERIFY)
      .setKeySize(2048).setDigests(KeyProperties.DIGEST_SHA256,KeyProperties.DIGEST_SHA512)
      .setSignaturePaddings(KeyProperties.SIGNATURE_PADDING_RSA_PKCS1).build());
    g.generateKeyPair();
  }
  return (KeyStore.PrivateKeyEntry)ks.getEntry(KEY_ALIAS,null);
 }
 static String pkg(String slot){return "app.nexusproxy.mobile.core."+slot;}
 static void extract(File archive,File out,String kind,String abi)throws Exception{
   boolean x="xray".equals(kind);
   try(InputStream raw=new BufferedInputStream(new FileInputStream(archive));
       InputStream in=x?new ZipInputStream(raw):new GZIPInputStream(raw);
       OutputStream bin=new BufferedOutputStream(new FileOutputStream(out))){
     if(x){
       ZipInputStream zip=(ZipInputStream)in;
       ZipEntry entry;
       while((entry=zip.getNextEntry())!=null&&!entry.getName().equals("xray"))zip.closeEntry();
       require(entry!=null,"Xray 压缩包缺少目标文件");
     }
     DataInputStream reader=new DataInputStream(in);
     byte[] header=new byte[20];reader.readFully(header);
     int machine=abi.equals("arm64-v8a")?183:abi.equals("x86_64")?62:abi.equals("x86")?3:40;
     require(header[0]==127&&header[1]=='E'&&header[2]=='L'&&header[3]=='F'&&header[16]==3&&(header[18]&255)==machine,"不是对应架构的 Android PIE 内核");
     bin.write(header);
     byte[] buf=new byte[65536];int n,total=0;
     while((n=in.read(buf))!=-1){total+=n;require(total<=150*1024*1024,"解压后文件过大");bin.write(buf,0,n);}
     require(total>1024*1024,"内核文件不完整");
   }
 }
 static void build(InputStream manifest,String abi,String kind,File bin,File unsigned,File output,KeyStore.PrivateKeyEntry key)throws Exception{
   try(ZipOutputStream z=new ZipOutputStream(new BufferedOutputStream(new FileOutputStream(unsigned)));InputStream in=new FileInputStream(bin)){
     z.setLevel(1);z.putNextEntry(new ZipEntry("AndroidManifest.xml"));z.write(read(manifest,128*1024));z.closeEntry();
     z.putNextEntry(new ZipEntry("lib/"+abi+"/lib"+kind+".so"));
     byte[] b=new byte[65536];int n;while((n=in.read(b))!=-1)z.write(b,0,n);z.closeEntry();
   }
   ApkSigner.SignerConfig signer=new ApkSigner.SignerConfig.Builder("NexusCore",key.getPrivateKey(),Collections.singletonList((X509Certificate)key.getCertificate())).build();
   new ApkSigner.Builder(Collections.singletonList(signer)).setInputApk(unsigned).setOutputApk(output)
    .setMinSdkVersion(29).setV1SigningEnabled(false).setV2SigningEnabled(true).setV3SigningEnabled(false).setV4SigningEnabled(false).build().sign();
 }
}
