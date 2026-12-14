//! What a static (musl) build links that the musl it is built with may not give.
//!
//! `renameat2` has no wrapper in the musl that zig bundles for the headless command line (packaging/linux/
//! build-server.sh), while this crate's `rename_new` and the frozen GALEED snapshot's `galeed-os` both call it for
//! `RENAME_NOREPLACE`. The symbol is given here once, as the system call itself, so that both link unchanged;
//! glibc and bionic builds keep their own C library's wrapper.

#[cfg(target_arch = "x86_64")]
const SYS_RENAMEAT2: std::ffi::c_long = 316;
#[cfg(target_arch = "aarch64")]
const SYS_RENAMEAT2: std::ffi::c_long = 276;
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
compile_error!("the musl build gives renameat2 for x86_64 and aarch64 only: add this architecture's system call number");

unsafe extern "C" {
    fn syscall(number: std::ffi::c_long, ...) -> std::ffi::c_long;
}

/// `renameat2(2)`: -1 with `errno` set on failure, as the C library's wrapper answers (musl's `syscall` sets it).
///
/// # Safety
/// `from` and `to` are NUL-terminated paths that live for the call, as for the C library's own.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn renameat2(olddir: i32, from: *const std::ffi::c_char, newdir: i32, to: *const std::ffi::c_char, flags: u32) -> i32 {
    // SAFETY: the arguments are those of renameat2(2), passed through as the kernel takes them.
    unsafe { syscall(SYS_RENAMEAT2, olddir as std::ffi::c_long, from, newdir as std::ffi::c_long, to, flags as std::ffi::c_long) as i32 }
}
