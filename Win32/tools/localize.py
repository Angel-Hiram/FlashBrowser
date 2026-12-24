"""Generate extension catalogs from the locale packs in Chromium 87.0.4280.141."""
import json
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# These are string resource IDs in the specific Chromium build in NOTICES.txt.
LABELS = dict(newTab=179, done=186, extensions=264, settings=4467,
              passwords=4511, history=5511, bookmarks=5525, downloads=4719,
              customize=1143, appearance=4441, engine=4891, system=5324,
              light=15808, dark=15810, clock=5590, query=7179, invalid=849,
              search=4895, flash=5040, managePasswords=7076)


def pack_resources(path):
    data = path.read_bytes()
    version, encoding, count, aliases = struct.unpack_from('<IB3xHH', data)
    if (version, encoding) != (5, 1):
        raise ValueError('Expected a Chromium 87 UTF-8 resource pack')
    table = [struct.unpack_from('<HI', data, 12 + 6*i) for i in range(count+1)]
    resources = {entry: data[start:table[i+1][1]]
                 for i, (entry, start) in enumerate(table[:-1])}
    for i in range(aliases):
        entry, index = struct.unpack_from('<HH', data, 12 + 6*(count+1) + 4*i)
        resources[entry] = resources[table[index][0]]
    return resources


def read_pack(path):
    resources = pack_resources(path)
    return {key: resources[num].decode('utf-8') for key, num in LABELS.items()}


def generate(paks):
    folders = set()
    for path in sorted(paks.glob('*.pak')):
        lang = path.stem
        catalog = read_pack(path)
        folder = 'en' if lang == 'en-US' else lang.replace('-', '_')
        dest = ROOT/'home/_locales'/folder
        dest.mkdir(exist_ok=True, parents=True)
        messages = {k: {'message': v} for k, v in catalog.items()}
        if any(not v or '$' in v for v in catalog.values()):
            raise ValueError(lang)
        (dest/'messages.json').write_text(
            json.dumps(messages, indent=2, ensure_ascii=False)+'\n', encoding='utf-8')
        folders.add(folder)
    print(f'Generated {len(folders)} locale catalogs')


if __name__ == '__main__':
    generate(Path(sys.argv[1]))
