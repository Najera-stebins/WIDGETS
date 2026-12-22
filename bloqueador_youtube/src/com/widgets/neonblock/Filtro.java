package com.widgets.neonblock;

import java.net.URI;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Decisiones sobre direcciones. Sin dependencias de Android, para poder probarlo en un PC. */
final class Filtro {
    static final String INICIO = "https://m.youtube.com/";

    /** Pagina oficial de acceso de Google; al terminar vuelve a YouTube. */
    static final String ACCESO = "https://accounts.google.com/ServiceLogin?service=youtube"
        + "&continue=https%3A%2F%2Fm.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue"
        + "%26app%3Dm%26next%3D%252F";
    /** El acceso pasa tambien por el dominio de cada pais, como accounts.google.es. */
    private static final Pattern GOOGLE = Pattern.compile(
        "(accounts|consent)\\.google\\.(com|[a-z]{2}|com?\\.[a-z]{2})"
        + "|(myaccount|gds)\\.google\\.com");

    private static final String[] DOMINIOS_ANUNCIOS = {
        "doubleclick.net", "googlesyndication.com", "googleadservices.com",
        "adservice.google.com", "googletagservices.com",
    };
    private static final String[] RUTAS_ANUNCIOS = {
        "/pagead/", "/api/stats/ads", "/get_midroll_",
    };
    private static final Pattern ENLACE = Pattern.compile("https://\\S+");

    private static final Pattern SALTAR = Pattern.compile(
        "(saltar|omitir|skip)( el| los| la)? (anuncios?|ads?|encuesta|survey)",
        Pattern.CASE_INSENSITIVE);
    /** "Patrocinado 1 de 2 · 0:15". Sin cuenta atras es un anuncio de la lista, no del video. */
    private static final Pattern EN_MARCHA = Pattern.compile(
        "(patrocinado|anuncio|publicidad|sponsored|ad)( \\d+ (de|of) \\d+)?\\W{0,5}\\d{1,2}:\\d{2}",
        Pattern.CASE_INSENSITIVE);

    private Filtro() {}

    /** Texto completo del boton; no vale que un titulo contenga esas palabras. */
    static boolean esTextoSaltar(CharSequence texto) {
        return texto != null && SALTAR.matcher(texto.toString().trim()).matches();
    }

    /** cookies: las de youtube.com, "a=1; b=2". LOGIN_INFO solo existe con sesion iniciada. */
    static boolean haySesion(String cookies) {
        if (cookies == null) return false;
        for (String c : cookies.split(";")) if (c.trim().startsWith("LOGIN_INFO=")) return true;
        return false;
    }

    /** Google no deja iniciar sesion si el navegador se anuncia como integrado ("; wv"). */
    static String agente(String original) {
        return original.replace("; wv)", ")").replaceFirst(" Version/\\d+\\.\\d+", "");
    }

    static boolean esAnuncioEnMarcha(CharSequence texto) {
        return texto != null && EN_MARCHA.matcher(texto.toString().trim()).matches();
    }

    static boolean esDominio(String host, String dominio) {
        return host.equals(dominio) || host.endsWith("." + dominio);
    }

    static boolean esYouTube(String host) {
        return host != null && (esDominio(host, "youtube.com") || esDominio(host, "youtu.be"));
    }

    static boolean esAnuncio(String host, String ruta) {
        if (host == null) return false;
        host = host.toLowerCase(Locale.ROOT);
        for (String d : DOMINIOS_ANUNCIOS) if (esDominio(host, d)) return true;
        if (esYouTube(host) && ruta != null) {
            for (String r : RUTAS_ANUNCIOS) if (ruta.startsWith(r)) return true;
        }
        return false;
    }

    /** Paginas que se quedan dentro de la app; el resto se abre en el navegador. */
    static boolean seQuedaDentro(String esquema, String host) {
        if (!"https".equals(esquema) || host == null) return false;
        return esYouTube(host) || GOOGLE.matcher(host).matches();
    }

    /** Primer enlace de YouTube en un texto compartido, o null si no hay ninguno. */
    static String enlaceYouTube(String texto) {
        if (texto == null) return null;
        Matcher m = ENLACE.matcher(texto);
        while (m.find()) {
            try {
                if (esYouTube(new URI(m.group()).getHost())) return m.group();
            } catch (java.net.URISyntaxException e) {
                // No es una direccion valida: se prueba con la siguiente.
            }
        }
        return null;
    }
}
