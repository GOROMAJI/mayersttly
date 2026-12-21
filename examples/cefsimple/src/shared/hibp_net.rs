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
pub(super) fn get(path: &str) -> Result<Vec<u8>, &'static str> {
    request(path, false)
}
pub(super) fn request(path: &str, translate: bool) -> Result<Vec<u8>, &'static str> {
    let host = if translate {
        "api.mymemory.translated.net"
    } else {
        "api.pwnedpasswords.com"
    };
    let max = 2 * 1024 * 1024;
    let err = if translate {
        "Ошибка сети MyMemory"
    } else {
        "Ошибка сети при обращении к HIBP"
    };
    let handle = |h: H| if h.is_null() { Err(err) } else { Ok(Handle(h)) };
    // Synchronous WinHTTP on a worker. Default certificate checks and HTTPS redirect policy.
    unsafe {
        let session = handle(WinHttpOpen(
            wide(if translate {
                "MayerSttly-Translate/1"
            } else {
                "MayerSttly-PasswordCheck/1"
            })
            .as_ptr(),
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
        if WinHttpSendRequest(
            req.0,
            wide(if translate {
                "Accept: application/json\r\n"
            } else {
                "Add-Padding: true\r\n"
            })
            .as_ptr(),
            u32::MAX,
            null_mut(),
            0,
            0,
            0,
        ) == 0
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
            return Err(if translate {
                "MyMemory не вернул HTTP 200"
            } else {
                "HIBP не вернул HTTP 200"
            });
        }
        let mut data = Vec::new();
        let mut buf = [0u8; 65536];
        let started = std::time::Instant::now();
        loop {
            let mut n = 0;
            if started.elapsed().as_secs() > 45
                || WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0
            {
                return Err(err);
            }
            if n == 0 {
                break;
            }
            if data.len() + n as usize > max {
                return Err("Превышен размер ответа");
            }
            data.extend_from_slice(&buf[..n as usize]);
        }
        Ok(data)
    }
}
