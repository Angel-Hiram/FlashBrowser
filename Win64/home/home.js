"use strict";
const byId = id => document.getElementById(id);
// Use the extension's UI locale. Website language preferences may differ.
const message = key => chrome.i18n.getMessage(key);
const uiLocale = chrome.i18n.getUILanguage().replace(/_/g, "-");
const root = document.documentElement;
root.lang = uiLocale;
root.dir = message("@@bidi_dir") || "ltr";
for (const el of document.querySelectorAll("[data-msg]")) {
  el.textContent = message(el.dataset.msg);
}
for (const el of document.querySelectorAll("[data-label]")) {
  el.setAttribute("aria-label", message(el.dataset.label));
}
byId("query").placeholder = message("query");
function webUrl(input) {
  try {
    const url=new URL(input);
    if(["https:","http:"].includes(url.protocol) && !url.username && !url.password) return url;
  } catch (_) {}
}
byId("search-form").addEventListener("submit",event=>{
  event.preventDefault();
  const q=byId("query").value.trim();
  if(!q) return;
  let url=webUrl(q);
  if (!url && !/\s/.test(q) && /^(localhost(:\d+)?([/?#]|$)|[^/:?#]+\.[^/:?#]+)/i.test(q)) {
    url=webUrl("https://"+q);
  }
  if(!url && /^[a-z][\w+.-]*:\/\//i.test(q)){
    byId("error").textContent=message("invalid")+" · HTTP / HTTPS";
    return;
  }
  byId("error").textContent="";
  if (url) {
    location.assign(url.href);
    return;
  }
  // Chromium resolves the user's current provider for every query.
  chrome.search.query({text:q, disposition:"CURRENT_TAB"},()=>{
    if (chrome.runtime.lastError) {
      byId("error").textContent=message("engine")+" · chrome://settings/search";
    }
  });
});
const dark = matchMedia("(prefers-color-scheme:dark)");
dark.addListener(() => {
  if (!["dark", "light"].includes(localStorage.getItem("theme"))) {
    root.dataset.theme = dark.matches ? "dark" : "light";
  }
});
