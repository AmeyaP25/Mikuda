// The big download button offers the file for the visitor's own computer.
// Without this script it stays "Download for Windows", and the menu still lists every file.
(function () {
  const main = document.getElementById('dl-main');
  const note = document.getElementById('dl-note');
  const menu = document.querySelector('.dl-menu');
  if (!main || !menu) return;

  const platform = ((navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || '');
  const touch = /iPhone|iPad|iPod|Android/i.test(navigator.userAgent) || navigator.maxTouchPoints > 1;
  const os = /mac/i.test(platform) && !touch ? 'mac' : 'windows';

  const pick = menu.querySelector('a[data-os="' + os + '"]');
  if (pick) {
    main.href = pick.href;
    main.querySelector('span').textContent = pick.dataset.label;
    main.querySelector('use').setAttribute('href', pick.dataset.icon);
    if (note && pick.dataset.note) note.textContent = pick.dataset.note;
    pick.hidden = true;
  }

  const more = document.querySelector('.dl-more');
  document.addEventListener('click', (e) => { if (more.open && !more.contains(e.target)) more.open = false; });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') more.open = false; });
})();
