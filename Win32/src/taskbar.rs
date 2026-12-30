//! The process owning the Chromium windows is a child of the portable launcher.
//! Give Explorer the launcher's relaunch command, icon and per-folder identity.
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle},
        process::ExitStatusExt,
    },
    path::Path,
    process::{Child, ExitStatus},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{w, Interface, Result, GUID, HSTRING, PROPVARIANT},
    Win32::{
        Foundation::{BOOL, HWND, LPARAM},
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile,
                StructuredStorage::{PropVariantChangeType, PVCHF_DEFAULT},
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
            },
            Variant::VT_LPWSTR,
        },
        UI::{
            Shell::{
                IShellLinkW,
                PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY},
                SetCurrentProcessExplicitAppUserModelID, ShellLink,
                SHChangeNotify, SHCNE_UPDATEITEM, SHCNF_PATHW,
            },
            WindowsAndMessaging::{
                EnumWindows, GetClassNameW, GetWindow, GetWindowThreadProcessId, IsWindowVisible,
                GW_OWNER,
            },
        },
    },
};
use windows_sys::Win32::{
    Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{
        GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    },
    UI::WindowsAndMessaging::{FindWindowExW, HWND_MESSAGE},
};

// System.AppUserModel properties from propkey.h. Their canonical type is LPWSTR.
const fn key(pid: u32) -> PROPERTYKEY {
    PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid,
    }
}
const COMMAND: PROPERTYKEY = key(2);
const ICON: PROPERTYKEY = key(3);
const NAME: PROPERTYKEY = key(4);
const ID: PROPERTYKEY = key(5);

fn wide_value(value: &str) -> Result<PROPVARIANT> {
    let mut wide = PROPVARIANT::default();
    unsafe {
        PropVariantChangeType(
            &mut wide,
            &PROPVARIANT::from(value),
            PVCHF_DEFAULT,
            VT_LPWSTR,
        )?;
        Ok(wide)
    }
}
fn property(store: &IPropertyStore, key: &PROPERTYKEY, value: &str) -> Result<()> {
    unsafe { store.SetValue(key, &wide_value(value)?) }
}

pub struct Shell {
    id: String,
    exe: String,
    icon: String,
}

impl Shell {
    pub fn start(root: &Path) -> Option<Self> {
        let exe = root.join("FlashBrowser.exe").to_str()?.to_owned();
        let hash = format!("{:x}", Sha256::digest(exe.to_lowercase().as_bytes()));
        // Give the round icon a new shell identity even if the folder was reused.
        let id = format!("FlashBrowser.Portable.Round.{}", &hash[..16]);
        let path = root.join("FlashBrowser-Round.ico");
        let icon = if path.is_file() {
            path.to_str()?.to_owned()
        } else {
            exe.clone()
        };
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
            let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(&id));
        }
        let shell = Self { id, exe, icon };
        // A pinned copy of this shortcut works even on shells that decline to
        // honor window-level relaunch metadata. Never edit existing taskbar pins.
        let _ = shell.shortcut(root);
        Some(shell)
    }

    fn shortcut(&self, root: &Path) -> Result<()> {
        let exe = HSTRING::from(&self.exe);
        let dest = root.join("Flash Browser.lnk");
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&exe)?;
            link.SetWorkingDirectory(&HSTRING::from(root.as_os_str()))?;
            link.SetIconLocation(&HSTRING::from(&self.icon), 0)?;
            link.SetDescription(w!("Flash Browser"))?;
            if let Ok(store) = link.cast::<IPropertyStore>() {
                // Some compatibility layers support links but not shell properties.
                if property(&store, &ID, &self.id).is_ok() {
                    let _ = store.Commit();
                }
            }
            let file: IPersistFile = link.cast()?;
            // Regenerate in the portable directory so moving the whole bundle
            // updates the absolute path. Replace the link, never follow a symlink.
            let tmp = tempfile::tempdir_in(root)?;
            let name = tmp.path().join("Flash Browser.lnk");
            file.Save(&HSTRING::from(name.as_os_str()), true)?;
            std::fs::rename(name, &dest)?;
            // Refresh just our two Explorer entries, without resetting the icon cache.
            for path in [Path::new(&self.exe), dest.as_path()] {
                let wide = HSTRING::from(path.as_os_str());
                SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(wide.as_ptr().cast()), None);
            }
            Ok(())
        }
    }

    fn set_window(&self, hwnd: HWND) -> Result<()> {
        unsafe {
            let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd)?;
            let command = format!(r#""{}""#, self.exe);
            let icon = format!("{},0", self.icon);
            // Avoid refreshing Explorer when the window already matches.
            if store
                .GetValue(&ID)
                .is_ok_and(|id| Some(id) == wide_value(&self.id).ok())
                && store
                    .GetValue(&ICON)
                    .is_ok_and(|value| Some(value) == wide_value(&icon).ok())
                && store
                    .GetValue(&COMMAND)
                    .is_ok_and(|cmd| Some(cmd) == wide_value(&command).ok())
            {
                return Ok(());
            }
            // Explorer reads the relaunch fields when the AppUserModelID is set.
            property(&store, &COMMAND, &command)?;
            property(&store, &ICON, &icon)?;
            property(&store, &NAME, &format!("@{},-101", self.exe))?;
            property(&store, &ID, &self.id)?;
            store.Commit()
        }
    }

    pub fn wait(&self, child: &mut Child) -> io::Result<ExitStatus> {
        let root = Path::new(&self.exe).parent().unwrap();
        let profile = root.join("Data").join("User Data");
        let title = profile
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>();
        let mut pid = child.id();
        let mut next: Option<OwnedHandle> = None;
        loop {
            let process = next
                .as_ref()
                .map(AsHandle::as_handle)
                .unwrap_or_else(|| child.as_handle());
            let (status, owned_windows) = self.watch(pid, process)?;
            // A second launcher forwarding a URL to an existing session has no
            // windows. It must exit instead of becoming a second watcher.
            if !status.success() || !owned_windows || !restarting(&profile) {
                return Ok(status);
            }
            // Chromium launches its own replacement. Never start another copy
            // or rewrite the profile while it is restoring the session.
            let start = Instant::now();
            loop {
                if let Some((new_pid, handle)) = replacement(root, &title, pid) {
                    pid = new_pid;
                    next = Some(handle);
                    break;
                }
                // Slow disks and emulated 32-bit systems may need over 20s before
                // the singleton is available. Only confirmed restarts reach this wait.
                if start.elapsed() >= Duration::from_secs(120) {
                    return Ok(status);
                }
                thread::sleep(Duration::from_millis(75));
            }
        }
    }

    fn watch(&self, pid: u32, process: BorrowedHandle<'_>) -> io::Result<(ExitStatus, bool)> {
        // Start with an empty HWND cache for every process, even if Windows
        // immediately reuses a window handle from the previous browser.
        let mut scan = Scan {
            pid,
            windows: Vec::new(),
        };
        let mut seen = Vec::new();
        let mut owned_windows = false;
        let mut refresh = Instant::now();
        let mut interval = Duration::from_millis(800);
        loop {
            scan.windows.clear();
            // EnumWindows is synchronous. The pointer is valid for this call only.
            unsafe {
                let _ = EnumWindows(Some(collect), LPARAM((&mut scan as *mut Scan) as isize));
            }
            if !owned_windows && !scan.windows.is_empty() {
                owned_windows = true;
                refresh = Instant::now();
            }
            // Chromium can update shell properties just after showing a
            // restored window. Recheck early, then at the normal interval.
            if owned_windows && refresh.elapsed() >= interval {
                seen.clear();
                refresh = Instant::now();
                interval = Duration::from_secs(10);
            }
            for &hwnd in scan.windows.iter().filter(|h| !seen.contains(*h)) {
                let _ = self.set_window(hwnd);
            }
            std::mem::swap(&mut scan.windows, &mut seen);
            let delay = if owned_windows { 400 } else { 75 };
            unsafe {
                match WaitForSingleObject(process.as_raw_handle(), delay) {
                    WAIT_TIMEOUT => continue,
                    WAIT_OBJECT_0 => {
                        let mut code = 0;
                        if GetExitCodeProcess(process.as_raw_handle(), &mut code) == 0 {
                            return Err(io::Error::last_os_error());
                        }
                        return Ok((ExitStatus::from_raw(code), owned_windows));
                    }
                    _ => return Err(io::Error::last_os_error()),
                }
            }
        }
    }
}

fn restarting(profile: &Path) -> bool {
    std::fs::read(profile.join("Local State"))
        .ok()
        .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
        .is_some_and(|state| {
            state.pointer("/was/restarted").and_then(|v| v.as_bool()) == Some(true)
        })
}

// Chromium 87 uses a message-only window titled with the full user-data
// directory as its per-profile singleton (chrome_process_finder.cc).
fn replacement(root: &Path, title: &[u16], previous: u32) -> Option<(u32, OwnedHandle)> {
    let mut pid = 0;
    let hwnd = unsafe {
        FindWindowExW(
            HWND_MESSAGE,
            std::ptr::null_mut(),
            windows_sys::w!("Chrome_MessageWindow"),
            title.as_ptr(),
        )
    };
    if hwnd.is_null() {
        return None;
    }
    unsafe {
        GetWindowThreadProcessId(HWND(hwnd), Some(&mut pid));
    }
    if pid == 0 || pid == previous {
        return None;
    }
    let raw = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if raw.is_null() {
        return None;
    }
    // This handle pins the process identity until it exits, even across
    // multiple language changes. No write or termination rights are needed.
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut image = vec![0u16; 32768];
    let mut len = image.len() as u32;
    if unsafe { QueryFullProcessImageNameW(raw, 0, image.as_mut_ptr(), &mut len) } == 0 {
        return None;
    }
    let actual = std::fs::canonicalize(OsString::from_wide(&image[..len as usize])).ok()?;
    let expected = root
        .join("Browser")
        .join("chrome.exe")
        .canonicalize()
        .ok()?;
    if actual != expected {
        return None;
    }
    Some((pid, handle))
}

impl Drop for Shell {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
struct Scan {
    pid: u32,
    windows: Vec<HWND>,
}

unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
    let scan = &mut *(data.0 as *mut Scan);
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == scan.pid && IsWindowVisible(hwnd).as_bool() && GetWindow(hwnd, GW_OWNER).is_err() {
        let mut class = [0; 64];
        let length = GetClassNameW(hwnd, &mut class);
        if class[..length as usize]
            .iter()
            .copied()
            .eq("Chrome_WidgetWin_1".encode_utf16())
        {
            scan.windows.push(hwnd);
        }
    }
    BOOL(1)
}
