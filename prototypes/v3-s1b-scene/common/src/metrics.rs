use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::*;
use windows::core::Result;

pub fn cpu_ms() -> Result<f64> {
    // SAFETY: pseudo-handle du processus courant, quatre structures locales valides.
    unsafe {
        let (mut a, mut b, mut k, mut u) = Default::default();
        GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u)?;
        let f = |t: FILETIME| (((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64) as f64 / 1e4;
        Ok(f(k) + f(u))
    }
}

/// (mémoire privée engagée, working set) en Mio.
pub fn memory_mib() -> Result<(f64, f64)> {
    // SAFETY: idem ; la structure étendue est passée avec sa vraie taille, comme l'API le prévoit.
    unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS_EX::default();
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )?;
        Ok((pmc.PrivateUsage as f64 / 1048576.0, pmc.WorkingSetSize as f64 / 1048576.0))
    }
}
