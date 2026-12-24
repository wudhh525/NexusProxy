package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import android.app.*;
import android.content.*;
import android.service.quicksettings.*;
public class Quick extends TileService{
 static void refresh(){requestListeningState(app,new ComponentName(app,Quick.class));if(instance!=null)instance.getMainExecutor().execute(()->{if(instance!=null)instance.update();});}
 static volatile Quick instance;
 public void onDestroy(){if(instance==this)instance=null;super.onDestroy();}
 public void onStartListening(){instance=this;update();}
 public void onStopListening(){instance=null;}
 void update(){Tile t=getQsTile();if(t!=null){t.setState(Tunnel.active()?Tile.STATE_ACTIVE:Tile.STATE_INACTIVE);t.updateTile();}}
 public void onClick(){if(Tunnel.active()){serial.execute(Tunnel::disconnect);return;}
 Intent i=screen().putExtra("toggle",tileKey);
 if(android.os.Build.VERSION.SDK_INT>=34) startActivityAndCollapse(PendingIntent.getActivity(this,13,i,PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT));
 else startActivityAndCollapse(i);}
}
