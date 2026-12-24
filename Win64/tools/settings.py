"""Single-user settings and removal of printer setup in Chromium 87."""
import gzip

from branding import write_resources
from localize import pack_resources


def without(text, first, last):
    if text.count(first) != 1:
        raise ValueError(f'Unexpected Settings marker {first!r}')
    start = text.index(first)
    end = text.index(last, start) + len(last)
    return text[:start] + text[end:]


def customize_settings(path):
    # Resources are from the exact Chromium release pinned by package.py.
    # Preserve page printing, PDF viewing and the native print dialog.
    resources = pack_resources(path)
    main, lazy, router = (gzip.decompress(resources[i]).decode('utf-8')
                          for i in (13103, 13104, 13105))
    main = without(main, '<template is="dom-if" if="[[showPage_(pageVisibility.printing)]]"',
                   '</template>')
    main = without(main, '<a href="/printing"', '</a>')
    # The lazy loader also waits for every named element to be registered.
    main = without(main, '"settings-printing-page",', '",')
    lazy = without(lazy, 'Polymer({is:"settings-cloud-printers"',
                   'navigateTo(routes.CLOUD_PRINTERS)}});')
    router = without(router, 'r.PRINTING=r.ADVANCED.createSection("/printing",',
                     'r.PRINTING.createChild("/cloudPrinters");')
    # Keep the Google services and import controls while removing the profile
    # name, avatar, profile editor and its route.
    main = without(main, '<template is="dom-if" if="[[!shouldShowSyncAccountControl_(',
                   '<!-- if="[[!shouldShowSyncAccountControl_()]]" -->')
    main = without(main, '<div class="cr-row" id="edit-profile"', '</cr-icon-button>\n          </div>')
    main = without(main, '<template is="dom-if" route-path="/manageProfile"', '</template>')
    router = without(router, 'if(visibility.people!==false){r.MANAGE_PROFILE=',
                     'r.PEOPLE.createChild("/manageProfile")}')
    # The two standalone picker pages have separate WebUI entry points.
    # Do not load the profile manager scripts when opened by a legacy link.
    for key, marker in [(10781, b'<user-manager-pages'), (13370, b'<profile-picker-app')]:
        original = resources[key]
        packed = original.startswith(b'\x1f\x8b')
        if marker not in (gzip.decompress(original) if packed else original):
            raise ValueError("Unexpected profile manager resource")
        page = (b'<!doctype html><meta charset="utf-8"><meta name="color-scheme" '
                b'content="light dark"><title>Flash Browser</title>'
                b'<p><a href="chrome://newtab/">Flash Browser</a></p>')
        resources[key] = gzip.compress(page, mtime=0) if packed else page
    from simple_settings import simplify
    main, lazy, router = simplify(main, lazy, router)
    for key, source in ((13103, main), (13104, lazy), (13105, router)):
        if any(marker in source for marker in (
            'settings-printing-page', 'settings-cloud-printers', '"/printing"',
            '"/cloudPrinters"', 'printingPageTitle', 'CLOUD_PRINTERS')):
            raise ValueError(f'Unmatched printing UI in {key}')
        resources[key] = gzip.compress(source.encode('utf-8'), mtime=0)
    write_resources(path, resources)
