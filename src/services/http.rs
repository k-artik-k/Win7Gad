use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, URL_COMPONENTS,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

/// Strict validation blocking non-HTTP(S) schemes (file://, ms-msdt:, smb UNC, javascript:, control chars).
pub fn is_safe_http_url(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() || s.len() > 2048 {
        return false;
    }
    if s.chars()
        .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '<' | '>' | '\\'))
    {
        return false;
    }
    let rest = if let Some(r) = s.strip_prefix("https://") {
        r
    } else if let Some(r) = s.strip_prefix("HTTPS://") {
        r
    } else if let Some(r) = s.strip_prefix("http://") {
        r
    } else if let Some(r) = s.strip_prefix("HTTP://") {
        r
    } else {
        return false;
    };
    let host = rest.split(&['/', '?', '#'][..]).next().unwrap_or("");
    !host.is_empty() && !host.starts_with('@') && !host.contains('@')
}

pub fn http_get_string(url: &str, timeout_ms: i32) -> Result<String, String> {
    let url = url.trim();
    if !is_safe_http_url(url) {
        return Err("Rejected unsafe or non-HTTP(S) URL".to_string());
    }

    let url_h = HSTRING::from(url);
    let mut host_buf = vec![0u16; 256];
    let mut path_buf = vec![0u16; 2048];
    let mut scheme_buf = vec![0u16; 32];

    let mut uc = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszScheme: windows::core::PWSTR(scheme_buf.as_mut_ptr()),
        dwSchemeLength: scheme_buf.len() as u32,
        lpszHostName: windows::core::PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: windows::core::PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        ..Default::default()
    };

    unsafe {
        WinHttpCrackUrl(url_h.as_wide(), 0, &mut uc)
            .map_err(|e| format!("WinHttpCrackUrl failed: {e}"))?;

        let scheme = utf16_slice_str(&scheme_buf, uc.dwSchemeLength as usize);
        let host = utf16_slice_str(&host_buf, uc.dwHostNameLength as usize);
        let path_part = utf16_slice_str(&path_buf, uc.dwUrlPathLength as usize);
        if host.is_empty() || (!scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http")) {
            return Err("Unsupported URL scheme".to_string());
        }
        let is_https = scheme.eq_ignore_ascii_case("https");
        let port = uc.nPort;

        let ua = HSTRING::from("Win7Sidebar/3.0");
        let h_session = WinHttpOpen(
            &ua,
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _ = WinHttpSetTimeouts(h_session, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        let _ = WinHttpSetOption(
            Some(h_session),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy.to_ne_bytes()),
        );

        let host_h = HSTRING::from(host);
        let h_connect = WinHttpConnect(h_session, &host_h, port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpConnect failed".to_string());
        }

        let verb = HSTRING::from("GET");
        let path_h = HSTRING::from(if path_part.is_empty() { "/" } else { &path_part });
        let flags = if is_https {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let h_req = WinHttpOpenRequest(
            h_connect,
            &verb,
            &path_h,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if h_req.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpOpenRequest failed".to_string());
        }

        let sent = WinHttpSendRequest(h_req, None, None, 0, 0, 0).is_ok();
        let recv = sent && WinHttpReceiveResponse(h_req, std::ptr::null_mut()).is_ok();
        if !recv {
            let err = windows::Win32::Foundation::GetLastError().0;
            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err(format!("HTTP request failed (win32 err {})", err));
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            h_req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut _),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .is_ok()
            && status_code >= 400
        {
            let _ = WinHttpCloseHandle(h_req);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err(format!("HTTP error status {}", status_code));
        }

        let mut body = Vec::new();
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(h_req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk_len = avail.min(65536) as usize;
            let mut buf = vec![0u8; chunk_len];
            let mut read = 0u32;
            if WinHttpReadData(
                h_req,
                buf.as_mut_ptr() as *mut _,
                chunk_len as u32,
                &mut read,
            )
            .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > 2 * 1024 * 1024 {
                break;
            }
        }

        let _ = WinHttpCloseHandle(h_req);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        Ok(String::from_utf8_lossy(&body).into_owned())
    }
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn utf16_slice_str(buf: &[u16], len: usize) -> String {
    let n = len.min(buf.len());
    let sub = &buf[..n];
    let z = sub.iter().position(|&c| c == 0).unwrap_or(sub.len());
    String::from_utf16_lossy(&sub[..z])
}

#[cfg(test)]
mod tests {
    use super::is_safe_http_url;

    #[test]
    fn url_safety_blocks_dangerous_schemes() {
        assert!(is_safe_http_url("https://example.com/feed.xml"));
        assert!(is_safe_http_url("http://news.ycombinator.com/item?id=1"));
        assert!(!is_safe_http_url("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_safe_http_url("ms-msdt:/id"));
        assert!(!is_safe_http_url("javascript:alert(1)"));
        assert!(!is_safe_http_url("\\\\evil-server\\share\\file.exe"));
        assert!(!is_safe_http_url("https://user@evil.com/phish"));
        assert!(!is_safe_http_url("https://example.com/\ncmd"));
    }
}
