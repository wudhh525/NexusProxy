package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import android.content.*;
import android.net.VpnService;
public class Boot extends BroadcastReceiver{
 public void onReceive(Context c, Intent i){
  if(Intent.ACTION_BOOT_COMPLETED.equals(i.getAction())&&prefs().getBoolean("boot",false)&&file("last").exists()&&VpnService.prepare(c)==null)
   try{c.startForegroundService(new Intent(c,Tunnel.class).setAction("BOOT"));}catch(Exception ignored){}
 }
}
