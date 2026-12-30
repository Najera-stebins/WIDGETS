package com.zaza.schedule;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Recibe la alarma, el arranque del movil y los cambios de hora. En todos los casos toca revisar la lista. */
public class ReminderReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        Reminders.fire(context);
        TodayWidget.refresh(context);
    }
}
