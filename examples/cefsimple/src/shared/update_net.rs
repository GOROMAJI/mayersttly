use super::Res;
#[cfg(not(windows))]
pub fn get(_: &str, _: &str, _: usize) -> Res<Vec<u8>> {
    Err("Требуется Windows")
}
#[cfg(not(windows))]
pub fn sha(_: &[u8]) -> Res<String> {
    Err("Требуется Windows")
}
#[cfg(windows)]
pub use win::{get, sha};
#[cfg(windows)]
mod win {
    use super::Res;
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
    };
    type H = *mut c_void;
    #[link(name = "winhttp")]
    unsafe extern "system" {
        fn WinHttpOpen(
            agent: *const u16,
            access: u32,
            proxy: *const u16,
            bypass: *const u16,
            flags: u32,
        ) -> H;
        fn WinHttpSetTimeouts(h: H, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
        fn WinHttpConnect(h: H, host: *const u16, port: u16, reserved: u32) -> H;
        fn WinHttpOpenRequest(
            h: H,
            verb: *const u16,
            path: *const u16,
            ver: *const u16,
            referer: *const u16,
            accept: *const *const u16,
            flags: u32,
        ) -> H;
        fn WinHttpSendRequest(
            h: H,
            headers: *const u16,
            len: u32,
            body: H,
            size: u32,
            total: u32,
            ctx: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(h: H, reserved: H) -> i32;
        fn WinHttpQueryHeaders(
            h: H,
            level: u32,
            name: *const u16,
            buf: H,
            len: *mut u32,
            index: *mut u32,
        ) -> i32;
        fn WinHttpReadData(h: H, buf: H, len: u32, read: *mut u32) -> i32;
        fn WinHttpCloseHandle(h: H) -> i32;
    }
    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptHashCertificate2(
            alg: *const u16,
            flags: u32,
            reserved: H,
            data: *const u8,
            len: u32,
            out: *mut u8,
            size: *mut u32,
        ) -> i32;
    }
    struct Handle(H);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    pub fn sha(bytes: &[u8]) -> Res<String> {
        let mut digest = [0u8; 32];
        let mut len = 32;
        if unsafe {
            CryptHashCertificate2(
                wide("SHA256").as_ptr(),
                0,
                null_mut(),
                bytes.as_ptr(),
                bytes.len() as u32,
                digest.as_mut_ptr(),
                &mut len,
            )
        } == 0
            || len != 32
        {
            return Err("Ошибка SHA-256");
        }
        Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
    }
    pub fn get(host: &str, path: &str, max: usize) -> Res<Vec<u8>> {
        let err = "Ошибка сети при обращении к GitHub";
        let handle = |h: H| if h.is_null() { Err(err) } else { Ok(Handle(h)) };
        // Synchronous WinHTTP on a worker. Default certificate checks and HTTPS redirect policy.
        unsafe {
            let session = handle(WinHttpOpen(
                wide("MayerSttly-Updater/1").as_ptr(),
                4,
                null(),
                null(),
                0,
            ))?;
            if WinHttpSetTimeouts(session.0, 10000, 15000, 15000, 30000) == 0 {
                return Err(err);
            }
            let conn = handle(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
            let req = handle(WinHttpOpenRequest(
                conn.0,
                wide("GET").as_ptr(),
                wide(path).as_ptr(),
                null(),
                null(),
                null(),
                0x00800000,
            ))?;
            if WinHttpSendRequest(req.0, null(), 0, null_mut(), 0, 0, 0) == 0
                || WinHttpReceiveResponse(req.0, null_mut()) == 0
            {
                return Err(err);
            }
            let mut code = 0u32;
            let mut size = 4;
            if WinHttpQueryHeaders(
                req.0,
                19 | 0x20000000,
                null(),
                (&mut code as *mut u32).cast(),
                &mut size,
                null_mut(),
            ) == 0
                || code != 200
            {
                return Err("GitHub не вернул HTTP 200");
            }
            let mut data = Vec::new();
            let mut buf = [0u8; 65536];
            let started = std::time::Instant::now();
            loop {
                let mut n = 0;
                if started.elapsed().as_secs() > 900
                    || WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n)
                        == 0
                {
                    return Err(err);
                }
                if n == 0 {
                    break;
                }
                if data.len() + n as usize > max {
                    return Err("Превышен размер файла обновления");
                }
                data.extend_from_slice(&buf[..n as usize]);
            }
            Ok(data)
        }
    }
}
