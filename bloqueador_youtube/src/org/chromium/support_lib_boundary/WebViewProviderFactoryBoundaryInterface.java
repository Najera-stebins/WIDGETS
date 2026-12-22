package org.chromium.support_lib_boundary;

import android.webkit.WebView;
import java.lang.reflect.InvocationHandler;

/**
 * El WebView de Android busca estas interfaces por su nombre completo, asi que
 * ni el paquete ni el nombre se pueden cambiar. Solo se declara lo que se usa.
 */
public interface WebViewProviderFactoryBoundaryInterface {
    InvocationHandler createWebView(WebView webView);
}
