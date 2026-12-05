//! Windows probes start suspended and enter a kill-on-close Job before executing.
use super::{bounded_read, Output};
use std::ffi::OsStr;
use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::time::Duration;
use windows_sys::Win32::{
    Foundation::{
        SetHandleInformation, GENERIC_READ, HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE,
        WAIT_OBJECT_0, WAIT_TIMEOUT,
    },
    Security::SECURITY_ATTRIBUTES,
    Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    },
    System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        },
        Pipes::CreatePipe,
        Threading::{
            CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
            InitializeProcThreadAttributeList, ResumeThread, TerminateProcess,
            UpdateProcThreadAttribute, WaitForSingleObject, CREATE_NO_WINDOW, CREATE_SUSPENDED,
            CREATE_UNICODE_ENVIRONMENT, EXTENDED_STARTUPINFO_PRESENT, PROCESS_INFORMATION,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST, STARTF_USESTDHANDLES, STARTUPINFOEXW,
        },
    },
};

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(Some(0)).collect()
}

struct Attributes(Vec<usize>);
impl Attributes {
    unsafe fn new(handles: &mut [HANDLE]) -> Result<Self, &'static str> {
        unsafe {
            let mut bytes = 0;
            InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut bytes);
            if bytes == 0 {
                return Err("No se pudo preparar el aislamiento de canales.");
            }
            let mut storage = vec![0usize; bytes.div_ceil(std::mem::size_of::<usize>())];
            if InitializeProcThreadAttributeList(storage.as_mut_ptr().cast(), 1, 0, &mut bytes) == 0
            {
                return Err("No se pudo preparar el aislamiento de canales.");
            }
            let mut attributes = Self(storage);
            if UpdateProcThreadAttribute(
                attributes.0.as_mut_ptr().cast(),
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_mut_ptr().cast(),
                std::mem::size_of_val(handles),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ) == 0
            {
                return Err("No se pudieron aislar los canales de la sonda.");
            }
            Ok(attributes)
        }
    }
}
impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe {
            DeleteProcThreadAttributeList(self.0.as_mut_ptr().cast());
        }
    }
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
        let security = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: 1,
        };
        let null_name = wide(OsStr::new("NUL"));
        let stdin = CreateFileW(
            null_name.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            &security,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        );
        if stdin == INVALID_HANDLE_VALUE {
            return Err("No se pudo preparar la entrada de la sonda.");
        }
        let stdin = owned(stdin);
        let mut handles = [
            out_write.as_raw_handle().cast(),
            err_write.as_raw_handle().cast(),
            stdin.as_raw_handle().cast(),
        ];
        let mut attributes = Attributes::new(&mut handles)?;
        let mut startup: STARTUPINFOEXW = std::mem::zeroed();
        startup.StartupInfo.cb = std::mem::size_of_val(&startup) as u32;
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.StartupInfo.hStdInput = stdin.as_raw_handle().cast();
        startup.StartupInfo.hStdOutput = out_write.as_raw_handle().cast();
        startup.StartupInfo.hStdError = err_write.as_raw_handle().cast();
        startup.lpAttributeList = attributes.0.as_mut_ptr().cast();
        let mut info: PROCESS_INFORMATION = std::mem::zeroed();
        if CreateProcessW(
            application.as_ptr(),
            command.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            CREATE_SUSPENDED
                | CREATE_NO_WINDOW
                | CREATE_UNICODE_ENVIRONMENT
                | EXTENDED_STARTUPINFO_PRESENT,
            env.as_ptr().cast(),
            cwd.as_ptr(),
            &startup.StartupInfo,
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
        drop(attributes);
        drop(stdin);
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
            return Err(if wait == WAIT_TIMEOUT {
                "La sonda superó el tiempo permitido. Vuelve a revisar la instalación."
            } else {
                "Windows no pudo comprobar el resultado de la sonda."
            });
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
    fn quotes_native_arguments_without_changing_backslashes_or_quotes() {
        assert_eq!(
            String::from_utf16(&quote(OsStr::new("José Smith"))).unwrap(),
            "\"José Smith\""
        );
        assert_eq!(
            String::from_utf16(&quote(OsStr::new("a\"b\\"))).unwrap(),
            "\"a\\\"b\\\\\""
        );
    }
    #[test]
    fn concurrent_windows_probes_keep_independent_timeouts() {
        let slow = std::thread::spawn(|| {
            run(
                &std::env::current_exe().unwrap(),
                &[
                    "--exact",
                    "probe::windows::tests::fixture_hang",
                    "--ignored",
                    "--nocapture",
                ],
                Duration::from_secs(3),
            )
        });
        let start = std::time::Instant::now();
        assert!(run(
            &std::env::current_exe().unwrap(),
            &[
                "--exact",
                "probe::windows::tests::fixture_hang",
                "--ignored",
                "--nocapture"
            ],
            Duration::from_millis(200)
        )
        .is_err());
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(slow.join().unwrap().is_err());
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
    #[allow(clippy::zombie_processes)] // Intentionally orphaned; the parent probe must terminate its Job.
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
        // The bounded reader deliberately closes stdout early. Bypass libtest's
        // final status print, which otherwise panics on that expected broken pipe.
        std::process::exit(0);
    }
    #[test]
    #[ignore = "internal probe fixture"]
    fn fixture_hang() {
        std::thread::sleep(Duration::from_secs(30));
    }
}
