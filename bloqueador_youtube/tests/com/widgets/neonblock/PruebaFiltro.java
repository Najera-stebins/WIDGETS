package com.widgets.neonblock;

/** Pruebas de Filtro sin librerias: falla con AssertionError. */
public class PruebaFiltro {
    private static int hechas;

    private static void igual(Object esperado, Object real) {
        hechas++;
        if (esperado == null ? real != null : !esperado.equals(real)) {
            throw new AssertionError("Esperado " + esperado + ", obtenido " + real);
        }
    }

    public static void main(String[] args) {
        igual(true, Filtro.esAnuncio("ad.doubleclick.net", "/x"));
        igual(true, Filtro.esAnuncio("www.youtube.com", "/pagead/adview"));
        igual(true, Filtro.esAnuncio("m.youtube.com", "/api/stats/ads"));
        // Lo que nunca se debe bloquear: el video y sus datos.
        igual(false, Filtro.esAnuncio("rr1---sn-abc.googlevideo.com", "/videoplayback"));
        igual(false, Filtro.esAnuncio("m.youtube.com", "/youtubei/v1/player"));
        igual(false, Filtro.esAnuncio("m.youtube.com", "/api/stats/watchtime"));
        igual(false, Filtro.esAnuncio("nodoubleclick.net", "/"));
        igual(false, Filtro.esAnuncio(null, null));

        igual(true, Filtro.seQuedaDentro("https", "m.youtube.com"));
        igual(true, Filtro.seQuedaDentro("https", "accounts.google.com"));
        igual(false, Filtro.seQuedaDentro("https", "accounts.google.com.malo.example"));
        igual(false, Filtro.seQuedaDentro("https", "youtube.com.malo.example"));
        igual(false, Filtro.seQuedaDentro("http", "m.youtube.com"));
        igual(false, Filtro.seQuedaDentro("intent", "m.youtube.com"));

        igual("https://youtu.be/abc?si=1", Filtro.enlaceYouTube("Mira esto https://youtu.be/abc?si=1 ya"));
        igual("https://youtu.be/b", Filtro.enlaceYouTube("https://otra.example/a https://youtu.be/b"));
        igual(null, Filtro.enlaceYouTube("https://otra.example/youtube.com"));
        igual(null, Filtro.enlaceYouTube("https://youtube.com@malo.example/"));
        igual(null, Filtro.enlaceYouTube(null));

        igual(true, Filtro.esTextoSaltar("Saltar anuncio"));
        igual(true, Filtro.esTextoSaltar(" Omitir anuncios "));
        igual(true, Filtro.esTextoSaltar("Skip ads"));
        igual(false, Filtro.esTextoSaltar("Como saltar anuncios en YouTube"));
        igual(false, Filtro.esTextoSaltar("Saltar"));
        igual(false, Filtro.esTextoSaltar(null));
        igual(true, Filtro.esTextoSaltar("Omitir encuesta"));

        igual(true, Filtro.esAnuncioEnMarcha("Patrocinado · 0:15"));
        igual(true, Filtro.esAnuncioEnMarcha("Patrocinado 1 de 2 · 0:15"));
        igual(true, Filtro.esAnuncioEnMarcha("Anuncio 1 de 2 • 1:05"));
        igual(true, Filtro.esAnuncioEnMarcha("Sponsored 1 of 2 · 0:05"));
        igual(false, Filtro.esAnuncioEnMarcha("Patrocinado"));
        igual(false, Filtro.esAnuncioEnMarcha("Anuncio de Navidad 3:20"));
        igual(false, Filtro.esAnuncioEnMarcha("0:15"));
        igual(false, Filtro.esAnuncioEnMarcha(null));

        igual(true, Filtro.seQuedaDentro("https", java.net.URI.create(Filtro.ACCESO).getHost()));
        igual(true, Filtro.seQuedaDentro("https", "accounts.google.es"));
        igual(true, Filtro.seQuedaDentro("https", "accounts.google.co.uk"));
        igual(true, Filtro.seQuedaDentro("https", "accounts.youtube.com"));
        igual(false, Filtro.seQuedaDentro("https", "accounts.google.malo.com"));
        igual(false, Filtro.seQuedaDentro("https", "accounts-google.com"));
        igual(true, Filtro.haySesion("PREF=a; LOGIN_INFO=x"));
        igual(false, Filtro.haySesion("PREF=LOGIN_INFO=; VISITOR=1"));
        igual(false, Filtro.haySesion(null));
        igual("Mozilla/5.0 (Linux; Android 15; X Build/A) AppleWebKit/537.36 (KHTML, like Gecko) "
            + "Chrome/143.0.0.0 Mobile Safari/537.36",
            Filtro.agente("Mozilla/5.0 (Linux; Android 15; X Build/A; wv) AppleWebKit/537.36 "
            + "(KHTML, like Gecko) Version/4.0 Chrome/143.0.0.0 Mobile Safari/537.36"));
        System.out.println("Filtro: " + hechas + " comprobaciones OK");
    }
}
