// Chromium supplies the page handler and the current search engine.
const ui = /*LOCALES*/{};
const lang = document.documentElement.lang.toLowerCase();
const strings = ui[lang] || ui[lang.split("-")[0]] || ui.en;
const input = document.getElementById("query");
const error = document.getElementById("error");
input.placeholder = strings.query;
input.setAttribute("aria-label", strings.query);

const page = new newTabPage.mojom.PageCallbackRouter();
const handler = new newTabPage.mojom.PageHandlerRemote();
const factory = newTabPage.mojom.PageHandlerFactory.getRemote();
factory.createPageHandler(page.$.bindNewPipeAndPassRemote(),handler.$.bindNewPipeAndPassReceiver());
let pending = "";
let started = 0;
input.addEventListener("input", () => {
  pending = "";
  error.textContent = "";
});
page.autocompleteResultChanged.addListener(result => {
  if (!pending || result.input.data.length !== pending.length ||
      result.input.data.some((c,i)=>c !== pending.charCodeAt(i))) return;
  const match = result.matches[0];
  if (!match || !match.allowedToBeDefaultMatch) return;
  pending = "";
  if (!/^https?:\/\//i.test(match.destinationUrl.url)) {
    error.textContent = strings.invalid;
    return;
  }
  const elapsed = {microseconds: Math.floor((performance.now()-started)*1000)};
  handler.openAutocompleteMatch(0,match.destinationUrl,false,elapsed,0,false,false,false,false);
});
document.getElementById("search-form").addEventListener("submit", event => {
  event.preventDefault();
  const q = input.value.trim();
  if (!q) return;
  if (/^[a-z][\w+.-]*:\/\//i.test(q) && !/^https?:\/\//i.test(q)) {
    error.textContent = strings.invalid;
    return;
  }
  pending = q;
  started = performance.now();
  handler.queryAutocomplete({data:Array.from({length:q.length},(_,i)=>q.charCodeAt(i))},true);
});
