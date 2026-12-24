import {readFileSync} from "node:fs";
import assert from "node:assert/strict";
import {runInNewContext} from "node:vm";
const read = file => readFileSync(new URL("../home/"+file, import.meta.url),"utf8");
const manifest = JSON.parse(read("manifest.json"));
assert.deepEqual(manifest.chrome_url_overrides,{newtab:"index.html"});
assert.deepEqual(manifest.background.scripts,["action.js"]);
const stock = "chrome://newtab/";
const updated = [];
let install;
const chrome = {
  runtime:{onInstalled:{addListener:fn=>install=fn}},
  extension:{getViews:({tabId})=>tabId===7?[{}]:[]},
  tabs:{
    query:(params,cb)=>{
      assert.equal(params.windowType,"normal");
      assert.equal(params.active,true);
      cb([
        {id:1,url:stock},
        {id:2,url:"chrome-search://local-ntp/local-ntp.html"},
        {id:3,url:"",pendingUrl:"chrome://new-tab-page/"},
        {id:4,url:"https://example.org/"},
        {id:5,url:stock,pendingUrl:"https://example.org/"},
        {id:6,url:stock,incognito:true},
        {id:7,url:stock},
        {id:8,url:"chrome-extension://sample/index.html"}
      ]);
    },
    update:(id,opts,cb)=>{updated.push([id,opts.url]);cb();}
  }
};
// No tab creation, deletion or navigation listeners in the helper.
runInNewContext(read("action.js"),{chrome});
assert.deepEqual(updated,[]);
install();
assert.deepEqual(updated,[[1,stock],[2,stock],[3,stock]]);
console.log("Native new tab and first-install handling passed.");
