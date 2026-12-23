//! Ressources du processus courant, pour prouver qu'un cycle de vie ne laisse rien derrière lui (autotest du pont).
//!
//! Lecture seule, sur le processus d'Azuria uniquement : aucun autre processus n'est ouvert.

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows::Win32::System::Memory::{GetProcessHeap, HEAP_SUMMARY, HeapSummary};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetCurrentProcessId, GetGuiResources, GetProcessHandleCount,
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

#[cfg(test)]
mod tests {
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
        assert!(held > 4000.0 && left < 1000.0, "tenu {held} Kio, puis {left} Kio");
    }
}
