use std::{
    io,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    process::Child,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM},
    System::{
        JobObjects::*,
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
    },
};

pub struct Job(OwnedHandle);
impl Job {
    pub fn create() -> io::Result<Self> {
        let raw = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = Self(unsafe { OwnedHandle::from_raw_handle(raw) });
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if unsafe {
            SetInformationJobObject(
                raw,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }
    pub fn attach(&self, child: &Child) -> io::Result<()> {
        if unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), child.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    pub fn terminate(&self) -> io::Result<()> {
        if unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    pub fn contains(&self, pid: u32) -> bool {
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return false;
            }
            let mut inside = 0;
            let valid = IsProcessInJob(process, self.0.as_raw_handle(), &mut inside);
            CloseHandle(process);
            valid != 0 && inside != 0
        }
    }
    pub fn has_window(&self) -> bool {
        struct Search<'a> {
            job: &'a Job,
            found: bool,
        }
        unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
            let search = unsafe { &mut *(data as *mut Search<'_>) };
            let mut pid = 0;
            unsafe {
                if IsWindowVisible(window) != 0 && GetWindowTextLengthW(window) > 0 {
                    GetWindowThreadProcessId(window, &mut pid);
                    if search.job.contains(pid) {
                        search.found = true;
                        return 0;
                    }
                }
            }
            1
        }
        let mut search = Search {
            job: self,
            found: false,
        };
        unsafe { EnumWindows(Some(visit), (&mut search as *mut Search<'_>) as isize) };
        search.found
    }
}
