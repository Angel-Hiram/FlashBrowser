#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod taskbar;
use anyhow::{Context, Result};
use flash_browser::browser::{self, Config};
use std::{env, ffi::OsString, fs, path::PathBuf};

fn run(root: PathBuf, args: Vec<OsString>, verify: bool) -> Result<()> {
    let cfg = Config::load(&root)?;
    browser::check(&root, &cfg, verify)?;
    if verify {
        let data = root.join("Data");
        fs::create_dir_all(&data)?;
        let report=format!("Chromium {} files verified\r\nFlash Player {} PPAPI x86 {}\r\n{} portable extensions selected\r\n",
            browser::CHROMIUM,browser::FLASH,if cfg.flash{"verified"}else{"disabled"},flash_browser::extensions::scan(&root)?.len());
        fs::write(data.join("verification.txt"), report)?;
        return Ok(());
    }
    let mut cmd = browser::launch_plan(&root, &cfg, &args)?;
    #[cfg(windows)]
    let shell = taskbar::Shell::start(&root);
    let mut child = cmd.spawn().context("Chromium could not start")?;
    #[cfg(windows)]
    let status = match shell {
        Some(shell) => shell.wait(&mut child)?,
        None => child.wait()?,
    };
    #[cfg(not(windows))]
    let status = child.wait()?;
    anyhow::ensure!(
        status.success(),
        "Chromium exited with {status}. Close other copies and try again."
    );
    Ok(())
}
fn main() -> Result<()> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let verify = args.len() == 1 && args[0] == "--verify";
    let root = env::current_exe()?
        .parent()
        .context("Missing application folder")?
        .to_owned();
    if let Err(e) = run(root, args, verify) {
        #[cfg(windows)]
        if !verify {
            flash_browser::win::error(&format!("{e:#}"));
        }
        return Err(e);
    }
    Ok(())
}
