#![cfg(windows)]

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, RawHandle};
use std::path::{Component, Path, PathBuf};
use windows_sys::Win32::Foundation::{HANDLE, NTSTATUS, UNICODE_STRING};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, GetFinalPathNameByHandleW, BY_HANDLE_FILE_INFORMATION,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
const FILE_SHARE_DELETE: u32 = 0x0000_0004;

// NtCreateFile constants
const OBJ_CASE_INSENSITIVE: u32 = 0x0000_0040;
const FILE_NON_DIRECTORY_FILE: u32 = 0x0000_0040;
const FILE_SYNCHRONOUS_IO_NONALERT: u32 = 0x0000_0020;
const FILE_OPEN_REPARSE_POINT_NT: u32 = 0x0020_0000;
const FILE_OPEN: u32 = 0x0000_0001;
const FILE_OVERWRITE_IF: u32 = 0x0000_0005;
const FILE_CREATE: u32 = 0x0000_0002;
const FILE_GENERIC_WRITE_NT: u32 = 0x4010_0196; // STANDARD_RIGHTS_WRITE | FILE_WRITE_* | FILE_READ_ATTRIBUTES (0x80) | SYNCHRONIZE
const DELETE_ACCESS: u32 = 0x0001_0000;

const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;
const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;

#[repr(C)]
struct OBJECT_ATTRIBUTES {
    length: u32,
    root_directory: HANDLE,
    object_name: *mut UNICODE_STRING,
    attributes: u32,
    security_descriptor: *mut std::ffi::c_void,
    security_quality_of_service: *mut std::ffi::c_void,
}

#[repr(C)]
struct IO_STATUS_BLOCK {
    status: NTSTATUS,
    information: usize,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtCreateFile(
        file_handle: *mut HANDLE,
        desired_access: u32,
        object_attributes: *mut OBJECT_ATTRIBUTES,
        io_status_block: *mut IO_STATUS_BLOCK,
        allocation_size: *mut i64,
        file_attributes: u32,
        share_access: u32,
        create_disposition: u32,
        create_options: u32,
        ea_buffer: *mut std::ffi::c_void,
        ea_length: u32,
    ) -> NTSTATUS;
}

/// Checks restricted filenames AND rejects Windows Alternate Data Streams (`:` in any
/// relative component or filename, resolving CLD-W2-028).
pub fn check_secret_or_ads_component(relative: &Path) -> Result<(), String> {
    for comp in relative.components() {
        match comp {
            Component::Normal(os) => {
                let s = os.to_string_lossy();
                // CLD-W2-028: Block ALL NTFS Alternate Data Streams (`foo:bar`, `.env:x`, `.env::$DATA`)
                if s.contains(':') {
                    return Err(format!("ntfs_ads_blocked: ':' disallowed in component '{}'", s));
                }
                let lower = s.to_ascii_lowercase();
                if lower == "secrets"
                    || lower == ".env"
                    || lower.starts_with(".env.")
                    || lower == "id_rsa"
                    || lower == "id_ed25519"
                    || lower == "id_ecdsa"
                    || lower == "credentials.json"
                    || lower == "credentials"
                    || lower == ".npmrc"
                    || lower == ".git-credentials"
                    || lower.ends_with(".key")
                    || lower.ends_with(".pem")
                    || lower.ends_with(".pfx")
                    || lower.ends_with(".p12")
                    || lower.ends_with(".secret")
                {
                    return Err(format!("secret_component_blocked: '{}'", s));
                }
            }
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("path_escape_blocked: non-relative component in relative path".to_string());
            }
            Component::CurDir => {}
        }
    }
    Ok(())
}

/// Deterministic helper for testing CDX-W2-030: applies `FSCTL_SET_REPARSE_POINT`
/// (NTFS junction mount point -> `target_dir`) directly to an existing empty directory.
pub fn set_dir_junction_in_place(dir_path: &Path, target_dir: &Path) -> Result<(), String> {
    let canon_target = std::fs::canonicalize(target_dir)
        .map_err(|e| format!("canon target failed: {}", e))?;
    // Normalize `\\?\D:\...` -> `\??\D:\...` for NTFS mount point reparse buffer
    let target_str = canon_target.display().to_string();
    let nt_target = if let Some(rest) = target_str.strip_prefix(r"\\?\") {
        format!(r"\??\{}", rest)
    } else {
        format!(r"\??\{}", target_str)
    };
    let subst_u16: Vec<u16> = nt_target.encode_utf16().collect();
    let print_u16: Vec<u16> = target_str
        .strip_prefix(r"\\?\")
        .unwrap_or(&target_str)
        .encode_utf16()
        .collect();

    let subst_bytes = subst_u16.len() * 2;
    let print_bytes = print_u16.len() * 2;
    // MOUNT_POINT_REPARSE_DATA_BUFFER header is 8 bytes (ReparseTag + ReparseDataLength + Reserved)
    // + 8 bytes (SubstituteNameOffset, SubstituteNameLength, PrintNameOffset, PrintNameLength)
    // + path UTF-16 bytes + 2 UTF-16 nulls
    let reparse_data_len = 8 + subst_bytes + 2 + print_bytes + 2;
    let total_len = 8 + reparse_data_len;
    let mut buf = vec![0u8; total_len];
    buf[0..4].copy_from_slice(&IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    buf[4..6].copy_from_slice(&(reparse_data_len as u16).to_le_bytes());
    buf[8..10].copy_from_slice(&0u16.to_le_bytes()); // SubstituteNameOffset
    buf[10..12].copy_from_slice(&(subst_bytes as u16).to_le_bytes());
    let print_off = (subst_bytes + 2) as u16;
    buf[12..14].copy_from_slice(&print_off.to_le_bytes());
    buf[14..16].copy_from_slice(&(print_bytes as u16).to_le_bytes());

    let mut off = 16usize;
    for w in subst_u16 {
        buf[off..off + 2].copy_from_slice(&w.to_le_bytes());
        off += 2;
    }
    off += 2; // null terminator
    for w in print_u16 {
        buf[off..off + 2].copy_from_slice(&w.to_le_bytes());
        off += 2;
    }

    let dir_file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .open(dir_path)
        .map_err(|e| format!("open dir for reparse failed: {}", e))?;

    let mut bytes_returned: u32 = 0;
    let ok = unsafe {
        DeviceIoControl(
            dir_file.as_raw_handle(),
            FSCTL_SET_REPARSE_POINT,
            buf.as_ptr() as *const _,
            buf.len() as u32,
            std::ptr::null_mut(),
            0,
            &mut bytes_returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(format!(
            "FSCTL_SET_REPARSE_POINT failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn final_path_of_handle(h: RawHandle) -> Result<PathBuf, String> {
    let mut buf = vec![0u16; 32768];
    let len = unsafe { GetFinalPathNameByHandleW(h as HANDLE, buf.as_mut_ptr(), buf.len() as u32, 0) };
    if len == 0 || (len as usize) >= buf.len() {
        return Err(format!(
            "GetFinalPathNameByHandleW failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(PathBuf::from(OsString::from_wide(&buf[..len as usize])))
}

pub fn raw_nt_create_relative_for_probe(
    parent_handle: &File,
    leaf: &std::ffi::OsStr,
    create_new: bool,
) -> Result<(File, usize), String> {
    let mut leaf_u16: Vec<u16> = leaf.encode_wide().collect();
    let byte_len = (leaf_u16.len() * 2) as u16;
    let mut ustr = UNICODE_STRING {
        Length: byte_len,
        MaximumLength: byte_len,
        Buffer: leaf_u16.as_mut_ptr(),
    };
    let mut oa = OBJECT_ATTRIBUTES {
        length: std::mem::size_of::<OBJECT_ATTRIBUTES>() as u32,
        root_directory: parent_handle.as_raw_handle(),
        object_name: &mut ustr,
        attributes: OBJ_CASE_INSENSITIVE,
        security_descriptor: std::ptr::null_mut(),
        security_quality_of_service: std::ptr::null_mut(),
    };
    let mut iosb = IO_STATUS_BLOCK {
        status: 0,
        information: 0,
    };
    let mut raw_file_h: HANDLE = std::ptr::null_mut();
    const FILE_OPEN_IF: u32 = 0x0000_0003;
    let disp = if create_new { FILE_CREATE } else { FILE_OPEN_IF };
    let st = unsafe {
        NtCreateFile(
            &mut raw_file_h,
            FILE_GENERIC_WRITE_NT | DELETE_ACCESS,
            &mut oa,
            &mut iosb,
            std::ptr::null_mut(),
            0x0000_0080,
            FILE_SHARE_READ,
            disp,
            FILE_NON_DIRECTORY_FILE | FILE_OPEN_REPARSE_POINT_NT | FILE_SYNCHRONOUS_IO_NONALERT,
            std::ptr::null_mut(),
            0,
        )
    };
    if st < 0 || raw_file_h.is_null() {
        return Err(format!("NTSTATUS=0x{:08x}", st as u32));
    }
    Ok((unsafe { File::from_raw_handle(raw_file_h) }, iosb.information))
}

/// Validates and opens the parent directory handle using configurable `parent_share_mode`,
/// rejecting any reparse-point ancestor along the walk inside `canon_root`.
fn open_pinned_parent_dir(
    canon_root: &Path,
    rel_parent: &Path,
    parent_share_mode: u32,
) -> Result<(File, PathBuf), String> {
    let mut cur = canon_root.to_path_buf();
    for comp in rel_parent.components() {
        match comp {
            Component::Normal(seg) => cur.push(seg),
            Component::CurDir => continue,
            _ => return Err("path_escape_blocked: non-normal parent component".to_string()),
        }
        let meta = std::fs::symlink_metadata(&cur)
            .map_err(|e| format!("parent missing or inaccessible '{}': {}", cur.display(), e))?;
        if meta.file_type().is_symlink() || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return Err(format!("reparse_point_blocked: parent '{}'", cur.display()));
        }
    }

    let parent_file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(parent_share_mode)
        .open(&cur)
        .map_err(|e| format!("open_parent_dir_failed: {}", e))?;

    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(parent_file.as_raw_handle(), &mut info) } == 0 {
        return Err(format!(
            "GetFileInformationByHandle(parent) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err("reparse_point_blocked: parent handle is reparse point".to_string());
    }
    let post_parent = final_path_of_handle(parent_file.as_raw_handle())?;
    if !post_parent.starts_with(canon_root) {
        return Err(format!(
            "path_escape_blocked: parent resolves outside worktree: {}",
            post_parent.display()
        ));
    }
    Ok((parent_file, post_parent))
}

/// BUGGY COMPARISON BASELINE (reproduces CDX-W2-030): opens parent with `FILE_SHARE_WRITE`,
/// invokes `on_parent_pinned` hook before opening leaf by pathname (`post_parent.join(leaf)`).
pub fn open_write_pathname_with_hook_for_repro<F>(
    worktree_root: &Path,
    relative_path: &Path,
    on_parent_pinned: F,
) -> Result<(File, PathBuf), String>
where
    F: FnOnce(&Path),
{
    check_secret_or_ads_component(relative_path)?;
    let canon_root = std::fs::canonicalize(worktree_root).map_err(|e| e.to_string())?;
    let rel_parent = relative_path.parent().unwrap_or_else(|| Path::new(""));
    let leaf = relative_path
        .file_name()
        .ok_or_else(|| "missing filename".to_string())?;

    let (parent_handle, post_parent) =
        open_pinned_parent_dir(&canon_root, rel_parent, FILE_SHARE_READ | FILE_SHARE_WRITE)?;

    // Hook simulates concurrent attacker mutating parent directory while handle allows FILE_SHARE_WRITE
    on_parent_pinned(&post_parent);

    // Pathname-based open re-walks `post_parent\leaf`!
    let target = post_parent.join(leaf);
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&target)
        .map_err(|e| format!("pathname_open_failed: {}", e))?;

    let post_canon = final_path_of_handle(file.as_raw_handle())?;
    drop(parent_handle);
    if !post_canon.starts_with(&canon_root) {
        return Err(format!(
            "post_open_escaped_created_file: '{}'",
            post_canon.display()
        ));
    }
    Ok((file, post_canon))
}

/// APPROACH A (`NtCreateFile` relative to pinned `RootDirectory` handle) + `CLD-W2-028` ADS block +
/// hardlink/reparse post-checks + `FILE_OVERWRITE_IF` only after creating safe unlinked handle.
/// Optionally accepts `parent_share_mode` (`FILE_SHARE_READ | FILE_SHARE_WRITE` OR strict `FILE_SHARE_READ`).
pub fn open_confined_write_nt_relative_with_hook<F>(
    worktree_root: &Path,
    relative_path: &Path,
    create_new: bool,
    parent_share_mode: u32,
    on_parent_pinned: F,
) -> Result<(File, PathBuf), String>
where
    F: FnOnce(&Path),
{
    check_secret_or_ads_component(relative_path)?;
    let canon_root = std::fs::canonicalize(worktree_root).map_err(|e| e.to_string())?;
    let rel_parent = relative_path.parent().unwrap_or_else(|| Path::new(""));
    let leaf = relative_path
        .file_name()
        .ok_or_else(|| "missing filename".to_string())?;

    let (parent_handle, post_parent) =
        open_pinned_parent_dir(&canon_root, rel_parent, parent_share_mode)?;

    on_parent_pinned(&post_parent);

    // Re-check parent handle itself right before NtCreateFile (defends against in-place FSCTL reparse
    // tag mutation if FILE_SHARE_WRITE was allowed, or fails closed immediately!)
    let mut parent_info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(parent_handle.as_raw_handle(), &mut parent_info) } == 0 {
        return Err("parent_handle_revalidate_failed".to_string());
    }
    if (parent_info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err("reparse_point_blocked: parent mutated in-place before NtCreateFile".to_string());
    }

    // Relative UTF-16 leaf name passed to NtCreateFile with RootDirectory = parent_handle
    let mut leaf_u16: Vec<u16> = leaf.encode_wide().collect();
    let byte_len = (leaf_u16.len() * 2) as u16;
    let mut ustr = UNICODE_STRING {
        Length: byte_len,
        MaximumLength: byte_len,
        Buffer: leaf_u16.as_mut_ptr(),
    };
    let mut oa = OBJECT_ATTRIBUTES {
        length: std::mem::size_of::<OBJECT_ATTRIBUTES>() as u32,
        root_directory: parent_handle.as_raw_handle(),
        object_name: &mut ustr,
        attributes: OBJ_CASE_INSENSITIVE,
        security_descriptor: std::ptr::null_mut(),
        security_quality_of_service: std::ptr::null_mut(),
    };
    let mut iosb = IO_STATUS_BLOCK {
        status: 0,
        information: 0,
    };
    let mut raw_file_h: HANDLE = std::ptr::null_mut();

    // Open WITHOUT overwriting (`FILE_OPEN` first if existing check, or `FILE_CREATE` vs `FILE_OPEN_IF = 3`)
    // Wait: `FILE_OPEN_IF (3)` opens existing WITHOUT truncating or creates new!
    const FILE_OPEN_IF: u32 = 0x0000_0003;
    let disp = if create_new { FILE_CREATE } else { FILE_OPEN_IF };
    let st = unsafe {
        NtCreateFile(
            &mut raw_file_h,
            FILE_GENERIC_WRITE_NT | DELETE_ACCESS,
            &mut oa,
            &mut iosb,
            std::ptr::null_mut(),
            0x0000_0080, // FILE_ATTRIBUTE_NORMAL
            FILE_SHARE_READ,
            disp,
            FILE_NON_DIRECTORY_FILE | FILE_OPEN_REPARSE_POINT_NT | FILE_SYNCHRONOUS_IO_NONALERT,
            std::ptr::null_mut(),
            0,
        )
    };
    if st < 0 || raw_file_h.is_null() {
        return Err(format!("NtCreateFile failed: NTSTATUS=0x{:08x}", st as u32));
    }
    let file = unsafe { File::from_raw_handle(raw_file_h) };

    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(format!(
            "GetFileInformationByHandle(target) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
        return Err("reparse_point_blocked: target is a symlink/reparse point".to_string());
    }
    if info.nNumberOfLinks > 1 {
        return Err(format!(
            "hardlink_escape_blocked: target has {} links (max 1)",
            info.nNumberOfLinks
        ));
    }

    let post_canon = final_path_of_handle(file.as_raw_handle())?;
    if !post_canon.starts_with(&canon_root) {
        return Err(format!(
            "path_escape_blocked: target resolves outside worktree: {}",
            post_canon.display()
        ));
    }
    check_secret_or_ads_component(
        post_canon
            .strip_prefix(&canon_root)
            .map_err(|_| "strip_prefix failed".to_string())?,
    )?;

    if !create_new {
        file.set_len(0)
            .map_err(|e| format!("truncate_failed: {}", e))?;
    }
    drop(parent_handle);
    Ok((file, post_canon))
}

pub fn share_read_only_flag() -> u32 {
    FILE_SHARE_READ
}

pub fn share_read_write_flag() -> u32 {
    FILE_SHARE_READ | FILE_SHARE_WRITE
}

// Keep unused `FILE_OPEN` / `FILE_OVERWRITE_IF` constants cleanly documented for comparison reference
pub fn _probe_constants_ref() -> (u32, u32) {
    (FILE_OPEN, FILE_OVERWRITE_IF)
}
