//! Les processus d'Azuria : ressources du processus courant, pour prouver qu'un cycle de vie ne laisse rien derrière lui
//! (autotest du pont), et Azuria lancé juste avant (`--quit`).
//!
//! Lecture seule. Des autres programmes, seul le nom est lu, dans la liste de Windows ; aucun n'est ouvert.

use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD,
    THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::Memory::{GetProcessHeap, HEAP_SUMMARY, HeapSummary};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetCurrentProcessId, GetGuiResources, GetProcessHandleCount,
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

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

/// Combien de temps avant nous a été lancé le plus récent des autres processus du même programme. Ceux lancés après nous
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
        let twins = processes.iter().filter(|(process, other)| *process != id && other == name);
        let leads = twins.filter_map(|(process, _)| {
            // Fini entre-temps, ou d'un autre utilisateur : ce n'est pas l'Azuria que l'on cherche.
            let twin = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, *process).ok()?;
            let at = created(twin);
            let _ = CloseHandle(twin);
            me.checked_sub(at.ok()?).filter(|lead| *lead > 0)
        });
        Ok(leads.min().map(|lead| Duration::from_nanos(lead.saturating_mul(100))))
    }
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
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Command, Stdio};

    /// Ce test se relance lui-même : l'enfant doit voir son parent, le parent ne doit pas voir son enfant.
    #[test]
    fn only_a_twin_launched_before_us_is_seen() {
        const CHILD: &str = "AZURIA_TEST_TWIN";
        if std::env::var_os(CHILD).is_some() {
            println!("\ntwin={}", super::twin_lead().unwrap().is_some());
            let _ = std::io::stdin().read(&mut [0]); // reste vivant jusqu'à ce que le parent ait regardé
            return;
        }
        let before = super::twin_lead().unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "process::tests::only_a_twin_launched_before_us_is_seen", "--nocapture"])
            .env(CHILD, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines().map(Result::unwrap);
        let seen = lines.find(|line| line.starts_with("twin="));
        let during = super::twin_lead().unwrap();
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
        assert_eq!(seen.as_deref(), Some("twin=true"), "l'enfant voit son parent");
        assert_eq!(during, before, "le parent ne compte pas son enfant");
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
