"""Compile Flash Browser Home into Chromium 87's built-in New Tab WebUI."""
from pathlib import Path
import base64,gzip,json,re
from branding import write_resources
from localize import pack_resources

home = Path(__file__).resolve().parents[1]/'home'

def install(path):
    r=pack_resources(path)
    def unpack(k):
        return (gzip.decompress(r[k]) if r[k].startswith(b'\x1f\x8b') else r[k]).decode()
    def write(k,v):
        r[k]=gzip.compress(v.encode(),mtime=0) if r[k].startswith(b'\x1f\x8b') else v.encode()
    assert '<ntp-app>' in unpack(11563)
    bundle=unpack(11540)
    imports=bundle[:bundle.index('/**')]
    assert 'new_tab_page.mojom-lite.js' in imports
    ui={}
    for file in sorted((home/'_locales').glob('*/messages.json')):
        catalog=json.loads(file.read_text('utf-8'))
        ui[file.parent.name.replace('_','-').lower()]={k:catalog[k]['message'] for k in ('query','invalid','engine')}
    js=(home/'native.js').read_text('utf-8').replace('/*LOCALES*/{}',json.dumps(ui,separators=(',',':')))
    css=(home/'home.css').read_text('utf-8')
    icon='data:image/png;base64,'+base64.b64encode((home/'icon.png').read_bytes()).decode()
    body=(home/'index.html').read_text('utf-8').split('<body>')[1].split('</body>')[0].replace('src="icon.png"',f'src="{icon}"')
    page=f'''<!doctype html>
<html lang="$i18n{{language}}" dir="$i18n{{textdirection}}">
<head><meta charset="utf-8">
<meta name="color-scheme" content="light dark">
<meta name="referrer" content="no-referrer">
<title>$i18n{{title}}</title><style>{css}</style></head>
<body>{body}<script type="module" src="new_tab_page.js"></script></body></html>'''
    write(11563,page)
    write(11540,imports+'\n'+js)
    # Google is the sole built-in provider.
    main=unpack(13103)
    router=unpack(13105)
    from simple_settings import sub
    main=sub(main,r'<select class="md-select" on-change="onChange_" aria-labelledby="searchExplanation".*?</select>',
             '<template is="dom-repeat" items="[[searchEngines_]]"><span hidden$="[[!item.default]]">[[item.name]]</span></template>')
    main=sub(main,r'<!-- Manage search engines -->.*?</cr-link-row>')
    main=sub(main,r'<template is="dom-if" route-path="/searchEngines">.*?</template>')
    router=sub(router,re.escape('const removedPages=new Set(['),'const removedPages=new Set(["/searchEngines",')
    main,router=remove_search_section(main,router)
    write(13103,main)
    write(13105,router)
    write_resources(path,r)

def remove_search_section(main, router):
    from simple_settings import sub
    main=sub(main,r'<settings-section page-title="\$i18n\{searchPageTitle\}" section="search">.*?</settings-section>')
    main=sub(main,r'<a href="/search">.*?</a>')
    router=sub(router,re.escape('const removedPages=new Set(["/searchEngines",'),
               'const removedPages=new Set(["/search","/searchEngines",')
    return main,router
