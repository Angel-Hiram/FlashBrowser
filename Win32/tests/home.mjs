import {readFileSync} from "node:fs";
import assert from "node:assert/strict";
import {runInNewContext} from "node:vm";
const read = file => readFileSync(new URL("../home/"+file, import.meta.url), "utf8");
const manifest = JSON.parse(read("manifest.json"));
assert.deepEqual(manifest.permissions, ["search","tabs"]);
assert.equal(manifest.chrome_url_overrides.newtab,"index.html");
const html = read("index.html");
assert(!/recent|caution|warning|id="engine"/i.test(html));
assert(html.indexOf('src="theme.js"') < html.indexOf('rel="stylesheet"'));
assert(!read("home.css").includes("transition:background"));
const chrome = {runtime:{}};
const elements = {};
let submit, next, provider="Bing";
const element = id => elements[id] ||= {dataset:{},style:{},options:[],append(){},setAttribute(){},
  addEventListener(name,fn){if(name==="submit")submit=fn;}};
chrome.i18n = {getUILanguage:()=>"es",getMessage:key=>key};
chrome.search = {query:(options,cb)=>{next=[provider,options.text,options.disposition];cb();}};
const document = {getElementById:element,documentElement:element("root"),querySelectorAll:()=>[],
  createElement:element,createElementNS:element,addEventListener(){}};
runInNewContext(read("home.js"),{document,chrome,URL,location:{assign:url=>next=url},
  localStorage:{getItem:()=>null},matchMedia:()=>({addListener(){}}),setInterval(){}});
assert(!/<(?:button|nav|time|header)\b/.test(html));
assert(!/setInterval|clock|createElement/.test(read("home.js")));
assert.equal((html.match(/<input /g)||[]).length,1);
for (const [saved,dark,expected] of [
  ["system",true,"dark"],[null,false,"light"],["dark",false,"dark"],["light",true,"light"]
]) {
  runInNewContext(read("theme.js"),{document,localStorage:{getItem:()=>saved},
    matchMedia:()=>({matches:dark})});
  assert.equal(document.documentElement.dataset.theme,expected);
}
function test(value){
  next=null;
  elements.query.value=value;
  submit({preventDefault(){}});
  return next;
}
for(provider of ["Bing","DuckDuckGo","Custom"]){
  assert.deepEqual(test("  hola mundo  "),[provider,"hola mundo","CURRENT_TAB"]);
}
assert.equal(test("example.org"),"https://example.org/");
assert.equal(test("http://localhost:8080/"),"http://localhost:8080/");
assert.equal(test("file:///sample"),null);
assert.equal(test("  "),null);
console.log("Minimal Home, initial theme, browser search and direct URLs passed.");
