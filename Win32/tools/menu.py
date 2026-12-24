"""Customize the native Chromium 87.0.4280.141 menus and accelerator table."""
import struct

def customize_menu(data, pe):
    # (start RVA of AddItemWithStringId arguments, command, resource)
    if pe.FILE_HEADER.Machine == 0x8664:
        target = 0x34eee0
        entries = [(0x6926e97,35003,334),(0x6926ec1,35011,335),(0x7006d32,40014,329)]
    elif pe.FILE_HEADER.Machine == 0x14c:
        target = 0x2dc8e0
        entries = [(0x5d6f3c1,35003,334),(0x5d6f3e7,35011,335),(0x639430f,40014,329)]
    else:
        raise ValueError('Unsupported Chromium architecture')
    for rva, command, resource in entries:
        if pe.FILE_HEADER.Machine == 0x14c:
            # Omit both pushes and their matching callee-cleanup call.
            args = struct.pack('<3sIBI',bytes.fromhex('89 f1 68'),resource,0x68,command)
        else:
            args = struct.pack('<4sI2sI',bytes.fromhex('48 89 f1 ba'),command,b'\x41\xb8',resource)
        if command == 40014 and pe.FILE_HEADER.Machine == 0x8664:
            # Import is a tail call. Keep the x64 epilogue and return normally.
            restore = bytes.fromhex('48 83 c4 28 5f 5e')
            prefix = args + restore + b'\xe9'
            replacement = args + restore + b'\xc3' + b'\x90'*4
        else:
            prefix = args + b'\xe8'
            replacement = b'\x90'*(len(prefix)+4)
        expected = prefix + struct.pack('<i',target-rva-len(prefix)-4)
        offset = pe.get_offset_from_rva(rva)
        if data[offset:offset+len(expected)] != expected:
            raise ValueError(f'Unexpected menu registration for {command}')
        data[offset:offset+len(expected)] = replacement
    customize_context(data, pe)


def customize_context(data, pe):
    """RenderViewContextMenu, RecentTabsSubMenuModel and AcceleratorMapping.

    Only applied to hash-pinned Chromium binaries by brand.py. Validate both
    arguments and call targets. Keep the remaining menu model logic intact.
    """
    x64 = pe.FILE_HEADER.Machine == 0x8664
    if x64:
        add_item, add_separator = 0x34eee0, 0x354380
        prints = (0x5af1d1d, 0x5af2dca, 0x5af3471)
        casts = (0x5af1b52, 0x5af1bff, 0x5af3494)
        empty, separator, accel = 0x700614f, 0x7006141, 0x8f544a4
    elif pe.FILE_HEADER.Machine == 0x14c:
        add_item, add_separator = 0x2dc8e0, 0x2e0f80
        prints = (0x50b01f1, 0x50b1058, 0x50b1485)
        casts = (0x50b0055, 0x50b00f1, 0x50b14a8)
        empty, separator, accel = 0x6393c2f, 0x6393c1e, 0x7d5d7f4
    else:
        raise ValueError('Unexpected architecture')

    def omit(rva, arguments, target):
        call = arguments + b'\xe8'
        expected = call + struct.pack('<i', target - (rva + len(call) + 4))
        offset = pe.get_offset_from_rva(rva)
        if data[offset:offset+len(expected)] != expected:
            raise ValueError(f'Unexpected menu code at {rva:x}')
        data[offset:offset+len(expected)] = b'\x90' * len(expected)

    def item(command_rva, command, string):
        # The model pointer is already set. On x86 omit both pushes so
        # skipping this __thiscall does not affect the stack.
        if x64:
            omit(command_rva - 1, struct.pack('<BI2sI',0xba,command,b'\x41\xb8',string), add_item)
        else:
            omit(command_rva - 6, struct.pack('<BIBI',0x68,string,0x68,command), add_item)

    for location in prints:
        item(location,35003,6058)
    for location in casts:
        item(location,35011,335)
    # The no-foreign-sessions branch adds a separator followed by a label.
    omit(separator, bytes.fromhex('48 89 f1 31 d2' if x64 else '89 f1 6a 00'), add_separator)
    item(empty,40240,321)

    # Only the standard Ctrl+P entry, bounded by Ctrl+O and Ctrl+R.
    # Retain the fixed table layout, using an unassigned key and no command.
    offset = pe.get_offset_from_rva(accel) - 8
    block = struct.pack('<9I',79,4,40000, 80,4,35003, 82,4,33002)
    if data[offset-12:offset+24] != block or data.count(block) != 1:
        raise ValueError('Unexpected accelerator list')
    struct.pack_into('<3I', data,offset,0xff,0,0)
    disable_printing(data, pe)


def disable_printing(data, pe):
    """Disable the native basic print shortcut and Blink window.print().

    Only for the unsigned, hash-checked 87.0.4280.141 images in brand.py.
    Newly created about:blank frames can print before printing.enabled
    reaches the renderer. Follow LocalDOMWindow::print's normal early return,
    before either scheduling a print on load or calling ChromeClient.Print.
    """
    if pe.FILE_HEADER.Machine == 0x8664:
        branch, accelerator = 0x45942a0, 0x8f54748
        guard = bytes.fromhex('7454 83795800 754e')
        epilogue = bytes.fromhex('4883c428 5f 5e c3')
    elif pe.FILE_HEADER.Machine == 0x14c:
        branch, accelerator = 0x3d8901c, 0x7d5da98
        guard = bytes.fromhex('744a 83793c00 7544')
        epilogue = bytes.fromhex('5e 5f 5d c20400')
    else:
        raise ValueError('Unsupported architecture')
    pos = pe.get_offset_from_rva(branch)
    end = pos + 2 + guard[1]
    body = data[pos:pos+256]
    # kDuring_Microtask_Print, kCrossOriginWindowPrint, kSameOriginIframeWindowPrint.
    if (not body.startswith(guard) or data[end:end+len(epilogue)] != epilogue or
            not all(struct.pack('<I',feature) in body for feature in (1336,1414,3154))):
        raise ValueError('Unexpected LocalDOMWindow::print implementation')
    # Ctrl+Shift+P (IDC_BASIC_PRINT), between AltGr+Left and Ctrl+Shift+Delete.
    offset = pe.get_offset_from_rva(accelerator)
    block = struct.pack('<9I',37,32,33000, 80,6,35007, 46,6,40013)
    if data[offset-12:offset+24] != block or data.count(block) != 1:
        raise ValueError('Unexpected basic print accelerator')
    # Reserved VK 0xff, with a distinct modifier from the former Ctrl+P slot.
    struct.pack_into('<3I',data,offset,0xff,6,0)
    data[pos] = 0xeb
