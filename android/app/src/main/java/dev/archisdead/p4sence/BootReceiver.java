package dev.archisdead.p4sence;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import java.io.File;

public class BootReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent i) {
        if (new File(c.getFilesDir(), "autostart").exists()) {
            c.startForegroundService(new Intent(c, PresenceService.class).putExtra("boot", true));
        }
    }
}
