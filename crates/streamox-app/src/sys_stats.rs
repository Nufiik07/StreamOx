//! Ultra-lightweight native Windows process CPU % & RAM MB sampler (zero allocations, zero crates).

use std::time::{Duration, Instant};

pub const RAM_WATCHDOG_THRESHOLD_MB: f32 = 85.0;

pub struct SystemStatsMonitor {
    pub cpu_pct: f32,
    pub ram_mb: f32,
    pub private_mb: f32,
    pub watchdog_trim_count: u64,
    last_sample: Instant,
    last_ws_trim: Instant,
    #[cfg(target_os = "windows")]
    last_proc_time_100ns: u64,
    #[cfg(target_os = "windows")]
    cpu_cores: f32,
}

impl Default for SystemStatsMonitor {
    fn default() -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get() as f32)
            .unwrap_or(4.0)
            .max(1.0);
        Self {
            cpu_pct: 0.0,
            ram_mb: 0.0,
            private_mb: 0.0,
            watchdog_trim_count: 0,
            last_sample: Instant::now() - Duration::from_secs(5),
            last_ws_trim: Instant::now() - Duration::from_secs(30),
            #[cfg(target_os = "windows")]
            last_proc_time_100ns: 0,
            #[cfg(target_os = "windows")]
            cpu_cores: cores,
        }
    }
}

#[cfg(target_os = "windows")]
mod win_api {
    #[repr(C)]
    #[derive(Default)]
    pub struct FileTime {
        pub low: u32,
        pub high: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct ProcessMemoryCounters {
        pub cb: u32,
        pub page_fault_count: u32,
        pub peak_working_set_size: usize,
        pub working_set_size: usize,
        pub quota_peak_paged_pool_usage: usize,
        pub quota_paged_pool_usage: usize,
        pub quota_peak_non_paged_pool_usage: usize,
        pub quota_non_paged_pool_usage: usize,
        pub pagefile_usage: usize,
        pub peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentProcess() -> isize;
        pub fn GetProcessTimes(
            hprocess: isize,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        pub fn K32GetProcessMemoryInfo(
            hprocess: isize,
            ppsmemcounters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
        pub fn K32EmptyWorkingSet(hprocess: isize) -> i32;
    }

    pub fn ft_to_u64(ft: &FileTime) -> u64 {
        ((ft.high as u64) << 32) | (ft.low as u64)
    }
}

impl SystemStatsMonitor {
    /// Samples current process CPU %, Working Set RAM MB, and Private Usage every 3 seconds.
    /// Returns `true` when a fresh sample was taken.
    pub fn sample_if_due(&mut self) -> bool {
        let elapsed = self.last_sample.elapsed();
        if elapsed < Duration::from_secs(3) {
            return false;
        }
        let dt_secs = elapsed.as_secs_f32().max(0.1);
        self.last_sample = Instant::now();

        #[cfg(target_os = "windows")]
        unsafe {
            let h = win_api::GetCurrentProcess();
            let mut mem = win_api::ProcessMemoryCounters {
                cb: std::mem::size_of::<win_api::ProcessMemoryCounters>() as u32,
                ..Default::default()
            };
            if win_api::K32GetProcessMemoryInfo(h, &mut mem, mem.cb) != 0 {
                self.ram_mb = (mem.working_set_size as f32) / (1024.0 * 1024.0);
                self.private_mb = (mem.pagefile_usage as f32) / (1024.0 * 1024.0);
            }
            let (mut c, mut e, mut k, mut u) = (
                win_api::FileTime::default(),
                win_api::FileTime::default(),
                win_api::FileTime::default(),
                win_api::FileTime::default(),
            );
            if win_api::GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0 {
                let total_100ns = win_api::ft_to_u64(&k) + win_api::ft_to_u64(&u);
                if self.last_proc_time_100ns > 0 && total_100ns >= self.last_proc_time_100ns {
                    let delta_secs = (total_100ns - self.last_proc_time_100ns) as f32 * 1e-7;
                    self.cpu_pct = ((delta_secs / (dt_secs * self.cpu_cores)) * 100.0).clamp(0.0, 100.0);
                }
                self.last_proc_time_100ns = total_100ns;
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = dt_secs;
        }
        true
    }

    /// Returns true if the live RAM watchdog should perform a non-disruptive cache trim.
    pub fn should_trigger_watchdog_trim(ram_mb: f32, is_live_or_rec: bool, ultra_low_ram: bool) -> bool {
        (is_live_or_rec || ultra_low_ram) && ram_mb > RAM_WATCHDOG_THRESHOLD_MB
    }

    /// Asks Windows to release untouched startup/shader/freed-heap pages from the process
    /// Working Set (throttled to avoid page-fault churn).
    pub fn trim_os_working_set_if_due(&mut self) {
        if self.last_ws_trim.elapsed() < Duration::from_secs(20) {
            return;
        }
        self.trim_os_working_set_inner();
    }

    /// Immediate Working Set trim when sources are hidden or capture stops (min 3s cooldown).
    pub fn trim_os_working_set_now(&mut self) {
        if self.last_ws_trim.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.trim_os_working_set_inner();
    }

    fn trim_os_working_set_inner(&mut self) {
        self.last_ws_trim = Instant::now();
        #[cfg(target_os = "windows")]
        unsafe {
            let h = win_api::GetCurrentProcess();
            let _ = win_api::K32EmptyWorkingSet(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watchdog_triggers_above_85mb_threshold_without_false_positives() {
        assert!(!SystemStatsMonitor::should_trigger_watchdog_trim(74.5, true, true));
        assert!(!SystemStatsMonitor::should_trigger_watchdog_trim(85.0, true, true));
        assert!(SystemStatsMonitor::should_trigger_watchdog_trim(85.1, true, true));
        assert!(SystemStatsMonitor::should_trigger_watchdog_trim(96.0, true, false));
        assert!(!SystemStatsMonitor::should_trigger_watchdog_trim(92.0, false, false));
    }
}
