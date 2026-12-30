package com.zaza.schedule;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import java.time.LocalDateTime;
import java.time.ZoneId;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Guarda la lista de avisos y mantiene programada solo la alarma del siguiente. */
final class Reminders {
    static final String CHANNEL = "recordatorios";
    private static final String KEY = "list";

    private Reminders() {}

    static synchronized void replace(Context c, String json) throws JSONException {
        JSONArray fresh = new JSONArray(json);
        // Un aviso vencido que aun no se ha mostrado no debe perderse al abrir la app.
        fire(c);
        prefs(c).edit().putString(KEY, fresh.toString()).commit();
        schedule(c, fresh);
    }

    /** Muestra los vencidos y programa el siguiente. */
    static synchronized void fire(Context c) {
        try {
            JSONArray all = new JSONArray(prefs(c).getString(KEY, "[]"));
            JSONArray left = new JSONArray();
            long now = System.currentTimeMillis();
            for (int i = 0; i < all.length(); i++) {
                JSONObject r = all.getJSONObject(i);
                if (millis(r) <= now) show(c, r); else left.put(r);
            }
            prefs(c).edit().putString(KEY, left.toString()).commit();
            schedule(c, left);
        } catch (JSONException e) {
            prefs(c).edit().remove(KEY).commit();
        }
    }

    private static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences("reminders", Context.MODE_PRIVATE);
    }

    // Se guarda la hora local, asi un cambio de zona horaria no desplaza los avisos.
    private static long millis(JSONObject r) throws JSONException {
        return LocalDateTime.parse(r.getString("at")).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli();
    }

    private static void schedule(Context c, JSONArray list) throws JSONException {
        AlarmManager am = c.getSystemService(AlarmManager.class);
        PendingIntent pi = PendingIntent.getBroadcast(c, 0, new Intent(c, ReminderReceiver.class),
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        am.cancel(pi);
        if (list.length() == 0) return;
        long next = Long.MAX_VALUE;
        for (int i = 0; i < list.length(); i++) next = Math.min(next, millis(list.getJSONObject(i)));
        if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) {
            am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next, pi);
        } else {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next, pi);
        }
    }

    static void createChannel(Context c) {
        c.getSystemService(NotificationManager.class).createNotificationChannel(
                new NotificationChannel(CHANNEL, "Recordatorios", NotificationManager.IMPORTANCE_HIGH));
    }

    static boolean enabled(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        NotificationChannel ch = nm.getNotificationChannel(CHANNEL);
        return nm.areNotificationsEnabled() && (ch == null || ch.getImportance() != NotificationManager.IMPORTANCE_NONE);
    }

    static void test(Context c) {
        try {
            show(c, new JSONObject().put("title", "Aviso de prueba").put("text", "Las notificaciones funcionan"));
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    private static void show(Context c, JSONObject r) throws JSONException {
        createChannel(c);
        int id = r.toString().hashCode();
        Intent i = new Intent(c, MainActivity.class).putExtra("task", r.optString("id")).putExtra("day", r.optString("day"));
        // Cada aviso usa su propio codigo: con uno compartido todos abririan la misma tarea.
        PendingIntent open = PendingIntent.getActivity(c, id, i, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        Notification n = new Notification.Builder(c, CHANNEL)
                .setSmallIcon(R.drawable.ic_note)
                .setContentTitle(r.getString("title"))
                .setContentText(r.optString("text"))
                .setCategory(Notification.CATEGORY_REMINDER)
                .setContentIntent(open)
                .setAutoCancel(true)
                .build();
        c.getSystemService(NotificationManager.class).notify(id, n);
    }
}
