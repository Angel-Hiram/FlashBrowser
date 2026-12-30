from branding import write_resources
from localize import pack_resources
import gzip,re
from pathlib import Path
import tomllib


def label_versions(resources):
    """Show the launcher version separately from Chromium's engine version."""
    manifest = Path(__file__).resolve().parents[1] / 'Cargo.toml'
    version = tomllib.loads(manifest.read_text(encoding='utf-8'))['package']['version']
    if not re.fullmatch(r'[0-9]+[.][0-9]+[.][0-9]+', version):
        raise ValueError('Unexpected Flash Browser version')
    source = gzip.decompress(resources[13103])
    title = b'<h1 class="product-title">$i18n{aboutProductTitle}'
    engine = b'$i18n{aboutBrowserVersion}'
    if source.count(title) != 1 or source.count(engine) != 1:
        raise ValueError('Unexpected About page layout')
    source = source.replace(title, title + b' ' + version.encode('ascii'))
    source = source.replace(engine, b'Chromium &middot; ' + engine)
    resources[13103] = gzip.compress(source, mtime=0)


def update_languages(folder):
    packs=list((folder/'Locales').glob('*.pak'))
    assert len(packs)==53
    for p in packs:
        r=pack_resources(p)
        text=r[15508].decode()
        # Some translations put the linked project name before the product.
        parts=re.split(r'(<a [^>]*>.*?</a>)',text)
        assert len(parts)==5
        if p.stem in ('es','es-419'):
            result='Flash Browser se ha creado gracias al proyecto de software libre <a target="_blank" href="$1">Chromium</a>\u00a0y a otro\u00a0<a target="_blank" href="$2">software libre</a>.'
        else:
            product='क्रोमियम' if p.stem=='hi' else 'Chromium'
            assert sum(t.count(product) for t in parts[::2])==1, p
            parts[::2]=[t.replace(product,'Flash Browser') for t in parts[::2]]
            result=''.join(parts)
            if p.stem=='ko':
                result=result.replace('Flash Browser은','Flash Browser는')
        assert result.count('Flash Browser')==1
        assert all(result.count('href="$'+k+'"')==1 for k in ('1','2'))
        if result!=text:
            r[15508]=result.encode()
            write_resources(p,r)

def update(folder):
    update_languages(folder)
    p=folder/'resources.pak'
    r=pack_resources(p)
    s=gzip.decompress(r[13104])
    s,n=re.subn(rb'<cr-link-row id="advanced-protection-program-link"[^>]*>\s*</cr-link-row>',b'',s)
    assert n==1 and b'advanced-protection-program-link' not in s
    r[13104]=gzip.compress(s,mtime=0)
    label_versions(r)
    remove_store_message(r)
    remove_store_footer(r)
    write_resources(p,r)

def remove_store_message(resources):
    source=gzip.decompress(resources[11311])
    start=source.index(b'<div id="no-items"')
    end=source.index(b'</div>',start)+6
    assert b'$i18nRaw{noExtensionsOrApps}' in source[start:end]
    result=source[:start]+source[end:]
    assert b'noExtensionsOrApps' not in result
    resources[11311]=gzip.compress(result,mtime=0)

def remove_store_footer(resources):
    source=gzip.decompress(resources[11311])
    result,n=re.subn(rb'<div>\s*<div class="separator"></div>\s*<a class="section-item" id="more-extensions"[^>]*>[^\x60]*?</a>\s*</div>',b'',source)
    assert n==1 and b'openChromeWebStore' not in result
    for token in (b'id="sections-extensions"',b'id="sections-shortcuts"'):
        assert result.count(token)==1
    resources[11311]=gzip.compress(result,mtime=0)
