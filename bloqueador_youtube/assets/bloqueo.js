// Se ejecuta dentro de YouTube antes que su propio codigo.
(function () {
  'use strict';
  if (window.__neonBlock || typeof NeonBlock === 'undefined' || !NeonBlock.activo()) return;
  Object.defineProperty(window, '__neonBlock', { value: true });

  // 1. Quitar los anuncios de los datos del reproductor, antes de que los lea.
  var CLAVES = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
  function limpiar(datos) {
    if (!datos || typeof datos !== 'object') return datos;
    CLAVES.forEach(function (k) { if (k in datos) delete datos[k]; });
    if (datos.playerResponse) limpiar(datos.playerResponse);
    if (Array.isArray(datos)) datos.forEach(function (d) {
      if (d && d.playerResponse) limpiar(d.playerResponse);
    });
    return datos;
  }

  var parse = JSON.parse;
  JSON.parse = function () { return limpiar(parse.apply(this, arguments)); };
  var json = Response.prototype.json;
  Response.prototype.json = function () { return json.apply(this, arguments).then(limpiar); };

  // El primer video de una pagina llega escrito en el HTML, no por la red.
  var inicial = limpiar(window.ytInitialPlayerResponse);
  Object.defineProperty(window, 'ytInitialPlayerResponse', {
    configurable: true,
    get: function () { return inicial; },
    set: function (v) { inicial = limpiar(v); }
  });

  // 2. Ocultar los anuncios de las listas y de debajo del video.
  function ponerEstilo() {
    var e = document.createElement('style');
    e.textContent = [
      'ad-slot-renderer', 'ytm-promoted-video-renderer',
      'ytm-promoted-sparkles-web-renderer', 'ytm-promoted-sparkles-text-search-renderer',
      'ytm-companion-ad-renderer', 'ytm-companion-slot', 'ytm-paid-content-overlay-renderer',
      '.ytp-ad-overlay-container', '#player-ads', '#masthead-ad'
    ].join(',') + '{display:none!important}';
    document.documentElement.appendChild(e);
  }
  if (document.documentElement) ponerEstilo();
  else new MutationObserver(function (_, o) {
    if (document.documentElement) { o.disconnect(); ponerEstilo(); }
  }).observe(document, { childList: true });

  // 3. Red de seguridad: si aun asi empieza un anuncio, saltarlo.
  setInterval(function () {
    if (document.hidden) return;
    var anuncio = document.querySelector('.ad-showing');
    if (!anuncio) return;
    var boton = anuncio.querySelector(
      '.ytp-ad-skip-button,.ytp-ad-skip-button-modern,.ytp-skip-ad-button');
    if (boton) boton.click();
    var video = anuncio.querySelector('video');
    if (video && isFinite(video.duration) && video.currentTime < video.duration - 0.2) {
      video.currentTime = video.duration - 0.1;
    }
  }, 500);
})();
