const $ = (s, r = document) => r.querySelector(s);
const cs = () => getComputedStyle(document.documentElement);
const ic = (n) => `<svg class="i" aria-hidden="true"><use href="#i-${n}"/></svg>`;
// theme
const saved = new URLSearchParams(location.search).get('theme') || localStorage.getItem('kokogram-theme');
if (saved) document.documentElement.dataset.theme = saved;
document.querySelectorAll('[data-theme-set]').forEach((b) => b.addEventListener('click', () => {
  document.documentElement.dataset.theme = b.dataset.themeSet;
  localStorage.setItem('kokogram-theme', b.dataset.themeSet);
  paint();
}));
function paint() {
  const names = ['bg', 'surface', 'surface2', 'highlight', 'ink', 'ink2', 'ink3', 'accent', 'ok', 'warn', 'danger', 'mention'];
  $('#pal').innerHTML = names.map((n) => `<div class="sw" style="background:var(--${n});color:${['ink', 'accent', 'ok', 'warn', 'danger', 'mention'].includes(n) ? 'var(--bg)' : 'var(--ink)'};box-shadow:inset 0 0 0 1px var(--line)">${n}</div>`).join('');
  $('#ucolors').innerHTML = Array.from({ length: 12 }, (_, i) => `<span class="chip" style="color:var(--u${i})">user${i}</span>`).join('');
}
paint();
$('#icons').innerHTML = [...document.querySelectorAll('symbol[id^="i-"]')].map((s) => `<div style="display:grid;gap:4px;justify-items:center;width:72px">${ic(s.id.slice(2))}<span class="note" style="font-size:var(--t-xs)">${s.id.slice(2)}</span></div>`).join('');
// messages
const M = [['23:39', 'alice', 2, 'Welcome to Kokogram. A username and a password, nothing else.'], ['23:39', 'bob', 8, 'The server stores ciphertext and nothing it can read.'], ['23:39', 'carol', 5, 'Does it resume after a reconnect?'], ['23:40', 'alice', 2, 'Yes. Messages carry client ids, the server dedupes, and the client resumes from the last id it saw.']];
$('#msgs').innerHTML = M.map((m) => `<div class="msg"><time>${m[0]}</time><span class="u" style="color:var(--u${m[2]})">${m[1]}</span><span class="b">${m[3]}</span></div>`).join('');
// safety number and recovery phrase, made here so the page has no made-up state beyond sample digits
$('#safety').innerHTML = Array.from({ length: 12 }, (_, i) => `<span>${String((i * 7919 + 104729) % 100000).padStart(5, '0')}</span>`).join(' ');
$('#phrase').innerHTML = ['anchor','brisk','candle','drift','ember','fable','glide','harbor','ivory','jolt','kettle','lantern'].map((w, i) => `<span class="chip">${i + 1} ${w}</span>`).join('');
// sliding highlight
document.querySelectorAll('[data-hl]').forEach((l) => {
  const hl = $('.hl', l), items = [...l.querySelectorAll('.item')];
  const go = (it) => { hl.style.height = it.offsetHeight + 'px'; hl.style.transform = `translateY(${it.offsetTop}px)`; };
  const cur = () => items.find((i) => i.getAttribute('aria-current') === 'true') || items[0];
  go(cur());
  items.forEach((it) => { it.addEventListener('mouseenter', () => go(it)); it.addEventListener('focus', () => go(it)); it.addEventListener('click', () => { items.forEach((x) => x.removeAttribute('aria-current')); it.setAttribute('aria-current', 'true'); go(it); }); });
  l.addEventListener('mouseleave', () => go(cur()));
});
// connection
const c = $('#conn'), seq = [['online', 'wifi'], ['connecting', 'refresh'], ['offline', 'wifi-off'], ['error', 'alert']];
let n = 0;
c.addEventListener('click', () => { n = (n + 1) % seq.length; c.dataset.s = seq[n][0]; $('.ic', c).innerHTML = ic(seq[n][1]); $('.tx', c).textContent = { online: 'online', connecting: 'connecting', offline: 'offline, sending later', error: 'sign in again' }[seq[n][0]]; });
// motion table
const s = cs();
$('#motion').innerHTML = ['hover', 'ui', 'move'].map((k) => `<tr><td>${k}</td><td>${s.getPropertyValue('--d-' + k)}</td></tr>`).join('') + ['out', 'in-out', 'morph'].map((k) => `<tr><td>ease ${k}</td><td>${s.getPropertyValue('--ease-' + k)}</td></tr>`).join('');
