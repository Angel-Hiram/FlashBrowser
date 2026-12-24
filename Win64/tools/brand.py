"""Customize the toolbar, icons and Windows product metadata in unsigned Chromium."""
from menu import customize_menu
from branding import version_info, single_user_toolbar
from pathlib import Path
from hashlib import sha256
import struct, sys
import pefile

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT/'assets'
HASHES = {
    'chrome.exe':'b4e960f6c1fafbe536b5fba2c2391f09160a911ef030bd4dea954d48cf77c448',
    'chrome.dll':'4581532a6750ebe95e1e3a07eb350e968d8d587366d9d3101cbf2f6f5ca1c38c'
}

def brand(path):
    data = bytearray(path.read_bytes())
    if sha256(data).hexdigest() != HASHES[path.name]:
        raise ValueError(f'Unexpected original Chromium binary {path}')
    with pefile.PE(str(path), fast_load=True) as pe:
        if pe.OPTIONAL_HEADER.DATA_DIRECTORY[4].Size:
            raise ValueError('Expected an unsigned build')
        pe.parse_data_directories([2])
        kinds = {item.id:item.directory.entries for item in pe.DIRECTORY_ENTRY_RESOURCE.entries}
        if path.name == "chrome.exe":
            version_info(data, pe, kinds[16][0].directory.entries[0].data.struct)
        else:
            single_user_toolbar(data, pe)
            customize_menu(data, pe)
        groups = {str(g.name or g.id):g.directory.entries[0].data.struct for g in kinds[14]}
        icons = {g.id:g.directory.entries[0].data.struct for g in kinds[3]}
        main = groups['IDR_MAINFRAME' if path.suffix=='.exe' else '101']
        base = pe.get_offset_from_rva(main.OffsetToData)
        n = struct.unpack_from('<H',data,base+4)[0]
        if n != 7:
            raise ValueError('Unexpected main icon count')
        for i in range(n):
            pos = base + 6 + 14*i
            width, height, _, _, planes, depth, old, ident = struct.unpack_from('<BBBBHHIH',data,pos)
            image = (ASSETS/'icons'/f'{width or 256}.png').read_bytes()
            icon = icons[ident]
            if not (width==height and old==icon.Size and len(image)<=old):
                raise ValueError('Unexpected resource dimensions')
            offset = pe.get_offset_from_rva(icon.OffsetToData)
            data[offset:offset+old] = image.ljust(old,b'\0')
            struct.pack_into('<I',data,icon.get_field_absolute_offset('Size'),len(image))
            struct.pack_into('<HI',data,pos+6,32,len(image))
    digest = sha256(data).hexdigest()
    check = ASSETS/f'chrome-{path.suffix[1:]}.sha256'
    if check.read_text().strip() != digest:
        raise ValueError(f'Unexpected branded {path.name} checksum {digest}')
    path.write_bytes(data)

if __name__ == '__main__':
    folder = Path(sys.argv[1])
    brand(folder/'chrome.exe')
    brand(folder/'87.0.4280.141/chrome.dll')
