package org.chromium.support_lib_boundary;

import java.lang.reflect.InvocationHandler;

/** Ver WebViewProviderFactoryBoundaryInterface. */
public interface WebViewProviderBoundaryInterface {
    InvocationHandler addDocumentStartJavaScript(String script, String[] allowedOriginRules);
}
