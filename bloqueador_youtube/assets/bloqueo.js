// Se ejecuta dentro de YouTube antes que su propio codigo.
(function () {
  'use strict';
  if (window.__neonBlock || typeof NeonBlock === 'undefined' || !NeonBlock.activo()) return;
  Object.defineProperty(window, '__neonBlock', { value: true });

  // 1. Quitar los anuncios de los datos, antes de que YouTube los lea.
  var CLAVES = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
  var PIEZAS = ['adSlotRenderer', 'promotedVideoRenderer', 'compactPromotedVideoRenderer',
    'promotedSparklesWebRenderer', 'promotedSparklesTextSearchRenderer',
    'carouselAdRenderer', 'bannerPromoRenderer', 'statementBannerRenderer'];

  // Elemento de una lista que es un anuncio, suelto o dentro de su recuadro.
  function esAnuncio(x) {
    if (!x || typeof x !== 'object') return false;
    if (PIEZAS.some(function (k) { return k in x; })) return true;
    var rico = x.richItemRenderer || x.richSectionRenderer;
    if (rico) return esAnuncio(rico.content);
    var corto = x.command && x.command.reelWatchEndpoint;
    return !!(corto && corto.adClientParams && corto.adClientParams.isAd);
  }

  function recorrer(d) {
    if (Array.isArray(d)) {
      for (var i = d.length - 1; i >= 0; i--) {
        if (esAnuncio(d[i])) d.splice(i, 1);
        else if (d[i] && typeof d[i] === 'object') recorrer(d[i]);
      }
      return;
    }
    for (var k in d) {
      if (CLAVES.indexOf(k) >= 0) delete d[k];
      else if (d[k] && typeof d[k] === 'object') recorrer(d[k]);
    }
  }

  function limpiar(datos) {
    // Solo las respuestas de YouTube: recorrer todo lo demas seria gastar bateria.
    if (datos && typeof datos === 'object') {
      try {
        if (Array.isArray(datos) || datos.responseContext || datos.playerResponse ||
            datos.videoDetails || CLAVES.some(function (k) { return k in datos; })) recorrer(datos);
      } catch (e) { /* datos de solo lectura: se dejan como estan */ }
    }
    return datos;
  }

  // Con Proxy la funcion sigue pareciendo la original del navegador.
  JSON.parse = new Proxy(JSON.parse, {
    apply: function (f, t, a) { return limpiar(Reflect.apply(f, t, a)); }
  });
  Response.prototype.json = new Proxy(Response.prototype.json, {
    apply: function (f, t, a) { return Reflect.apply(f, t, a).then(limpiar); }
  });

  var respuesta = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, 'response');
  Object.defineProperty(XMLHttpRequest.prototype, 'response', {
    configurable: true,
    enumerable: respuesta.enumerable,
    get: new Proxy(respuesta.get, {
      apply: function (f, t, a) {
        var r = Reflect.apply(f, t, a);
        return t.responseType === 'json' ? limpiar(r) : r;
      }
    })
  });

  // Lo primero de una pagina llega escrito en el HTML, no por la red.
  ['ytInitialPlayerResponse', 'ytInitialData'].forEach(function (nombre) {
    var valor = limpiar(window[nombre]);
    Object.defineProperty(window, nombre, {
      configurable: true,
      get: function () { return valor; },
      set: function (v) { valor = limpiar(v); }
    });
  });

  // 2. Ocultar los que se cuelen, con el hueco que dejan.
  function ponerEstilo() {
    var e = document.createElement('style');
    var oculto = '{display:none!important}';
    e.textContent = [
      'ad-slot-renderer', 'ytm-promoted-video-renderer', 'ytm-promoted-sparkles-web-renderer',
      'ytm-promoted-sparkles-text-search-renderer', 'ytm-companion-ad-renderer',
      'ytm-companion-slot', 'ytm-statement-banner-renderer', 'ytm-carousel-ad-renderer',
      '.ytp-ad-overlay-container', '#player-ads', '#masthead-ad'
    ].join(',') + oculto +
      'ytm-rich-item-renderer:has(ad-slot-renderer),ytm-item-section-renderer:has(>lazy-list>ad-slot-renderer:only-child)' + oculto;
    document.documentElement.appendChild(e);
  }
  if (document.documentElement) ponerEstilo();
  else new MutationObserver(function (_, o) {
    if (document.documentElement) { o.disconnect(); ponerEstilo(); }
  }).observe(document, { childList: true });

  // 3. Red de seguridad: si aun asi empieza un anuncio, saltarlo.
  setInterval(function () {
    if (document.hidden) return;
    var anuncio = document.querySelector('.ad-showing,.ad-interrupting');
    if (!anuncio) return;
    var boton = anuncio.querySelector(
      '.ytp-ad-skip-button,.ytp-ad-skip-button-modern,.ytp-skip-ad-button');
    if (boton) boton.click();
    var video = anuncio.querySelector('video');
    if (video && isFinite(video.duration) && video.currentTime < video.duration - 0.2) {
      video.currentTime = video.duration - 0.1;
    }
  }, 300);
})();
