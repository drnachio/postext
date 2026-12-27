(function () {
  'use strict';
  function alongside(v) { return v.hasAttribute('data-pt-alongside'); }
  document.addEventListener('play', function (e) {
    var started = e.target;
    if (!started || typeof started.tagName !== 'string' || started.tagName.toLowerCase() !== 'video') return;
    var together = alongside(started);
    var videos = document.getElementsByTagName('video');
    var pause = [];
    for (var i = 0; i < videos.length; i++) {
      var v = videos[i];
      if (v === started || v.paused) continue;
      if (together && alongside(v)) continue;
      pause.push(v);
    }
    for (var j = 0; j < pause.length; j++) pause[j].pause();
  }, true);
})();
