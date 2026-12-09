// couqs.my.id: copy buttons, and a hint for the visitor's system. Nothing else.
(function () {
  var ua = navigator.userAgent || '';
  var os = /Android/i.test(ua) ? 'unix' : /Windows/i.test(ua) ? 'windows' : /Mac|Linux|X11/i.test(ua) ? 'unix' : '';
  if (os) {
    var el = document.querySelector('[data-os="' + os + '"]');
    if (el) { el.classList.add('you'); }
  }
  document.querySelectorAll('.cmd button').forEach(function (b) {
    b.addEventListener('click', function () {
      var code = b.parentNode.querySelector('code');
      var text = code ? code.textContent : '';
      var done = function () {
        var old = b.textContent;
        b.textContent = b.getAttribute('data-done') || 'ok';
        setTimeout(function () { b.textContent = old; }, 1400);
      };
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done, function () {});
      } else {
        var r = document.createRange(); r.selectNodeContents(code);
        var s = window.getSelection(); s.removeAllRanges(); s.addRange(r);
        try { document.execCommand('copy'); done(); } catch (e) {}
        s.removeAllRanges();
      }
    });
  });
})();
