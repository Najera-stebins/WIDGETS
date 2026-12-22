package com.widgets.neonblock;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ComponentName;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.res.ColorStateList;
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
import android.view.Menu;
import android.view.MenuItem;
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
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.CompoundButton;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.PopupMenu;
import android.widget.ProgressBar;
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
    private static final int M_CUENTA = 1;
    private static final int M_OFICIAL = 2;
    private static final int M_OTRAS = 3;
    private static final int M_INFO = 4;
    private static final int FONDO = Color.rgb(0x0a, 0x0a, 0x0a);
    private static final int CLARO = Color.rgb(0xe6, 0xe6, 0xe6);
    private static final int GRIS = Color.rgb(0x9a, 0x9a, 0x9a);
    private static final int OSCURO = Color.rgb(0x4a, 0x4a, 0x4a);

    private FrameLayout raiz;
    private LinearLayout contenido;
    private WebView web;
    private TextView estado;
    private Switch interruptor;
    private TextView titulo;
    private String script;
    /** true si el WebView ejecuta el script antes que la pagina. */
    private boolean scriptAlInicio;
    private View vistaCompleta;
    private WebChromeClient.CustomViewCallback cierreCompleta;
    private ProgressBar progreso;
    /** Los ajustes solo guardan una referencia debil: sin este campo se perderia. */
    private final SharedPreferences.OnSharedPreferenceChangeListener alCambiarAjustes =
        new SharedPreferences.OnSharedPreferenceChangeListener() {
            @Override
            public void onSharedPreferenceChanged(SharedPreferences p, String clave) {
                // El panel de ajustes rapidos se abre encima sin pausar esta pantalla.
                if (Ajustes.ACTIVO.equals(clave)) {
                    interruptor.setChecked(Ajustes.activo(MainActivity.this));
                }
            }
        };
    /** Se lee desde hilos del WebView. */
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
        progreso = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progreso.setProgressTintList(ColorStateList.valueOf(GRIS));
        progreso.setVisibility(View.INVISIBLE);
        contenido.addView(progreso, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, dp(2)));
        web = crearWeb();
        contenido.addView(web, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        raiz.addView(contenido);
        setContentView(raiz);
        pintarEstado();

        // Al recrearse, el intent sigue siendo el primero: solo cuenta en el arranque.
        String destino = estadoGuardado == null
            ? enlaceDe(getIntent()) : estadoGuardado.getString(DIRECCION);
        web.loadUrl(destino == null ? Filtro.INICIO : destino);
        Ajustes.de(this).registerOnSharedPreferenceChangeListener(alCambiarAjustes);
    }

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private View crearBarra() {
        LinearLayout barra = new LinearLayout(this);
        barra.setGravity(Gravity.CENTER_VERTICAL);
        barra.setPadding(dp(16), 0, dp(4), 0);

        titulo = new TextView(this);
        titulo.setText("Neon Block");
        titulo.setTextColor(CLARO);
        titulo.setTextSize(15);
        titulo.setSingleLine(true);
        // Si no cabe, se corta por delante: lo que identifica a una web es el final.
        titulo.setEllipsize(TextUtils.TruncateAt.START);
        titulo.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        titulo.setGravity(Gravity.CENTER_VERTICAL);
        titulo.setMinHeight(dp(48));
        // Recarga la pagina; fuera de YouTube, vuelve a YouTube.
        titulo.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (enYouTube()) web.reload();
                else web.loadUrl(Filtro.INICIO);
            }
        });
        barra.addView(titulo, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        estado = new TextView(this);
        estado.setTextSize(12);
        estado.setPadding(0, 0, dp(8), 0);
        barra.addView(estado);

        interruptor = new Switch(this);
        interruptor.setContentDescription("Bloquear anuncios");
        interruptor.setMinHeight(dp(48));
        int[][] estados = {{android.R.attr.state_checked}, {}};
        interruptor.setThumbTintList(new ColorStateList(estados, new int[] {CLARO, GRIS}));
        interruptor.setTrackTintList(new ColorStateList(estados, new int[] {GRIS, OSCURO}));
        interruptor.setChecked(activo);
        interruptor.setOnCheckedChangeListener(new CompoundButton.OnCheckedChangeListener() {
            @Override
            public void onCheckedChanged(CompoundButton boton, boolean marcado) {
                activo = marcado;
                Ajustes.activar(MainActivity.this, marcado);
                pintarEstado();
                // El script decide al cargar la pagina, asi que hay que recargarla.
                // En la pagina de acceso no: se perderia lo escrito.
                if (enYouTube()) web.reload();
            }
        });
        barra.addView(interruptor);

        Button menu = new Button(this, null, android.R.attr.borderlessButtonStyle);
        menu.setText("\u22ee");
        menu.setTextSize(20);
        menu.setTextColor(GRIS);
        menu.setContentDescription("Men\u00fa");
        menu.setPadding(0, 0, 0, 0);
        menu.setMinWidth(0);
        menu.setMinimumWidth(0);
        menu.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                abrirMenu(v);
            }
        });
        barra.addView(menu, new LinearLayout.LayoutParams(dp(48), dp(48)));
        return barra;
    }

    private boolean enYouTube() {
        String url = web.getUrl();
        return url != null && Filtro.esYouTube(Uri.parse(url).getHost());
    }

    private void abrirMenu(View ancla) {
        PopupMenu menu = new PopupMenu(this, ancla, Gravity.END);
        Menu m = menu.getMenu();
        m.add(0, M_CUENTA, 0, haySesion() ? "Cerrar sesi\u00f3n" : "Iniciar sesi\u00f3n");
        m.add(0, M_OFICIAL, 1, servicioActivado()
            ? "Abrir la app de YouTube" : "Activar en la app de YouTube");
        m.add(0, M_OTRAS, 2, "Bloquear en otras apps")
            .setCheckable(true).setChecked(Dns.puesto(this));
        m.add(0, M_INFO, 3, "Informaci\u00f3n");
        menu.setOnMenuItemClickListener(new PopupMenu.OnMenuItemClickListener() {
            @Override
            public boolean onMenuItemClick(MenuItem opcion) {
                elegir(opcion.getItemId());
                return true;
            }
        });
        menu.show();
    }

    private void elegir(int opcion) {
        switch (opcion) {
            case M_CUENTA:
                if (haySesion()) confirmarSalida();
                else web.loadUrl(Filtro.ACCESO);
                break;
            case M_OFICIAL:
                abrirOficial();
                break;
            case M_OTRAS:
                cambiarDns();
                break;
            default:
                mostrarInfo();
        }
    }

    private void abrirOficial() {
        if (!servicioActivado()) {
            explicarPermiso();
            return;
        }
        Intent i = getPackageManager().getLaunchIntentForPackage(YOUTUBE);
        if (i != null) startActivity(i);
        else avisar("No encuentro la app de YouTube");
    }

    private void cambiarDns() {
        if (!Dns.controlable(this)) {
            explicarDns();
        } else if (!activo) {
            avisar("Enciende antes el interruptor");
        } else {
            Dns.usar(this, !Dns.puesto(this));
            avisar(Dns.puesto(this) ? "Bloqueo activado en otras apps"
                : "Bloqueo desactivado en otras apps");
        }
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
                            WebStorage.getInstance().deleteAllData();
                            if (isDestroyed()) return;
                            web.loadUrl(Filtro.INICIO);
                        }
                    });
                }
            })
            .show();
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
        estado.setText(activo ? "Bloqueo activado" : "Bloqueo desactivado");
        estado.setTextColor(activo ? CLARO : GRIS);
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
        if (enlace == null) return;
        salirDeCompleta();
        web.loadUrl(enlace);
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
    }

    @Override
    protected void onDestroy() {
        Ajustes.de(this).unregisterOnSharedPreferenceChangeListener(alCambiarAjustes);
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
            boolean mostrar = !enYouTube && host != null;
            titulo.setText(mostrar ? host : "Neon Block");
            estado.setVisibility(mostrar ? View.GONE : View.VISIBLE);
            if (!scriptAlInicio && enYouTube) v.evaluateJavascript(script, null);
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
        public void onProgressChanged(WebView v, int porcentaje) {
            progreso.setProgress(porcentaje);
            progreso.setVisibility(porcentaje < 100 ? View.VISIBLE : View.INVISIBLE);
        }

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
