package com.zaza.schedule;

import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationManager;
import android.content.Context;
import android.content.Intent;
import java.time.LocalDateTime;
import java.time.ZoneId;
import java.time.temporal.ChronoUnit;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;
import org.robolectric.annotation.SQLiteMode;
import org.robolectric.shadows.ShadowAlarmManager;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 34)
@GraphicsMode(GraphicsMode.Mode.LEGACY)
@SQLiteMode(SQLiteMode.Mode.LEGACY)
public class RemindersTest {
    private final Context c = RuntimeEnvironment.getApplication();
    private final LocalDateTime now = LocalDateTime.now().truncatedTo(ChronoUnit.MINUTES);

    private static String item(LocalDateTime at, String title) {
        return "{\"at\":\"" + at + "\",\"title\":\"" + title + "\",\"text\":\"x\"}";
    }

    private ShadowAlarmManager alarms() {
        ShadowAlarmManager.setCanScheduleExactAlarms(true);
        return shadowOf(c.getSystemService(AlarmManager.class));
    }

    @Test
    public void programaSoloElSiguiente() throws Exception {
        ShadowAlarmManager a = alarms();
        LocalDateTime first = now.plusHours(1);
        Reminders.replace(c, "[" + item(now.plusHours(5), "B") + "," + item(first, "A") + "]");
        assertEquals(1, a.getScheduledAlarms().size());
        assertEquals(first.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli(), a.peekNextScheduledAlarm().triggerAtTime);
        Reminders.replace(c, "[]");
        assertEquals(0, a.getScheduledAlarms().size());
    }

    @Test
    public void muestraElVencidoUnaVezYProgramaElResto() throws Exception {
        ShadowAlarmManager a = alarms();
        Reminders.replace(c, "[" + item(now.minusMinutes(1), "Vencido") + "," + item(now.plusHours(2), "Luego") + "]");
        new ReminderReceiver().onReceive(c, new Intent(Intent.ACTION_BOOT_COMPLETED));
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        assertEquals(1, shadowOf(nm).size());
        assertEquals("Vencido", shadowOf(nm).getAllNotifications().get(0).extras.getString(Notification.EXTRA_TITLE));
        assertEquals(1, a.getScheduledAlarms().size());
        nm.cancelAll();
        Reminders.fire(c);
        assertEquals(0, shadowOf(nm).size());
    }

    @Test
    public void textoDelWidget() {
        assertEquals(java.util.Arrays.asList("A", "B"), TodayWidget.items("{\"2027-01-06\":[\"A\",\"B\"]}", "2027-01-06"));
        assertEquals(java.util.Collections.singletonList("Nada pendiente"), TodayWidget.items("{\"2027-01-06\":[]}", "2027-01-06"));
        assertEquals(java.util.Collections.singletonList("Abre la app para actualizar"), TodayWidget.items("{}", "2027-01-06"));
    }

    @Test
    public void laPantallaPrincipalArranca() {
        assertNotNull(Robolectric.buildActivity(MainActivity.class).setup().get());
    }
}
