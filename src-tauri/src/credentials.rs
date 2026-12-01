use windows_sys::Win32::Security::Credentials::*;

fn target(id: &str) -> Vec<u16> {
    format!("CoCode/AI/{id}\0").encode_utf16().collect()
}

pub fn write(id: &str, secret: &str) -> Result<(), String> {
    let mut name = target(id);
    let entry = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        CredentialBlobSize: secret.len() as u32,
        CredentialBlob: secret.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    if unsafe { CredWriteW(&entry, 0) } == 0 {
        return Err(format!(
            "无法保存 Windows 凭据：{}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

pub fn read(id: &str) -> Result<String, String> {
    let mut entry = std::ptr::null_mut();
    if unsafe { CredReadW(target(id).as_ptr(), CRED_TYPE_GENERIC, 0, &mut entry) } == 0 {
        return Err("无法读取 Windows 凭据，请在 AI 服务中重新输入密钥".into());
    }
    let bytes = unsafe {
        let credential = &*entry;
        if credential.CredentialBlobSize == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(
                credential.CredentialBlob,
                credential.CredentialBlobSize as usize,
            )
            .to_vec()
        }
    };
    unsafe { CredFree(entry.cast()) };
    String::from_utf8(bytes).map_err(|_| "凭据格式异常，请重新输入密钥".into())
}

pub fn remove(id: &str) {
    unsafe {
        CredDeleteW(target(id).as_ptr(), CRED_TYPE_GENERIC, 0);
    }
}
