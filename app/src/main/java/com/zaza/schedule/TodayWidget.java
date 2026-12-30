package com.zaza.schedule;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.widget.RemoteViews;
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Widget con las tareas pendientes de hoy. La app le deja calculados los proximos 30 dias. */
public class TodayWidget extends AppWidgetProvider {
    @Override
    public void onUpdate(Context c, AppWidgetManager m, int[] ids) {
        m.updateAppWidget(ids, views(c));
        m.notifyAppWidgetViewDataChanged(ids, R.id.tasks);
    }

    static void save(Context c, String json) {
        c.getSharedPreferences("widget", Context.MODE_PRIVATE).edit().putString("days", json).apply();
        refresh(c);
    }

    static void refresh(Context c) {
        AppWidgetManager m = AppWidgetManager.getInstance(c);
        if (m == null) return; // moviles sin soporte de widgets
        int[] ids = m.getAppWidgetIds(new ComponentName(c, TodayWidget.class));
        if (ids.length == 0) return;
        m.updateAppWidget(ids, views(c));
        m.notifyAppWidgetViewDataChanged(ids, R.id.tasks);
    }

    static List<String> items(Context c) {
        return items(c.getSharedPreferences("widget", Context.MODE_PRIVATE).getString("days", "{}"), LocalDate.now().toString());
    }

    static List<String> items(String json, String day) {
        try {
            JSONArray l = new JSONObject(json).optJSONArray(day);
            if (l == null) return Collections.singletonList("Abre la app para actualizar");
            if (l.length() == 0) return Collections.singletonList("Nada pendiente");
            List<String> out = new ArrayList<>();
            for (int i = 0; i < l.length(); i++) out.add(l.getString(i));
            return out;
        } catch (JSONException e) {
            return Collections.singletonList("Abre la app para actualizar");
        }
    }

    private static RemoteViews views(Context c) {
        LocalDate d = LocalDate.now();
        RemoteViews v = new RemoteViews(c.getPackageName(), R.layout.widget);
        v.setTextViewText(R.id.day, d.format(DateTimeFormatter.ofPattern("EEE d MMM", new Locale("es"))));
        v.setRemoteAdapter(R.id.tasks, new Intent(c, WidgetService.class));
        // Las filas solo pueden completar este Intent, por eso debe ser modificable; el destino queda fijado.
        v.setPendingIntentTemplate(R.id.tasks, PendingIntent.getActivity(c, 2, new Intent(c, MainActivity.class),
                PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0)));
        v.setOnClickPendingIntent(R.id.root, PendingIntent.getActivity(c, 1, new Intent(c, MainActivity.class), PendingIntent.FLAG_IMMUTABLE));
        return v;
    }
}
