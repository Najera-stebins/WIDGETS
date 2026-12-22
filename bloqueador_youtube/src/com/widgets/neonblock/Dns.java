package com.widgets.neonblock;

import android.Manifest;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.provider.Settings;

/**
 * Bloqueo en todas las apps con el DNS privado de Android. No ocupa la VPN.
 * Cambiarlo desde la app exige un permiso que solo se concede con adb; sin el,
 * el usuario lo pone a mano en los ajustes.
 */
final class Dns {
    static final String SERVIDOR = "dns.adguard-dns.com";
    private static final String MODO = "private_dns_mode";
    private static final String NOMBRE = "private_dns_specifier";
    private static final String CON_NOMBRE = "hostname";
    private static final String USAR = "dns_usar";
    private static final String MODO_PREVIO = "dns_modo_previo";
    private static final String NOMBRE_PREVIO = "dns_nombre_previo";

    private Dns() {}

    static boolean controlable(Context c) {
        return c.checkSelfPermission(Manifest.permission.WRITE_SECURE_SETTINGS)
            == PackageManager.PERMISSION_GRANTED;
    }

    private static String leer(Context c, String clave) {
        try {
            return Settings.Global.getString(c.getContentResolver(), clave);
        } catch (SecurityException e) {
            return null;
        }
    }

    static boolean puesto(Context c) {
        return CON_NOMBRE.equals(leer(c, MODO)) && SERVIDOR.equals(leer(c, NOMBRE));
    }

    /** El usuario quiere (o no) que el interruptor general mueva tambien el DNS. */
    static void usar(Context c, boolean valor) {
        Ajustes.de(c).edit().putBoolean(USAR, valor).apply();
        aplicar(c, valor && Ajustes.activo(c));
    }

    static void alCambiarInterruptor(Context c, boolean activo) {
        if (Ajustes.de(c).getBoolean(USAR, false)) aplicar(c, activo);
    }

    private static void aplicar(Context c, boolean poner) {
        if (!controlable(c) || poner == puesto(c)) return;
        SharedPreferences p = Ajustes.de(c);
        if (poner) {
            p.edit().putString(MODO_PREVIO, leer(c, MODO))
                .putString(NOMBRE_PREVIO, leer(c, NOMBRE)).apply();
            // El nombre va primero: con el modo puesto y sin nombre no habria DNS.
            escribir(c, NOMBRE, SERVIDOR);
            escribir(c, MODO, CON_NOMBRE);
        } else {
            String modo = p.getString(MODO_PREVIO, null);
            escribir(c, MODO, modo == null ? "opportunistic" : modo);
            escribir(c, NOMBRE, p.getString(NOMBRE_PREVIO, null));
        }
    }

    private static void escribir(Context c, String clave, String valor) {
        Settings.Global.putString(c.getContentResolver(), clave, valor);
    }
}
