package com.widgets.neonblock;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ComponentName;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.text.TextUtils;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.webkit.CookieManager;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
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
import android.widget.Toast;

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
    private static final String YOUTUBE = "com.google.android.youtube";
    private static final String DIRECCION = "direccion";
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
    private Button otras;
    private Button cuenta;
    private TextView titulo;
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
        contenido.addView(crearBotones());
        web = crearWeb();
        contenido.addView(web, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        raiz.addView(contenido);
        setContentView(raiz);
        pintarEstado();

        String enlace = enlaceDe(getIntent());
        if (enlace != null) {
            web.loadUrl(enlace);
        } else {
            String previa = estadoGuardado == null ? null : estadoGuardado.getString(DIRECCION);
            web.loadUrl(previa == null ? Filtro.INICIO : previa);
        }
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private View crearBarra() {
        LinearLayout barra = new LinearLayout(this);
        barra.setGravity(Gravity.CENTER_VERTICAL);
        barra.setPadding(dp(14), dp(4), dp(10), dp(4));

        titulo = new TextView(this);
        titulo.setText("NEON//BLOCK");
        titulo.setTextColor(CIAN);
        titulo.setTextSize(15);
        titulo.setSingleLine(true);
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
                pintarBotones();
                // El script decide al cargar la pagina, asi que hay que recargarla.
                web.reload();
            }
        });
        barra.addView(interruptor);
        return barra;
    }

    private View crearBotones() {
        LinearLayout fila = new LinearLayout(this);
        oficial = crearBoton(fila, 2f);
        otras = crearBoton(fila, 2f);
        cuenta = crearBoton(fila, 1.5f);
        cuenta.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (haySesion()) confirmarSalida();
                else web.loadUrl(Filtro.ACCESO);
            }
        });
        Button info = crearBoton(fila, 1f);
        info.setText("Info");
        info.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                mostrarInfo();
            }
        });
        otras.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (Dns.controlable(MainActivity.this)) {
                    if (!activo) {
                        avisar("Enciende antes el interruptor");
                        return;
                    }
                    Dns.usar(MainActivity.this, !Dns.puesto(MainActivity.this));
                    pintarBotones();
                } else {
                    explicarDns();
                }
            }
        });
        // Activa el servicio o, si ya lo esta, abre la app oficial.
        oficial.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (!servicioActivado()) {
                    explicarPermiso();
                    return;
                }
                Intent i = getPackageManager()
                    .getLaunchIntentForPackage(YOUTUBE);
                if (i != null) startActivity(i);
                else avisar("No encuentro la app de YouTube");
            }
        });
        return fila;
    }

    private Button crearBoton(LinearLayout fila, float peso) {
        Button b = new Button(this, null, android.R.attr.borderlessButtonStyle);
        b.setAllCaps(false);
        b.setTextSize(12);
        b.setTextColor(CIAN);
        b.setPadding(dp(4), 0, dp(4), 0);
        fila.addView(b, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, peso));
        return b;
    }

    private static boolean haySesion() {
        return Filtro.haySesion(CookieManager.getInstance().getCookie(Filtro.INICIO));
    }

    private void confirmarSalida() {
        new AlertDialog.Builder(this)
            .setTitle("Cerrar sesi\u00f3n")
            .setMessage("Se borrar\u00e1 tu cuenta de Neon Block. En el resto del m\u00f3vil no cambia nada.")
            .setNegativeButton("Cancelar", null)
            .setPositiveButton("Cerrar sesi\u00f3n", new DialogInterface.OnClickListener() {
                @Override
                public void onClick(DialogInterface d, int cual) {
                    CookieManager.getInstance().removeAllCookies(new ValueCallback<Boolean>() {
                        @Override
                        public void onReceiveValue(Boolean borradas) {
                            CookieManager.getInstance().flush();
                            pintarBotones();
                            web.loadUrl(Filtro.INICIO);
                        }
                    });
                }
            })
            .show();
    }

    private void pintarBotones() {
        cuenta.setText(haySesion() ? "Cuenta: ON" : "Iniciar sesi\u00f3n");
        oficial.setText(servicioActivado() ? "Abrir app YouTube" : "Activar en app YouTube");
        otras.setText(Dns.puesto(this) ? "Otras apps: ON" : "Otras apps: OFF");
    }

    private void avisar(String texto) {
        Toast.makeText(this, texto, Toast.LENGTH_LONG).show();
    }

    private void copiar(String texto) {
        getSystemService(ClipboardManager.class)
            .setPrimaryClip(ClipData.newPlainText("Neon Block", texto));
    }

    private void explicarDns() {
        final boolean puesto = Dns.puesto(this);
        new AlertDialog.Builder(this)
            .setTitle("Bloquear en otras apps")
            .setMessage(puesto
                ? "Para quitarlo, busca DNS privado en los ajustes y elige Autom\u00e1tico."
                : "Usa el DNS privado de Android con el servidor p\u00fablico de AdGuard, que ver\u00e1 "
                    + "los nombres de las webs que consultas. No corta Tailscale.\n\n"
                    + "1. Al continuar se copia " + Dns.SERVIDOR + "\n"
                    + "2. Busca DNS privado en los ajustes\n"
                    + "3. Elige Nombre de host, p\u00e9galo y guarda")
            .setNegativeButton("Ahora no", null)
            .setPositiveButton("Continuar", new DialogInterface.OnClickListener() {
                @Override
                public void onClick(DialogInterface d, int cual) {
                    if (!puesto) copiar(Dns.SERVIDOR);
                    startActivity(new Intent(Settings.ACTION_WIRELESS_SETTINGS));
                }
            })
            .show();
    }

    private static String version(PackageInfo p) {
        return p == null ? "no instalado" : p.versionName;
    }

    private PackageInfo paquete(String nombre) {
        try {
            return getPackageManager().getPackageInfo(nombre, 0);
        } catch (PackageManager.NameNotFoundException e) {
            return null;
        }
    }

    /** Datos para saber que falla sin tener el movil delante. */
    private void mostrarInfo() {
        SharedPreferences p = Ajustes.de(this);
        final String texto = "Neon Block " + version(paquete(getPackageName()))
            + "\nAndroid " + Build.VERSION.RELEASE + " / " + Build.MODEL
            + "\nYouTube " + version(paquete(YOUTUBE))
            + "\nWebView " + version(WebView.getCurrentWebViewPackage())
            + "\nBloqueo: " + (activo ? "ON" : "OFF")
            + "\nServicio en app YouTube: " + (servicioActivado() ? "ON" : "OFF")
            + "\nDNS en otras apps: " + (Dns.puesto(this) ? "ON" : "OFF")
            + "\nSesi\u00f3n iniciada: " + (haySesion() ? "si" : "no")
            + "\nScript al inicio: " + (scriptAlInicio ? "si" : "no")
            + "\nAnuncios silenciados: " + p.getInt(Ajustes.SILENCIADOS, 0)
            + "\nAnuncios saltados: " + p.getInt(Ajustes.SALTADOS, 0)
            + "\n\u00daltima detecci\u00f3n: " + p.getString(Ajustes.ULTIMA_PISTA, "ninguna");
        new AlertDialog.Builder(this)
            .setTitle("Informaci\u00f3n")
            .setMessage(texto)
            .setNegativeButton("Cerrar", null)
            .setPositiveButton("Copiar", new DialogInterface.OnClickListener() {
                @Override
                public void onClick(DialogInterface d, int cual) {
                    copiar(texto);
                }
            })
            .show();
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
        s.setUserAgentString(Filtro.agente(s.getUserAgentString()));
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
        // Solo la direccion: el historial completo puede superar el limite y cerrar la app.
        salida.putString(DIRECCION, web.getUrl());
    }

    @Override
    protected void onPause() {
        web.onPause();
        // Guarda ya la sesion, por si Android cierra la app en segundo plano.
        CookieManager.getInstance().flush();
        super.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        web.onResume();
        // El boton de ajustes rapidos puede haberlo cambiado.
        interruptor.setChecked(Ajustes.activo(this));
        pintarBotones();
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
        setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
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
        public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail detalle) {
            // Android cerro el proceso de la pagina, casi siempre por falta de memoria.
            // Sin esto se cerraria la app entera.
            recreate();
            return true;
        }

        @Override
        public void onPageStarted(WebView v, String url, Bitmap icono) {
            String host = Uri.parse(url).getHost();
            boolean enYouTube = Filtro.esYouTube(host);
            // Fuera de YouTube se ve la direccion: asi se sabe donde se escribe la contrasena.
            titulo.setText(enYouTube || host == null ? "NEON//BLOCK" : host);
            if (!scriptAlInicio && enYouTube) v.evaluateJavascript(script, null);
        }

        @Override
        public void onPageFinished(WebView v, String url) {
            pintarBotones();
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
            setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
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
