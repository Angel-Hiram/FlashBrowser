"""Brand the build's Windows file properties and localized window titles."""
import struct
from localize import pack_resources

APP_NAME = b"Flash Browser"
# Product and window titles, menu, settings and profile controls. Leave
# Chromium author credits, version diagnostics, updater and legal text alone.
TITLE_IDS = (101, 166, 273, 274, 285, 295, 310, 349, 400, 401, 423, 424,
             449, 456, 459, 468, 470, 492, 500, 527, 533, 536, 538, 540,
             541, 546, 551, 574, 580, 581, 587, 592, 609, 610, 611, 627,
             638, 639, 647, 648, 649, 650, 654, 657, 658, 15507, 15509,
             15510, 15660, 15661, 15662)


def padded(data):
    return data + bytes(-len(data) % 4)


def wide(value):
    return value.decode('utf-8').encode('utf-16le') + bytes(2)


def version_info(data, pe, resource):
    # Keep the original version numbers, attribution and full commit hash.
    info, other = pe.FileInfo[0]
    table, = info.StringTable
    start = pe.get_offset_from_rva(resource.OffsetToData)
    end = start + resource.Size
    if (pe.VS_VERSIONINFO[0].get_file_offset() != start or
            other.get_file_offset() + other.Length != end):
        raise ValueError('Unexpected version layout')
    begin = table.get_file_offset()
    out = bytearray(data[start:begin+24])
    for key, value in table.entries.items():
        if key in (b'FileDescription', b'ProductName', b'ProductShortName'):
            if value != b'Chromium':
                raise ValueError('Unexpected product identifier')
            value = APP_NAME
        if key == b'LastChange':
            value = value.split(b'-')[0]
        text = wide(value)
        item = bytearray(padded(bytes(6) + wide(key)) + text)
        struct.pack_into('<HHH', item, 0, len(item), len(text)//2, 1)
        out.extend(padded(item))
    for entry in [info, table]:
        offset = entry.get_file_offset() - start
        struct.pack_into('<H', out, offset, len(out)-offset)
    out.extend(data[other.get_file_offset():end])
    if len(out) > resource.Size:
        raise ValueError('Version resource overflow')
    struct.pack_into('<H', out, 0, len(out))
    data[start:end] = out.ljust(resource.Size, b'\0')
    struct.pack_into('<I', data, resource.get_field_absolute_offset('Size'), len(out))


def incognito_warning(resources, lang):
    # Extensions > Details > Allow in incognito. Keep the warning visible.
    text = resources[539].decode('utf-8')
    if lang == 'kn':
        # The upstream Kannada warning omitted the subject. Retain its
        # second sentence, which explains how to disable incognito access.
        text = ('ಎಚ್ಚರಿಕೆ: ನಿಮ್ಮ ಬ್ರೌಸಿಂಗ್ ಇತಿಹಾಸವನ್ನು ವಿಸ್ತರಣೆಗಳು ದಾಖಲಿಸುವುದನ್ನು '
                'ತಡೆಯಲು Flash Browser‌ಗೆ ಸಾಧ್ಯವಿಲ್ಲ.' + text.split('.', 1)[1])
    else:
        text = text.replace('Chromium', 'Flash Browser').replace('क्रोमियम', 'Flash Browser')
    if text.count('Flash Browser') != 1:
        raise ValueError('Unexpected incognito warning in ' + lang)
    resources[539] = text.encode('utf-8')


def brand_titles(folder):
    # Rebuild the alias table so changing one title cannot accidentally
    # replace the same string in an unrelated resource.
    packs = list(folder.glob('*.pak'))
    if len(packs) != 53:
        raise ValueError('Unexpected locale count')
    for path in packs:
        resources = pack_resources(path)
        # Some translations transliterate the brand, including Hindi.
        original_name = resources[101]
        if not original_name:
            raise ValueError('Missing product name')
        for key in TITLE_IDS:
            resources[key] = resources[key].replace(original_name, APP_NAME).replace(b'Chromium', APP_NAME)
        incognito_warning(resources, path.stem)
        if any(APP_NAME not in resources[key] for key in (285, 295)):
            raise ValueError('Unrecognized window title in ' + path.name)
        write_resources(path, resources)


def write_resources(path, resources):
    # Preserve resources shared through aliases and rebuild all affected offsets.
    primary, aliases = {}, []
    for key in sorted(resources):
        data = resources[key]
        if data in primary:
            aliases.append((key, primary[data][0]))
        else:
            primary[data] = (len(primary), key)
    header = bytearray(struct.pack('<IB3xHH', 5, 1, len(primary), len(aliases)))
    pos = 12 + 6*(len(primary)+1) + 4*len(aliases)
    for data, (_, key) in primary.items():
        header.extend(struct.pack('<HI', key, pos))
        pos += len(data)
    header.extend(struct.pack('<HI', 0, pos))
    for key, index in aliases:
        header.extend(struct.pack('<HH', key, index))
    path.write_bytes(header + b''.join(primary))
    if pack_resources(path) != resources:
        raise ValueError('Resource mismatch ' + str(path))


def brand_product_icons(folder, icons):
    # In Chromium 87 the About page uses chrome://theme/current-channel-logo
    # (IDR_PRODUCT_LOGO_32) in both density packs. Also match the 16px mark.
    for scale in (1, 2):
        path = folder / f'chrome_{scale * 100}_percent.pak'
        resources = pack_resources(path)
        for key, pixels in [(10307, 16*scale), (10308, 32*scale)]:
            image = (icons / f'{pixels}.png').read_bytes()
            for data in (resources[key], image):
                if not data.startswith(b'\x89PNG\r\n\x1a\n') or struct.unpack_from('>II', data, 16) != (pixels, pixels):
                    raise ValueError('Unexpected product icon dimensions')
            resources[key] = image
        write_resources(path, resources)


def single_user_toolbar(data, pe):
    """Keep the native Incognito badge, omit the normal avatar in ToolbarView::Init.

    This layout is specific to Hibbiki x64 87.0.4280.141. The caller verifies
    the complete original image before applying this toolbar customization.
    """
    # Chromium chrome/browser/ui/views/toolbar/toolbar_view.cc lines 236-279.
    # Use the standalone button layout with the same visibility rule as the
    # off-the-record badge. Leave button creation, ownership and layout intact.
    start = pe.get_offset_from_rva(0x3418e7)
    old = bytes.fromhex(
        '488d0d7a6ca008e87d4ed2ff8844243784c0741fb9c8030000e837c0cc07'
        '4989c6498b9424f00400004889c1e8582d5f06eb03')
    # ToolbarView -> Browser -> Profile. IsOffTheRecord is the same virtual
    # query used in AvatarToolbarButtonDelegate::GetState for this build.
    # The original standalone button path inverts the local flag at rsp+0x37.
    badge = bytes.fromhex(
        '498b8c24f0040000'  # browser_
        '488b8950010000'    # browser_->profile()
        '488b01ff5018'      # profile->IsOffTheRecord()
        '340188442437'      # store the inverse for the existing layout code
    )
    if data[start:start+len(old)+3] != old + bytes.fromhex('4531f6'):
        raise ValueError("Unexpected toolbar layout")
    data[start:start+len(old)] = badge.ljust(len(old), b'\x90')

    # Remove Ctrl+Shift+M from the native keyboard shortcut table. Leave the
    # adjacent fullscreen and task manager shortcuts alone.
    shortcut = struct.pack('<III', 0x4D, 6, 40134)  # IDC_SHOW_AVATAR_MENU
    table = data.index(shortcut)
    if data.count(shortcut) != 1 or data[table-12:table] != struct.pack('<III', 0x7A, 0, 34030):
        raise ValueError("Unexpected profile menu shortcut")
    struct.pack_into('<I', data, table, 0)  # VKEY_UNKNOWN
