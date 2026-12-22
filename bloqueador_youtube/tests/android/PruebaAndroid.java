package com.widgets.neonblock;

import static org.junit.Assert.*;
import static org.robolectric.Shadows.shadowOf;

import android.app.AlertDialog;
import android.content.*;
import android.graphics.Rect;
import android.media.AudioManager;
import android.os.*;
import android.provider.Settings;
import android.view.*;
import android.view.accessibility.*;
import android.webkit.*;
import android.widget.*;
import java.util.*;
import org.junit.*;
import org.junit.runner.RunWith;
import org.robolectric.*;
import org.robolectric.android.controller.*;
import org.robolectric.annotation.*;
import org.robolectric.shadows.*;

/** Ejecuta la pantalla y el servicio con el codigo real de Android 14 (Robolectric). */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 34, shadows = PruebaAndroid.Nodo.class)
@LooperMode(LooperMode.Mode.PAUSED)
public class PruebaAndroid {
    private final Context app = RuntimeEnvironment.getApplication();

    private static <T extends View> T buscar(View v, Class<T> c, String texto) {
        if (c.isInstance(v) && (texto == null
                || ((TextView) v).getText().toString().startsWith(texto))) return c.cast(v);
        if (v instanceof ViewGroup) for (int i = 0; i < ((ViewGroup) v).getChildCount(); i++) {
            T r = buscar(((ViewGroup) v).getChildAt(i), c, texto);
            if (r != null) return r;
        }
        return null;
    }
    private static View raiz(MainActivity a) { return a.findViewById(android.R.id.content); }
    private static WebView web(MainActivity a) { return buscar(raiz(a), WebView.class, null); }
    private static String url(MainActivity a) { return shadowOf(web(a)).getLastLoadedUrl(); }
    private static void reposo() { shadowOf(Looper.getMainLooper()).idle(); }
    private static Intent compartir(String t) {
        return new Intent(RuntimeEnvironment.getApplication(), MainActivity.class)
            .setAction(Intent.ACTION_SEND).putExtra(Intent.EXTRA_TEXT, t);
    }

    @Test public void arrancaYDibuja() {
        MainActivity a = Robolectric.buildActivity(MainActivity.class).setup().get();
        assertEquals(Filtro.INICIO, url(a));
        assertTrue(buscar(raiz(a), Switch.class, null).isChecked());
        assertNotNull(buscar(raiz(a), TextView.class, "Bloqueo activado"));
        for (int i = 0; i < 4; i++) {
            buscar(raiz(a), Button.class, "\u22ee").performClick();
            PopupMenu m = ShadowPopupMenu.getLatestPopupMenu();
            assertEquals(4, m.getMenu().size());
            shadowOf(m).getOnMenuItemClickListener().onMenuItemClick(m.getMenu().getItem(i));
            m.dismiss();
            reposo();
        }
        AlertDialog d = ShadowAlertDialog.getLatestAlertDialog();
        assertTrue(shadowOf(d).getMessage().toString().contains("Neon Block 1."));
        assertEquals(Filtro.ACCESO, url(a));
    }

    @Test @GraphicsMode(GraphicsMode.Mode.NATIVE) @Config(qualifiers = "w393dp-h852dp-xxhdpi")
    public void captura() throws Exception {
        MainActivity a = Robolectric.buildActivity(MainActivity.class).setup().get();
        for (int k = 0; k < 2; k++) {
            View v = raiz(a);
            android.graphics.Bitmap b = android.graphics.Bitmap.createBitmap(v.getWidth(), 420,
                android.graphics.Bitmap.Config.ARGB_8888);
            v.draw(new android.graphics.Canvas(b));
            b.compress(android.graphics.Bitmap.CompressFormat.PNG, 100,
                new java.io.FileOutputStream("build/barra" + k + ".png"));
            buscar(v, Switch.class, null).performClick();
            pasar(500);
        }
        android.graphics.drawable.Drawable d = a.getDrawable(R_ICONO);
        android.graphics.Bitmap b = android.graphics.Bitmap.createBitmap(324, 324,
            android.graphics.Bitmap.Config.ARGB_8888);
        d.setBounds(0, 0, 324, 324);
        d.draw(new android.graphics.Canvas(b));
        b.compress(android.graphics.Bitmap.CompressFormat.PNG, 100,
            new java.io.FileOutputStream("build/icono.png"));
    }
    private final int R_ICONO = app.getResources().getIdentifier("icono", "drawable", app.getPackageName());

    @Test public void botonRapidoActualizaLaPantallaAbierta() {
        MainActivity a = Robolectric.buildActivity(MainActivity.class).setup().get();
        Ajustes.activar(app, false);
        reposo();
        assertFalse(buscar(raiz(a), Switch.class, null).isChecked());
        assertNotNull(buscar(raiz(a), TextView.class, "Bloqueo desactivado"));
    }

    @Test public void interruptorNoRecargaElAcceso() {
        MainActivity a = Robolectric.buildActivity(MainActivity.class).setup().get();
        int antes = shadowOf(web(a)).getReloadInvocations();
        web(a).loadUrl(Filtro.ACCESO);
        buscar(raiz(a), Switch.class, null).performClick();
        assertEquals(antes, shadowOf(web(a)).getReloadInvocations());
        web(a).loadUrl(Filtro.INICIO);
        buscar(raiz(a), Switch.class, null).performClick();
        assertEquals(antes + 1, shadowOf(web(a)).getReloadInvocations());
    }

    @Test public void enElAccesoSeVeLaDireccion() {
        MainActivity a = Robolectric.buildActivity(MainActivity.class).setup().get();
        WebViewClient c = shadowOf(web(a)).getWebViewClient();
        c.onPageStarted(web(a), Filtro.ACCESO, null);
        assertNotNull(buscar(raiz(a), TextView.class, "accounts.google.com"));
        assertEquals(View.GONE, buscar(raiz(a), TextView.class, "Bloqueo").getVisibility());
        c.onPageStarted(web(a), Filtro.INICIO, null);
        assertNotNull(buscar(raiz(a), TextView.class, "Neon Block"));
        assertEquals(View.VISIBLE, buscar(raiz(a), TextView.class, "Bloqueo").getVisibility());
    }

    @Test public void compartirYRecrear() {
        ActivityController<MainActivity> c = Robolectric.buildActivity(MainActivity.class,
            compartir("Mira https://youtu.be/uno")).setup();
        assertEquals("https://youtu.be/uno", url(c.get()));
        c.newIntent(compartir("https://youtu.be/dos"));
        assertEquals("https://youtu.be/dos", url(c.get()));
        c.recreate();
        assertEquals("https://youtu.be/dos", url(c.get()));
        c.pause().stop().destroy();
    }

    @Test public void pantallaCompletaYAtras() {
        MainActivity a = Robolectric.buildActivity(MainActivity.class).setup().get();
        final int[] cierres = {0};
        View v = new View(a);
        shadowOf(web(a)).getWebChromeClient().onShowCustomView(v,
            new WebChromeClient.CustomViewCallback() {
                public void onCustomViewHidden() { cierres[0]++; }
            });
        assertNotNull(v.getParent());
        a.onBackPressed();
        assertNull(v.getParent());
        assertEquals(1, cierres[0]);
        assertFalse(a.isFinishing());
    }

    @Test public void caidaDelProcesoWebNoCierraLaApp() {
        MainActivity a = Robolectric.buildActivity(MainActivity.class).setup().get();
        assertTrue(shadowOf(web(a)).getWebViewClient().onRenderProcessGone(web(a), null));
    }

    @Test public void dnsPoneYDevuelveElAnterior() {
        ContentResolver r = app.getContentResolver();
        Settings.Global.putString(r, "private_dns_mode", "off");
        Dns.usar(app, true);
        assertFalse("sin permiso no debe cambiar nada", Dns.puesto(app));
        shadowOf(RuntimeEnvironment.getApplication())
            .grantPermissions("android.permission.WRITE_SECURE_SETTINGS");
        Dns.usar(app, true);
        assertTrue(Dns.puesto(app));
        Ajustes.activar(app, false);
        assertEquals("off", Settings.Global.getString(r, "private_dns_mode"));
        Ajustes.activar(app, true);
        assertTrue(Dns.puesto(app));
        Dns.usar(app, false);
        assertEquals("off", Settings.Global.getString(r, "private_dns_mode"));
    }

    // ---- Servicio en la app oficial ----

    /** Robolectric no busca por identificador ni por texto en hijos: se hace aqui. */
    @Implements(AccessibilityNodeInfo.class)
    public static class Nodo extends ShadowAccessibilityNodeInfo {
        @RealObject AccessibilityNodeInfo yo;
        @Implementation protected List<AccessibilityNodeInfo> findAccessibilityNodeInfosByViewId(String id) {
            List<AccessibilityNodeInfo> r = new ArrayList<>();
            for (int i = 0; i < yo.getChildCount(); i++)
                if (id.equals(yo.getChild(i).getViewIdResourceName())) r.add(yo.getChild(i));
            return r;
        }
        @Implementation protected List<AccessibilityNodeInfo> findAccessibilityNodeInfosByText(String t) {
            List<AccessibilityNodeInfo> r = new ArrayList<>();
            for (int i = 0; i < yo.getChildCount(); i++) {
                CharSequence c = yo.getChild(i).getText();
                if (c != null && c.toString().toLowerCase().contains(t.toLowerCase())) r.add(yo.getChild(i));
            }
            return r;
        }
    }

    public static class Servicio extends ServicioYouTube {
        AccessibilityNodeInfo activa;
        List<AccessibilityWindowInfo> ventanas = new ArrayList<>();
        @Override public AccessibilityNodeInfo getRootInActiveWindow() { return activa; }
        @Override public List<AccessibilityWindowInfo> getWindows() { return ventanas; }
    }

    private Servicio servicio;
    private AudioManager audio;
    private int clics;

    private static AccessibilityNodeInfo nodo(String paquete, Rect r) {
        AccessibilityNodeInfo n = AccessibilityNodeInfo.obtain();
        n.setPackageName(paquete);
        n.setBoundsInScreen(r);
        n.setVisibleToUser(true);
        return n;
    }
    private AccessibilityNodeInfo pantalla() {
        return nodo("com.google.android.youtube", new Rect(0, 0, 1080, 2400));
    }
    private AccessibilityNodeInfo con(AccessibilityNodeInfo raiz, String id, String texto,
            int y, boolean pulsable) {
        AccessibilityNodeInfo n = nodo("com.google.android.youtube", new Rect(700, y, 1000, y + 90));
        if (id != null) n.setViewIdResourceName("com.google.android.youtube:id/" + id);
        n.setText(texto);
        n.setClickable(pulsable);
        shadowOf(n).setOnPerformActionListener((accion, args) -> {
            if (accion == AccessibilityNodeInfo.ACTION_CLICK) clics++;
            return true;
        });
        shadowOf(raiz).addChild(n);
        return raiz;
    }
    private void pasar(int ms) {
        shadowOf(Looper.getMainLooper()).idleFor(java.time.Duration.ofMillis(ms));
    }
    private void aviso() { servicio.onAccessibilityEvent(new AccessibilityEvent()); }
    private boolean mudo() { return audio.isStreamMute(AudioManager.STREAM_MUSIC); }
    private int toques() { return shadowOf(servicio).getGesturesDispatched().size(); }

    @Before public void preparar() {
        audio = app.getSystemService(AudioManager.class);
        servicio = Robolectric.buildService(Servicio.class).create().get();
        servicio.onServiceConnected();
        pasar(5000);
    }

    @Test public void silenciaSaltaYDevuelveElSonido() {
        servicio.activa = con(pantalla(), "skip_ad_button", null, 600, true);
        aviso();
        pasar(250);
        assertTrue(mudo());
        assertEquals(1, clics);
        servicio.activa = pantalla();
        pasar(1000);
        assertFalse(mudo());
        assertEquals(1, Ajustes.de(app).getInt(Ajustes.SALTADOS, 0));
        assertEquals(1, Ajustes.de(app).getInt(Ajustes.SILENCIADOS, 0));
    }

    @Test public void detectaPorTextoAunqueAcabeDeBuscar() {
        servicio.activa = pantalla();
        aviso();
        pasar(250);
        servicio.activa = con(pantalla(), null, "Patrocinado 1 de 2 \u00b7 0:15", 600, false);
        aviso();
        pasar(1300);
        assertTrue(mudo());
    }

    @Test public void alSalirDeYouTubeVuelveElSonido() {
        servicio.activa = con(pantalla(), "ad_progress_text", "0:10", 600, false);
        aviso();
        pasar(250);
        assertTrue(mudo());
        servicio.activa = nodo("com.android.launcher", new Rect(0, 0, 1080, 2400));
        pasar(500);
        assertFalse(mudo());
    }

    @Test public void apagadoNoHaceNada() {
        Ajustes.activar(app, false);
        servicio.activa = con(pantalla(), "skip_ad_button", null, 600, true);
        aviso();
        pasar(2000);
        assertFalse(mudo());
        assertEquals(0, clics);
    }

    @Test public void unComentarioNoEsElBoton() {
        servicio.activa = con(pantalla(), null, "Skip ad", 1900, true);
        aviso();
        pasar(3000);
        assertEquals(0, clics);
        assertFalse(mudo());
    }

    @Test public void dejaDePulsarSiNoSirve() {
        servicio.activa = con(pantalla(), "skip_ad_button", null, 600, true);
        aviso();
        pasar(10000);
        assertEquals(6, clics + toques());
        assertTrue(toques() > 0);
    }

    @Test public void noTocaSiHayOtraVentanaEncima() {
        AccessibilityWindowInfo v = AccessibilityWindowInfo.obtain();
        shadowOf(v).setRoot(con(pantalla(), "skip_ad_button", null, 600, false));
        servicio.ventanas.add(v);
        servicio.activa = nodo("com.android.systemui", new Rect(0, 0, 1080, 2400));
        aviso();
        pasar(3000);
        assertTrue(mudo());
        assertEquals(0, toques());
    }

    @Test public void respetaElVolumenDelUsuario() {
        servicio.activa = con(pantalla(), "ad_progress_text", "0:10", 600, false);
        aviso();
        pasar(250);
        audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_UNMUTE, 0);
        pasar(2000);
        assertFalse(mudo());
    }

    @Test public void siYaEstabaEnSilencioSigueEnSilencio() {
        audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_MUTE, 0);
        servicio.activa = con(pantalla(), "ad_progress_text", "0:10", 600, false);
        aviso();
        pasar(250);
        servicio.activa = pantalla();
        pasar(2000);
        assertTrue(mudo());
    }

    @Test public void siSeDesactivaYReactivaVuelveAFuncionar() {
        servicio.activa = con(pantalla(), "ad_progress_text", "0:10", 600, false);
        aviso();
        servicio.onUnbind(new Intent());
        servicio.onServiceConnected();
        aviso();
        pasar(250);
        assertTrue(mudo());
    }
}
