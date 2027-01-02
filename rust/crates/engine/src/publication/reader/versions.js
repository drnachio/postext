(function () {
  var dataEl = document.getElementById('pt-versions-data');
  var main = document.querySelector('main.postext-book') || document.getElementById('pt-book');
  var bar = document.getElementById('pt-versions');
  var select = document.getElementById('pt-version');
  var status = document.getElementById('pt-version-status');
  if (!dataEl || !main || !bar || !select) return;
  var data = JSON.parse(dataEl.textContent);
  var current = data.initial;
  var kept = Object.create(null);
  var shared = null;
  var key = 'postext.version:' + location.pathname;

  function byName(name) {
    for (var i = 0; i < data.versions.length; i++) if (data.versions[i].name === name) return data.versions[i];
    return null;
  }
  // Only media addresses written by the book can hold a shared picture.
  // Leave links, text and other attributes alone, even if they name a mark.
  function mediaIn(root, visit) {
    var nodes = root.querySelectorAll('img, image, video, audio, source');
    for (var i = 0; i < nodes.length; i++) {
      var el = nodes[i];
      if (el.localName === 'image') {
        visit(el.getAttributeNode('href'));
        visit(el.getAttributeNode('xlink:href'));
      } else {
        visit(el.getAttributeNode('src'));
        if (el.localName === 'video') visit(el.getAttributeNode('poster'));
      }
    }
  }
  function mediaUrl(url) {
    return typeof url === 'string' && /^data:(?:image|audio|video)\/[a-z0-9.+-]+;base64,/i.test(url);
  }
  var placeOf = function (src, dst, index, frac) {
    var page = src[index];
    if (!page || dst.length === 0) return { index: 0, frac: 0 };
    var chapter = page[0], start = page[1];
    for (var k = index; start < 0 && k > 0; k--) if (src[k - 1][0] === chapter) start = src[k - 1][2];
    var pick = -1, first = -1;
    for (var j = 0; j < dst.length; j++) {
      if (dst[j][0] !== chapter) continue;
      if (first < 0) first = j;
      if (dst[j][1] >= 0 && dst[j][1] <= start) pick = j;
    }
    if (pick < 0) pick = first >= 0 ? first : Math.min(index, dst.length - 1);
    return { index: pick, frac: dst[pick][1] === start && start >= 0 ? frac : 0 };
  };
  // The pictures the first version shows are written in its pages once,
  // marked; the other versions' pages name them.
  function sharedAssets() {
    if (!shared) {
      shared = Object.create(null);
      mediaIn(main, function (attr) {
        if (!attr || !mediaUrl(attr.value)) return;
        var m = /#pt-asset-(\d+)$/.exec(attr.value);
        if (m) shared[m[1]] = attr.value;
      });
    }
    return shared;
  }
  // The sheets, or the blocks that a reflowable page names. One that is
  // not in the page keeps its number.
  function pages() {
    var ids = byName(current).parts, out = [];
    if (!ids) return main.querySelectorAll('.pt-doc > .pt-page');
    for (var i = 0; i < ids.length; i++) out.push(document.getElementById(ids[i]));
    return out;
  }
  // The page most in view, and how far down it the window's top is.
  function where() {
    var list = pages();
    var vw = window.innerWidth, vh = window.innerHeight;
    var best = 0, area = -1, frac = 0;
    for (var i = 0; i < list.length; i++) {
      if (!list[i]) continue;
      var r = list[i].getBoundingClientRect();
      var h = Math.max(0, Math.min(r.bottom, vh) - Math.max(r.top, 0));
      var w = Math.max(0, Math.min(r.right, vw) - Math.max(r.left, 0));
      if (h * w > area) { area = h * w; best = i; frac = r.height > 0 ? Math.max(0, -r.top) / r.height : 0; }
    }
    return { index: best, frac: frac };
  }
  function placeIn(from, to, at) {
    return placeOf(byName(from).pages, byName(to).pages, at.index, at.frac);
  }
  function nodesOf(name) {
    if (kept[name]) return kept[name];
    var templates = document.querySelectorAll('template[data-pt-version]');
    var tpl = null;
    for (var i = 0; i < templates.length; i++) if (templates[i].getAttribute('data-pt-version') === name) tpl = templates[i];
    if (!tpl) return null;
    var frag = tpl.content.cloneNode(true);
    mediaIn(frag, function (attr) {
      if (!attr) return;
      var m = /^pt-asset:(\d+)$/.exec(attr.value);
      if (!m) return;
      var url = data.assets && Object.prototype.hasOwnProperty.call(data.assets, m[1])
        ? data.assets[m[1]] : sharedAssets()[m[1]];
      if (mediaUrl(url)) attr.value = url;
    });
    var out = [];
    for (var c = frag.firstChild; c; c = c.nextSibling) out.push(c);
    return out;
  }
  function go(at) {
    var el = pages()[at.index];
    if (!el) return;
    el.scrollIntoView({ block: 'start', inline: 'nearest' });
    var r = el.getBoundingClientRect();
    window.scrollBy(0, at.frac > 0 ? r.height * at.frac : -(bar.offsetHeight + 24));
  }
  function remember(name) {
    try { localStorage.setItem(key, name); } catch (e) {}
    try {
      var u = new URL(location.href);
      u.searchParams.set(data.param, name);
      history.replaceState(history.state, '', u.href);
    } catch (e) {}
  }
  function show(name, keepPlace) {
    var target = byName(name);
    if (!target || name === current) return;
    var nodes = nodesOf(name);
    if (!nodes) return;
    var at = keepPlace ? placeIn(current, name, where()) : null;
    document.dispatchEvent(new CustomEvent('postext:versionleave', { detail: { version: current } }));
    if (current === data.initial) sharedAssets();
    var old = [];
    while (main.firstChild) old.push(main.removeChild(main.firstChild));
    kept[current] = old;
    for (var i = 0; i < nodes.length; i++) main.appendChild(nodes[i]);
    delete kept[name];
    current = name;
    select.value = name;
    document.documentElement.setAttribute('data-pt-version', name);
    document.dispatchEvent(new CustomEvent('postext:version', { detail: { version: name } }));
    if (at) go(at);
    if (status) status.textContent = data.words.showing.replace('{version}', target.label);
  }

  var asked = null;
  try { asked = new URL(location.href).searchParams.get(data.param); } catch (e) {}
  if (!asked || !byName(asked)) {
    try { asked = localStorage.getItem(key); } catch (e) { asked = null; }
  }
  document.documentElement.setAttribute('data-pt-version', current);
  if (asked && byName(asked) && asked !== current) {
    show(asked, false);
    if (location.hash) {
      var anchor = document.getElementById(decodeURIComponent(location.hash.slice(1)));
      if (anchor) anchor.scrollIntoView();
    }
  }
  select.value = current;
  select.addEventListener('change', function () {
    show(select.value, true);
    remember(select.value);
  });
  document.body.classList.add('pt-has-versions');
  bar.hidden = false;
})();
