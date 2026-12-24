"use strict";
// During installation Chromium can create its first tab before it registers
// the override. Revisit only that stock page once the manifest is active.
// Chrome handles ordinary new tabs, reloads and subsequent launches itself.
chrome.runtime.onInstalled.addListener(() => {
  const stock = new Set(["chrome://newtab/", "chrome://new-tab-page/",
                          "chrome-search://local-ntp/local-ntp.html"]);
  chrome.tabs.query({windowType:"normal", active:true}, tabs => {
    if (chrome.runtime.lastError) return;
    for (const tab of tabs) {
      if (tab.incognito || !stock.has(tab.pendingUrl || tab.url)) continue;
      if (chrome.extension.getViews({tabId:tab.id}).length) continue;
      chrome.tabs.update(tab.id, {url:"chrome://newtab/"}, () => void chrome.runtime.lastError);
    }
  });
});
