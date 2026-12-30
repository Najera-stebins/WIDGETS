package com.zaza.schedule;

import android.content.Context;
import android.content.Intent;
import android.widget.RemoteViews;
import android.widget.RemoteViewsService;
import java.util.Collections;
import java.util.List;

/** Filas de la lista del widget. */
public class WidgetService extends RemoteViewsService {
    @Override
    public RemoteViewsFactory onGetViewFactory(Intent intent) {
        return new Rows(getApplicationContext());
    }

    private static final class Rows implements RemoteViewsFactory {
        private final Context c;
        private List<String> rows = Collections.emptyList();

        Rows(Context c) {
            this.c = c;
        }

        @Override public void onCreate() {}
        @Override public void onDataSetChanged() { rows = TodayWidget.items(c); }
        @Override public void onDestroy() {}
        @Override public int getCount() { return rows.size(); }
        @Override public RemoteViews getLoadingView() { return null; }
        @Override public int getViewTypeCount() { return 1; }
        @Override public long getItemId(int i) { return i; }
        @Override public boolean hasStableIds() { return false; }

        @Override
        public RemoteViews getViewAt(int i) {
            RemoteViews v = new RemoteViews(c.getPackageName(), R.layout.widget_row);
            if (i < rows.size()) v.setTextViewText(R.id.row, rows.get(i));
            v.setOnClickFillInIntent(R.id.row, new Intent());
            return v;
        }
    }
}
