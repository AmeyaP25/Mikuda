// Counts visits and downloads with Google Analytics, on the real website only.
// A press on a download link is the event "file_download"; Analytics sees it by itself.
if (location.hostname === 'mikuda.ferdousmikdad.com') {
  window.dataLayer = window.dataLayer || [];
  window.gtag = function () { dataLayer.push(arguments); };

  // Never for ads. No cookies where the law wants a yes first: the EU, its neighbours and the UK.
  gtag('consent', 'default', { ad_storage: 'denied', ad_user_data: 'denied', ad_personalization: 'denied', analytics_storage: 'granted' });
  gtag('consent', 'default', {
    ad_storage: 'denied', ad_user_data: 'denied', ad_personalization: 'denied', analytics_storage: 'denied',
    region: ['AT', 'BE', 'BG', 'HR', 'CY', 'CZ', 'DK', 'EE', 'FI', 'FR', 'DE', 'GR', 'HU', 'IE', 'IT', 'LV', 'LT', 'LU', 'MT', 'NL', 'PL', 'PT', 'RO', 'SK', 'SI', 'ES', 'SE', 'IS', 'LI', 'NO', 'GB', 'CH'],
  });
  gtag('js', new Date());
  gtag('config', 'G-154MZTDH2M', { allow_google_signals: false, allow_ad_personalization_signals: false });

  const tag = document.createElement('script');
  tag.async = true;
  tag.src = 'https://www.googletagmanager.com/gtag/js?id=G-154MZTDH2M';
  document.head.append(tag);
}
