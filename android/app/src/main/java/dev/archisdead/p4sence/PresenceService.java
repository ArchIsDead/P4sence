package dev.archisdead.p4sence;

import android.app.Activity;
import android.app.AppOpsManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.app.usage.UsageEvents;
import android.app.usage.UsageStatsManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.content.pm.ServiceInfo;
import android.net.Uri;
import android.os.Build;
import android.os.IBinder;
import android.os.Process;
import android.provider.Settings;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

public class PresenceService extends Service {
    static {
        System.loadLibrary("discord_partner_sdk");
        System.loadLibrary("p4sence");
    }

    static native void nativeStart(PresenceService s, String dir, boolean boot);

    static native void nativeStop();

    @Override
    public IBinder onBind(Intent i) {
        return null;
    }

    @Override
    public int onStartCommand(Intent i, int flags, int id) {
        NotificationManager nm = getSystemService(NotificationManager.class);
        nm.createNotificationChannel(
                new NotificationChannel("p4", "Presence", NotificationManager.IMPORTANCE_LOW));
        Intent launch = getPackageManager().getLaunchIntentForPackage(getPackageName());
        PendingIntent open = PendingIntent.getActivity(this, 0, launch, PendingIntent.FLAG_IMMUTABLE);
        Notification n = new Notification.Builder(this, "p4")
                .setContentTitle("P4sence")
                .setContentText("Presence is running")
                .setSmallIcon(R.drawable.ic_stat)
                .setContentIntent(open)
                .setOngoing(true)
                .build();
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        } else {
            startForeground(1, n);
        }
        boolean boot = i != null && i.getBooleanExtra("boot", false);
        nativeStart(this, getFilesDir().getAbsolutePath(), boot);
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        nativeStop();
        super.onDestroy();
    }

    static String foreground(Context c, long window) {
        UsageStatsManager m = (UsageStatsManager) c.getSystemService(Context.USAGE_STATS_SERVICE);
        long now = System.currentTimeMillis();
        UsageEvents ev = m.queryEvents(now - window, now);
        UsageEvents.Event e = new UsageEvents.Event();
        String last = null;
        while (ev.hasNextEvent()) {
            ev.getNextEvent(e);
            if (e.getEventType() == UsageEvents.Event.MOVE_TO_FOREGROUND) {
                last = e.getPackageName();
            }
        }
        return last;
    }

    static boolean granted(Context c) {
        AppOpsManager a = (AppOpsManager) c.getSystemService(Context.APP_OPS_SERVICE);
        return a.checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), c.getPackageName())
                == AppOpsManager.MODE_ALLOWED;
    }

    static boolean discord(Context c) {
        try {
            c.getPackageManager().getPackageInfo("com.discord", 0);
            return true;
        } catch (PackageManager.NameNotFoundException e) {
            return false;
        }
    }

    static String[] apps(Context c) {
        PackageManager pm = c.getPackageManager();
        Intent q = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        List<String> out = new ArrayList<>();
        Set<String> seen = new HashSet<>();
        for (ResolveInfo r : pm.queryIntentActivities(q, 0)) {
            String pkg = r.activityInfo.packageName;
            if (pkg.equals(c.getPackageName()) || !seen.add(pkg)) {
                continue;
            }
            out.add(r.loadLabel(pm).toString().replace('\t', ' ') + "\t" + pkg);
        }
        Collections.sort(out, String.CASE_INSENSITIVE_ORDER);
        return out.toArray(new String[0]);
    }

    static void openUsage(Context c) {
        c.startActivity(new Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    static void battery(Context c) {
        c.startActivity(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
                Uri.parse("package:" + c.getPackageName())).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }

    static void notif(Context c) {
        if (Build.VERSION.SDK_INT >= 33 && c instanceof Activity) {
            final Activity a = (Activity) c;
            a.runOnUiThread(() -> a.requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 1));
        }
    }

    static void begin(Context c) {
        c.startForegroundService(new Intent(c, PresenceService.class));
    }

    static void end(Context c) {
        c.stopService(new Intent(c, PresenceService.class));
    }
}
