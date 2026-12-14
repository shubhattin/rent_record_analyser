// PWA install prompt (the one browser API the Topcoat runtime can't express).
//
// The install section (`#pwa-install`, rendered hidden by
// src/components/pwa_install.rs) is shown only when installing is possible:
// - Chromium: after `beforeinstallprompt`; the button opens the browser prompt.
// - iPhone / iPad: always (Safari has no prompt API); the button opens the
//   "Share → Add to Home Screen" steps (`#pwa-ios-steps`).
// Nothing is shown when already running as the installed app.
(() => {
  const standalone =
    window.matchMedia('(display-mode: standalone)').matches || navigator.standalone === true;
  if (standalone) return;

  const ios =
    /iPad|iPhone|iPod/.test(navigator.userAgent) ||
    (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  let deferred = null;

  const section = () => document.getElementById('pwa-install');
  const show = () => {
    const el = section();
    if (el) el.hidden = false;
  };
  const hide = () => {
    const el = section();
    if (el) el.hidden = true;
  };

  window.addEventListener('beforeinstallprompt', (event) => {
    event.preventDefault();
    deferred = event;
    show();
  });
  window.addEventListener('appinstalled', () => {
    deferred = null;
    hide();
  });

  const ready = () => {
    if (ios) show();
    else if (deferred) show();
    document.getElementById('pwa-install-button')?.addEventListener('click', async () => {
      if (deferred) {
        deferred.prompt();
        const { outcome } = await deferred.userChoice;
        deferred = null;
        if (outcome === 'accepted') hide();
      } else if (ios) {
        document.getElementById('pwa-ios-steps')?.showModal();
      }
    });
    const steps = document.getElementById('pwa-ios-steps');
    steps?.addEventListener('click', (event) => {
      if (event.target === steps || event.target.closest('[data-close]')) steps.close();
    });
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', ready);
  else ready();
})();
