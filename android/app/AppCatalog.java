package app.nexusproxy.mobile;

import android.content.Intent;
import android.content.pm.*;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.util.LruCache;
import java.io.ByteArrayOutputStream;
import java.util.*;
import org.json.JSONArray;
import static app.nexusproxy.mobile.Nexus.*;

// Keep icon decoding off the UI and VPN threads. Only launcher entries returned
// to this WebView may be requested; no extra package visibility or file access.
final class AppCatalog {
 private static volatile Map<String,ApplicationInfo> visible = Collections.emptyMap();
 private static final LruCache<String, byte[]> icons = new LruCache<String,byte[]>(1024*1024) {
  protected int sizeOf(String key,byte[] data){return data.length;}
 };

 static void clear(){
  visible=Collections.emptyMap();
  icons.evictAll();
 }

 static JSONArray list() throws Exception {
  PackageManager pm=app.getPackageManager();
  Intent launch=new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
  Map<String,String> labels=new HashMap<>();
  Map<String,ApplicationInfo> apps=new HashMap<>();
  for(ResolveInfo r:pm.queryIntentActivities(launch,0)){
   if(r.activityInfo==null||r.activityInfo.applicationInfo==null)continue;
   ApplicationInfo info=r.activityInfo.applicationInfo;
   String pkg=info.packageName;
   if(pkg==null||pkg.equals(app.getPackageName())||labels.containsKey(pkg))continue;
   String label=pkg;
   try{
    CharSequence value=info.loadLabel(pm);
    if(value!=null&&!value.toString().trim().isEmpty())label=value.toString().trim();
   }catch(RuntimeException ignored){}
   labels.put(pkg,label);
   apps.put(pkg,info);
  }
  List<String> packages=new ArrayList<>(labels.keySet());
  java.text.Collator order=java.text.Collator.getInstance(Locale.getDefault());
  packages.sort((a,b)->{
   int result=order.compare(labels.get(a),labels.get(b));
   return result==0?a.compareTo(b):result;
  });
  Map<Integer,Integer> counts=new HashMap<>();
  for(ApplicationInfo app:apps.values())counts.merge(app.uid,1,Integer::sum);
  JSONArray rows=new JSONArray();
  for(String pkg:packages){
   boolean system=(apps.get(pkg).flags & (ApplicationInfo.FLAG_SYSTEM|ApplicationInfo.FLAG_UPDATED_SYSTEM_APP))!=0;
   int uid=apps.get(pkg).uid;
   rows.put(obj("pkg",pkg,"label",labels.get(pkg),"system",system,"uid",uid,"shared",counts.get(uid)>1));
  }
  visible=Collections.unmodifiableMap(apps);
  icons.evictAll();
  return rows;
 }

 static byte[] icon(String pkg){
  Map<String,ApplicationInfo> current=visible;
  ApplicationInfo info=current.get(pkg);
  if(info==null)return null;
  byte[] data=icons.get(pkg);
  if(data!=null)return data;
  Bitmap image=null;
  try{
   // Some launchers expose an activity but reject a second getApplicationInfo(pkg).
   // Use the metadata Android already returned, not a second package query.
   Drawable icon=info.loadIcon(app.getPackageManager());
   int size=Math.max(48,Math.min(112,Math.round(40*app.getResources().getDisplayMetrics().density)));
   image=Bitmap.createBitmap(size,size,Bitmap.Config.ARGB_8888);
   int w=icon.getIntrinsicWidth(),h=icon.getIntrinsicHeight();
   if(w<=0||h<=0){w=size;h=size;}
   float scale=(float)size/Math.max(w,h);
   int dx=(size-Math.round(w*scale))/2,dy=(size-Math.round(h*scale))/2;
   icon.setBounds(dx,dy,size-dx,size-dy);
   icon.draw(new Canvas(image));
   ByteArrayOutputStream out=new ByteArrayOutputStream();
   if(!image.compress(Bitmap.CompressFormat.PNG,100,out))return null;
   data=out.toByteArray();
   if(current==visible)icons.put(pkg,data);
   return data;
  }catch(RuntimeException unavailable){return null;}
  finally{if(image!=null)image.recycle();}
 }
}
