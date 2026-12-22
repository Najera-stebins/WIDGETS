package com.widgets.neonblock;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ComponentName;
import android.content.ActivityNotFoundException;
import android.content.DialogInterface;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.text.TextUtils;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.CookieManager;
import android.webkit.JavascriptInterface;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.CompoundButton;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.Switch;
import android.widget.TextView;

import org.chromium.support_lib_boundary.WebViewProviderBoundaryInterface;
import org.chromium.support_lib_boundary.WebViewProviderFactoryBoundaryInterface;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

/** YouTube en un WebView, con un interruptor que activa o desactiva el bloqueo. */
public class MainActivity extends Activity {
    private static final String TAG = "NeonBlock";
    private static final int CIAN = Color.rgb(0x00, 0xf0, 0xff);
    private static final int MAGENTA = Color.rgb(0xff, 0x2a, 0x6d);
    private static final int VERDE = Color.rgb(0x05, 0xff, 0xa1);
    private static final int FONDO = Color.rgb(0x07, 0x07, 0x0d);

    private FrameLayout raiz;
    private LinearLayout contenido;
    private WebView web;
    private TextView estado;
    private Switch interruptor;
    private Button oficial;
    private String script;
    /** true si el WebView ejecuta el script antes que la pagina. */
    private boolean scriptAlInicio;
    private View vistaCompleta;
    private WebChromeClient.CustomViewCallback cierreCompleta;
    /** Se leen desde hilos del WebView. */
    private volatile boolean activo;

    @Override
    protected void onCreate(Bundle estadoGuardado) {
        super.onCreate(estadoGuardado);
        activo = Ajustes.activo(this);
        script = leerAsset("bloqueo.js");

        raiz = new FrameLayout(this);
        contenido = new LinearLayout(this);
        contenido.setOrientation(LinearLayout.VERTICAL);
        contenido.setBackgroundColor(FONDO);
        contenido.addView(crearBarra());
        contenido.addView(crearBotonOficial());
        web = crearWeb();
        contenido.addView(web, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        raiz.addView(contenido);
        setContentView(raiz);
        pintarEstado();

        String enlace = enlaceDe(getIntent());
        if (enlace != null) {
            web.loadUrl(enlace);
        } else if (estadoGuardado == null || web.restoreState(estadoGuardado) == null) {
            web.loadUrl(Filtro.INICIO);
        }
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private View crearBarra() {
        LinearLayout barra = new LinearLayout(this);
        barra.setGravity(Gravity.CENTER_VERTICAL);
        barra.setPadding(dp(14), dp(4), dp(10), dp(4));

        TextView titulo = new TextView(this);
        titulo.setText("NEON//BLOCK");
        titulo.setTextColor(CIAN);
        titulo.setTextSize(15);
        titulo.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        barra.addView(titulo, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        estado = new TextView(this);
        estado.setTextSize(12);
        estado.setTypeface(Typeface.MONOSPACE);
        estado.setPadding(0, 0, dp(8), 0);
        barra.addView(estado);

        interruptor = new Switch(this);
        interruptor.setContentDescription("Bloquear anuncios");
        interruptor.setMinHeight(dp(48));
        interruptor.setChecked(activo);
        interruptor.setOnCheckedChangeListener(new CompoundButton.OnCheckedChangeListener() {
            @Override
            public void onCheckedChanged(CompoundButton boton, boolean marcado) {
                activo = marcado;
                Ajustes.activar(MainActivity.this, marcado);
                pintarEstado();
                // El script decide al cargar la pagina, asi que hay que recargarla.
                web.reload();
            }
        });
        barra.addView(interruptor);
        return barra;
    }

    /** Activa el servicio o, si ya lo esta, abre la app oficial. */
    private View crearBotonOficial() {
        oficial = new Button(this, null, android.R.attr.borderlessButtonStyle);
        oficial.setAllCaps(false);
        oficial.setTextColor(CIAN);
        oficial.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (!servicioActivado()) {
                    explicarPermiso();
                    return;
                }
                Intent i = getPackageManager()
                    .getLaunchIntentForPackage("com.google.android.youtube");
                if (i != null) startActivity(i);
            }
        });
        return oficial;
    }

    private boolean servicioActivado() {
        String lista = Settings.Secure.getString(getContentResolver(),
            Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES);
        if (lista == null) return false;
        ComponentName mio = new ComponentName(this, ServicioYouTube.class);
        for (String s : TextUtils.split(lista, ":")) {
            if (mio.equals(ComponentName.unflattenFromString(s))) return true;
        }
        return false;
    }

    private void explicarPermiso() {
        new AlertDialog.Builder(this)
            .setTitle("Usar en la app de YouTube")
            .setMessage("Neon Block necesita el permiso de accesibilidad para ver el bot\u00f3n "
                + "Saltar anuncio, pulsarlo y silenciar los anuncios.\n\n"
                + "Solo act\u00faa en la app de YouTube y no guarda ni env\u00eda nada.\n\n"
                + "En la pantalla siguiente busca Neon Block y act\u00edvalo.")
            .setNegativeButton("Ahora no", null)
            .setPositiveButton("Abrir ajustes", new DialogInterface.OnClickListener() {
                @Override
                public void onClick(DialogInterface d, int cual) {
                    startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS));
                }
            })
            .show();
    }

    private void pintarEstado() {
        estado.setText(activo ? "BLOQUEO ON" : "BLOQUEO OFF");
        estado.setTextColor(activo ? VERDE : MAGENTA);
    }

    private WebView crearWeb() {
        WebView w = new WebView(this);
        w.setBackgroundColor(FONDO);
        WebSettings s = w.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        CookieManager.getInstance().setAcceptThirdPartyCookies(w, true);
        w.addJavascriptInterface(new Puente(), "NeonBlock");
        w.setWebViewClient(new Cliente());
        w.setWebChromeClient(new Pantalla());
        scriptAlInicio = registrarScriptAlInicio(w);
        return w;
    }

    /**
     * Equivale a WebViewCompat.addDocumentStartJavaScript de androidx.webkit, sin
     * depender de la libreria. Si el WebView no lo admite, onPageStarted lo suple.
     */
    private boolean registrarScriptAlInicio(WebView w) {
        try {
            Method crear = Class
                .forName("org.chromium.support_lib_glue.SupportLibReflectionUtil", false,
                    WebView.getWebViewClassLoader())
                .getDeclaredMethod("createWebViewProviderFactory");
            WebViewProviderFactoryBoundaryInterface fabrica = adaptar(
                WebViewProviderFactoryBoundaryInterface.class,
                (InvocationHandler) crear.invoke(null));
            WebViewProviderBoundaryInterface proveedor = adaptar(
                WebViewProviderBoundaryInterface.class, fabrica.createWebView(w));
            proveedor.addDocumentStartJavaScript(script,
                new String[] {"https://youtube.com", "https://*.youtube.com"});
            return true;
        } catch (Exception | LinkageError e) {
            Log.w(TAG, "Sin inyeccion al inicio; se usa onPageStarted", e);
            return false;
        }
    }

    private static <T> T adaptar(Class<T> tipo, InvocationHandler manejador) {
        return tipo.cast(Proxy.newProxyInstance(
            MainActivity.class.getClassLoader(), new Class<?>[] {tipo}, manejador));
    }

    private String leerAsset(String nombre) {
        try (InputStream in = getAssets().open(nombre)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] bufer = new byte[8192];
            int n;
            while ((n = in.read(bufer)) > 0) out.write(bufer, 0, n);
            return out.toString("UTF-8");
        } catch (IOException e) {
            throw new IllegalStateException("Falta " + nombre + " en el APK", e);
        }
    }

    private static String enlaceDe(Intent intent) {
        if (intent == null || !Intent.ACTION_SEND.equals(intent.getAction())) return null;
        return Filtro.enlaceYouTube(intent.getStringExtra(Intent.EXTRA_TEXT));
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        String enlace = enlaceDe(intent);
        if (enlace != null) web.loadUrl(enlace);
    }

    @Override
    protected void onSaveInstanceState(Bundle salida) {
        super.onSaveInstanceState(salida);
        web.saveState(salida);
    }

    @Override
    protected void onPause() {
        web.onPause();
        super.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        web.onResume();
        // El boton de ajustes rapidos puede haberlo cambiado.
        interruptor.setChecked(Ajustes.activo(this));
        oficial.setText(servicioActivado()
            ? "Abrir la app de YouTube" : "Activar en la app de YouTube");
    }

    @Override
    protected void onDestroy() {
        raiz.removeAllViews();
        contenido.removeAllViews();
        web.destroy();
        super.onDestroy();
    }

    @Override
    public void onBackPressed() {
        if (vistaCompleta != null) {
            salirDeCompleta();
        } else if (web.canGoBack()) {
            web.goBack();
        } else {
            super.onBackPressed();
        }
    }

    private void salirDeCompleta() {
        if (vistaCompleta == null) return;
        raiz.removeView(vistaCompleta);
        vistaCompleta = null;
        contenido.setVisibility(View.VISIBLE);
        getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_VISIBLE);
        getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        cierreCompleta.onCustomViewHidden();
        cierreCompleta = null;
    }

    /** Lo unico que la pagina puede preguntar a la app. */
    private class Puente {
        @JavascriptInterface
        public boolean activo() {
            return activo;
        }
    }

    private class Cliente extends WebViewClient {
        @Override
        public void onPageStarted(WebView v, String url, Bitmap icono) {
            if (!scriptAlInicio && Filtro.esYouTube(Uri.parse(url).getHost())) {
                v.evaluateJavascript(script, null);
            }
        }

        @Override
        public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
            Uri u = r.getUrl();
            if (!activo || r.isForMainFrame() || !Filtro.esAnuncio(u.getHost(), u.getPath())) {
                return null;
            }
            return new WebResourceResponse("text/plain", "utf-8",
                new ByteArrayInputStream(new byte[0]));
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
            Uri u = r.getUrl();
            if (!r.isForMainFrame() || Filtro.seQuedaDentro(u.getScheme(), u.getHost())) {
                return false;
            }
            // Los esquemas intent: y vnd.youtube: abririan la app oficial, con anuncios.
            if ("https".equals(u.getScheme()) || "http".equals(u.getScheme())) {
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW, u));
                } catch (ActivityNotFoundException e) {
                    Log.w(TAG, "No hay navegador para abrir el enlace");
                }
            }
            return true;
        }
    }

    private class Pantalla extends WebChromeClient {
        @Override
        public void onShowCustomView(View vista, CustomViewCallback cierre) {
            if (vistaCompleta != null) {
                cierre.onCustomViewHidden();
                return;
            }
            vistaCompleta = vista;
            cierreCompleta = cierre;
            vista.setBackgroundColor(Color.BLACK);
            contenido.setVisibility(View.GONE);
            raiz.addView(vista, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
            getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        }

        @Override
        public void onHideCustomView() {
            salirDeCompleta();
        }
    }
}
