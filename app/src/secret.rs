//! Credentials: Windows Credential Manager for tokens, DPAPI for private files.
use crate::util::*;
use windows::{core::*, Win32::{Foundation::*, Security::{Credentials::*, Cryptography::*}}};
fn target(k: &str) -> Vec<u16> { wide(&format!("{}/{k}", ls_core::brand::ID)) }
pub fn put(k: &str, v: &str) -> bool { let mut t = target(k); let mut u = wide(ls_core::brand::ID); let mut b = v.as_bytes().to_vec(); let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(t.as_mut_ptr()), CredentialBlobSize: b.len() as u32, CredentialBlob: b.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, UserName: PWSTR(u.as_mut_ptr()), ..Default::default() }; unsafe { CredWriteW(&c, 0).is_ok() } }
pub fn get(k: &str) -> Option<String> { unsafe { let t = target(k); let mut p = std::ptr::null_mut(); CredReadW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None, &mut p).ok()?; let c = &*p; let s = String::from_utf8(std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()).ok(); CredFree(p as _); s } }
pub fn delete(k: &str) { unsafe { let t = target(k); let _ = CredDeleteW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None); } }
unsafe fn blob(f: impl Fn(&CRYPT_INTEGER_BLOB, &mut CRYPT_INTEGER_BLOB) -> Result<()>, d: &[u8]) -> Option<Vec<u8>> { let i = CRYPT_INTEGER_BLOB { cbData: d.len() as u32, pbData: d.as_ptr() as _ }; let mut o = CRYPT_INTEGER_BLOB::default(); f(&i, &mut o).ok()?; let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec(); let _ = LocalFree(Some(HLOCAL(o.pbData as _))); Some(v) }
pub fn protect(d: &[u8]) -> Option<Vec<u8>> { unsafe { blob(|i, o| CryptProtectData(i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, o), d) } }
pub fn unprotect(d: &[u8]) -> Option<Vec<u8>> { unsafe { blob(|i, o| CryptUnprotectData(i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, o), d) } }
pub fn random(n: usize) -> Vec<u8> { let mut v = vec![0; n]; unsafe { let _ = BCryptGenRandom(None, &mut v, BCRYPT_USE_SYSTEM_PREFERRED_RNG); } v }
pub fn sha256(d: &[u8]) -> Vec<u8> { let mut o = vec![0; 32]; unsafe { let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, d, &mut o); } o }
pub fn b64url(d: &[u8]) -> String { const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"; let mut s = String::new(); for c in d.chunks(3) { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; for i in 0..=c.len() { s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char); } } s }
