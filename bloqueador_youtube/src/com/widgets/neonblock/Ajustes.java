package com.widgets.neonblock;

import android.content.Context;
import android.content.SharedPreferences;

/** El interruptor: lo comparten la pantalla, el servicio y el boton de ajustes rapidos. */
final class Ajustes {
    static final String ACTIVO = "activo";
    static final String SILENCIADO = "silenciado";

    static final String SALTADOS = "saltados";
    static final String SILENCIADOS = "silenciados";
    static final String ULTIMA_PISTA = "ultima_pista";

    private Ajustes() {}

    static void contar(Context c, String clave) {
        SharedPreferences p = de(c);
        p.edit().putInt(clave, p.getInt(clave, 0) + 1).apply();
    }

    static SharedPreferences de(Context c) {
        return c.getSharedPreferences("MainActivity", Context.MODE_PRIVATE);
    }

    static boolean activo(Context c) {
        return de(c).getBoolean(ACTIVO, true);
    }

    static void activar(Context c, boolean valor) {
        de(c).edit().putBoolean(ACTIVO, valor).apply();
        Dns.alCambiarInterruptor(c, valor);
    }
}
