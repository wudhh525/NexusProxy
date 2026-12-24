package app.nexusproxy.mobile;
import static app.nexusproxy.mobile.Nexus.*;
import android.content.*;
import android.content.pm.PackageInstaller;
import org.json.*;
public final class InstallResult extends BroadcastReceiver {
 @Override public void onReceive(Context context,Intent result){
  try{
   JSONObject job=new JSONObject(prefs().getString("pending","{}"));
   if(!job.has("nonce")||!job.getString("nonce").equals(result.getAction())||
      result.getIntExtra(PackageInstaller.EXTRA_SESSION_ID,-1)!=job.getInt("id"))return;
   int status=result.getIntExtra(PackageInstaller.EXTRA_STATUS,-999);
   if(status==PackageInstaller.STATUS_PENDING_USER_ACTION){
     Intent prompt=result.getParcelableExtra(Intent.EXTRA_INTENT);
     MainActivity a=MainActivity.current.get();
     try{if(a!=null)a.startActivity(prompt);else context.startActivity(prompt.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));}
     catch(Exception e){Upgrades.info(job.getString("kind"),"系统安装授权未打开，请取消等待后在前台重试");}
     return;
   }
   String error;
   switch(status){
    case PackageInstaller.STATUS_FAILURE_ABORTED:error="已取消安装";break;
    case PackageInstaller.STATUS_FAILURE_BLOCKED:error="系统策略禁止安装";break;
    case PackageInstaller.STATUS_FAILURE_INCOMPATIBLE:error="架构或系统版本不兼容";break;
    case PackageInstaller.STATUS_FAILURE_STORAGE:error="存储空间不足";break;
    case PackageInstaller.STATUS_FAILURE_CONFLICT:error="已有包签名冲突";break;
    case PackageInstaller.STATUS_FAILURE_INVALID:error="安装包或签名无效";break;
    default:error="安装器返回状态 "+status;
   }
   PendingResult task=goAsync();
   serial.execute(()->{try{Upgrades.complete(job,status==PackageInstaller.STATUS_SUCCESS,error);}finally{task.finish();}});
  }catch(Exception ignored){}
 }
}
