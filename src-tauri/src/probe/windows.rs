//! Windows probes start suspended and enter a kill-on-close Job before executing.
use super::{bounded_read, Output};
use std::ffi::OsStr;
use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::time::Duration;
use windows_sys::Win32::{
    Foundation::{SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT, WAIT_OBJECT_0},
    Security::SECURITY_ATTRIBUTES,
    System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        },
        Pipes::CreatePipe,
        Threading::{
            CreateProcessW, GetExitCodeProcess, ResumeThread, TerminateProcess,
            WaitForSingleObject, CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT,
            PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOW,
        },
    },
};

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(Some(0)).collect()
}

// Microsoft CRT argv quoting. This command line is passed directly to CreateProcess,
// never to cmd.exe or PowerShell. Restrict the application itself to an absolute EXE.
fn quote(value: &OsStr) -> Vec<u16> {
    let mut result = vec![34];
    let mut slashes = 0;
    for c in value.encode_wide() {
        if c == 92 {
            slashes += 1;
            continue;
        }
        result.extend(std::iter::repeat_n(
            92,
            if c == 34 { slashes * 2 + 1 } else { slashes },
        ));
        slashes = 0;
        result.push(c);
    }
    result.extend(std::iter::repeat_n(92, slashes * 2));
    result.push(34);
    result
}

unsafe fn owned(handle: HANDLE) -> OwnedHandle {
    // Callers have just obtained a fresh, valid, uniquely owned Win32 handle.
    unsafe { OwnedHandle::from_raw_handle(handle.cast()) }
}
fn pipe() -> Result<(File, OwnedHandle), &'static str> {
    let mut read = std::ptr::null_mut();
    let mut write = std::ptr::null_mut();
    let attrs = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: 1,
    };
    unsafe {
        if CreatePipe(&mut read, &mut write, &attrs, 0) == 0 {
            return Err("No se pudo crear la tubería de la sonda.");
        }
        let reader = owned(read);
        let writer = owned(write);
        if SetHandleInformation(read, HANDLE_FLAG_INHERIT, 0) == 0 {
            return Err("No se pudo proteger la tubería de la sonda.");
        }
        Ok((File::from(reader), writer))
    }
}

pub fn run(path: &Path, args: &[&str], timeout: Duration) -> Result<Output, &'static str> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err("Selecciona un ejecutable .exe con ruta absoluta.");
    }
    if path.as_os_str().encode_wide().any(|c| c == 0) || args.iter().any(|a| a.contains('\0')) {
        return Err("Argumentos de sonda inválidos.");
    }
    let application = wide(path.as_os_str());
    let mut command = quote(path.as_os_str());
    for arg in args {
        command.push(32);
        command.extend(quote(OsStr::new(arg)));
    }
    command.push(0);
    // Deliberately no HOME, credentials, language loaders or inherited user PATH.
    let system_root = std::env::var_os("SystemRoot").ok_or("No se encontró Windows.")?;
    let root = Path::new(&system_root);
    if !root.is_absolute() {
        return Err("La carpeta de Windows no es absoluta.");
    }
    let cwd = wide(root.as_os_str());
    let env = format!("LC_ALL=C\0SystemRoot={}\0\0", root.display())
        .encode_utf16()
        .collect::<Vec<_>>();
    let (stdout, out_write) = pipe()?;
    let (stderr, err_write) = pipe()?;
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return Err("No se pudo aislar la sonda de Windows.");
        }
        let job = owned(job);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job.as_raw_handle().cast(),
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&limits) as u32,
        ) == 0
        {
            return Err("No se pudo limitar la sonda de Windows.");
        }
        let mut startup: STARTUPINFOW = std::mem::zeroed();
        startup.cb = std::mem::size_of_val(&startup) as u32;
        startup.dwFlags = STARTF_USESTDHANDLES;
        startup.hStdOutput = out_write.as_raw_handle().cast();
        startup.hStdError = err_write.as_raw_handle().cast();
        let mut info: PROCESS_INFORMATION = std::mem::zeroed();
        if CreateProcessW(
            application.as_ptr(),
            command.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            CREATE_SUSPENDED | CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT,
            env.as_ptr().cast(),
            cwd.as_ptr(),
            &startup,
            &mut info,
        ) == 0
        {
            return Err("No se pudo ejecutar la sonda. Comprueba permisos y arquitectura.");
        }
        let process = owned(info.hProcess);
        let thread = owned(info.hThread);
        if AssignProcessToJobObject(job.as_raw_handle().cast(), info.hProcess) == 0
            || ResumeThread(info.hThread) == u32::MAX
        {
            TerminateProcess(info.hProcess, 1);
            return Err("No se pudo iniciar la sonda dentro del aislamiento de Windows.");
        }
        drop(thread);
        drop(out_write);
        drop(err_write);
        let stdout = std::thread::spawn(move || bounded_read(stdout));
        let stderr = std::thread::spawn(move || bounded_read(stderr));
        let wait = WaitForSingleObject(
            info.hProcess,
            timeout.as_millis().min(u32::MAX as u128 - 1) as u32,
        );
        let mut code = 0;
        let success = wait == WAIT_OBJECT_0 && GetExitCodeProcess(info.hProcess, &mut code) != 0;
        // Kills descendants too, including any child retaining a stdout/stderr pipe.
        drop(job);
        drop(process);
        let stdout = stdout.join().unwrap_or_default();
        let stderr = stderr.join().unwrap_or_default();
        if !success {
            return Err("La sonda superó el tiempo permitido o no pudo completarse.");
        }
        Ok(Output {
            code: Some(code as i32),
            stdout,
            stderr,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_relative_paths_and_shell_scripts() {
        for file in [Path::new("node.exe"), Path::new("C:\\Tools\\node.cmd")] {
            assert!(run(file, &[], Duration::from_secs(1)).is_err());
        }
    }
    #[test]
    fn windows_probe_bounds_output_and_terminates_inherited_pipes() {
        let exe = std::env::current_exe().unwrap();
        let start = std::time::Instant::now();
        let result = run(
            &exe,
            &[
                "--exact",
                "probe::windows::tests::fixture_descendant",
                "--ignored",
                "--nocapture",
            ],
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(result.code, Some(0));
        assert!(result.stdout.len() <= 16384);
        assert!(start.elapsed() < Duration::from_secs(5));
        let start = std::time::Instant::now();
        assert!(run(
            &exe,
            &[
                "--exact",
                "probe::windows::tests::fixture_hang",
                "--ignored",
                "--nocapture"
            ],
            Duration::from_millis(200)
        )
        .is_err());
        assert!(start.elapsed() < Duration::from_secs(3));
    }
    #[test]
    #[ignore = "internal probe fixture"]
    fn fixture_descendant() {
        let _child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "probe::windows::tests::fixture_hang",
                "--ignored",
                "--nocapture",
            ])
            .spawn()
            .unwrap();
        use std::io::Write;
        let _ = std::io::stdout().write_all(&vec![b'x'; 40000]);
    }
    #[test]
    #[ignore = "internal probe fixture"]
    fn fixture_hang() {
        std::thread::sleep(Duration::from_secs(30));
    }
}
