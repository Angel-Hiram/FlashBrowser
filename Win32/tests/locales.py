"""Verify shipped messages against all 53 Chromium UI language packs."""
import json
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
home = root / 'home'
manifest = json.loads((home/'manifest.json').read_text(encoding='utf-8'))
assert manifest['default_locale']=='en'
html = (home/'index.html').read_text(encoding='utf-8')
script = (home/'home.js').read_text(encoding='utf-8')
keys = set(re.findall(r'data-(?:msg|label)="([^"]+)"', html))
keys.update(re.findall(r'__MSG_(\w+)__', json.dumps(manifest)))
keys.update(re.findall(r'message\("(\w+)"\)', script))
keys.update(['flash','extensions','passwords','bookmarks','history','downloads'])
catalogs = {f.parent.name: json.loads(f.read_text(encoding='utf-8'))
            for f in (home/'_locales').glob('*/messages.json')}
assert len(catalogs)==53
if len(sys.argv)>1:
    packs = {'en' if f.stem=='en-US' else f.stem.replace('-', '_')
             for f in Path(sys.argv[1]).glob('*.pak')}
    assert packs==set(catalogs)
for name, catalog in catalogs.items():
    assert not keys-catalog.keys(), (name, keys-catalog.keys())
    assert set(catalog)==set(catalogs['en'])
    assert all(item['message'].strip() and '\ufffd' not in item['message']
               for item in catalog.values())
assert catalogs['es']['passwords']['message']=='Contraseñas'
assert catalogs['en']['passwords']['message']=='Passwords'
print('All',len(catalogs),'locales passed.',len(keys),'required keys checked per locale.')
