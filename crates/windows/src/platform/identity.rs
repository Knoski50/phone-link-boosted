use super::wide;
use ed25519_dalek::SigningKey;
use std::{fs, io, path::Path, ptr};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
use zeroize::{Zeroize, Zeroizing};

pub fn load_or_create(root: &Path) -> io::Result<String> {
    let path = root.join("device.dpapi");
    let mut seed = Zeroizing::new([0_u8; 32]);
    match fs::read(&path) {
        Ok(mut bytes) => {
            let value = Zeroizing::new(unsafe { transform(&mut bytes, false)? });
            if value.len() != seed.len() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            seed.copy_from_slice(&value);
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            getrandom::getrandom(seed.as_mut())
                .map_err(|_| io::Error::other("Secure random source unavailable"))?;
            let protected = unsafe { transform(seed.as_mut(), true)? };
            let pending = root.join("device.new");
            use std::io::Write;
            let mut file = fs::File::create(&pending)?;
            file.write_all(&protected)?;
            file.sync_all()?;
            drop(file);
            fs::rename(pending, path)?;
        }
        Err(err) => return Err(err),
    }
    Ok(hex::encode(
        SigningKey::from_bytes(&seed).verifying_key().to_bytes(),
    ))
}

unsafe fn transform(input: &mut [u8], protect: bool) -> io::Result<Vec<u8>> {
    if input.len() > 4096 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let source = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_mut_ptr(),
    };
    let mut output: CRYPT_INTEGER_BLOB = std::mem::zeroed();
    let result = if protect {
        CryptProtectData(
            &source,
            wide("MobSync device identity").as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    } else {
        CryptUnprotectData(
            &source,
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if result == 0 {
        return Err(io::Error::last_os_error());
    }
    let bytes = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
    let copy = bytes.to_vec();
    bytes.zeroize();
    LocalFree(output.pbData.cast());
    Ok(copy)
}
