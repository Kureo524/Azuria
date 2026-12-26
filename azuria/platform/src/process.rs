//! Les processus d'Azuria : ressources du processus courant, pour prouver qu'un cycle de vie ne laisse rien derrière lui
//! (autotest du pont), et Azuria lancé juste avant (`--quit`).
//!
//! Seul un programme d'Azuria peut être arrêté ([`end`]). Des autres, seul le nom est lu, dans la liste de Windows. Seuls les
//! processus de notre session qui portent notre nom, et l'Explorateur, sont ouverts, pour lire leur date de création.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, ERROR_NO_MORE_FILES, ERROR_TIMEOUT, FILETIME, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD,
    THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::Memory::{GetProcessHeap, HEAP_SUMMARY, HeapSummary};
use windows::Win32::System::ProcessStatus::{
    EnumProcesses, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{
    GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetCurrentProcessId, GetGuiResources, GetProcessHandleCount,
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    TerminateProcess, WaitForSingleObject,
};

use windows::core::Error;

pub type Result<T> = windows::core::Result<T>;

/// Un relevé : handles du noyau, objets GDI et USER, fils, mémoire privée (Mio), tas (Kio).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Resources {
    pub handles: u32,
    pub gdi: u32,
    pub user: u32,
    pub threads: u32,
    /// Tout le processus : pilote graphique et moteur JavaScript compris, donc bruyant (plusieurs Mio).
    pub private_mib: f64,
    /// Octets vivants du tas du processus, où Rust et le C++ allouent : ni pages gardées en réserve, ni pilote.
    pub heap_kib: f64,
}

pub fn resources() -> Result<Resources> {
    // SAFETY: pseudo-handle et tas du processus courant, valables sans être fermés ; structures locales, de la taille déclarée ;
    // l'instantané des fils est refermé avant de sortir, y compris après une erreur de parcours.
    unsafe {
        let me = GetCurrentProcess();
        let mut handles = 0;
        GetProcessHandleCount(me, &mut handles)?;
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?;
        let mut entry = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let (mut threads, mine) = (0, GetCurrentProcessId());
        let first = Thread32First(snapshot, &mut entry);
        let mut next = first.clone();
        while next.is_ok() {
            threads += u32::from(entry.th32OwnerProcessID == mine);
            next = Thread32Next(snapshot, &mut entry);
        }
        CloseHandle(snapshot)?;
        first?; // sinon, « 0 fil » passerait pour une mesure
        let mut memory =
            PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        GetProcessMemoryInfo(me, (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>(), memory.cb)?;
        let mut heap = HEAP_SUMMARY { cb: size_of::<HEAP_SUMMARY>() as u32, ..Default::default() };
        HeapSummary(GetProcessHeap()?, 0, &mut heap).ok()?;
        Ok(Resources {
            handles,
            gdi: GetGuiResources(me, GR_GDIOBJECTS),
            user: GetGuiResources(me, GR_USEROBJECTS),
            threads,
            private_mib: memory.PrivateUsage as f64 / (1024.0 * 1024.0),
            heap_kib: heap.cbAllocated as f64 / 1024.0,
        })
    }
}

/// Combien de temps avant nous a été lancé le plus récent des autres processus de ce programme dans la session. Ceux lancés après nous
/// ne comptent pas : deux commandes simultanées ne s'attendent pas l'une l'autre.
pub fn twin_lead() -> Result<Option<Duration>> {
    // SAFETY: structures locales, de la taille déclarée ; instantané et poignées à nous, fermés une seule fois ; le
    // pseudo-handle du processus courant n'est pas fermé.
    unsafe {
        let mut processes: Vec<(u32, [u16; 260])> = Vec::new();
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let first = Process32FirstW(snapshot, &mut entry);
        let mut next = first.clone();
        while next.is_ok() {
            processes.push((entry.th32ProcessID, entry.szExeFile));
            entry.szExeFile = [0; 260]; // la fin d'un nom plus long ne reste pas derrière le suivant
            next = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot)?;
        first?;
        let id = GetCurrentProcessId();
        let Some((_, name)) = processes.iter().find(|(process, _)| *process == id) else { return Ok(None) };
        let me = created(GetCurrentProcess())?;
        let here = session(id);
        let twins =
            processes.iter().filter(|(process, other)| *process != id && other == name && session(*process) == here);
        let dates = twins.filter_map(|(process, _)| {
            // Fini entre-temps : ce n'est plus l'Azuria que l'on cherche.
            let twin = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, *process).ok()?;
            let at = created(twin);
            let _ = CloseHandle(twin);
            at.ok()
        });
        Ok(shortest_lead(me, dates))
    }
}

/// Du plus récent de ceux qui ont commencé avant `me`. Dates en centaines de nanosecondes.
fn shortest_lead(me: u64, others: impl Iterator<Item = u64>) -> Option<Duration> {
    let leads = others.filter(|at| *at < me).map(|at| me - at);
    leads.min().map(|lead| Duration::from_nanos(lead.saturating_mul(100)))
}

/// Les fils des programmes de ce nom : processus, fil.
pub(crate) fn threads(name: &str) -> Result<Vec<(u32, u32)>> {
    // SAFETY: structures locales, de la taille déclarée ; instantané à nous, fermé une seule fois.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS | TH32CS_SNAPTHREAD, 0)?;
        let mut processes = Vec::new();
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut next = Process32FirstW(snapshot, &mut entry);
        while next.is_ok() {
            let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case(name) {
                processes.push(entry.th32ProcessID);
            }
            next = Process32NextW(snapshot, &mut entry);
        }
        let mut found = Vec::new();
        let mut entry = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut next = Thread32First(snapshot, &mut entry);
        while next.is_ok() {
            if processes.contains(&entry.th32OwnerProcessID) {
                found.push((entry.th32OwnerProcessID, entry.th32ThreadID));
            }
            next = Thread32Next(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        Ok(found)
    }
}

/// Les programmes qui tournent. Leurs noms (4 ms) ne sont relus que si la liste des numéros (0,01 ms) a changé, ou chaque
/// minute : un numéro peut être redonné. Aucun programme n'est ouvert, ni jeu, ni anti-triche.
#[derive(Default)]
pub struct Running {
    ids: Vec<u32>,
    names: Option<Vec<(u32, String)>>,
    read: Option<Instant>,
}

impl Running {
    /// `None` : Windows n'a pas donné la liste entière.
    pub fn refresh(&mut self) -> Option<&[(u32, String)]> {
        let ids = ids();
        if self.stale(ids.as_deref()) {
            self.names = names();
            self.read = Some(Instant::now());
            self.ids = ids.unwrap_or_default();
        }
        self.names.as_deref()
    }

    fn stale(&self, ids: Option<&[u32]>) -> bool {
        self.names.is_none() || ids != Some(&self.ids) || self.read.is_none_or(|at| at.elapsed() >= REREAD)
    }
}

const REREAD: Duration = Duration::from_secs(60);

fn ids() -> Option<Vec<u32>> {
    let mut ids = vec![0u32; 1024];
    loop {
        let (size, mut used) = (size_of_val(ids.as_slice()) as u32, 0);
        // SAFETY: tableau à nous, de la taille annoncée.
        unsafe { EnumProcesses(ids.as_mut_ptr(), size, &mut used) }.ok()?;
        if used < size {
            ids.truncate(used as usize / size_of::<u32>());
            ids.sort_unstable();
            return Some(ids);
        }
        ids.resize(ids.len() * 2, 0); // plein : il en manque peut-être
    }
}

/// Numéro et nom de chaque programme. `None` si la lecture s'est arrêtée avant la fin : ce qu'on cherche est peut-être dans la
/// partie manquante.
fn names() -> Option<Vec<(u32, String)>> {
    let mut found = Vec::with_capacity(400);
    // SAFETY: structure locale, de la taille déclarée ; instantané à nous, fermé une seule fois.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut next = Process32FirstW(snapshot, &mut entry);
        while next.is_ok() {
            let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
            found.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
            next = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        whole(&next).then_some(found)
    }
}

/// La lecture est-elle allée au bout, ou s'est-elle arrêtée sur une erreur ?
fn whole(end: &Result<()>) -> bool {
    end.as_ref().is_err_and(|end| end.code() == ERROR_NO_MORE_FILES.to_hresult())
}

/// Ce processus, sous un nom que Windows ne redonnera pas : son numéro et sa date de création.
pub fn identity() -> Result<String> {
    // SAFETY: pseudo-poignée du processus courant, toujours valable.
    Ok(format!("{}-{:x}", std::process::id(), unsafe { created(GetCurrentProcess()) }?))
}

/// Le programme de ce nom (voir [`identity`]), s'il tourne encore : de quoi attendre sa fin et l'arrêter.
pub fn open(identity: &str) -> Option<OwnedHandle> {
    let (id, at) = identity.split_once('-')?;
    let rights = PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION;
    // SAFETY: poignée neuve, à nous ; lue pendant qu'elle vit. Même numéro mais autre date : un autre programme.
    unsafe {
        let process = OwnedHandle::from_raw_handle(OpenProcess(rights, false, id.parse().ok()?).ok()?.0);
        let same = format!("{:x}", created(HANDLE(process.as_raw_handle())).ok()?) == at;
        same.then_some(process)
    }
}

/// Arrête ce programme sans rien lui demander, et attend sa fin.
pub fn end(process: &OwnedHandle, within: Duration) -> Result<()> {
    let process = HANDLE(process.as_raw_handle());
    // SAFETY: poignée vivante, avec les droits d'attendre et d'arrêter.
    unsafe {
        // Déjà fini, ou en train : l'arrêt est refusé, et l'attente dit ce qu'il en est.
        let stopped = TerminateProcess(process, 3);
        match WaitForSingleObject(process, within.as_millis() as u32) {
            WAIT_OBJECT_0 => Ok(()),
            _ => stopped.and(Err(Error::from(ERROR_TIMEOUT))),
        }
    }
}

/// Depuis combien de temps ce programme tourne. Seule sa date de création est lue.
pub(crate) fn age(process: u32) -> Result<Duration> {
    // SAFETY: poignée à nous, fermée une seule fois ; lecture de l'heure sans précondition.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process)?;
        let created = created(handle);
        let _ = CloseHandle(handle);
        let now = GetSystemTimeAsFileTime();
        let now = u64::from(now.dwHighDateTime) << 32 | u64::from(now.dwLowDateTime);
        Ok(Duration::from_nanos(now.saturating_sub(created?).saturating_mul(100)))
    }
}

/// La session Windows d'un processus ; `None` s'il est fini.
fn session(process: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: un entier à nous.
    unsafe { ProcessIdToSessionId(process, &mut session) }.ok().map(|()| session)
}

/// Date de création d'un processus, en centaines de nanosecondes.
///
/// # Safety
/// `process` est une poignée valable, avec le droit de lire ses informations.
unsafe fn created(process: HANDLE) -> Result<u64> {
    let [mut creation, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: poignée garantie par l'appelant ; quatre dates à nous.
    unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) }?;
    Ok(u64::from(creation.dwHighDateTime) << 32 | u64::from(creation.dwLowDateTime))
}

#[cfg(test)]
mod tests {
    use super::{Duration, Instant, shortest_lead};
    use crate::testing::Other;

    #[test]
    fn only_those_launched_before_count_and_the_latest_wins() {
        assert_eq!(shortest_lead(1_000, [400, 900, 1_001].into_iter()), Some(Duration::from_micros(10)));
        assert_eq!(shortest_lead(1_000, [1_000, 1_001].into_iter()), None);
    }

    #[test]
    fn a_twin_is_the_same_program_under_the_same_name() {
        let me = std::env::current_exe().unwrap();
        assert_eq!(Other::launch(&me).ask("twin"), "true", "il voit son parent, lancé avant lui");

        // Le même programme sous un autre nom n'est pas un jumeau.
        let renamed = std::env::temp_dir().join(format!("azuria-test-{}.exe", std::process::id()));
        std::fs::copy(&me, &renamed).unwrap();
        let answer = Other::launch(&renamed).ask("twin");
        let _ = std::fs::remove_file(&renamed); // un antivirus peut encore le lire : le dossier temporaire le garde
        assert_eq!(answer, "false");
    }

    #[test]
    fn a_program_that_starts_is_seen_at_the_next_look() {
        let mut running = super::Running::default();
        let has = |running: &mut super::Running, id: u32| {
            running.refresh().unwrap().iter().find(|(process, _)| *process == id).map(|(_, name)| name.clone())
        };
        let me = std::env::current_exe().unwrap();
        let mine = has(&mut running, std::process::id()).unwrap();
        assert_eq!(Some(mine.as_str()), me.file_name().unwrap().to_str());
        let other = Other::launch(&me);
        assert_eq!(has(&mut running, other.id()), Some(mine));
        let id = other.id();
        drop(other);
        assert_eq!(has(&mut running, id), None);

        // Un numéro peut être redonné : au bout d'un moment, les noms sont relus même si la liste n'a pas bougé.
        let ids = running.ids.clone();
        assert!(!running.stale(Some(&ids)));
        assert!(running.stale(Some(&ids[1..])) && running.stale(None));
        running.read = Instant::now().checked_sub(super::REREAD);
        assert!(running.stale(Some(&ids)));
    }

    #[test]
    fn a_list_cut_short_is_not_a_list() {
        use super::{ERROR_NO_MORE_FILES, ERROR_TIMEOUT, Error, whole};
        assert!(whole(&Err(Error::from(ERROR_NO_MORE_FILES))));
        assert!(!whole(&Err(Error::from(ERROR_TIMEOUT))) && !whole(&Ok(())));
    }

    #[test]
    fn a_program_is_ended_by_its_identity_and_not_by_its_number_alone() {
        let mut other = Other::launch(&std::env::current_exe().unwrap());
        let identity = other.ask("identity");
        let (id, at) = identity.split_once('-').unwrap();
        assert_eq!(id, other.id().to_string());
        assert!(super::open(&format!("{id}-{}0", at)).is_none(), "même numéro, autre programme");
        assert!(super::open("n'importe quoi").is_none());
        let process = super::open(&identity).unwrap();
        super::end(&process, Duration::from_secs(5)).unwrap();
        super::end(&process, Duration::from_secs(5)).unwrap(); // déjà fini
        assert!(super::open(&identity).is_none() || other.ended());
    }

    #[test]
    fn the_current_process_is_measured() {
        let r = super::resources().unwrap();
        assert!(r.handles > 0 && r.threads >= 1 && r.private_mib > 0.0, "{r:?}");
    }

    #[test]
    fn the_heap_counts_live_bytes_only() {
        let heap = || super::resources().unwrap().heap_kib;
        let before = heap();
        let block = std::hint::black_box(vec![1u8; 4 << 20]);
        let held = heap() - before;
        drop(block);
        let left = heap() - before;
        assert!(held > 3000.0 && left < 1000.0, "tenu {held} Kio, puis {left} Kio");
    }
}
