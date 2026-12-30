package com.zaza.schedule;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.widget.RemoteViews;
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;
import java.util.Locale;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Widget con las tareas pendientes de hoy. La app le deja calculados los proximos 30 dias. */
public class TodayWidget extends AppWidgetProvider {
    @Override
    public void onUpdate(Context c, AppWidgetManager m, int[] ids) {
        m.updateAppWidget(ids, views(c));
    }

    static void save(Context c, String json) {
        c.getSharedPreferences("widget", Context.MODE_PRIVATE).edit().putString("days", json).apply();
        refresh(c);
    }

    static void refresh(Context c) {
        AppWidgetManager m = AppWidgetManager.getInstance(c);
        if (m == null) return; // moviles sin soporte de widgets
        m.updateAppWidget(new ComponentName(c, TodayWidget.class), views(c));
    }

    static String text(String json, String day) {
        try {
            JSONArray l = new JSONObject(json).optJSONArray(day);
            if (l == null) return "Abre la app para actualizar";
            if (l.length() == 0) return "Nada pendiente";
            StringBuilder b = new StringBuilder();
            for (int i = 0; i < l.length(); i++) b.append(i == 0 ? "" : "\n").append(l.getString(i));
            return b.toString();
        } catch (JSONException e) {
            return "Abre la app para actualizar";
        }
    }

    private static RemoteViews views(Context c) {
        LocalDate d = LocalDate.now();
        RemoteViews v = new RemoteViews(c.getPackageName(), R.layout.widget);
        v.setTextViewText(R.id.day, d.format(DateTimeFormatter.ofPattern("EEE d MMM", new Locale("es"))));
        v.setTextViewText(R.id.tasks, text(c.getSharedPreferences("widget", Context.MODE_PRIVATE).getString("days", "{}"), d.toString()));
        v.setOnClickPendingIntent(R.id.root, PendingIntent.getActivity(c, 1, new Intent(c, MainActivity.class), PendingIntent.FLAG_IMMUTABLE));
        return v;
    }
}
