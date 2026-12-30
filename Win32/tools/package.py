"""Build a clean portable archive from pinned inputs, without copying user profiles."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

import pefile

from branding import brand_titles, brand_product_icons
from about_security import update as update_about_security
from native_home import install as install_home
from settings import customize_settings
from brand import brand, ROOT

ENGINE = '766262503bdf774beeb64965973e541314988c6a8e218789b8d65258f4e842b4'
FLASH = '2b37e916199e1ef8e8e76ed44da1c4aaa8b069f6a093cb6db5c021c83f9c5beb'
APP = 'FlashBrowser-1.0.1-Win32'
COMMANDS = {
    'Open SWF': '--open-swf',
}

def check(path, digest):
    with path.open('rb') as f:
        if hashlib.file_digest(f, 'sha256').hexdigest()!=digest:
            raise ValueError(f'Incorrect input file: {path}')

def unpack(archive, dest):
    check(archive, ENGINE)
    if shutil.which("7z"):
        subprocess.run(["7z","x",str(archive),"-o"+str(dest)], check=True)
    else:
        import libarchive
        with libarchive.file_reader(str(archive)) as entries:
            for item in entries:
                path = Path(item.pathname)
                if path.is_absolute() or ".." in path.parts or not (item.isfile or item.isdir):
                    raise ValueError("Invalid archive member")
                if item.isfile:
                    target = dest/path
                    target.parent.mkdir(parents=True,exist_ok=True)
                    with target.open('wb') as f:
                        for block in item.get_blocks():
                            f.write(block)

def check_launcher(path):
    """Reject the wrong Windows target and unbundled toolchain DLLs."""
    with pefile.PE(str(path), fast_load=True) as pe:
        if pe.FILE_HEADER.Machine != 0x14c:
            raise ValueError(f'Wrong launcher architecture: {path}')
        pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY[name] for name in
            ('IMAGE_DIRECTORY_ENTRY_IMPORT', 'IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT')])
        for table in ('DIRECTORY_ENTRY_IMPORT', 'DIRECTORY_ENTRY_DELAY_IMPORT'):
            for entry in getattr(pe, table, []):
                name = entry.dll.decode('ascii').lower()
                if name.startswith(('libunwind', 'libgcc_s', 'libwinpthread', 'libc++', 'libstdc++')):
                    raise ValueError(f'{path} imports {name}. Rebuild with static runtime libraries.')


def package(args):
    check_launcher(args.bin/'FlashBrowser.exe')
    check(args.plugin, FLASH)
    args.out.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=args.out.parent) as work:
        folder=Path(work)/APP
        folder.mkdir()
        unpack(args.engine,Path(work))
        runtime=folder/'Browser'
        (Path(work)/'Chrome-bin').rename(runtime)
        # The Win32-only distribution has no 64-bit Native Client host.
        for helper in ['nacl64.exe','nacl_irt_x86_64.nexe']:
            (runtime/'87.0.4280.141'/helper).unlink()
        brand(runtime/'chrome.exe')
        brand(runtime/'87.0.4280.141/chrome.dll')
        brand_titles(runtime/'87.0.4280.141/Locales')
        brand_product_icons(runtime/'87.0.4280.141', ROOT/'assets/icons')
        customize_settings(runtime/'87.0.4280.141/resources.pak')
        install_home(runtime/'87.0.4280.141/resources.pak')
        update_about_security(runtime/'87.0.4280.141')
        shutil.copyfile(args.bin/'FlashBrowser.exe',folder/'FlashBrowser.exe')
        shutil.copyfile(ROOT/'assets/icon.ico', folder/'FlashBrowser-Round.ico')
        (folder/'Plugins').mkdir()
        shutil.copyfile(args.plugin,folder/'Plugins/32bit.dll')
        (folder/'Extensions').mkdir()
        shutil.copyfile(ROOT/'Extensions-README.txt',folder/'Extensions/README.txt')
        for doc in ['START HERE.txt','CHROMIUM-LICENSE.txt','NOTICES.txt','portable.json']:
            shutil.copyfile(ROOT/doc,folder/doc)
        for name,command in COMMANDS.items():
            (folder/(name+'.cmd')).write_bytes(
                ('@echo off\r\nsetlocal DisableDelayedExpansion\r\n'
                 'start "" "%~dp0FlashBrowser.exe" '+command+'\r\n').encode('ascii'))
        zip_path=Path(work)/'portable.zip'
        with zipfile.ZipFile(zip_path,'w',zipfile.ZIP_DEFLATED,compresslevel=6) as z:
            for p in sorted(folder.rglob('*')):
                if p.is_file():
                    z.write(p,p.relative_to(work).as_posix())
        with zipfile.ZipFile(zip_path) as z:
            if z.testzip():
                raise ValueError("Archive validation failed")
        zip_path.replace(args.out)
    print(args.out.resolve())

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--engine',type=Path,required=True,help='Original chrome.nosync.7z')
    parser.add_argument('--plugin',type=Path,required=True,help='Adobe Flash Player 32.0.0.371 x86 PPAPI DLL')
    parser.add_argument('--bin',type=Path,default=ROOT/'target/release')
    parser.add_argument('--out',type=Path,default=ROOT/'dist/FlashBrowser-1.0.1-Portable-Win32.zip')
    package(parser.parse_args())
