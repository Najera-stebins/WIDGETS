package com.widgets.neonblock;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.GestureDescription;
import android.content.Intent;
import android.graphics.Path;
import android.graphics.Rect;
import android.media.AudioManager;
import android.os.Handler;
import android.os.Looper;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;

import java.util.List;

/** En la app oficial de YouTube: pulsa "Saltar" y silencia mientras hay un anuncio. */
public class ServicioYouTube extends AccessibilityService {
    private static final String YOUTUBE = "com.google.android.youtube";
    private static final String ID = YOUTUBE + ":id/";
    private static final String[] IDS_SALTAR = {
        "skip_ad_button", "modern_skip_ad_text", "skip_ad_button_container",
    };
    private static final String[] IDS_ANUNCIO = {
        "ad_progress_text", "ad_countdown", "player_learn_more_button",
    };
    private static final String[] TEXTOS_SALTAR = {"Saltar", "Omitir", "Skip"};
    private static final int ESPERA_MS = 200;
    private static final int REPASO_MS = 500;

    private final Handler reloj = new Handler(Looper.getMainLooper());
    private AudioManager audio;
    private boolean programado;

    private final Runnable revision = new Runnable() {
        @Override
        public void run() {
            programado = false;
            // Mientras haya anuncio se repasa solo: al salir de YouTube dejan de
            // llegar avisos y el movil se quedaria mudo.
            if (revisar()) programar(REPASO_MS);
        }
    };

    @Override
    protected void onServiceConnected() {
        audio = getSystemService(AudioManager.class);
        // Por si Android cerro el servicio en mitad de un anuncio.
        devolverSonido();
    }

    @Override
    public void onAccessibilityEvent(AccessibilityEvent evento) {
        programar(ESPERA_MS);
    }

    private void programar(int ms) {
        if (programado || audio == null) return;
        programado = true;
        reloj.postDelayed(revision, ms);
    }

    /** Devuelve true si hay un anuncio en marcha. */
    private boolean revisar() {
        AccessibilityNodeInfo raiz = Ajustes.activo(this) ? getRootInActiveWindow() : null;
        if (raiz == null || !YOUTUBE.contentEquals(raiz.getPackageName() == null
                ? "" : raiz.getPackageName())) {
            devolverSonido();
            return false;
        }
        AccessibilityNodeInfo saltar = botonSaltar(raiz);
        if (saltar == null && porId(raiz, IDS_ANUNCIO) == null) {
            devolverSonido();
            return false;
        }
        silenciar();
        if (saltar != null) pulsar(saltar);
        return true;
    }

    private static AccessibilityNodeInfo porId(AccessibilityNodeInfo raiz, String[] ids) {
        for (String id : ids) {
            for (AccessibilityNodeInfo n : raiz.findAccessibilityNodeInfosByViewId(ID + id)) {
                if (n.isVisibleToUser()) return n;
            }
        }
        return null;
    }

    private static AccessibilityNodeInfo botonSaltar(AccessibilityNodeInfo raiz) {
        AccessibilityNodeInfo n = porId(raiz, IDS_SALTAR);
        if (n != null) return n;
        for (String texto : TEXTOS_SALTAR) {
            List<AccessibilityNodeInfo> nodos = raiz.findAccessibilityNodeInfosByText(texto);
            for (AccessibilityNodeInfo c : nodos) {
                if (c.isVisibleToUser() && (Filtro.esTextoSaltar(c.getText())
                        || Filtro.esTextoSaltar(c.getContentDescription()))) {
                    return c;
                }
            }
        }
        return null;
    }

    private void pulsar(AccessibilityNodeInfo boton) {
        // El texto no suele ser pulsable, pero si el recuadro que lo contiene.
        AccessibilityNodeInfo n = boton;
        for (int i = 0; i < 4 && n != null; i++, n = n.getParent()) {
            if (n.isClickable()) {
                if (n.performAction(AccessibilityNodeInfo.ACTION_CLICK)) return;
                break;
            }
        }
        Rect r = new Rect();
        boton.getBoundsInScreen(r);
        if (r.isEmpty() || r.left < 0 || r.top < 0) return;
        Path toque = new Path();
        toque.moveTo(r.centerX(), r.centerY());
        dispatchGesture(new GestureDescription.Builder()
            .addStroke(new GestureDescription.StrokeDescription(toque, 0, 50)).build(), null, null);
    }

    private void silenciar() {
        // Si ya estaba en silencio lo puso el usuario: no se toca ni se devuelve.
        if (audio.isStreamMute(AudioManager.STREAM_MUSIC)) return;
        Ajustes.de(this).edit().putBoolean(Ajustes.SILENCIADO, true).apply();
        audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_MUTE, 0);
    }

    private void devolverSonido() {
        if (audio == null || !Ajustes.de(this).getBoolean(Ajustes.SILENCIADO, false)) return;
        audio.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_UNMUTE, 0);
        Ajustes.de(this).edit().putBoolean(Ajustes.SILENCIADO, false).apply();
    }

    @Override
    public void onInterrupt() {
        devolverSonido();
    }

    @Override
    public boolean onUnbind(Intent intent) {
        reloj.removeCallbacks(revision);
        devolverSonido();
        return super.onUnbind(intent);
    }
}
