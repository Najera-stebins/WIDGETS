package com.zaza.schedule;

import android.Manifest;
import android.app.Activity;
import android.appwidget.AppWidgetManager;
import android.content.ActivityNotFoundException;
import android.content.ComponentName;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.print.PrintManager;
import android.provider.Settings;
import android.util.AtomicFile;
import android.util.Base64;
import android.view.View;
import android.webkit.JavascriptInterface;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.TextView;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.time.Instant;
import java.time.LocalDate;
import java.time.ZoneId;
import org.json.JSONException;
import org.json.JSONObject;

public class MainActivity extends Activity {
    // Origen ficticio: los archivos se sirven desde assets, sin red.
    private static final String HOST = "schedule-zaza.invalid";
    private static final int PICK = 1;
    private static final int SAVE = 2;

    private static int crashes; // cierres seguidos del proceso web, se conserva entre recreate()
    private WebView web;
    private ValueCallback<Uri[]> picker;
    private byte[] pending;
    private boolean loaded;
    private AtomicFile data;
    private AtomicFile previous;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        data = new AtomicFile(new File(getFilesDir(), "datos.json"));
        previous = new AtomicFile(new File(getFilesDir(), "datos-anterior.json"));
        Reminders.createChannel(this);
        web = new WebView(this);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(true); // necesario para leer el archivo que elige el usuario
        web.setWebViewClient(new Client());
        web.setWebChromeClient(new Chrome());
        web.addJavascriptInterface(new Bridge(), "Zaza");
        setContentView(web);
        web.loadUrl("https://" + HOST + "/index.html");
    }

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        setIntent(i);
        if (loaded) openTask();
    }

    /** Si la app se abrio desde una notificacion, muestra esa tarea. */
    private void openTask() {
        String task = getIntent().getStringExtra("task");
        String day = getIntent().getStringExtra("day");
        // Al volver desde Recientes Android repite el Intent antiguo: no hay que saltar otra vez a esa tarea.
        if ((getIntent().getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return;
        if (task == null || task.isEmpty()) return;
        getIntent().removeExtra("task");
        web.evaluateJavascript("openTask(" + JSONObject.quote(task) + "," + JSONObject.quote(day) + ")", null);
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if (loaded) web.evaluateJavascript("onNotifications(" + Reminders.enabled(this) + ")", null);
    }

    @Override
    protected void onDestroy() {
        web.destroy();
        super.onDestroy();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        web.evaluateJavascript("window.onBack ? onBack() : false", v -> {
            if (!"true".equals(v)) moveTaskToBack(true);
        });
    }

    @Override
    protected void onActivityResult(int code, int result, Intent reply) {
        super.onActivityResult(code, result, reply);
        if (code == PICK && picker != null) {
            picker.onReceiveValue(WebChromeClient.FileChooserParams.parseResult(result, reply));
            picker = null;
        } else if (code == SAVE) {
            byte[] bytes = pending;
            pending = null;
            boolean ok = false;
            if (result == RESULT_OK && reply != null && reply.getData() != null && bytes != null) {
                try (OutputStream o = getContentResolver().openOutputStream(reply.getData(), "wt")) {
                    o.write(bytes);
                    ok = true;
                } catch (IOException | RuntimeException e) {
                    ok = false;
                }
            }
            web.evaluateJavascript("onSaved(" + ok + ")", null);
        }
    }

    private final class Client extends WebViewClient {
        @Override
        public void onPageFinished(WebView v, String url) {
            if (loaded) return;
            loaded = true;
            crashes = 0;
            openTask();
        }

        @Override
        public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail d) {
            // Android puede cerrar el proceso web por falta de memoria: se reabre en vez de fallar.
            loaded = false;
            if (++crashes < 3) {
                recreate();
            } else {
                // Si falla siempre, reiniciar sin fin no ayuda: se explica como arreglarlo.
                crashes = 0;
                TextView t = new TextView(MainActivity.this);
                t.setText(R.string.webview_broken);
                t.setTextSize(18);
                t.setPadding(60, 160, 60, 60);
                setContentView(t);
            }
            return true;
        }

        @Override
        public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
            Uri u = r.getUrl();
            if (!"https".equals(u.getScheme()) || !HOST.equals(u.getHost())) return null;
            String name = u.getLastPathSegment();
            String type = name == null ? null : name.endsWith(".html") ? "text/html" : name.endsWith(".css") ? "text/css" : name.endsWith(".js") ? "text/javascript" : null;
            if (type != null) {
                try {
                    InputStream in = getAssets().open("www/" + name);
                    return new WebResourceResponse(type, "utf-8", in);
                } catch (IOException e) {
                    // se responde 404 mas abajo
                }
            }
            return new WebResourceResponse("text/plain", "utf-8", 404, "Not Found", null, null);
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
            return !HOST.equals(r.getUrl().getHost());
        }
    }

    private final class Chrome extends WebChromeClient {
        @Override
        public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> cb, FileChooserParams p) {
            if (picker != null) picker.onReceiveValue(null);
            picker = cb;
            // Se acepta cualquier tipo: muchos gestores no reconocen .ics ni .json. La app valida el contenido.
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
            try {
                startActivityForResult(i, PICK);
                return true;
            } catch (ActivityNotFoundException e) {
                picker = null;
                return false;
            }
        }
    }

    private final class Bridge {
        @JavascriptInterface
        public void setReminders(String json) {
            try {
                Reminders.replace(getApplicationContext(), json);
            } catch (JSONException e) {
                throw new IllegalArgumentException(e);
            }
        }

        @JavascriptInterface
        public void requestNotifications() {
            if (Build.VERSION.SDK_INT >= 33) {
                runOnUiThread(() -> requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 3));
            } else if (!Reminders.enabled(MainActivity.this)) {
                runOnUiThread(() -> web.evaluateJavascript("onNotifications(false)", null));
            }
        }

        @JavascriptInterface
        public String load() {
            return read(data);
        }

        /** Copia automatica: como quedaron los datos el ultimo dia de uso anterior. */
        @JavascriptInterface
        public String loadPrevious() {
            return read(previous);
        }

        private String read(AtomicFile f) {
            try {
                return new String(f.readFully(), StandardCharsets.UTF_8);
            } catch (IOException e) {
                return ""; // todavia no existe
            }
        }

        private void keepPrevious() {
            File f = data.getBaseFile();
            LocalDate last = Instant.ofEpochMilli(f.lastModified()).atZone(ZoneId.systemDefault()).toLocalDate();
            if (!f.exists() || last.equals(LocalDate.now())) return;
            String old = read(data);
            try {
                new JSONObject(old); // unos datos danados no deben sustituir a una copia buena
                write(previous, old);
            } catch (JSONException e) {
                // se conserva la copia que hubiera
            }
        }

        // AtomicFile conserva la version anterior si el movil se apaga a mitad de la escritura.
        @JavascriptInterface
        public boolean store(String json) {
            keepPrevious();
            return write(data, json);
        }

        private boolean write(AtomicFile data, String json) {
            FileOutputStream o = null;
            try {
                o = data.startWrite();
                o.write(json.getBytes(StandardCharsets.UTF_8));
                data.finishWrite(o);
                return true;
            } catch (IOException e) {
                if (o != null) data.failWrite(o);
                return false;
            }
        }

        @JavascriptInterface
        public void setWidget(String json) {
            TodayWidget.save(getApplicationContext(), json);
        }

        /** Devuelve false si la pantalla de inicio no permite anadir widgets desde una app. */
        @JavascriptInterface
        public boolean addWidget() {
            AppWidgetManager m = getSystemService(AppWidgetManager.class);
            return m != null && m.isRequestPinAppWidgetSupported()
                    && m.requestPinAppWidget(new ComponentName(MainActivity.this, TodayWidget.class), null, null);
        }

        @JavascriptInterface
        public boolean notificationsEnabled() {
            return Reminders.enabled(getApplicationContext());
        }

        @JavascriptInterface
        public void testNotification() {
            Reminders.test(getApplicationContext());
        }

        @JavascriptInterface
        public void openSettings(String which) {
            Intent i = "notifications".equals(which)
                    ? new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName())
                    : new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", getPackageName(), null));
            runOnUiThread(() -> startActivity(i));
        }

        @JavascriptInterface
        public void print() {
            runOnUiThread(() -> getSystemService(PrintManager.class)
                    .print("Schedule Zaza", web.createPrintDocumentAdapter("schedule-zaza"), null));
        }

        @JavascriptInterface
        public void saveFile(String name, String mime, String base64) {
            byte[] bytes = Base64.decode(base64, Base64.DEFAULT);
            runOnUiThread(() -> {
                pending = bytes;
                Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                        .setType(mime).putExtra(Intent.EXTRA_TITLE, name);
                try {
                    startActivityForResult(i, SAVE);
                } catch (ActivityNotFoundException e) {
                    pending = null;
                    web.evaluateJavascript("onSaved(false)", null);
                }
            });
        }

        @JavascriptInterface
        public void share(String text) {
            Intent i = new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text);
            runOnUiThread(() -> startActivity(Intent.createChooser(i, null)));
        }

        @JavascriptInterface
        @SuppressWarnings("deprecation")
        public void setBars(String color, boolean dark) {
            int c = Color.parseColor(color);
            runOnUiThread(() -> {
                getWindow().setStatusBarColor(c);
                getWindow().setNavigationBarColor(c);
                web.setBackgroundColor(c);
                getWindow().getDecorView().setSystemUiVisibility(dark ? 0
                        : View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
            });
        }
    }
}
