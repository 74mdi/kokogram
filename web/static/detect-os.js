// Highlights the packages that fit this device. The list stays complete and works without this file.
(function () {
  var ua = navigator.userAgent;
  var kinds = /iPhone|iPad/i.test(ua) ? ['ipa'] : /Android/i.test(ua) ? ['apk'] : /Windows NT [56]\./i.test(ua) ? ['exe7'] : /Windows/i.test(ua) ? ['exe'] : /Linux|X11/i.test(ua) ? ['flatpak', 'appimage'] : [];
  var note = document.getElementById('detected');
  if (!kinds.length) {
    if (note) { note.textContent = 'No desktop package fits this device. Use the web app or the Android or iPhone build.'; note.hidden = false; }
    return;
  }
  var items = document.querySelectorAll('.dl li');
  for (var i = 0; i < items.length; i++) {
    if (kinds.indexOf(items[i].getAttribute('data-kind')) >= 0) items[i].setAttribute('data-mine', '');
  }
  if (note) { note.textContent = 'Highlighted: packages that fit this device.'; note.hidden = false; }
})();
