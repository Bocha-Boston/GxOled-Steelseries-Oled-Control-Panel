//! "Start with Windows" (reworked in v0.7.0).
//!
//! Windows starts GxOled at sign-in when `HKCU\…\CurrentVersion\Run` has a `GxOled` value **and** Task Manager has
//! not disabled it. Task Manager keeps its own switch in `HKCU\…\Explorer\StartupApproved\Run`: a 12-byte binary
//! value whose first byte is even when the entry is enabled and odd when it is disabled; no value means enabled.
//!
//! Up to v0.6.2 GxOled looked at the `Run` value only. An entry disabled in Task Manager therefore showed as "on",
//! and switching it on again in GxOled changed nothing. Clicks made before the base station was found were queued
//! until it connected (several clicks could then flip the setting back), and an error from the settings window was
//! not shown. Now:
//! * the state shown is the state Windows uses (both keys),
//! * switching on writes the `Run` value and removes a "disabled" mark left by Task Manager,
//! * switching off removes the `Run` value (and Task Manager's mark, so nothing is left behind),
//! * every change is read back, and the result, not the click, decides what the switch shows,
//! * the setting is handled immediately, base station or not.

/// `true` when Task Manager's StartupApproved data (first byte even) lets the entry start.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn approved_allows_start(data: Option<&[u8]>) -> bool {
    match data {
        None => true,
        Some([]) => true,
        Some([first, ..]) => first % 2 == 0,
    }
}

/// The program a startup command launches: the quoted path at its start, or an unquoted path up to ".exe".
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn command_target(command: &str) -> Option<std::path::PathBuf> {
    let command = command.trim_matches('\0').trim();
    if let Some(rest) = command.strip_prefix('"') {
        let path = &rest[..rest.find('"')?];
        return (!path.is_empty()).then(|| std::path::PathBuf::from(path));
    }
    let end = command.to_ascii_lowercase().find(".exe")? + ".exe".len();
    Some(std::path::PathBuf::from(&command[..end]))
}

#[cfg(target_os = "windows")]
pub use imp::*;

#[cfg(target_os = "windows")]
mod imp {
    use super::{approved_allows_start, command_target};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE,
        REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };

    /// The two registry keys (under HKEY_CURRENT_USER). Tests use their own scratch keys.
    pub struct Keys {
        pub run: &'static str,
        pub approved: &'static str,
    }

    const REAL: Keys = Keys {
        run: r"Software\Microsoft\Windows\CurrentVersion\Run",
        approved: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
    };
    const NAME: &str = "GxOled";
    /// Name used by the upstream-branded app; migrated once to `NAME`.
    const LEGACY_NAME: &str = "ggoled_app";
    const ERROR_FILE_NOT_FOUND: u32 = 2;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    struct Key(HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            unsafe { RegCloseKey(self.0) };
        }
    }

    /// `Ok(None)` when the key does not exist.
    fn open(path: &str, access: u32) -> anyhow::Result<Option<Key>> {
        let mut key = std::ptr::null_mut();
        let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, access, &mut key) };
        match status {
            0 => Ok(Some(Key(key))),
            ERROR_FILE_NOT_FOUND => Ok(None),
            _ => anyhow::bail!("Could not open the Windows startup settings (error {status})"),
        }
    }

    /// Raw data and type of a value (bounded to 64 KiB); `None` when it does not exist.
    fn read(path: &str, name: &str) -> anyhow::Result<Option<(u32, Vec<u8>)>> {
        let Some(key) = open(path, KEY_QUERY_VALUE)? else { return Ok(None) };
        let name = wide(name);
        let mut kind = 0u32;
        let mut len = 0u32;
        let status = unsafe { RegQueryValueExW(key.0, name.as_ptr(), std::ptr::null(), &mut kind, std::ptr::null_mut(), &mut len) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != 0 {
            anyhow::bail!("Could not read the Windows startup settings (error {status})");
        }
        // Registry data is untrusted input: bound the allocation.
        if len > 64 * 1024 {
            return Ok(None);
        }
        let mut data = vec![0u8; len as usize];
        let status = unsafe { RegQueryValueExW(key.0, name.as_ptr(), std::ptr::null(), &mut kind, data.as_mut_ptr(), &mut len) };
        if status != 0 || len as usize > data.len() {
            return Ok(None);
        }
        data.truncate(len as usize);
        Ok(Some((kind, data)))
    }

    /// The command stored under `Run` for `name` (`REG_SZ` or `REG_EXPAND_SZ`).
    fn run_command(keys: &Keys, name: &str) -> anyhow::Result<Option<String>> {
        let Some((kind, data)) = read(keys.run, name)? else { return Ok(None) };
        if (kind != REG_SZ && kind != REG_EXPAND_SZ) || data.len() % 2 != 0 {
            return Ok(None);
        }
        let units: Vec<u16> = data.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        let text = String::from_utf16_lossy(&units);
        let text = text.trim_matches('\0').trim();
        Ok((!text.is_empty()).then(|| text.to_owned()))
    }

    /// Task Manager's mark. A key that cannot be read counts as "no mark" (Windows then starts the entry), so a
    /// locked StartupApproved key cannot freeze the switch.
    fn approved_data(keys: &Keys, name: &str) -> anyhow::Result<Option<Vec<u8>>> {
        let data = match read(keys.approved, name) {
            Ok(data) => data,
            Err(error) => {
                eprintln!("Task Manager's startup mark could not be read: {error}");
                None
            }
        };
        Ok(data.filter(|(kind, _)| *kind == REG_BINARY).map(|(_, data)| data))
    }

    fn delete(path: &str, name: &str) -> anyhow::Result<()> {
        let Some(key) = open(path, KEY_SET_VALUE)? else { return Ok(()) };
        let status = unsafe { RegDeleteValueW(key.0, wide(name).as_ptr()) };
        if status != 0 && status != ERROR_FILE_NOT_FOUND {
            anyhow::bail!("Could not change the Windows startup settings (error {status})");
        }
        Ok(())
    }

    fn write_run_value(keys: &Keys) -> anyhow::Result<()> {
        let exe = std::env::current_exe()?;
        // Native UTF-16, quoted: a lossy UTF-8 round trip could corrupt unusual paths.
        let mut command: Vec<u16> = vec![u16::from(b'"')];
        command.extend(exe.as_os_str().encode_wide());
        command.push(u16::from(b'"'));
        command.push(0);
        let bytes: Vec<u8> = command.iter().flat_map(|u| u.to_le_bytes()).collect();
        let mut key = std::ptr::null_mut();
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wide(keys.run).as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut key,
                std::ptr::null_mut(),
            )
        };
        if status != 0 {
            anyhow::bail!("Could not open the Windows startup settings (error {status})");
        }
        let key = Key(key);
        let status = unsafe { RegSetValueExW(key.0, wide(NAME).as_ptr(), 0, REG_SZ, bytes.as_ptr(), bytes.len() as u32) };
        if status != 0 {
            anyhow::bail!("Could not enable Windows startup (error {status})");
        }
        Ok(())
    }

    /// What Windows will do at the next sign-in: the `Run` value exists and Task Manager allows it.
    pub fn enabled() -> anyhow::Result<bool> {
        enabled_in(&REAL)
    }

    /// Switch it on or off and return the state Windows reports afterwards.
    pub fn set(on: bool) -> anyhow::Result<bool> {
        set_in(&REAL, on)
    }

    /// Run once at start-up: migrate the upstream-branded entry and repoint an entry whose program was moved or
    /// deleted. Returns the state to show.
    pub fn prepare() -> anyhow::Result<bool> {
        prepare_in(&REAL)
    }

    pub fn enabled_in(keys: &Keys) -> anyhow::Result<bool> {
        Ok(run_command(keys, NAME)?.is_some() && approved_allows_start(approved_data(keys, NAME)?.as_deref()))
    }

    pub fn set_in(keys: &Keys, on: bool) -> anyhow::Result<bool> {
        if on {
            write_run_value(keys)?;
            // Task Manager's "disabled" would keep the entry from starting; switching on in GxOled is the user's
            // explicit wish to start it, so the mark is removed (no value = enabled).
            if !approved_allows_start(approved_data(keys, NAME)?.as_deref()) {
                delete(keys.approved, NAME)?;
            }
        } else {
            delete(keys.run, NAME)?;
            // Tidy-up only: without the Run value nothing starts, whatever the mark says.
            if let Err(error) = delete(keys.approved, NAME) {
                eprintln!("Could not remove Task Manager's startup mark: {error}");
            }
            // An entry of the upstream-branded app would start GxOled's predecessor (or be migrated back).
            delete(keys.run, LEGACY_NAME)?;
        }
        let now = enabled_in(keys)?;
        if now != on {
            anyhow::bail!(if on {
                "Windows did not keep the startup entry (a security program may block changes to it)."
            } else {
                "Windows did not remove the startup entry (a security program may block changes to it)."
            });
        }
        Ok(now)
    }

    pub fn prepare_in(keys: &Keys) -> anyhow::Result<bool> {
        if run_command(keys, LEGACY_NAME)?.is_some() {
            // Keep the user's choice under the new name, then remove the old one. If the removal fails the old
            // value is left alone, but GxOled's own value is not recreated on every start (that used to make the
            // setting impossible to switch off).
            if run_command(keys, NAME)?.is_none() {
                write_run_value(keys)?;
            }
            if let Err(error) = delete(keys.run, LEGACY_NAME) {
                eprintln!("Could not remove the legacy startup entry: {error}");
            }
        }
        // An entry pointing at a copy that no longer exists (an update unpacked elsewhere) would show "on" while
        // nothing starts. An entry whose program still exists - another copy kept on purpose - is left alone.
        if let Some(command) = run_command(keys, NAME)? {
            if command_target(&command).is_some_and(|target| !target.exists()) {
                if let Err(error) = write_run_value(keys) {
                    eprintln!("Could not repair the Windows startup entry: {error}");
                }
            }
        }
        enabled_in(keys)
    }

    #[cfg(test)]
    pub(super) mod scratch {
        //! Scratch keys under `HKCU\Software\GxOled-tests` (never the real startup keys), and raw writes that
        //! imitate what Task Manager and older versions leave behind.
        use super::*;
        use windows_sys::Win32::System::Registry::RegDeleteTreeW;

        pub const KEYS: Keys = Keys {
            run: r"Software\GxOled-tests\Run",
            approved: r"Software\GxOled-tests\StartupApproved\Run",
        };

        pub fn write_raw(path: &str, name: &str, kind: u32, data: &[u8]) {
            let mut key = std::ptr::null_mut();
            let status = unsafe {
                RegCreateKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, std::ptr::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, std::ptr::null(), &mut key, std::ptr::null_mut())
            };
            assert_eq!(status, 0);
            let key = Key(key);
            let status = unsafe { RegSetValueExW(key.0, wide(name).as_ptr(), 0, kind, data.as_ptr(), data.len() as u32) };
            assert_eq!(status, 0);
        }

        pub fn utf16(text: &str) -> Vec<u8> {
            text.encode_utf16().chain(std::iter::once(0)).flat_map(|u| u.to_le_bytes()).collect()
        }

        pub fn clear() {
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(r"Software\GxOled-tests").as_ptr()) };
        }

        pub fn exists(path: &str, name: &str) -> bool {
            read(path, name).ok().flatten().is_some()
        }

        pub const LEGACY: &str = LEGACY_NAME;
        pub const OWN: &str = NAME;
    }
}

#[cfg(test)]
mod tests {
    use super::{approved_allows_start, command_target};
    use std::path::PathBuf;

    #[test]
    fn task_manager_marks_are_read_like_windows_does() {
        assert!(approved_allows_start(None), "no mark = enabled");
        assert!(approved_allows_start(Some(&[])));
        assert!(approved_allows_start(Some(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(approved_allows_start(Some(&[6, 0, 0, 0])));
        assert!(!approved_allows_start(Some(&[3, 0, 0, 0, 0x12, 0x34, 0, 0, 0, 0, 0, 0])), "disabled in Task Manager");
        assert!(!approved_allows_start(Some(&[7])));
        assert!(!approved_allows_start(Some(&[1])));
    }

    #[test]
    fn the_program_of_a_startup_command_is_found() {
        assert_eq!(command_target(r#""C:\Apps\GxOled.exe""#), Some(PathBuf::from(r"C:\Apps\GxOled.exe")));
        assert_eq!(command_target(r#""C:\My Apps\gx.exe" --tray"#), Some(PathBuf::from(r"C:\My Apps\gx.exe")));
        assert_eq!(command_target(r"C:\Apps\GxOled.EXE --x"), Some(PathBuf::from(r"C:\Apps\GxOled.EXE")));
        assert_eq!(command_target(""), None);
        assert_eq!(command_target(r#""""#), None);
        assert_eq!(command_target("no program here"), None);
    }
}

/// The real Win32 registry calls, on scratch keys (Windows CI).
#[cfg(all(test, target_os = "windows"))]
mod registry_tests {
    use super::imp::{enabled_in, prepare_in, scratch, set_in};
    use windows_sys::Win32::System::Registry::{REG_BINARY, REG_EXPAND_SZ};

    /// The tests share one scratch key: one at a time.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn switching_on_and_off_follows_both_keys() {
        let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        scratch::clear();
        let k = &scratch::KEYS;
        assert!(!enabled_in(k).unwrap(), "nothing there: off");
        assert!(set_in(k, true).unwrap());
        assert!(enabled_in(k).unwrap());
        // Task Manager disables it: GxOled must show "off" now, not "on".
        scratch::write_raw(k.approved, scratch::OWN, REG_BINARY, &[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(!enabled_in(k).unwrap(), "disabled in Task Manager");
        // Switching on in GxOled removes the mark, so Windows really starts it again.
        assert!(set_in(k, true).unwrap());
        assert!(!scratch::exists(k.approved, scratch::OWN));
        // Switching off removes everything (also an enabled mark Task Manager may have written).
        scratch::write_raw(k.approved, scratch::OWN, REG_BINARY, &[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(!set_in(k, false).unwrap());
        assert!(!scratch::exists(k.run, scratch::OWN) && !scratch::exists(k.approved, scratch::OWN));
        // Off stays off over a restart of GxOled.
        assert!(!prepare_in(k).unwrap());
        scratch::clear();
    }

    #[test]
    fn an_expandable_string_entry_counts_and_a_legacy_entry_is_migrated_once() {
        let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        scratch::clear();
        let k = &scratch::KEYS;
        let exe = std::env::current_exe().unwrap();
        scratch::write_raw(k.run, scratch::OWN, REG_EXPAND_SZ, &scratch::utf16(&format!("\"{}\"", exe.display())));
        assert!(enabled_in(k).unwrap(), "REG_EXPAND_SZ is read as on");
        assert!(!set_in(k, false).unwrap());
        // The upstream-branded app's entry: migrated to GxOled's name and removed.
        scratch::write_raw(k.run, scratch::LEGACY, windows_sys::Win32::System::Registry::REG_SZ, &scratch::utf16(&format!("\"{}\"", exe.display())));
        assert!(prepare_in(k).unwrap());
        assert!(!scratch::exists(k.run, scratch::LEGACY));
        // Switched off afterwards, nothing brings it back on the next start.
        assert!(!set_in(k, false).unwrap());
        assert!(!prepare_in(k).unwrap());
        scratch::clear();
    }

    #[test]
    fn an_entry_pointing_at_a_deleted_copy_is_repointed_at_this_one() {
        let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        scratch::clear();
        let k = &scratch::KEYS;
        scratch::write_raw(k.run, scratch::OWN, windows_sys::Win32::System::Registry::REG_SZ, &scratch::utf16(r#""C:\nowhere\old\gxoled.exe""#));
        assert!(prepare_in(k).unwrap());
        scratch::clear();
    }
}
