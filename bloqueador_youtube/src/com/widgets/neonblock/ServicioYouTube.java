package com.widgets.neonblock;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.GestureDescription;
import android.content.Intent;
import android.graphics.Path;
import android.graphics.Rect;
import android.media.AudioManager;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;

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
    private static final String[] TEXTOS_ANUNCIO = {
        "Patrocinado", "Anuncio", "Publicidad", "Sponsored",
    };
    private static final int ESPERA_MS = 200;
    private static final int REPASO_MS = 400;
    /** Buscar por texto recorre toda la pantalla de YouTube: se hace con menos frecuencia. */
    private static final int ENTRE_TEXTOS_MS = 1000;
    /** Si tras esto el boton sigue ahi, no es un boton de saltar: se deja en paz. */
    private static final int MAX_PULSACIONES = 6;

    private final Handler reloj = new Handler(Looper.getMainLooper());
    private AudioManager audio;
    private boolean programado;
    private boolean enAnuncio;
    private int pulsaciones;
    private int ausencias;
    private long ultimoTexto;
    private String pista;

    private final Runnable revision = new Runnable() {
        @Override
        public void run() {
            programado = false;
            int espera = revisar();
            if (espera > 0) programar(espera);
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

    /**
     * Devuelve en cuantos ms hay que volver a mirar, o 0 si basta con esperar al
     * siguiente aviso. Durante un anuncio se repasa siempre: al salir de YouTube
     * dejan de llegar avisos y el movil se quedaria mudo.
     */
    private int revisar() {
        AccessibilityNodeInfo raiz = Ajustes.activo(this) ? ventanaYouTube() : null;
        AccessibilityNodeInfo saltar = null;
        boolean anuncio = false;
        int pendiente = 0;
        if (raiz != null) {
            saltar = porId(raiz, IDS_SALTAR);
            anuncio = saltar != null || porId(raiz, IDS_ANUNCIO) != null;
            long ahora = SystemClock.uptimeMillis();
            // Durante un anuncio se busca siempre: el boton puede no tener identificador.
            if (saltar == null && (enAnuncio || ahora - ultimoTexto >= ENTRE_TEXTOS_MS)) {
                ultimoTexto = ahora;
                saltar = porTexto(raiz, TEXTOS_SALTAR, true);
                anuncio = anuncio || saltar != null
                    || porTexto(raiz, TEXTOS_ANUNCIO, false) != null;
            } else if (!anuncio) {
                // Aun no toca buscar por texto: se deja apuntado para no perder el anuncio.
                pendiente = (int) (ENTRE_TEXTOS_MS - (ahora - ultimoTexto));
            }
        }
        if (!anuncio) {
            // Al cambiar de anuncio la pantalla queda vacia un momento: se mira dos veces
            // para no soltar un golpe de sonido entre uno y otro.
            if (enAnuncio && raiz != null && ++ausencias < 2) return REPASO_MS;
            if (enAnuncio && pulsaciones > 0) Ajustes.contar(this, Ajustes.SALTADOS);
            enAnuncio = false;
            pulsaciones = 0;
            devolverSonido();
            return pendiente;
        }
        ausencias = 0;
        if (!enAnuncio) {
            enAnuncio = true;
            Ajustes.contar(this, Ajustes.SILENCIADOS);
            Ajustes.de(this).edit().putString(Ajustes.ULTIMA_PISTA, pista).apply();
            // Solo al empezar: si el usuario sube el volumen a mano, manda el usuario.
            silenciar();
        }
        if (saltar != null && pulsaciones < MAX_PULSACIONES) pulsar(saltar);
        return REPASO_MS;
    }

    /** Tambien la encuentra en ventana flotante o con el panel de avisos abierto. */
    private AccessibilityNodeInfo ventanaYouTube() {
        for (AccessibilityWindowInfo v : getWindows()) {
            AccessibilityNodeInfo r = v.getRoot();
            if (esYouTube(r)) return r;
        }
        AccessibilityNodeInfo r = getRootInActiveWindow();
        return esYouTube(r) ? r : null;
    }

    private static boolean esYouTube(AccessibilityNodeInfo n) {
        return n != null && n.getPackageName() != null
            && YOUTUBE.contentEquals(n.getPackageName());
    }

    private AccessibilityNodeInfo porId(AccessibilityNodeInfo raiz, String[] ids) {
        for (String id : ids) {
            for (AccessibilityNodeInfo n : raiz.findAccessibilityNodeInfosByViewId(ID + id)) {
                if (n.isVisibleToUser()) {
                    pista = id;
                    return n;
                }
            }
        }
        return null;
    }

    private AccessibilityNodeInfo porTexto(AccessibilityNodeInfo raiz, String[] textos,
            boolean saltar) {
        for (String texto : textos) {
            for (AccessibilityNodeInfo n : raiz.findAccessibilityNodeInfosByText(texto)) {
                if (n.isVisibleToUser() && enReproductor(raiz, n)
                        && (coincide(n.getText(), saltar)
                            || coincide(n.getContentDescription(), saltar))) {
                    pista = "texto " + texto;
                    return n;
                }
            }
        }
        return null;
    }

    private static boolean coincide(CharSequence t, boolean saltar) {
        return saltar ? Filtro.esTextoSaltar(t) : Filtro.esAnuncioEnMarcha(t);
    }

    /** En vertical el video va arriba: un comentario que diga "skip ad" no cuenta. */
    private static boolean enReproductor(AccessibilityNodeInfo raiz, AccessibilityNodeInfo n) {
        Rect pantalla = new Rect();
        Rect r = new Rect();
        raiz.getBoundsInScreen(pantalla);
        n.getBoundsInScreen(r);
        return pantalla.width() >= pantalla.height()
            || r.centerY() < pantalla.top + pantalla.height() / 2;
    }

    private void pulsar(AccessibilityNodeInfo boton) {
        // Si el boton sigue ahi tras pulsarlo, el siguiente intento es un toque real.
        boolean clic = pulsaciones++ % 2 == 0;
        // El texto no suele ser pulsable, pero si el recuadro que lo contiene.
        AccessibilityNodeInfo n = boton;
        for (int i = 0; clic && i < 4 && n != null; i++, n = n.getParent()) {
            if (n.isClickable()) {
                if (n.performAction(AccessibilityNodeInfo.ACTION_CLICK)) return;
                break;
            }
        }
        // El toque va a un punto de la pantalla: con otra ventana encima le caeria a ella.
        if (!esYouTube(getRootInActiveWindow())) return;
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
        programado = false;
        enAnuncio = false;
        pulsaciones = 0;
        devolverSonido();
        return super.onUnbind(intent);
    }
}
