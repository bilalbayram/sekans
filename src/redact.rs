use regex::Regex;
use std::sync::OnceLock;


/// Strips URL credentials, query strings, and fragments so secrets/tokens never leak into pins or prompts.
/// Handles protocol-relative URLs with extra slashes (`///user:pass@host/path`), absolute URLs with extra
/// slashes (`https:///user:pass@host/path`), and browser-parseable special single-slash URLs (`http:/user:pass@host`).
pub fn sanitize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let before_q = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    let bytes = before_q.as_bytes();
    let strip_authority = |after_slashes: &str| -> String {
        let sep_idx = after_slashes.find(['/', '\\']);
        let (authority, path) = match sep_idx {
            Some(pos) => (&after_slashes[..pos], &after_slashes[pos..]),
            None => (after_slashes, ""),
        };
        let clean_authority = authority.rsplit('@').next().unwrap_or(authority);
        format!("{clean_authority}{path}")
    };
    if bytes.len() >= 2 && matches!(bytes[0], b'/' | b'\\') && matches!(bytes[1], b'/' | b'\\') {
        let slash_end = bytes
            .iter()
            .take_while(|&&b| matches!(b, b'/' | b'\\'))
            .count();
        return format!("//{}", strip_authority(&before_q[slash_end..]));
    }
    if let Some(colon_pos) = before_q.find(':') {
        let scheme = &before_q[..colon_pos];
        let valid_scheme = !scheme.is_empty()
            && scheme.as_bytes()[0].is_ascii_alphabetic()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'));
        if valid_scheme {
            let after_colon = &before_q[colon_pos + 1..];
            let ac_bytes = after_colon.as_bytes();
            let is_special = scheme.eq_ignore_ascii_case("http")
                || scheme.eq_ignore_ascii_case("https")
                || scheme.eq_ignore_ascii_case("ws")
                || scheme.eq_ignore_ascii_case("wss")
                || scheme.eq_ignore_ascii_case("ftp");
            let has_authority = (ac_bytes.len() >= 2
                && matches!(ac_bytes[0], b'/' | b'\\')
                && matches!(ac_bytes[1], b'/' | b'\\'))
                || (is_special && !ac_bytes.is_empty() && matches!(ac_bytes[0], b'/' | b'\\'));
            if has_authority {
                let slash_end = ac_bytes
                    .iter()
                    .take_while(|&&b| matches!(b, b'/' | b'\\'))
                    .count();
                return format!("{scheme}://{}", strip_authority(&after_colon[slash_end..]));
            }
        }
    }
    before_q.to_string()
}

/// Returns true when a structured property/attribute key name indicates a secret/credential
/// (normalized across snake_case, kebab-case, camelCase, dot-notation, and space-separated spellings
/// such as `apiKey`, `api key`, `api.key`, `private key`, `sessionId`, `auth.password`).
pub fn is_sensitive_field_key(key: &str) -> bool {
    let normalized: String = key
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if normalized.is_empty() {
        return false;
    }
    normalized.contains("password")
        || normalized.contains("passwd")
        || normalized.contains("passphrase")
        || normalized.contains("secret")
        || normalized.contains("token")
        || normalized.contains("apikey")
        || normalized.contains("accesskey")
        || normalized.contains("clientkey")
        || normalized.contains("masterkey")
        || normalized.contains("signingkey")
        || normalized.contains("encryptionkey")
        || normalized.contains("sshkey")
        || normalized.contains("sessionid")
        || normalized.contains("sessionkey")
        || normalized.contains("authorization")
        || normalized.contains("authkey")
        || normalized.contains("authheader")
        || normalized.contains("privatekey")
        || normalized.contains("cookie")
        || normalized.contains("credential")
}

fn is_line_scoped_header_key(key: &str) -> bool {
    let normalized: String = key
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    normalized.contains("authorization")
        || normalized.contains("authheader")
        || normalized.contains("cookie")
}

fn is_host_or_host_port(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    if let Some((host, port)) = s.split_once(':') {
        !host.is_empty()
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
            && (host.contains('.') || host.eq_ignore_ascii_case("localhost"))
            && !port.is_empty()
            && port.bytes().all(|b| b.is_ascii_digit())
    } else {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
            && (s.contains('.') || s.eq_ignore_ascii_case("localhost"))
    }
}

/// Returns true when `bytes[pos..]` starts with an absolute URL (`scheme://...` or JSON-escaped `scheme:\/\/...`)
/// or protocol-relative URL (`//host...`).
fn starts_url_like(bytes: &[u8], pos: usize) -> bool {
    if pos >= bytes.len() {
        return false;
    }
    if bytes[pos..].starts_with(b"//")
        && pos + 2 < bytes.len()
        && !is_ascii_url_ws(bytes[pos + 2])
        && bytes[pos + 2] != b'/'
    {
        return true;
    }
    if !bytes[pos].is_ascii_alphabetic() {
        return false;
    }
    let mut j = pos + 1;
    while j < bytes.len()
        && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'+' | b'-' | b'.'))
    {
        j += 1;
    }
    (j + 3 <= bytes.len() && &bytes[j..j + 3] == b"://")
        || (j + 5 <= bytes.len() && &bytes[j..j + 5] == b":\\/\\/")
}

/// Returns true when position `pos > start` begins a new embedded URL (`scheme://`, `scheme:\/\/`, or `//host`)
/// after any separator character (`=`, `,`, `;`, `|`, `(`, `[`, `→`, `🔗`, etc.).
fn is_embedded_url_start(bytes: &[u8], pos: usize, url_start: usize, no_scheme_until: &mut usize) -> bool {
    if pos <= url_start || pos >= bytes.len() {
        return false;
    }
    let prev = bytes[pos - 1];
    if bytes[pos..].starts_with(b"//") {
        prev != b':' && prev != b'/' && starts_url_like(bytes, pos)
    } else if !prev.is_ascii_alphabetic() && bytes[pos].is_ascii_alphabetic() && pos >= *no_scheme_until {
        let mut j = pos + 1;
        while j < bytes.len()
            && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'+' | b'-' | b'.'))
        {
            j += 1;
        }
        if (j + 3 <= bytes.len() && &bytes[j..j + 3] == b"://")
            || (j + 5 <= bytes.len() && &bytes[j..j + 5] == b":\\/\\/")
        {
            true
        } else {
            *no_scheme_until = j;
            false
        }
    } else {
        false
    }
}

/// O(1) incremental classifier for URL authority prefixes so whitespace/comma checks
/// never rescan the growing prefix (strictly O(n) even on repeated spaces/commas).
#[derive(Clone, Copy)]
struct AuthPrefixState {
    only_domain_chars: bool,
    saw_dot: bool,
    host_len: usize,
    colon_count: u8,
    only_port_digits: bool,
    port_len: usize,
}

impl AuthPrefixState {
    fn new() -> Self {
        Self {
            only_domain_chars: true,
            saw_dot: false,
            host_len: 0,
            colon_count: 0,
            only_port_digits: true,
            port_len: 0,
        }
    }

    #[inline]
    fn push(&mut self, b: u8) {
        if self.colon_count == 0 {
            if b == b':' {
                self.colon_count = 1;
            } else {
                self.host_len += 1;
                if b == b'.' {
                    self.saw_dot = true;
                } else if !(b.is_ascii_alphanumeric() || b == b'-') {
                    self.only_domain_chars = false;
                }
            }
        } else if b == b':' {
            self.colon_count = 2;
            self.only_port_digits = false;
        } else if self.colon_count == 1 {
            self.port_len += 1;
            if !b.is_ascii_digit() {
                self.only_port_digits = false;
            }
        }
    }

    #[inline]
    fn host_is_domain(&self, input: &str, authority_start: usize) -> bool {
        self.only_domain_chars
            && self.host_len > 0
            && (self.saw_dot
                || (self.host_len == 9
                    && input[authority_start..authority_start + 9].eq_ignore_ascii_case("localhost")))
    }

    #[inline]
    fn prefix_is_domain(&self, input: &str, authority_start: usize) -> bool {
        self.colon_count == 0 && self.host_is_domain(input, authority_start)
    }

    #[inline]
    fn is_host_or_host_port(&self, input: &str, authority_start: usize) -> bool {
        match self.colon_count {
            0 => self.host_is_domain(input, authority_start),
            1 => self.host_is_domain(input, authority_start) && self.only_port_digits && self.port_len > 0,
            _ => false,
        }
    }

    #[inline]
    fn is_userinfo_like(&self, input: &str, authority_start: usize) -> bool {
        self.colon_count > 0 && !self.is_host_or_host_port(input, authority_start)
    }
}

/// Returns the index of the next `@` inside the same authority token (before `/`, `\/`, `?`, `#`,
/// whitespace, structural delimiters, or a hard unquoted field separator), or `None`.
/// Tracks domain/host:port/userinfo classification in O(1) per character (strictly O(n)).
fn find_next_at_in_authority(
    input: &str,
    start: usize,
    authority_start: usize,
    escaped_slashes: bool,
    quote_delim: Option<u8>,
    mut st: AuthPrefixState,
) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut k = start;
    while k < bytes.len() {
        let b = bytes[k];
        if b == b'/'
            || (escaped_slashes && b == b'\\' && k + 1 < bytes.len() && bytes[k + 1] == b'/')
            || b == b'?'
            || b == b'#'
            || matches!(b, b'\r' | b'\n' | 0x0b | 0x0c)
        {
            return None;
        }
        if matches!(b, b' ' | b'\t') && !st.is_userinfo_like(input, authority_start) {
            return None;
        }
        if matches!(b, b'"' | b'`' | b'<' | b'>')
            && (quote_delim == Some(b) || st.prefix_is_domain(input, authority_start))
        {
            return None;
        }
        if matches!(b, b',' | b';')
            && is_hard_unquoted_sep_domain(
                bytes,
                k,
                st.prefix_is_domain(input, authority_start),
                st.is_userinfo_like(input, authority_start),
            )
        {
            return None;
        }
        if b == b'@' {
            return Some(k);
        }
        st.push(b);
        k += next_char_len(input, k);
    }
    None
}

/// Returns true when a single quote `'` at `idx` closes a single-quoted URL rather than
/// being an apostrophe inside a password or query value.
fn is_closing_single_quote(
    input: &str,
    idx: usize,
    in_auth: bool,
    prefix_is_domain: bool,
    in_query: bool,
    has_later_at: bool,
) -> bool {
    let bytes = input.as_bytes();
    let next = idx + 1;
    if next >= bytes.len() {
        return true;
    }
    let nb = bytes[next];
    if in_auth {
        if matches!(nb, b',' | b';')
            && is_hard_unquoted_sep_domain(bytes, next, prefix_is_domain, false)
        {
            return true;
        }
        if has_later_at {
            return false;
        }
    }
    if in_query {
        if matches!(nb, b',' | b';') {
            let after = next + 1;
            return after >= bytes.len()
                || is_ascii_url_ws(bytes[after])
                || matches!(bytes[after], b'\'' | b'"' | b'{' | b'}' | b']' | b')');
        }
        if matches!(nb, b')' | b']' | b'}' | b'>') {
            let after = next + 1;
            if after >= bytes.len()
                || is_ascii_url_ws(bytes[after])
                || matches!(bytes[after], b'\'' | b'"' | b')' | b']' | b'}' | b'>')
            {
                return true;
            }
            if matches!(bytes[after], b',' | b';' | b'.') {
                let after2 = after + 1;
                return after2 >= bytes.len()
                    || is_ascii_url_ws(bytes[after2])
                    || matches!(bytes[after2], b'\'' | b'"' | b'{' | b'}' | b']' | b')');
            }
            return false;
        }
        return is_ws_at(input, next);
    }
    is_ws_at(input, next)
        || matches!(nb, b',' | b';' | b')' | b']' | b'}' | b'>' | b':' | b'=')
}

/// Checks whether `input[start..]` is a relative route/query/fragment containing `=`
/// (e.g. `./checkout?code=PRIVATE`, `-callback?code=PRIVATE`, `~user?code=PRIVATE`,
/// `checkout?preview,yes&code=PRIVATE`, `checkout?O'Neil&code=PRIVATE`, `?code=PRIVATE`, `#code=PRIVATE`).
/// Returns `(matched, scanned_end)` so the caller can skip rescanning failed runs in amortized O(n) time.
fn scan_relative_query_or_frag_at(input: &str, start: usize) -> (bool, usize) {
    let bytes = input.as_bytes();
    if start >= bytes.len()
        || !(bytes[start].is_ascii_alphanumeric()
            || matches!(bytes[start], b'.' | b'_' | b'-' | b'~' | b'?' | b'#'))
    {
        return (false, start);
    }
    let mut k = start;
    while k < bytes.len() {
        let b = bytes[k];
        if b == b'?' || b == b'#' {
            let mut q = k + 1;
            let mut saw_eq = false;
            while q < bytes.len() {
                let qb = bytes[q];
                if qb == b'=' {
                    saw_eq = true;
                    q += 1;
                } else if qb.is_ascii_alphanumeric()
                    || matches!(
                        qb,
                        b'.' | b'_' | b'~' | b'-' | b'%' | b'[' | b']' | b'&' | b'+' | b'/'
                            | b':' | b'#' | b'?' | b'!' | b'$' | b'*' | b'@' | b'(' | b')'
                    )
                    || (matches!(qb, b',' | b';')
                        && q + 1 < bytes.len()
                        && !is_ascii_url_ws(bytes[q + 1])
                        && !matches!(bytes[q + 1], b'\'' | b'"' | b'{' | b'}' | b']' | b')'))
                    || (qb == b'\''
                        && q + 1 < bytes.len()
                        && !is_ascii_url_ws(bytes[q + 1])
                        && !matches!(bytes[q + 1], b',' | b';' | b')' | b']' | b'}' | b'>'))
                {
                    q += 1;
                } else {
                    break;
                }
            }
            return (saw_eq, q);
        }
        if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'-' | b'/') {
            k += 1;
        } else if !b.is_ascii() && !is_ws_at(input, k) {
            k += input[k..].chars().next().map_or(1, char::len_utf8);
        } else {
            return (false, k);
        }
    }
    (false, k)
}

/// Single-pass O(n) key-value credential redactor supporting:
/// - Complete quoted property names (including `.`, `[...]`, spaces: `"auth.password"`, `"user[password]"`, `"password confirmation"`)
/// - Arbitrary-length bare identifier keys (`veryLongApplicationSpecificConfigurationPrefixToken`)
/// - Whitespace including newlines around separators (`{"password":\n  "PRIVATE"}`)
/// - Multiline closed or truncated quoted strings (`"`, `'`, `` ` ``) including `\` + newline
/// - Backslash-escaped nested JSON strings & containers with exact odd/even backslash parity (`"x\\"`, `\"`)
/// - Balanced arrays/objects, valid JSON redaction for numeric values, and idempotent `[REDACTED]` preservation.
///
/// Unified whitespace classification shared identically between Rust and JavaScript
/// (union of Rust `char::is_whitespace` and ECMAScript `\s`, covering `\v`, `\f`, `\u{0085}`,
/// `\u{00A0}`, `\u{FEFF}`, etc.).
#[inline]
fn is_redactor_ws(ch: char) -> bool {
    matches!(
        ch,
        ' ' | '\t'
            | '\n'
            | '\r'
            | '\x0b'
            | '\x0c'
            | '\u{0085}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

#[inline]
fn is_redactor_horiz_ws(ch: char) -> bool {
    is_redactor_ws(ch) && !matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

#[inline]
fn is_ascii_url_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

#[inline]
fn is_horiz_ws_at(input: &str, idx: usize) -> bool {
    input
        .get(idx..)
        .and_then(|s| s.chars().next())
        .is_some_and(is_redactor_horiz_ws)
}

#[inline]
fn next_char_len(s: &str, idx: usize) -> usize {
    s.get(idx..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8)
}

/// Decodes JS/JSON `\uXXXX`, `\u{X...}`, and `\xXX` escapes anywhere inside a key slice
/// (quoted or bracketed, e.g. `user["p\u0061ssword"]`, `user["p\u{61}ssword"]`, `user["p\x61ssword"]`)
/// so `is_sensitive_field_key` recognizes it.
fn decode_key_unicode_escapes(key_slice: &str) -> String {
    if !key_slice.contains("\\u")
        && !key_slice.contains("\\U")
        && !key_slice.contains("\\x")
        && !key_slice.contains("\\X")
    {
        return key_slice.to_string();
    }
    let bytes = key_slice.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b'\\' && i + 2 < len {
            if matches!(bytes[i + 1], b'u' | b'U') {
                if bytes[i + 2] == b'{' {
                    let mut end = i + 3;
                    while end < len && bytes[end].is_ascii_hexdigit() {
                        end += 1;
                    }
                    if end > i + 3 && end < len && bytes[end] == b'}' {
                        let hex = &key_slice[i + 3..end];
                        let trimmed = hex.trim_start_matches('0');
                        let sig = if trimmed.is_empty() { "0" } else { trimmed };
                        if sig.len() <= 6
                            && let Ok(cp) = u32::from_str_radix(sig, 16)
                            && let Some(ch) = char::from_u32(cp)
                        {
                            out.push(ch);
                            i = end + 1;
                            continue;
                        }
                    }
                } else if i + 6 <= len
                    && let Some(u1) = parse_hex4(&bytes[i + 2..i + 6])
                {
                    if let Some(ch) = char::from_u32(u1 as u32) {
                        out.push(ch);
                    }
                    i += 6;
                    continue;
                }
            } else if matches!(bytes[i + 1], b'x' | b'X')
                && i + 4 <= len
                && bytes[i + 2].is_ascii_hexdigit()
                && bytes[i + 3].is_ascii_hexdigit()
                && let Ok(cp) = u32::from_str_radix(&key_slice[i + 2..i + 4], 16)
                && let Some(ch) = char::from_u32(cp)
            {
                out.push(ch);
                i += 4;
                continue;
            }
        }
        let ch = key_slice[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Decodes JSON/JS `\uXXXX`, `\u{...}`, `\xXX` escapes inside a quoted key slice
/// so truncated JSON objects like `{"pass\u0077ord":"PRIVATE"` still match `is_sensitive_field_key`.
fn decode_quoted_key_for_check(key_slice: &str) -> String {
    if key_slice.contains("\\u")
        || key_slice.contains("\\U")
        || key_slice.contains("\\x")
        || key_slice.contains("\\X")
    {
        let wrapped = format!("\"{key_slice}\"");
        if let Ok(decoded) = serde_json::from_str::<String>(&wrapped) {
            return decoded;
        }
        return decode_key_unicode_escapes(key_slice);
    }
    key_slice.to_string()
}

fn redact_sensitive_key_values(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;
    let mut no_plain_dq_until = 0usize;
    let mut no_plain_sq_until = 0usize;
    let mut no_esc_dq_until = 0usize;

    while i < len {
        // Attempt 1: Complete quoted property key (`"key":`, `'key':`, `\"key\":`) — NO length cap,
        // strictly O(n) via memoized unclosed-quote boundaries.
        let mut matched_key: Option<(usize, usize, Option<u8>, bool, bool)> = None;
        let is_esc_open = bytes[i] == b'\\' && i + 1 < len && bytes[i + 1] == b'"';
        let is_plain_quote_open =
            matches!(bytes[i], b'"' | b'\'') && !(i > 0 && bytes[i - 1] == b'\\');
        let can_scan_quote = if is_esc_open {
            i >= no_esc_dq_until
        } else if is_plain_quote_open {
            if bytes[i] == b'"' {
                i >= no_plain_dq_until
            } else {
                i >= no_plain_sq_until
            }
        } else {
            false
        };
        if can_scan_quote {
            let (q_ch, key_start, is_esc) = if is_esc_open {
                (b'"', i + 2, true)
            } else {
                (bytes[i], i + 1, false)
            };
            let mut k = key_start;
            let mut close_end: Option<usize> = None;
            while k < len {
                let cb = bytes[k];
                if cb == b'\r' || cb == b'\n' {
                    break;
                }
                if is_esc {
                    if cb == b'\\' {
                        let mut bs = 0usize;
                        while k + bs < len && bytes[k + bs] == b'\\' {
                            bs += 1;
                        }
                        if k + bs < len && bytes[k + bs] == b'"' {
                            if bs % 4 == 1 {
                                close_end = Some(k + bs + 1);
                                break;
                            }
                            k = k + bs + 1;
                            continue;
                        }
                        k += bs;
                        continue;
                    }
                    if cb == b'"' {
                        break;
                    }
                } else {
                    if cb == b'\\' {
                        let mut bs = 0usize;
                        while k + bs < len && bytes[k + bs] == b'\\' {
                            bs += 1;
                        }
                        k += if (bs & 1) == 1 && k + bs < len {
                            bs + next_char_len(input, k + bs)
                        } else {
                            bs
                        };
                        continue;
                    }
                    if cb == q_ch {
                        close_end = Some(k + 1);
                        break;
                    }
                }
                k += next_char_len(input, k);
            }
            if let Some(after_q) = close_end {
                let key_slice = &input[key_start..k];
                // Only treat as a quoted key if immediately followed by whitespace (including Unicode/escaped JSON ws) + `:` or `=`
                let mut p = after_q;
                while p < len {
                    if is_ws_at(input, p) {
                        p += next_char_len(input, p);
                        continue;
                    }
                    if is_esc && bytes[p] == b'\\' {
                        let mut bs = 0usize;
                        while p + bs < len && bytes[p + bs] == b'\\' {
                            bs += 1;
                        }
                        if p + bs < len && matches!(bytes[p + bs], b'n' | b'r' | b't') {
                            p += bs + 1;
                            continue;
                        }
                    }
                    break;
                }
                let decoded_key = decode_quoted_key_for_check(key_slice);
                if p < len
                    && matches!(bytes[p], b':' | b'=')
                    && is_sensitive_field_key(&decoded_key)
                {
                    matched_key = Some((
                        i,
                        p,
                        Some(q_ch),
                        is_esc,
                        is_line_scoped_header_key(&decoded_key),
                    ));
                }
            } else if is_esc {
                no_esc_dq_until = k;
            } else if q_ch == b'"' {
                no_plain_dq_until = k;
            } else {
                no_plain_sq_until = k;
            }
        }

        // Attempt 2: Bare identifier key (`password=`, `.password=`, `api.key=`, `user[password]=`,
        // `API  Key:`, `API\tKey:`, `veryLong...Token=`, or inside outer string `aria-label="token=..."`)
        if matched_key.is_none() {
            let b = bytes[i];
            let prev_blocks_ident = i > 0
                && (bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'_'
                    || bytes[i - 1] == b'-'
                    || (bytes[i - 1] == b'.'
                        && i >= 2
                        && (bytes[i - 2].is_ascii_alphanumeric()
                            || bytes[i - 2] == b'_'
                            || bytes[i - 2] == b'-')));
            let is_ident_start =
                (b.is_ascii_alphanumeric() || b == b'_' || b == b'-') && !prev_blocks_ident;
            if is_ident_start {
                let mut key_end = i + 1;
                while key_end < len {
                    let kb = bytes[key_end];
                    if kb.is_ascii_alphanumeric()
                        || kb == b'_'
                        || kb == b'-'
                        || (kb == b'.'
                            && key_end + 1 < len
                            && (bytes[key_end + 1].is_ascii_alphanumeric()
                                || bytes[key_end + 1] == b'_'
                                || bytes[key_end + 1] == b'-'))
                    {
                        key_end += 1;
                    } else if kb == b'['
                        || (is_horiz_ws_at(input, key_end) && {
                            let mut s0 = key_end + next_char_len(input, key_end);
                            while s0 < len && is_horiz_ws_at(input, s0) {
                                s0 += next_char_len(input, s0);
                            }
                            s0 < len && bytes[s0] == b'['
                        })
                    {
                        let mut br_open = key_end;
                        while br_open < len && is_horiz_ws_at(input, br_open) {
                            br_open += next_char_len(input, br_open);
                        }
                        let mut bk = br_open + 1;
                        while bk < len {
                            let cb = bytes[bk];
                            if cb.is_ascii_alphanumeric()
                                || matches!(cb, b'_' | b'-' | b'.' | b'"' | b'\'' | b'\\' | b'{' | b'}')
                            {
                                bk += 1;
                            } else if is_horiz_ws_at(input, bk) {
                                bk += next_char_len(input, bk);
                            } else {
                                break;
                            }
                        }
                        if bk > br_open && bk < len && bytes[bk] == b']' {
                            key_end = bk + 1;
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                let key_str = &input[i..key_end];
                let mut p = key_end;
                while p < len && is_horiz_ws_at(input, p) {
                    p += next_char_len(input, p);
                }
                let sep_is_valid = p < len
                    && (bytes[p] == b'='
                        || (bytes[p] == b':'
                            && !bytes[p..].starts_with(b"://")
                            && !bytes[p..].starts_with(b":\\/\\/")));
                let decoded_bare = decode_key_unicode_escapes(key_str);
                if sep_is_valid && is_sensitive_field_key(&decoded_bare) {
                    matched_key = Some((
                        i,
                        p,
                        None,
                        false,
                        is_line_scoped_header_key(&decoded_bare),
                    ));
                } else {
                    // Check bounded 2-word horizontal-whitespace-separated header/label keys
                    // (e.g. `API Key: PRIVATE`, `API  Key: PRIVATE`, `API\tKey: PRIVATE`, `API Key\u00A0: PRIVATE`)
                    if p > key_end
                        && p < len
                        && (bytes[p].is_ascii_alphanumeric() || bytes[p] == b'_')
                    {
                        let mut w2_end = p + 1;
                        while w2_end < len
                            && (bytes[w2_end].is_ascii_alphanumeric()
                                || bytes[w2_end] == b'_'
                                || bytes[w2_end] == b'-'
                                || (bytes[w2_end] == b'.'
                                    && w2_end + 1 < len
                                    && bytes[w2_end + 1].is_ascii_alphanumeric()))
                        {
                            w2_end += 1;
                        }
                        let mut p2 = w2_end;
                        while p2 < len && is_horiz_ws_at(input, p2) {
                            p2 += next_char_len(input, p2);
                        }
                        let sep2_valid = p2 < len
                            && (bytes[p2] == b'='
                                || (bytes[p2] == b':'
                                    && !bytes[p2..].starts_with(b"://")
                                    && !bytes[p2..].starts_with(b":\\/\\/")));
                        let decoded_w2 = decode_key_unicode_escapes(&input[i..w2_end]);
                        if sep2_valid && is_sensitive_field_key(&decoded_w2) {
                            matched_key = Some((
                                i,
                                p2,
                                None,
                                false,
                                is_line_scoped_header_key(&decoded_w2),
                            ));
                        }
                    }
                    if matched_key.is_none() {
                        out.push_str(key_str);
                        i = key_end;
                        continue;
                    }
                }
            }
        }

        let Some((emit_start, sep_pos, open_quote, is_escaped_json, is_line_header)) = matched_key
        else {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        };

        let sep_ch = bytes[sep_pos];
        let mut p = sep_pos + 1;
        while p < len {
            if is_ws_at(input, p) {
                p += next_char_len(input, p);
                continue;
            }
            if bytes[p] == b'\\' {
                let mut bs = 0usize;
                while p + bs < len && bytes[p + bs] == b'\\' {
                    bs += 1;
                }
                if p + bs < len && matches!(bytes[p + bs], b'n' | b'r' | b't') {
                    p += bs + 1;
                    continue;
                }
            }
            break;
        }
        if p >= len {
            out.push_str(&input[emit_start..p]);
            i = p;
            continue;
        }

        out.push_str(&input[emit_start..p]);
        let val_start = p;

        // Case A: Backslash-escaped JSON string value (`\"...\"`), whether the key was escaped (`\"password\":\"...\"`)
        // or plain inside an outer JSON string (`{"msg":"password=\"PRIVATE\"","trail":"...`).
        let escaped_open_end = if bytes[val_start] == b'\\' {
            let mut q = val_start;
            while q < len && bytes[q] == b'\\' {
                q += 1;
            }
            if q < len && bytes[q] == b'"' && (q - val_start) % 4 == 1 {
                Some(q + 1)
            } else {
                None
            }
        } else {
            None
        };

        if let Some(after_open) = escaped_open_end {
            let mut k = after_open;
            while k < len {
                if bytes[k] == b'\\' {
                    let mut bs = 0usize;
                    while k + bs < len && bytes[k + bs] == b'\\' {
                        bs += 1;
                    }
                    if k + bs < len && bytes[k + bs] == b'"' {
                        if (bs & 1) == 0 {
                            // Even backslashes before `"` closes the outer JSON string
                            k += bs;
                            break;
                        }
                        if bs % 4 == 1 {
                            k = k + bs + 1;
                            break;
                        }
                        k = k + bs + 1;
                        continue;
                    }
                    // Strictly O(n): advance past the entire backslash run
                    k += bs;
                    continue;
                }
                if bytes[k] == b'"' || bytes[k] == b'\r' || bytes[k] == b'\n' {
                    break;
                }
                k += input[k..].chars().next().map_or(1, char::len_utf8);
            }
            out.push_str(r#"\"[REDACTED]\""#);
            i = k;
            continue;
        }

        let vb = bytes[val_start];
        if matches!(vb, b'"' | b'\'' | b'`') {
            // Quoted string value (single-line, multiline, backslash-newline, or truncated)
            let q = vb;
            let mut k = val_start + 1;
            while k < len {
                if bytes[k] == b'\\' {
                    let mut bs = 0usize;
                    while k + bs < len && bytes[k + bs] == b'\\' {
                        bs += 1;
                    }
                    if bs % 2 == 1 && k + bs < len {
                        let next_len = input[k + bs..].chars().next().map_or(1, char::len_utf8);
                        k += bs + next_len;
                    } else {
                        k += bs;
                    }
                    continue;
                }
                if bytes[k] == q {
                    k += 1;
                    break;
                }
                k += input[k..].chars().next().map_or(1, char::len_utf8);
            }
            out.push(q as char);
            out.push_str("[REDACTED]");
            out.push(q as char);
            i = k;
            continue;
        }

        if input[val_start..].starts_with("[REDACTED]") {
            let mut k = val_start + "[REDACTED]".len();
            if is_line_header {
                k = scan_line_header_end(input, k);
            } else {
                let mut unq_br = 0usize;
                let mut unq_brace = 0usize;
                while k < len {
                    let cb = bytes[k];
                    if is_ws_at(input, k)
                        || matches!(cb, b'&' | b';' | b',' | b'"' | b'`')
                        || (cb == b']' && unq_br == 0)
                        || (cb == b'}' && unq_brace == 0)
                    {
                        break;
                    }
                    if cb == b'[' {
                        unq_br += 1;
                    } else if cb == b']' {
                        unq_br -= 1;
                    } else if cb == b'{' {
                        unq_brace += 1;
                    } else if cb == b'}' {
                        unq_brace -= 1;
                    }
                    k += next_char_len(input, k);
                }
            }
            out.push_str("[REDACTED]");
            i = k;
            continue;
        }

        if vb == b'[' || vb == b'{' {
            // Balanced container value (ordinary JSON or backslash-escaped nested JSON)
            let open_ch = vb;
            let close_ch = if open_ch == b'[' { b']' } else { b'}' };
            let mut k = val_start + 1;
            let mut depth = 1usize;
            let mut in_quote: Option<u8> = None;
            let mut in_esc_quote = false;
            while k < len && depth > 0 {
                let cb = bytes[k];
                if is_escaped_json {
                    if cb == b'\\' {
                        let mut bs = 0usize;
                        while k + bs < len && bytes[k + bs] == b'\\' {
                            bs += 1;
                        }
                        if k + bs < len && bytes[k + bs] == b'"' {
                            if (bs & 1) == 0 {
                                // Outer JSON string terminated
                                k += bs;
                                break;
                            }
                            if bs % 4 == 1 {
                                in_esc_quote = !in_esc_quote;
                            }
                            k = k + bs + 1;
                            continue;
                        }
                        k += bs;
                        continue;
                    }
                    if !in_esc_quote {
                        if cb == b'"' {
                            break;
                        }
                        if cb == open_ch {
                            depth += 1;
                        } else if cb == close_ch {
                            depth -= 1;
                        }
                    }
                    k += 1;
                } else {
                    if let Some(q) = in_quote {
                        if cb == b'\\' {
                            let mut bs = 0usize;
                            while k + bs < len && bytes[k + bs] == b'\\' {
                                bs += 1;
                            }
                            k += if bs % 2 == 1 && k + bs < len {
                                bs + next_char_len(input, k + bs)
                            } else {
                                bs
                            };
                            continue;
                        }
                        if cb == q {
                            in_quote = None;
                        }
                    } else if cb == b'"' || cb == b'\'' {
                        in_quote = Some(cb);
                    } else if cb == open_ch {
                        depth += 1;
                    } else if cb == close_ch {
                        depth -= 1;
                    }
                    k += next_char_len(input, k);
                }
            }
            // Consume any immediately-attached unquoted trailing suffix (e.g. `password=[1]PRIVATE`)
            while !is_escaped_json && k < len {
                let cb = bytes[k];
                if is_ws_at(input, k)
                    || matches!(cb, b'&' | b';' | b',' | b'"' | b'\'' | b'`' | b'}' | b']')
                {
                    break;
                }
                k += next_char_len(input, k);
            }
            if is_escaped_json {
                out.push_str(r#"\"[REDACTED]\""#);
            } else {
                out.push_str("\"[REDACTED]\"");
            }
            i = k;
            continue;
        }

        // Unquoted value (e.g. `password=O'PRIVATE`, `password=abc[1]PRIVATE`, `{"password":123456}`,
        // or line-scoped headers `headers["Authorization"] = Bearer PRIVATE`, `headers["Cookie"]=sid=ok; session=PRIVATE`)
        let mut k = val_start;
        if is_line_header {
            k = scan_line_header_end(input, val_start);
        } else {
            let mut unq_br: i32 = 0;
            let mut unq_brace: i32 = 0;
            while k < len {
                let cb = bytes[k];
                if is_ws_at(input, k)
                    || matches!(cb, b'&' | b';' | b',' | b'"' | b'`')
                    || (cb == b']' && unq_br == 0)
                    || (cb == b'}' && unq_brace == 0)
                {
                    break;
                }
                if cb == b'[' {
                    unq_br += 1;
                } else if cb == b']' {
                    unq_br -= 1;
                } else if cb == b'{' {
                    unq_brace += 1;
                } else if cb == b'}' {
                    unq_brace -= 1;
                }
                k += next_char_len(input, k);
            }
        }
        if k == val_start {
            i = val_start;
            continue;
        }
        if is_escaped_json {
            out.push_str(r#"\"[REDACTED]\""#);
        } else if open_quote == Some(b'"') && sep_ch == b':' && !is_line_header {
            out.push_str("\"[REDACTED]\"");
        } else {
            out.push_str("[REDACTED]");
        }
        i = k;
    }

    out
}

/// Returns true when `,` or `;` at `idx` is immediately followed by a known sensitive
/// credential field (`password=`, `token:`, `'password':`, etc.).
fn starts_sensitive_field_key(bytes: &[u8], idx: usize) -> bool {
    let mut k = idx + 1;
    if k >= bytes.len() {
        return false;
    }
    let next = bytes[k];
    let quoted_key = if matches!(next, b'\'' | b'"') {
        k += 1;
        Some(next)
    } else {
        None
    };
    let key_start = k;
    while k < bytes.len()
        && (bytes[k].is_ascii_alphanumeric() || matches!(bytes[k], b'_' | b'-' | b'.'))
    {
        k += 1;
    }
    if k == key_start {
        return false;
    }
    let key_slice = &bytes[key_start..k];
    if let Some(q) = quoted_key {
        if k >= bytes.len() || bytes[k] != q {
            return false;
        }
        k += 1;
    }
    while k < bytes.len() && is_ascii_url_ws(bytes[k]) {
        k += 1;
    }
    if k >= bytes.len() || !matches!(bytes[k], b'=' | b':') {
        return false;
    }
    std::str::from_utf8(key_slice).is_ok_and(is_sensitive_field_key)
}

/// Returns true when `,` or `;` in an unquoted string definitely terminates an authority/path token.
/// Takes incremental `prefix_is_domain` (O(1)) so repeated authority commas never rescan the prefix.
/// Scans an unquoted line-scoped header value (`Cookie: prefs={}; sid=PRIVATE`,
/// `authHeader=Digest realm="{}", response="PRIVATE"`, `{Authorization: Bearer PRIVATE}`)
/// while tracking nested quotes and `{...}` braces so interior `}` never terminates redaction early.
fn scan_line_header_end(input: &str, start: usize) -> usize {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut k = start;
    let mut brace_depth: usize = 0;
    let mut in_q: Option<u8> = None;
    while k < len {
        let cb = bytes[k];
        if cb == b'\r' || cb == b'\n' {
            break;
        }
        if let Some(q) = in_q {
            if cb == b'\\' {
                k += if k + 1 < len {
                    1 + next_char_len(input, k + 1)
                } else {
                    1
                };
                continue;
            }
            if cb == q {
                in_q = None;
            }
        } else if cb == b'"' || cb == b'\'' {
            in_q = Some(cb);
        } else if cb == b'{' {
            brace_depth += 1;
        } else if cb == b'}' {
            if brace_depth > 0 {
                brace_depth -= 1;
            } else {
                break;
            }
        }
        k += next_char_len(input, k);
    }
    k
}

fn is_hard_unquoted_sep_domain(
    bytes: &[u8],
    idx: usize,
    prefix_is_domain: bool,
    is_userinfo_like: bool,
) -> bool {
    let next_idx = idx + 1;
    if next_idx >= bytes.len() {
        return true;
    }
    let next = bytes[next_idx];
    if matches!(next, b'\r' | b'\n' | 0x0b | 0x0c | b'"' | b'`' | b'{' | b'}' | b'<' | b'>') {
        return true;
    }
    if matches!(next, b' ' | b'\t') && !is_userinfo_like {
        return true;
    }
    prefix_is_domain && starts_sensitive_field_key(bytes, idx)
}

fn is_ws_at(input: &str, idx: usize) -> bool {
    input
        .get(idx..)
        .and_then(|s| s.chars().next())
        .is_some_and(is_redactor_ws)
}

/// Sanitizes embedded absolute URLs (`scheme://...`), protocol-relative URLs (`//host/...`),
/// and relative routes (`/path?...`) in one strictly linear O(n) delimiter-aware pass:
/// - Recognizes absolute URL schemes of arbitrary length via `no_scheme_until` memoization.
/// - Redacts URL authority userinfo (`user:pass@`, `:pass@`, `token@`) with O(n) cached `@`
///   lookahead across single-quoted and parenthesized authorities.
/// - Strips query strings and fragments across nested punctuation (`()`, `[]`, `'`, `,`).
fn sanitize_embedded_urls(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;
    let mut no_scheme_until = 0usize;
    let mut no_rel_qf_until = 0usize;

    while i < len {
        let prev_byte = if i > 0 { Some(bytes[i - 1]) } else { None };
        let is_scheme_boundary = prev_byte.is_none_or(|b| !b.is_ascii_alphabetic());
        let is_slash_boundary = prev_byte
            .is_none_or(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'-')));

        let quote_delim = match prev_byte {
            Some(b @ (b'"' | b'\'' | b'`')) => Some(b),
            _ => None,
        };
        let paren_enclosed = prev_byte == Some(b'(');
        let bracket_enclosed = prev_byte == Some(b'[');

        // Classify whether position `i` starts an absolute URL (`scheme://` or JSON-escaped `scheme:\/\/`),
        // protocol-relative URL (`//host`), or relative route.
        // Memoized `no_scheme_until` + `no_rel_qf_until` + single-consumption guarantees strictly O(n) time.
        let url_kind: Option<(bool, usize, bool)> = if bytes[i..].starts_with(b"//") {
            if is_slash_boundary
                && prev_byte != Some(b':')
                && i + 2 < len
                && !is_ws_at(input, i + 2)
                && bytes[i + 2] != b'/'
            {
                Some((true, i + 2, false))
            } else {
                None
            }
        } else if bytes[i] == b'/' {
            if is_slash_boundary {
                Some((false, i + 1, false))
            } else {
                None
            }
        } else if is_scheme_boundary && bytes[i].is_ascii_alphabetic() {
            let mut matched_scheme = None;
            if i >= no_scheme_until {
                let mut j = i + 1;
                while j < len
                    && (bytes[j].is_ascii_alphanumeric() || matches!(bytes[j], b'+' | b'-' | b'.'))
                {
                    j += 1;
                }
                if j + 3 <= len && &bytes[j..j + 3] == b"://" {
                    let mut ap = j + 3;
                    while ap < len && bytes[ap] == b'/' {
                        ap += 1;
                    }
                    matched_scheme = Some((true, ap, false));
                } else if j + 5 <= len && &bytes[j..j + 5] == b":\\/\\/" {
                    let mut ap = j + 5;
                    while ap + 1 < len && bytes[ap] == b'\\' && bytes[ap + 1] == b'/' {
                        ap += 2;
                    }
                    matched_scheme = Some((true, ap, true));
                } else {
                    no_scheme_until = j;
                }
            }
            if matched_scheme.is_some() {
                matched_scheme
            } else if is_slash_boundary && i >= no_rel_qf_until {
                let (matched, end) = scan_relative_query_or_frag_at(input, i);
                if matched {
                    Some((false, i, false))
                } else {
                    no_rel_qf_until = end;
                    None
                }
            } else {
                None
            }
        } else if is_slash_boundary && i >= no_rel_qf_until {
            let (matched, end) = scan_relative_query_or_frag_at(input, i);
            if matched {
                Some((false, i, false))
            } else {
                no_rel_qf_until = end;
                None
            }
        } else {
            None
        };

        if let Some((has_authority, after_prefix, escaped_slashes)) = url_kind {
            let mut j = after_prefix;
            let mut auth_at_pos: Option<usize> = None;
            let mut saw_ambiguous_sensitive_sep = false;

            // Scan authority with O(n) cached `@` lookahead and O(1) incremental domain tracking
            if has_authority {
                let mut auth_paren_depth: i32 = 0;
                let mut auth_bracket_depth: i32 = 0;
                let mut auth_brace_depth: i32 = 0;
                let mut auth_st = AuthPrefixState::new();
                let mut cached_next_at: Option<Option<usize>> = None;
                let mut has_later_at = |from: usize, cur_st: AuthPrefixState| -> bool {
                    if let Some(prev) = cached_next_at {
                        match prev {
                            Some(pos) if pos >= from => return true,
                            None => return false,
                            _ => {}
                        }
                    }
                    let found = find_next_at_in_authority(
                        input,
                        from,
                        after_prefix,
                        escaped_slashes,
                        quote_delim,
                        cur_st,
                    );
                    cached_next_at = Some(found);
                    found.is_some()
                };
                while j < len {
                    let b = bytes[j];
                    if b == b'/'
                        || (escaped_slashes && b == b'\\' && j + 1 < len && bytes[j + 1] == b'/')
                        || b == b'?'
                        || b == b'#'
                    {
                        break;
                    }
                    if matches!(b, b'\r' | b'\n' | 0x0b | 0x0c)
                        || is_embedded_url_start(bytes, j, after_prefix, &mut no_scheme_until)
                    {
                        break;
                    }
                    let prefix_is_domain = auth_st.prefix_is_domain(input, after_prefix);
                    let userinfo_like = auth_st.is_userinfo_like(input, after_prefix);
                    let mut next_st = auth_st;
                    next_st.push(b);
                    if matches!(b, b' ' | b'\t')
                        && (auth_at_pos.is_some()
                            || !userinfo_like
                            || !has_later_at(j + 1, next_st))
                    {
                        break;
                    }
                    if matches!(b, b'"' | b'`' | b'<' | b'>')
                        && (quote_delim == Some(b)
                            || prefix_is_domain
                            || !has_later_at(j + 1, next_st))
                    {
                        break;
                    }
                    if b == b'{' {
                        if auth_brace_depth > 0 || has_later_at(j + 1, next_st) {
                            auth_brace_depth += 1;
                        } else {
                            break;
                        }
                    } else if b == b'}' {
                        if auth_brace_depth > 0 {
                            auth_brace_depth -= 1;
                        } else if !has_later_at(j + 1, next_st) {
                            break;
                        }
                    }
                    if let Some(qd) = quote_delim {
                        if b == qd
                            && (qd != b'\''
                                || is_closing_single_quote(
                                    input,
                                    j,
                                    true,
                                    prefix_is_domain,
                                    false,
                                    has_later_at(j + 1, next_st),
                                ))
                        {
                            break;
                        }
                        if matches!(b, b',' | b';') && starts_sensitive_field_key(bytes, j) {
                            saw_ambiguous_sensitive_sep = true;
                        }
                    } else {
                        if b == b'(' {
                            auth_paren_depth += 1;
                        } else if b == b')' {
                            if auth_paren_depth > 0 {
                                auth_paren_depth -= 1;
                            } else if paren_enclosed && !has_later_at(j + 1, next_st) {
                                break;
                            }
                        } else if b == b'[' {
                            auth_bracket_depth += 1;
                        } else if b == b']' {
                            if auth_bracket_depth > 0 {
                                auth_bracket_depth -= 1;
                            } else if bracket_enclosed && !has_later_at(j + 1, next_st) {
                                break;
                            }
                        }
                        if matches!(b, b',' | b';') {
                            if is_hard_unquoted_sep_domain(bytes, j, prefix_is_domain, userinfo_like)
                                || (matches!(bytes.get(j + 1), Some(b' ' | b'\t'))
                                    && (auth_at_pos.is_some() || !has_later_at(j + 1, next_st)))
                                || (auth_at_pos.is_some() && !has_later_at(j + 1, next_st))
                            {
                                break;
                            }
                            if starts_sensitive_field_key(bytes, j) {
                                saw_ambiguous_sensitive_sep = true;
                            }
                        }
                        if b == b'\'' {
                            let ends_here = j + 1 >= len
                                || is_ascii_url_ws(bytes[j + 1])
                                || ((matches!(bytes[j + 1], b'}' | b'>') || auth_at_pos.is_some())
                                    && !has_later_at(j + 1, next_st));
                            if ends_here {
                                break;
                            }
                        }
                    }
                    if b == b'@' {
                        auth_at_pos = Some(j);
                    }
                    auth_st = next_st;
                    j += input[j..].chars().next().map_or(1, char::len_utf8);
                }
            }

            // Scan path segment only if we didn't terminate authority on an external delimiter.
            let mut q_pos: Option<usize> = None;
            let can_scan_path = !has_authority
                || (j < len
                    && (matches!(bytes[j], b'/' | b'?' | b'#')
                        || (escaped_slashes
                            && bytes[j] == b'\\'
                            && j + 1 < len
                            && bytes[j + 1] == b'/')));
            if can_scan_path {
                while j < len {
                    let b = bytes[j];
                    if is_ws_at(input, j)
                        || matches!(b, b'<' | b'>' | b'"' | b'`' | b'{' | b'}' | b'^')
                        || is_embedded_url_start(bytes, j, after_prefix, &mut no_scheme_until)
                    {
                        break;
                    }
                    if let Some(qd) = quote_delim {
                        if b == qd
                            && (qd != b'\''
                                || is_closing_single_quote(input, j, false, false, false, false))
                        {
                            break;
                        }
                    } else {
                        if (paren_enclosed && b == b')') || (bracket_enclosed && b == b']') {
                            break;
                        }
                        if matches!(b, b',' | b';')
                            && is_hard_unquoted_sep_domain(bytes, j, true, false)
                        {
                            break;
                        }
                    }
                    if b == b'?' || b == b'#' {
                        q_pos = Some(j);
                        break;
                    }
                    j += input[j..].chars().next().map_or(1, char::len_utf8);
                }
            }

            let prefix_end = q_pos.unwrap_or(j);
            if auth_at_pos.is_some() || q_pos.is_some() {
                if let Some(at_idx) = auth_at_pos {
                    out.push_str(&input[i..after_prefix]);
                    if saw_ambiguous_sensitive_sep {
                        out.push_str("[REDACTED]");
                    } else {
                        out.push_str("[REDACTED]@");
                        out.push_str(&input[at_idx + 1..prefix_end]);
                    }
                } else {
                    out.push_str(&input[i..prefix_end]);
                }

                if let Some(qp) = q_pos {
                    let mut k = qp + 1;
                    let mut paren_depth: i32 = 0;
                    let mut bracket_depth: i32 = 0;
                    let mut brace_depth: i32 = 0;
                    let mut in_nested_dq = false;
                    while k < len {
                        let b = bytes[k];
                        if matches!(b, b'\r' | b'\n') {
                            break;
                        }
                        if in_nested_dq {
                            if b == b'\\' {
                                k += if k + 1 < len {
                                    1 + next_char_len(input, k + 1)
                                } else {
                                    1
                                };
                                continue;
                            }
                            if b == b'"' {
                                in_nested_dq = false;
                            }
                            k += next_char_len(input, k);
                            continue;
                        }
                        if matches!(b, b'<' | b'>' | b'`') {
                            break;
                        }
                        if is_ascii_url_ws(b)
                            && brace_depth == 0
                            && bracket_depth == 0
                            && paren_depth == 0
                            && !(quote_delim.is_some() && matches!(b, b' ' | b'\t'))
                        {
                            break;
                        }
                        let is_nested_dq_in_dq = quote_delim == Some(b'"')
                            && b == b'"'
                            && (brace_depth > 0 || bracket_depth > 0 || paren_depth > 0)
                            && k > qp + 1
                            && k + 1 < len
                            && (matches!(
                                bytes[k - 1],
                                b'=' | b',' | b'[' | b'{' | b'(' | b':'
                            ) || input[qp..k]
                                .chars()
                                .next_back()
                                .is_some_and(is_redactor_ws));
                        if (b == b'"'
                            && ((quote_delim == Some(b'"') && !is_nested_dq_in_dq)
                                || (quote_delim.is_none()
                                    && brace_depth == 0
                                    && bracket_depth == 0
                                    && paren_depth == 0
                                    && !(k > qp + 1
                                        && matches!(
                                            bytes[k - 1],
                                            b'=' | b',' | b'[' | b'{' | b'('
                                        )))))
                            || (b == b'}' && quote_delim != Some(b'\'') && brace_depth == 0)
                        {
                            break;
                        }
                        if is_nested_dq_in_dq
                            || (quote_delim != Some(b'"')
                                && b == b'"'
                                && (brace_depth > 0
                                    || bracket_depth > 0
                                    || paren_depth > 0
                                    || (k > qp + 1
                                        && matches!(
                                            bytes[k - 1],
                                            b'=' | b',' | b'[' | b'{' | b'('
                                        ))))
                        {
                            in_nested_dq = true;
                        } else if quote_delim != Some(b'"') && b == b'{' {
                            brace_depth += 1;
                        } else if quote_delim != Some(b'"') && b == b'}' && brace_depth > 0 {
                            brace_depth -= 1;
                        } else if let Some(qd) = quote_delim {
                            if b == qd
                                && (qd != b'\''
                                    || is_closing_single_quote(input, k, false, false, true, false))
                            {
                                break;
                            }
                            if qd == b'\'' || qd == b'"' {
                                if b == b'[' {
                                    bracket_depth += 1;
                                } else if b == b']' && bracket_depth > 0 {
                                    bracket_depth -= 1;
                                } else if b == b'{' {
                                    brace_depth += 1;
                                } else if b == b'}' && brace_depth > 0 {
                                    brace_depth -= 1;
                                } else if b == b'(' {
                                    paren_depth += 1;
                                } else if b == b')' && paren_depth > 0 {
                                    paren_depth -= 1;
                                }
                            }
                        } else if b == b'(' {
                            paren_depth += 1;
                        } else if b == b')' {
                            if paren_depth > 0 {
                                paren_depth -= 1;
                            } else if paren_enclosed {
                                let mut run_end = k + 1;
                                while run_end < len && bytes[run_end] == b')' {
                                    run_end += 1;
                                }
                                let closes = run_end >= len
                                    || is_ws_at(input, run_end)
                                    || matches!(bytes[run_end], b'"' | b'\'' | b'>' | b'}' | b']')
                                    || (matches!(bytes[run_end], b',' | b';' | b'.')
                                        && (run_end + 1 >= len
                                            || is_ws_at(input, run_end + 1)
                                            || matches!(
                                                bytes[run_end + 1],
                                                b'"' | b'\'' | b'}' | b']' | b')'
                                            )))
                                    || (bytes[run_end] == b'('
                                        && is_embedded_url_start(
                                            bytes,
                                            run_end + 1,
                                            run_end + 1,
                                            &mut no_scheme_until,
                                        ));
                                if closes {
                                    break;
                                }
                                k = run_end;
                                continue;
                            }
                        } else if b == b'[' {
                            bracket_depth += 1;
                        } else if b == b']' {
                            if bracket_depth > 0 {
                                bracket_depth -= 1;
                            } else if bracket_enclosed {
                                let mut run_end = k + 1;
                                while run_end < len && bytes[run_end] == b']' {
                                    run_end += 1;
                                }
                                let closes = run_end >= len
                                    || is_ws_at(input, run_end)
                                    || matches!(bytes[run_end], b'"' | b'\'' | b'>' | b'}' | b')')
                                    || (matches!(bytes[run_end], b',' | b';' | b'.')
                                        && (run_end + 1 >= len
                                            || is_ws_at(input, run_end + 1)
                                            || matches!(
                                                bytes[run_end + 1],
                                                b'"' | b'\'' | b'}' | b']' | b')'
                                            )))
                                    || (bytes[run_end] == b'['
                                        && is_embedded_url_start(
                                            bytes,
                                            run_end + 1,
                                            run_end + 1,
                                            &mut no_scheme_until,
                                        ));
                                if closes {
                                    break;
                                }
                                k = run_end;
                                continue;
                            }
                        }
                        k += input[k..].chars().next().map_or(1, char::len_utf8);
                    }
                    i = k;
                } else {
                    i = prefix_end;
                }
                continue;
            } else if prefix_end > i {
                // Consume recognized non-credential URL/path span ONCE so long schemes and repeated `/,` stay O(n).
                out.push_str(&input[i..prefix_end]);
                i = prefix_end;
                continue;
            }
        }

        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

/// In-place RFC-8259 JSON redactor with strict O(n) step budget and bounded recursion depth.
/// Preserves original key order and formatting while decoding JSON string escapes (`\/`, `\uXXXX`,
/// nested `JSON.stringify`), redacting sensitive keys' complete values, and recursively redacting
/// non-sensitive string values without mangling valid JSON structure.
struct JsonSpanRedactor<'a> {
    input: &'a str,
    bytes: &'a [u8],
    budget: &'a mut usize,
    str_depth: usize,
}

impl<'a> JsonSpanRedactor<'a> {
    fn charge(&mut self, n: usize) -> bool {
        if *self.budget < n {
            *self.budget = 0;
            return false;
        }
        *self.budget -= n;
        true
    }

    fn skip_ws(&mut self, mut p: usize) -> Option<usize> {
        let start = p;
        while p < self.bytes.len() && matches!(self.bytes[p], b' ' | b'\t' | b'\r' | b'\n') {
            p += 1;
        }
        if !self.charge((p - start).max(1)) {
            return None;
        }
        Some(p)
    }

    fn scan_string(&mut self, pos: usize) -> Option<usize> {
        if pos >= self.bytes.len() || self.bytes[pos] != b'"' {
            return None;
        }
        let mut p = pos + 1;
        let len = self.bytes.len();
        while p < len {
            if !self.charge(1) {
                return None;
            }
            let b = self.bytes[p];
            if b == b'"' {
                return Some(p + 1);
            }
            if b < 0x20 {
                return None;
            }
            if b == b'\\' {
                if p + 1 >= len {
                    return None;
                }
                match self.bytes[p + 1] {
                    b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => p += 2,
                    b'u' => {
                        if p + 6 > len
                            || !self.bytes[p + 2..p + 6]
                                .iter()
                                .all(|c| c.is_ascii_hexdigit())
                        {
                            return None;
                        }
                        p += 6;
                    }
                    _ => return None,
                }
            } else {
                p += 1;
            }
        }
        None
    }

    fn scan_number(&mut self, pos: usize) -> Option<usize> {
        let len = self.bytes.len();
        let mut p = pos;
        if p < len && self.bytes[p] == b'-' {
            p += 1;
        }
        if p >= len {
            return None;
        }
        if self.bytes[p] == b'0' {
            p += 1;
        } else if self.bytes[p].is_ascii_digit() {
            p += 1;
            while p < len && self.bytes[p].is_ascii_digit() {
                p += 1;
            }
        } else {
            return None;
        }
        if p < len && self.bytes[p] == b'.' {
            p += 1;
            if p >= len || !self.bytes[p].is_ascii_digit() {
                return None;
            }
            while p < len && self.bytes[p].is_ascii_digit() {
                p += 1;
            }
        }
        if p < len && matches!(self.bytes[p], b'e' | b'E') {
            p += 1;
            if p < len && matches!(self.bytes[p], b'+' | b'-') {
                p += 1;
            }
            if p >= len || !self.bytes[p].is_ascii_digit() {
                return None;
            }
            while p < len && self.bytes[p].is_ascii_digit() {
                p += 1;
            }
        }
        if !self.charge(p - pos) {
            return None;
        }
        Some(p)
    }

    fn skip_value(&mut self, pos: usize, jdepth: usize) -> Option<usize> {
        if jdepth > 32 || pos >= self.bytes.len() || !self.charge(1) {
            return None;
        }
        match self.bytes[pos] {
            b'"' => self.scan_string(pos),
            b'{' => {
                let mut p = self.skip_ws(pos + 1)?;
                if p < self.bytes.len() && self.bytes[p] == b'}' {
                    return Some(p + 1);
                }
                loop {
                    p = self.scan_string(p)?;
                    p = self.skip_ws(p)?;
                    if p >= self.bytes.len() || self.bytes[p] != b':' {
                        return None;
                    }
                    p = self.skip_ws(p + 1)?;
                    p = self.skip_value(p, jdepth + 1)?;
                    p = self.skip_ws(p)?;
                    if p >= self.bytes.len() {
                        return None;
                    }
                    if self.bytes[p] == b',' {
                        p = self.skip_ws(p + 1)?;
                        continue;
                    }
                    if self.bytes[p] == b'}' {
                        return Some(p + 1);
                    }
                    return None;
                }
            }
            b'[' => {
                let mut p = self.skip_ws(pos + 1)?;
                if p < self.bytes.len() && self.bytes[p] == b']' {
                    return Some(p + 1);
                }
                loop {
                    p = self.skip_value(p, jdepth + 1)?;
                    p = self.skip_ws(p)?;
                    if p >= self.bytes.len() {
                        return None;
                    }
                    if self.bytes[p] == b',' {
                        p = self.skip_ws(p + 1)?;
                        continue;
                    }
                    if self.bytes[p] == b']' {
                        return Some(p + 1);
                    }
                    return None;
                }
            }
            b't' => self.bytes[pos..].starts_with(b"true").then_some(pos + 4),
            b'f' => self.bytes[pos..].starts_with(b"false").then_some(pos + 5),
            b'n' => self.bytes[pos..].starts_with(b"null").then_some(pos + 4),
            b'-' | b'0'..=b'9' => self.scan_number(pos),
            _ => None,
        }
    }

    fn redact_value(&mut self, pos: usize, jdepth: usize, out: &mut String) -> Option<usize> {
        if jdepth > 32 || pos >= self.bytes.len() || !self.charge(1) {
            return None;
        }
        match self.bytes[pos] {
            b'"' => {
                let end = self.scan_string(pos)?;
                let raw_lit = &self.input[pos..end];
                let unescaped = serde_json::from_str::<String>(raw_lit).ok()?;
                let redacted = if self.str_depth < 6 {
                    redact_text_inner(&unescaped, self.str_depth + 1)
                } else {
                    let probe = unescaped
                        .replace("[REDACTED_JWT]", "")
                        .replace("[REDACTED_KEY]", "")
                        .replace("[REDACTED]", "");
                    if probe.contains('{')
                        || probe.contains('[')
                        || probe.contains(r#"\""#)
                        || probe.contains(r"\/")
                        || probe.contains(r"\u")
                    {
                        // Fail CLOSED at maximum nested-JSON recursion depth
                        "[REDACTED]".to_string()
                    } else {
                        redact_plain_text(&unescaped, self.str_depth)
                    }
                };
                if redacted != unescaped {
                    let encoded = serde_json::to_string(&redacted).ok()?;
                    out.push_str(&encoded);
                    return Some(end);
                }
                out.push_str(raw_lit);
                Some(end)
            }
            b'{' => {
                out.push('{');
                let ws0_start = pos + 1;
                let mut p = self.skip_ws(ws0_start)?;
                out.push_str(&self.input[ws0_start..p]);
                if p < self.bytes.len() && self.bytes[p] == b'}' {
                    out.push('}');
                    return Some(p + 1);
                }
                let mut seen_keys = std::collections::HashSet::new();
                let mut next_suffix: std::collections::HashMap<String, usize> =
                    std::collections::HashMap::new();
                loop {
                    let key_start = p;
                    let key_end = self.scan_string(key_start)?;
                    let raw_key = &self.input[key_start..key_end];
                    let unescaped_key = serde_json::from_str::<String>(raw_key).ok()?;
                    let is_sens = is_sensitive_field_key(&unescaped_key);
                    let sanitized_key = if self.str_depth < 6 {
                        redact_text_inner(&unescaped_key, self.str_depth + 1)
                    } else {
                        redact_plain_text(&unescaped_key, self.str_depth)
                    };
                    let mut final_key = sanitized_key.clone();
                    if seen_keys.contains(&final_key) {
                        let counter = next_suffix.entry(sanitized_key.clone()).or_insert(2);
                        while seen_keys.contains(&format!("{sanitized_key} [{counter}]")) {
                            *counter += 1;
                        }
                        final_key = format!("{sanitized_key} [{counter}]");
                        *counter += 1;
                    }
                    seen_keys.insert(final_key.clone());
                    if final_key != unescaped_key {
                        let encoded_key = serde_json::to_string(&final_key).ok()?;
                        out.push_str(&encoded_key);
                    } else {
                        out.push_str(raw_key);
                    }
                    p = key_end;
                    let ws1_start = p;
                    p = self.skip_ws(ws1_start)?;
                    out.push_str(&self.input[ws1_start..p]);
                    if p >= self.bytes.len() || self.bytes[p] != b':' {
                        return None;
                    }
                    out.push(':');
                    p += 1;
                    let ws2_start = p;
                    p = self.skip_ws(ws2_start)?;
                    out.push_str(&self.input[ws2_start..p]);
                    if is_sens {
                        p = self.skip_value(p, jdepth + 1)?;
                        out.push_str("\"[REDACTED]\"");
                    } else {
                        p = self.redact_value(p, jdepth + 1, out)?;
                    }
                    let ws3_start = p;
                    p = self.skip_ws(ws3_start)?;
                    out.push_str(&self.input[ws3_start..p]);
                    if p >= self.bytes.len() {
                        return None;
                    }
                    if self.bytes[p] == b',' {
                        out.push(',');
                        let ws4_start = p + 1;
                        p = self.skip_ws(ws4_start)?;
                        out.push_str(&self.input[ws4_start..p]);
                        continue;
                    }
                    if self.bytes[p] == b'}' {
                        out.push('}');
                        return Some(p + 1);
                    }
                    return None;
                }
            }
            b'[' => {
                out.push('[');
                let ws0_start = pos + 1;
                let mut p = self.skip_ws(ws0_start)?;
                out.push_str(&self.input[ws0_start..p]);
                if p < self.bytes.len() && self.bytes[p] == b']' {
                    out.push(']');
                    return Some(p + 1);
                }
                loop {
                    p = self.redact_value(p, jdepth + 1, out)?;
                    let ws1_start = p;
                    p = self.skip_ws(ws1_start)?;
                    out.push_str(&self.input[ws1_start..p]);
                    if p >= self.bytes.len() {
                        return None;
                    }
                    if self.bytes[p] == b',' {
                        out.push(',');
                        let ws2_start = p + 1;
                        p = self.skip_ws(ws2_start)?;
                        out.push_str(&self.input[ws2_start..p]);
                        continue;
                    }
                    if self.bytes[p] == b']' {
                        out.push(']');
                        return Some(p + 1);
                    }
                    return None;
                }
            }
            b't' => self.bytes[pos..].starts_with(b"true").then(|| {
                out.push_str("true");
                pos + 4
            }),
            b'f' => self.bytes[pos..].starts_with(b"false").then(|| {
                out.push_str("false");
                pos + 5
            }),
            b'n' => self.bytes[pos..].starts_with(b"null").then(|| {
                out.push_str("null");
                pos + 4
            }),
            b'-' | b'0'..=b'9' => {
                let end = self.scan_number(pos)?;
                out.push_str(&self.input[pos..end]);
                Some(end)
            }
            _ => None,
        }
    }
}

fn parse_hex4(bytes: &[u8]) -> Option<u16> {
    if bytes.len() < 4 {
        return None;
    }
    let mut val = 0u16;
    for &b in &bytes[..4] {
        let d = match b {
            b'0'..=b'9' => (b - b'0') as u16,
            b'a'..=b'f' => (b - b'a' + 10) as u16,
            b'A'..=b'F' => (b - b'A' + 10) as u16,
            _ => return None,
        };
        val = (val << 4) | d;
    }
    Some(val)
}

fn decode_json_string_lossy(raw_inner: &str) -> Option<String> {
    let bytes = raw_inner.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b'\\' {
            if i + 1 >= len {
                return None;
            }
            match bytes[i + 1] {
                b'"' => {
                    out.push('"');
                    i += 2;
                }
                b'\\' => {
                    out.push('\\');
                    i += 2;
                }
                b'/' => {
                    out.push('/');
                    i += 2;
                }
                b'b' => {
                    out.push('\x08');
                    i += 2;
                }
                b'f' => {
                    out.push('\x0c');
                    i += 2;
                }
                b'n' => {
                    out.push('\n');
                    i += 2;
                }
                b'r' => {
                    out.push('\r');
                    i += 2;
                }
                b't' => {
                    out.push('\t');
                    i += 2;
                }
                b'u' => {
                    let u1 = parse_hex4(bytes.get(i + 2..i + 6)?)?;
                    i += 6;
                    if (0xD800..=0xDBFF).contains(&u1) {
                        if bytes.get(i..i + 2) == Some(b"\\u")
                            && let Some(u2) = bytes.get(i + 2..i + 6).and_then(parse_hex4)
                            && (0xDC00..=0xDFFF).contains(&u2)
                        {
                            let cp = 0x10000 + (((u1 as u32 - 0xD800) << 10) | (u2 as u32 - 0xDC00));
                            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                            i += 6;
                        } else {
                            out.push('\u{FFFD}');
                        }
                    } else if (0xDC00..=0xDFFF).contains(&u1) {
                        out.push('\u{FFFD}');
                    } else {
                        out.push(char::from_u32(u1 as u32).unwrap_or('\u{FFFD}'));
                    }
                }
                _ => return None,
            }
        } else {
            let ch = raw_inner[i..].chars().next()?;
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    Some(out)
}

/// Strictly O(n) pass over plain/truncated text that decodes complete or truncated JSON double-quoted
/// string literals containing any JSON escape sequence (`\"`, `\/`, `\uXXXX`, `\t`, `\n`, `\r`, `\\`),
/// redacts the decoded content, and re-encodes only when redaction modified it.
fn redact_escaped_json_string_literals(input: &str, depth: usize) -> String {
    if !input.contains('\\') {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;
    let mut no_dq_until = 0usize;

    while i < len {
        if bytes[i] == b'"' && !(i > 0 && bytes[i - 1] == b'\\') && i >= no_dq_until {
            let mut p = i + 1;
            let mut has_any_esc = false;
            let mut valid_end: Option<usize> = None;
            while p < len {
                let b = bytes[p];
                if b == b'"' {
                    valid_end = Some(p + 1);
                    break;
                }
                if b < 0x20 {
                    break;
                }
                if b == b'\\' {
                    if p + 1 >= len {
                        break;
                    }
                    match bytes[p + 1] {
                        b'/' | b'"' | b'\\' | b'b' | b'f' | b'n' | b'r' | b't' => {
                            has_any_esc = true;
                            p += 2;
                        }
                        b'u' => {
                            if p + 6 <= len
                                && bytes[p + 2..p + 6]
                                    .iter()
                                    .all(|c| c.is_ascii_hexdigit())
                            {
                                has_any_esc = true;
                                p += 6;
                            } else {
                                break;
                            }
                        }
                        _ => break,
                    }
                } else {
                    p += 1;
                }
            }
            if let Some(end) = valid_end {
                if has_any_esc && !preceded_by_sensitive_assignment(input, 0, i) {
                    let decoded = serde_json::from_str::<String>(&input[i..end])
                        .ok()
                        .or_else(|| decode_json_string_lossy(&input[i + 1..end - 1]));
                    if let Some(unescaped) = decoded {
                        let redacted = if depth < 6 {
                            redact_text_inner(&unescaped, depth + 1)
                        } else {
                            "[REDACTED]".to_string()
                        };
                        if redacted != unescaped
                            && let Ok(encoded) = serde_json::to_string(&redacted)
                        {
                            out.push_str(&encoded);
                            i = end;
                            continue;
                        }
                    }
                }
                out.push_str(&input[i..end]);
                i = end;
                continue;
            } else {
                // Truncated/unclosed JSON string literal containing escapes
                // (e.g. `Error: {"url":"https://bob:PRIVATE\u0040host/pathaaaa`,
                // `{"msg":"password=\t\"PRIVATE`, or `{"msg":"user[\"password\"]=PRIVATE\ud83d`):
                // decode up to the last complete escape (falling back to lossy decoding when a
                // UTF-16 surrogate pair is split at truncation), redact with truncation awareness,
                // and re-emit without the synthetic closing quote.
                if has_any_esc && !preceded_by_sensitive_assignment(input, 0, i) && p > i + 1 {
                    let candidate = format!("{}\"", &input[i..p]);
                    let decoded = serde_json::from_str::<String>(&candidate)
                        .ok()
                        .or_else(|| decode_json_string_lossy(&input[i + 1..p]));
                    if let Some(unescaped) = decoded {
                        let redacted = if depth < 6 {
                            let inner = redact_text_inner(&unescaped, depth + 1);
                            redact_trailing_truncated_authority(inner)
                        } else {
                            "[REDACTED]".to_string()
                        };
                        if redacted != unescaped
                            && let Ok(encoded) = serde_json::to_string(&redacted)
                            && let Some(unclosed) = encoded.strip_suffix('"')
                        {
                            out.push_str(unclosed);
                            i = p;
                            continue;
                        }
                    }
                }
                no_dq_until = p;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Returns true when `input[plain_start..pos]` ends with a sensitive key assignment (`password=`,
/// `.password=`, `user[password]=`, `"credentials":`, `"pass\u0077ord":`, `\"credentials\":`,
/// `API  Key:`, `api.key=`, including Unicode whitespace like `\u{00A0}`), so any value
/// (quoted, escaped-quoted, unquoted scalar, or nested container) starting at `pos` stays owned
/// by its parent assignment.
fn trim_end_redactor_ws(input: &str, start: usize, mut end: usize) -> usize {
    while end > start {
        if let Some(ch) = input[start..end].chars().next_back()
            && is_redactor_ws(ch)
        {
            end -= ch.len_utf8();
        } else {
            break;
        }
    }
    end
}

fn trim_end_redactor_horiz_ws(input: &str, start: usize, mut end: usize) -> usize {
    while end > start {
        if let Some(ch) = input[start..end].chars().next_back()
            && is_redactor_horiz_ws(ch)
        {
            end -= ch.len_utf8();
        } else {
            break;
        }
    }
    end
}

/// Returns 0 if `input[plain_start..pos]` does not end with a sensitive assignment,
/// 1 for a regular sensitive key, or 2 for a line-scoped header key (`authorization`, `authheader`, `cookie`).
fn preceded_by_sensitive_assignment_kind(input: &str, plain_start: usize, pos: usize) -> u8 {
    let bytes = input.as_bytes();
    let p = trim_end_redactor_ws(input, plain_start, pos);
    if p <= plain_start || !matches!(bytes[p - 1], b':' | b'=') {
        return 0;
    }
    if bytes[p - 1] == b':'
        && (bytes[p - 1..].starts_with(b"://") || bytes[p - 1..].starts_with(b":\\/\\/"))
    {
        return 0;
    }
    let p = trim_end_redactor_ws(input, plain_start, p - 1);
    if p <= plain_start {
        return 0;
    }
    let last = bytes[p - 1];
    if matches!(last, b'"' | b'\'') {
        let q_ch = last;
        let close_q = p - 1;
        let mut close_bs = 0usize;
        let mut cb_pos = close_q;
        while cb_pos > plain_start && bytes[cb_pos - 1] == b'\\' {
            close_bs += 1;
            cb_pos -= 1;
        }
        // Reject escaped single quotes (`\'`) and non-closing escaped double quotes (`\\\"`) in O(1)
        // so every scan that enters the backward loop is itself a valid matching stop point (strict O(n)).
        if q_ch == b'\'' && (close_bs & 1) == 1 {
            return 0;
        }
        let is_esc_key = q_ch == b'"' && (close_bs & 1) == 1;
        if is_esc_key && close_bs % 4 != 1 {
            return 0;
        }
        let content_end = if is_esc_key { cb_pos } else { close_q };
        let mut k = content_end;
        while k > plain_start {
            k -= 1;
            let b = bytes[k];
            if b == b'\r' || b == b'\n' {
                return 0;
            }
            if b == q_ch {
                let mut bs = 0usize;
                let mut bpos = k;
                while bpos > plain_start && bytes[bpos - 1] == b'\\' {
                    bs += 1;
                    bpos -= 1;
                }
                let matches_open = if is_esc_key {
                    bs % 4 == 1
                } else {
                    (bs & 1) == 0
                };
                if matches_open {
                    let decoded = decode_quoted_key_for_check(&input[k + 1..content_end]);
                    if is_sensitive_field_key(&decoded) {
                        return if is_line_scoped_header_key(&decoded) { 2 } else { 1 };
                    }
                    return 0;
                }
            }
        }
        return 0;
    }
    // Unquoted single-word, bracketed, dotted, or 2-word key (`password=`, `password[]=`,
    // `user["password"]=`, `user["p\u0061ssword"]=`, `.password=`, `api.key=`, `API  Key:`)
    let key_end = p;
    let mut k = key_end;
    while k > plain_start {
        let prev_b = bytes[k - 1];
        if prev_b.is_ascii_alphanumeric() || matches!(prev_b, b'_' | b'-' | b'.') {
            k -= 1;
        } else if prev_b == b']' {
            let mut bk = k - 1;
            while bk > plain_start {
                let bb = bytes[bk - 1];
                if bb.is_ascii_alphanumeric()
                    || matches!(bb, b'_' | b'-' | b'.' | b'"' | b'\'' | b'\\' | b'{' | b'}')
                {
                    bk -= 1;
                } else if let Some(ch) = input[plain_start..bk].chars().next_back()
                    && is_redactor_horiz_ws(ch)
                {
                    bk -= ch.len_utf8();
                } else {
                    break;
                }
            }
            if bk < k && bk > plain_start && bytes[bk - 1] == b'[' {
                k = trim_end_redactor_horiz_ws(input, plain_start, bk - 1);
            } else {
                break;
            }
        } else {
            break;
        }
    }
    if k == key_end {
        return 0;
    }
    let dec1 = decode_key_unicode_escapes(&input[k..key_end]);
    if is_sensitive_field_key(&dec1) {
        return if is_line_scoped_header_key(&dec1) { 2 } else { 1 };
    }
    // Check 2-word key separated by horizontal whitespace (`API  Key:`, `API\tKey:`, `API\u00A0Key:`)
    let ws = trim_end_redactor_horiz_ws(input, plain_start, k);
    if ws < k && ws > plain_start {
        let mut k2 = ws;
        while k2 > plain_start
            && (bytes[k2 - 1].is_ascii_alphanumeric()
                || matches!(bytes[k2 - 1], b'_' | b'-' | b'.'))
        {
            k2 -= 1;
        }
        if k2 < ws {
            let dec2 = decode_key_unicode_escapes(&input[k2..key_end]);
            if is_sensitive_field_key(&dec2) {
                return if is_line_scoped_header_key(&dec2) { 2 } else { 1 };
            }
        }
    }
    0
}

fn preceded_by_sensitive_assignment(input: &str, plain_start: usize, pos: usize) -> bool {
    preceded_by_sensitive_assignment_kind(input, plain_start, pos) > 0
}

/// Advances past an entire sensitive value starting at `pos` (escaped-quoted `\"...\"`,
/// quoted scalar, balanced `{...}`/`[...]`, or unquoted scalar like `abc[1]PRIVATE`)
/// in UTF-8-safe O(value_len) time so nested containers or `[1]` spans are never detached.
fn skip_sensitive_value_end(input: &str, pos: usize) -> usize {
    let bytes = input.as_bytes();
    let len = bytes.len();
    if pos >= len {
        return len;
    }
    let b = bytes[pos];
    if b == b'\\' {
        let mut q = pos;
        while q < len && bytes[q] == b'\\' {
            q += 1;
        }
        if q < len && bytes[q] == b'"' && (q - pos) % 4 == 1 {
            let mut k = q + 1;
            while k < len {
                if bytes[k] == b'\\' {
                    let mut bs = 0usize;
                    while k + bs < len && bytes[k + bs] == b'\\' {
                        bs += 1;
                    }
                    if k + bs < len && bytes[k + bs] == b'"' {
                        if (bs & 1) == 0 {
                            return k + bs;
                        }
                        if bs % 4 == 1 {
                            return k + bs + 1;
                        }
                        k = k + bs + 1;
                        continue;
                    }
                    k += bs;
                    continue;
                }
                if bytes[k] == b'"' || bytes[k] == b'\r' || bytes[k] == b'\n' {
                    return k;
                }
                k += next_char_len(input, k);
            }
            return len;
        }
    }
    if matches!(b, b'"' | b'\'' | b'`') {
        let q = b;
        let mut k = pos + 1;
        while k < len {
            if bytes[k] == b'\\' {
                let mut bs = 0usize;
                while k + bs < len && bytes[k + bs] == b'\\' {
                    bs += 1;
                }
                if (bs & 1) == 1 && k + bs < len {
                    k += bs + next_char_len(input, k + bs);
                } else {
                    k += bs;
                }
                continue;
            }
            if bytes[k] == q {
                return k + 1;
            }
            k += next_char_len(input, k);
        }
        return len;
    }
    if b == b'{' || b == b'[' {
        let open_ch = b;
        let close_ch = if open_ch == b'[' { b']' } else { b'}' };
        let mut k = pos + 1;
        let mut depth = 1usize;
        let mut in_quote: Option<u8> = None;
        while k < len && depth > 0 {
            let cb = bytes[k];
            if let Some(q) = in_quote {
                if cb == b'\\' {
                    let mut bs = 0usize;
                    while k + bs < len && bytes[k + bs] == b'\\' {
                        bs += 1;
                    }
                    k += if (bs & 1) == 1 && k + bs < len {
                        bs + next_char_len(input, k + bs)
                    } else {
                        bs
                    };
                    continue;
                }
                if cb == q {
                    in_quote = None;
                }
            } else if cb == b'"' || cb == b'\'' {
                in_quote = Some(cb);
            } else if cb == open_ch {
                depth += 1;
            } else if cb == close_ch {
                depth -= 1;
            }
            k += next_char_len(input, k);
        }
        // Also consume any immediately-attached unquoted suffix (`password=[1]PRIVATE`)
        while k < len {
            let cb = bytes[k];
            if is_ws_at(input, k)
                || matches!(cb, b'&' | b';' | b',' | b'"' | b'\'' | b'`' | b'}' | b']')
            {
                break;
            }
            k += next_char_len(input, k);
        }
        return k;
    }
    // Unquoted scalar value (e.g. `password=abc[1]PRIVATE`)
    let mut k = pos;
    let mut unq_br: i32 = 0;
    let mut unq_brace: i32 = 0;
    while k < len {
        let cb = bytes[k];
        if is_ws_at(input, k)
            || matches!(cb, b'&' | b';' | b',' | b'"' | b'`')
            || (cb == b']' && unq_br == 0)
            || (cb == b'}' && unq_brace == 0)
        {
            break;
        }
        if cb == b'[' {
            unq_br += 1;
        } else if cb == b']' {
            unq_br -= 1;
        } else if cb == b'{' {
            unq_brace += 1;
        } else if cb == b'}' {
            unq_brace -= 1;
        }
        k += next_char_len(input, k);
    }
    k.max(pos + next_char_len(input, pos))
}

fn redact_plain_text(input: &str, depth: usize) -> String {
    static HEADER_PATTERNS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    static TOKEN_PATTERNS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();

    let header_patterns = HEADER_PATTERNS.get_or_init(|| {
        vec![
            // Quoted full Authorization / Cookie / Set-Cookie header lines (unquoted headers are
            // handled directly by `redact_sensitive_key_values` with quote+brace-depth awareness)
            (
                Regex::new(r#"(")((?i-u:authorization|(?:set-)?cookie)[\s\u{FEFF}\x0b]*[:=][\s\u{FEFF}\x0b]*)(?:\\.|[^"\\\r\n])+"#)
                    .unwrap(),
                "${1}${2}[REDACTED]",
            ),
            (
                Regex::new(r#"(')((?i-u:authorization|(?:set-)?cookie)[\s\u{FEFF}\x0b]*[:=][\s\u{FEFF}\x0b]*)(?:\\.|[^'\\\r\n])+"#)
                    .unwrap(),
                "${1}${2}[REDACTED]",
            ),
        ]
    });

    let token_patterns = TOKEN_PATTERNS.get_or_init(|| {
        vec![
            // Standalone Auth headers (Bearer / Basic / Token) with unified whitespace & ASCII case/boundary parity
            (
                Regex::new(r"(?-u:\b)((?i-u:bearer|basic|token))[\s\u{FEFF}\x0b]+[A-Za-z0-9\-._~+/]+=*")
                    .unwrap(),
                "$1 [REDACTED]",
            ),
            // JWTs & well-known API key prefixes (ASCII word-boundary parity with JS `\b`)
            (
                Regex::new(r"(?-u:\b)eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}(?-u:\b)")
                    .unwrap(),
                "[REDACTED_JWT]",
            ),
            (
                Regex::new(r"(?-u:\b)(sk-[A-Za-z0-9_-]{12,}|gh[pousr]_[A-Za-z0-9]{16,}|xox[baprs]-[A-Za-z0-9-]{10,})(?-u:\b)")
                    .unwrap(),
                "[REDACTED_KEY]",
            ),
        ]
    });

    let mut out = redact_escaped_json_string_literals(input, depth);
    out = sanitize_embedded_urls(&out);
    for (re, replacement) in header_patterns {
        out = re.replace_all(&out, *replacement).into_owned();
    }
    out = redact_sensitive_key_values(&out);
    for (re, replacement) in token_patterns {
        out = re.replace_all(&out, *replacement).into_owned();
    }
    out
}

fn redact_text_inner(input: &str, depth: usize) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut plain_start = 0usize;
    let mut i = 0usize;
    let mut budget = len.saturating_mul(4).saturating_add(256);
    let mut in_query_token = false;
    let mut in_url_auth = false;
    let mut url_auth_start = 0usize;
    let mut q_brace_depth: i32 = 0;
    let mut q_bracket_depth: i32 = 0;
    let mut q_paren_depth: i32 = 0;
    let mut q_in_dq = false;

    while i < len {
        let b = bytes[i];
        let is_ascii_ws = is_ascii_url_ws(b);
        let is_ws = is_ws_at(input, i);
        if in_query_token && q_in_dq {
            if matches!(b, b'\r' | b'\n') {
                in_query_token = false;
                in_url_auth = false;
                q_brace_depth = 0;
                q_bracket_depth = 0;
                q_paren_depth = 0;
                q_in_dq = false;
            } else if b == b'\\' {
                i += if i + 1 < len {
                    1 + next_char_len(input, i + 1)
                } else {
                    1
                };
                continue;
            } else {
                if b == b'"' {
                    q_in_dq = false;
                }
                i += next_char_len(input, i);
                continue;
            }
        } else if (in_query_token
            && (q_brace_depth > 0 || q_bracket_depth > 0 || q_paren_depth > 0)
            && matches!(b, b'\r' | b'\n'))
            || (is_ascii_ws
                && !(in_query_token
                    && (q_brace_depth > 0 || q_bracket_depth > 0 || q_paren_depth > 0)))
        {
            in_query_token = false;
            in_url_auth = false;
            q_brace_depth = 0;
            q_bracket_depth = 0;
            q_paren_depth = 0;
            q_in_dq = false;
        } else if in_query_token {
            if b == b'{' {
                q_brace_depth += 1;
            } else if b == b'}' && q_brace_depth > 0 {
                q_brace_depth -= 1;
            } else if b == b'[' {
                q_bracket_depth += 1;
            } else if b == b']' && q_bracket_depth > 0 {
                q_bracket_depth -= 1;
            } else if b == b'(' {
                q_paren_depth += 1;
            } else if b == b')' && q_paren_depth > 0 {
                q_paren_depth -= 1;
            } else if b == b'"' {
                if q_brace_depth > 0
                    || q_bracket_depth > 0
                    || q_paren_depth > 0
                    || (i > 0 && matches!(bytes[i - 1], b'=' | b',' | b'[' | b'{' | b'('))
                {
                    q_in_dq = true;
                } else {
                    in_query_token = false;
                    in_url_auth = false;
                }
            } else if b == b'\''
                && q_brace_depth == 0
                && q_bracket_depth == 0
                && q_paren_depth == 0
                && is_closing_single_quote(input, i, false, false, true, false)
            {
                in_query_token = false;
                in_url_auth = false;
            }
        } else if b == b'?' || b == b'#' {
            in_query_token = true;
            in_url_auth = false;
            q_brace_depth = 0;
            q_bracket_depth = 0;
            q_paren_depth = 0;
            q_in_dq = false;
        } else if bytes[i..].starts_with(b"://") {
            in_url_auth = true;
            let mut ap = i + 3;
            while ap < len && bytes[ap] == b'/' {
                ap += 1;
            }
            url_auth_start = ap;
        } else if bytes[i..].starts_with(b":\\/\\/") {
            in_url_auth = true;
            let mut ap = i + 5;
            while ap + 1 < len && bytes[ap] == b'\\' && bytes[ap + 1] == b'/' {
                ap += 2;
            }
            url_auth_start = ap;
        } else if bytes[i..].starts_with(b"//")
            && (i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric()
                    || matches!(bytes[i - 1], b'.' | b'_' | b'~' | b'-' | b':')))
        {
            in_url_auth = true;
            url_auth_start = i + 2;
        } else if in_url_auth
            && i >= url_auth_start
            && (b == b'/'
                || (b == b'\\' && i + 1 < len && bytes[i + 1] == b'/')
                || matches!(b, b'"' | b'`' | b'<' | b'>'))
        {
            in_url_auth = false;
        }

        if !in_query_token
            && !in_url_auth
            && !is_ws
            && i > plain_start
            && (matches!(bytes[i - 1], b':' | b'=')
                || is_ascii_url_ws(bytes[i - 1])
                || !bytes[i - 1].is_ascii())
        {
            let sens_kind = preceded_by_sensitive_assignment_kind(input, plain_start, i);
            if sens_kind > 0 {
                if sens_kind == 2 && !matches!(b, b'"' | b'\'' | b'`' | b'\\' | b'[' | b'{') {
                    i = scan_line_header_end(input, i).max(i + next_char_len(input, i));
                } else {
                    i = skip_sensitive_value_end(input, i);
                }
                continue;
            }
        }

        let is_subscript_bracket = b == b'['
            && i > 0
            && (bytes[i - 1].is_ascii_alphanumeric() || matches!(bytes[i - 1], b'_' | b'-' | b']'));
        if !in_query_token
            && !in_url_auth
            && matches!(b, b'{' | b'[')
            && !is_subscript_bracket
            && budget > 0
        {
            let mut local_out = String::new();
            let mut redactor = JsonSpanRedactor {
                input,
                bytes,
                budget: &mut budget,
                str_depth: depth,
            };
            if let Some(end) = redactor.redact_value(i, 0, &mut local_out) {
                let followed_by_assign = b == b'[' && {
                    let mut p = end;
                    while p < len && is_horiz_ws_at(input, p) {
                        p += next_char_len(input, p);
                    }
                    p < len && matches!(bytes[p], b'=' | b':' | b'[' | b'.')
                };
                if !followed_by_assign {
                    if plain_start < i {
                        out.push_str(&redact_plain_text(&input[plain_start..i], depth));
                    }
                    out.push_str(&local_out);
                    i = end;
                    plain_start = end;
                    in_query_token = false;
                    in_url_auth = false;
                    q_brace_depth = 0;
                    q_bracket_depth = 0;
                    q_paren_depth = 0;
                    q_in_dq = false;
                    continue;
                }
            }
        }
        i += next_char_len(input, i);
    }

    if plain_start == 0 {
        return redact_plain_text(input, depth);
    }
    if plain_start < len {
        out.push_str(&redact_plain_text(&input[plain_start..len], depth));
    }
    out
}

/// Redacts common credentials, embedded/nested JSON secrets, headers, tokens, JWTs, embedded URL queries,
/// and URL userinfo in strictly linear O(n) time without regex backtracking or key-length caps.
pub fn redact_text(input: &str) -> String {
    redact_text_inner(input, 0)
}

fn redact_trailing_truncated_authority(mut out: String) -> String {
    let plain = out.rfind("//").map(|idx| (idx + 2, idx));
    let esc = out.rfind(r"\/\/").map(|idx| (idx + 4, idx));
    let uni = if out.contains(r"\u") || out.contains(r"\U") {
        out.to_ascii_lowercase()
            .rfind(r"\u002f\u002f")
            .map(|idx| (idx + 12, idx))
    } else {
        None
    };
    if let Some((mut after_idx, slash_start)) = [plain, esc, uni]
        .into_iter()
        .flatten()
        .max_by_key(|(after, _)| *after)
    {
        let out_bytes = out.as_bytes();
        while after_idx < out_bytes.len() && out_bytes[after_idx] == b'/' {
            after_idx += 1;
        }
        let after = &out[after_idx..];
        let hard_terminated = after.is_empty()
            || after.contains(r"\/")
            || after.to_ascii_lowercase().contains(r"\u002f")
            || after
                .bytes()
                .any(|b| matches!(b, b'\r' | b'\n' | 0x0b | 0x0c | b'/' | b'?' | b'#'));
        let space_terminated = if hard_terminated {
            true
        } else if let Some(ws_pos) = after.bytes().position(|b| matches!(b, b' ' | b'\t')) {
            let first_tok = &after[..ws_pos];
            !first_tok.contains(':') || is_host_or_host_port(first_tok)
        } else {
            false
        };
        if !space_terminated {
            // Walk back past `scheme:` (if any) to see if the URL started inside quotes or `<...>`
            let bytes = out.as_bytes();
            let mut url_start = slash_start;
            if url_start > 0 && bytes[url_start - 1] == b':' {
                let mut s = url_start - 1;
                while s > 0
                    && (bytes[s - 1].is_ascii_alphanumeric()
                        || matches!(bytes[s - 1], b'+' | b'-' | b'.'))
                {
                    s -= 1;
                }
                if s < url_start - 1 {
                    url_start = s;
                }
            }
            let open_delim = if url_start > 0 {
                match bytes[url_start - 1] {
                    b'"' => Some('"'),
                    b'`' => Some('`'),
                    b'<' => Some('>'),
                    _ => None,
                }
            } else {
                None
            };
            let closed_wrapper = open_delim.is_some_and(|close| after.contains(close));
            let is_closed_host_port = |s: &str| -> bool {
                let trimmed = s.trim_end_matches(['"', '}', '>', '`', '\'']);
                if trimmed.len() == s.len() {
                    return false;
                }
                if let Some((host, port)) = trimmed.split_once(':') {
                    !host.is_empty()
                        && host
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
                        && (host.contains('.') || host.eq_ignore_ascii_case("localhost"))
                        && !port.is_empty()
                        && port.bytes().all(|b| b.is_ascii_digit())
                } else {
                    false
                }
            };
            let should_redact = if closed_wrapper {
                false
            } else if after.contains(':') {
                !is_closed_host_port(after)
            } else {
                !after
                    .bytes()
                    .any(|b| matches!(b, b'"' | b'<' | b'>' | b'`' | b'{' | b'}'))
            };
            if should_redact {
                out.truncate(after_idx);
                out.push_str("[REDACTED]");
            }
        }
    }
    out
}

/// Like `redact_text`, but when `was_truncated` is true also conservatively conceals
/// any trailing incomplete URL authority (`scheme://...`, `scheme:\/\/...`, `scheme:\u002f\u002f...`,
/// or `//...` without `/`) whose `@host` boundary may have been cut off by a byte/character read limit.
pub fn redact_text_truncated(input: &str, was_truncated: bool) -> String {
    let out = redact_text(input);
    if was_truncated {
        redact_trailing_truncated_authority(out)
    } else {
        out
    }
}

/// Shared client-side JavaScript equivalent of `redact_text`, injected into both
/// the Studio UI and the proxied web bridge from this single source of truth.
pub const JS_REDACT_TEXT_FN: &str = r##"
const SEKANS_WS_RE = /[\s\u0085]/;
function sekansIsWs(c) {
  return Boolean(c) && SEKANS_WS_RE.test(c);
}
function sekansIsHorizWs(c) {
  return Boolean(c) && SEKANS_WS_RE.test(c) && c !== "\r" && c !== "\n" && c !== "\u2028" && c !== "\u2029";
}
function sekansSanitizeUrl(raw) {
  const s = String(raw || "").trim();
  if (!s) return "";
  const beforeQ = s.split(/[?#]/)[0];
  const stripAuth = (after) => {
    const slashIdx = after.search(/[\/\\]/);
    const authority = slashIdx >= 0 ? after.slice(0, slashIdx) : after;
    const path = slashIdx >= 0 ? after.slice(slashIdx) : "";
    const cleanAuth = authority.includes("@") ? authority.slice(authority.lastIndexOf("@") + 1) : authority;
    return cleanAuth + path;
  };
  if (beforeQ.length >= 2 && (beforeQ[0] === "/" || beforeQ[0] === "\\") && (beforeQ[1] === "/" || beforeQ[1] === "\\")) {
    let sl = 0;
    while (sl < beforeQ.length && (beforeQ[sl] === "/" || beforeQ[sl] === "\\")) sl++;
    return "//" + stripAuth(beforeQ.slice(sl));
  }
  const colonIdx = beforeQ.indexOf(":");
  if (colonIdx > 0) {
    const scheme = beforeQ.slice(0, colonIdx);
    if (/^[A-Za-z][A-Za-z0-9+.-]*$/.test(scheme)) {
      const afterColon = beforeQ.slice(colonIdx + 1);
      const low = scheme.toLowerCase();
      const isSpecial = low === "http" || low === "https" || low === "ws" || low === "wss" || low === "ftp";
      const hasAuth = (afterColon.length >= 2 && (afterColon[0] === "/" || afterColon[0] === "\\") && (afterColon[1] === "/" || afterColon[1] === "\\"))
        || (isSpecial && afterColon.length >= 1 && (afterColon[0] === "/" || afterColon[0] === "\\"));
      if (hasAuth) {
        let sl = 0;
        while (sl < afterColon.length && (afterColon[sl] === "/" || afterColon[sl] === "\\")) sl++;
        return scheme + "://" + stripAuth(afterColon.slice(sl));
      }
    }
  }
  return beforeQ;
}
function sekansSafeSlice(str, maxLen) {
  const s = String(str ?? "");
  let out = s;
  if (out.length > maxLen) {
    let end = maxLen;
    if (end > 0) {
      const code = out.charCodeAt(end - 1);
      if (code >= 0xD800 && code <= 0xDBFF) end--;
    }
    out = out.slice(0, end);
  }
  return typeof out.toWellFormed === "function" ? out.toWellFormed() : out;
}
function sekansIsSensitiveFieldKey(key) {
  const n = String(key || "").replace(/[^A-Za-z0-9]/g, "").toLowerCase();
  if (!n) return false;
  return n.includes("password") || n.includes("passwd") || n.includes("passphrase") ||
    n.includes("secret") || n.includes("token") || n.includes("apikey") ||
    n.includes("accesskey") || n.includes("clientkey") || n.includes("masterkey") ||
    n.includes("signingkey") || n.includes("encryptionkey") || n.includes("sshkey") ||
    n.includes("sessionid") || n.includes("sessionkey") || n.includes("authorization") ||
    n.includes("authkey") || n.includes("authheader") || n.includes("privatekey") ||
    n.includes("cookie") || n.includes("credential");
}
function sekansIsLineScopedHeaderKey(key) {
  const n = String(key || "").replace(/[^A-Za-z0-9]/g, "").toLowerCase();
  return n.includes("authorization") || n.includes("authheader") || n.includes("cookie");
}
function sekansIsHostOrHostPort(str) {
  if (!str) return false;
  const ci = str.indexOf(":");
  if (ci >= 0) {
    if (ci === 0 || str.indexOf(":", ci + 1) >= 0) return false;
    const host = str.slice(0, ci), port = str.slice(ci + 1);
    return /^[A-Za-z0-9.-]+$/.test(host) && (host.includes(".") || host.toLowerCase() === "localhost") && /^[0-9]+$/.test(port);
  }
  return /^[A-Za-z0-9.-]+$/.test(str) && (str.includes(".") || str.toLowerCase() === "localhost");
}
function sekansDecodeKeyUnicodeEscapes(keySlice) {
  if (!keySlice.includes("\\u") && !keySlice.includes("\\U") && !keySlice.includes("\\x") && !keySlice.includes("\\X")) return keySlice;
  return keySlice
    .replace(/\\[uU]\{([0-9a-fA-F]+)\}/g, (m, hex) => {
      const trimmed = hex.replace(/^0+/, "") || "0";
      if (trimmed.length > 6) return m;
      const cp = parseInt(trimmed, 16);
      return cp <= 0x10FFFF ? String.fromCodePoint(cp) : m;
    })
    .replace(/\\[uU]([0-9a-fA-F]{4})/g, (_, hex) => String.fromCharCode(parseInt(hex, 16)))
    .replace(/\\[xX]([0-9a-fA-F]{2})/g, (_, hex) => String.fromCharCode(parseInt(hex, 16)));
}
function sekansDecodeQuotedKeyForCheck(keySlice) {
  if (keySlice.includes("\\u") || keySlice.includes("\\U") || keySlice.includes("\\x") || keySlice.includes("\\X")) {
    try { return JSON.parse('"' + keySlice + '"'); } catch (_) {}
    return sekansDecodeKeyUnicodeEscapes(keySlice);
  }
  return keySlice;
}
function sekansPrecededBySensitiveAssignmentKind(str, plainStart, pos) {
  let p = pos;
  while (p > plainStart && sekansIsWs(str[p - 1])) p--;
  if (p <= plainStart || (str[p - 1] !== ":" && str[p - 1] !== "=")) return 0;
  if (str[p - 1] === ":" && (str.startsWith("://", p - 1) || str.startsWith(":\\/\\/", p - 1))) return 0;
  p--;
  while (p > plainStart && sekansIsWs(str[p - 1])) p--;
  if (p <= plainStart) return 0;
  const last = str[p - 1];
  if (last === '"' || last === "'") {
    const qCh = last, closeQ = p - 1;
    let closeBs = 0, cbPos = closeQ;
    while (cbPos > plainStart && str[cbPos - 1] === "\\") { closeBs++; cbPos--; }
    if (qCh === "'" && (closeBs % 2 === 1)) return 0;
    const isEscKey = qCh === '"' && (closeBs % 2 === 1);
    if (isEscKey && closeBs % 4 !== 1) return 0;
    const contentEnd = isEscKey ? cbPos : closeQ;
    let k = contentEnd;
    while (k > plainStart) {
      k--;
      const c = str[k];
      if (c === "\r" || c === "\n") return 0;
      if (c === qCh) {
        let bs = 0, bpos = k;
        while (bpos > plainStart && str[bpos - 1] === "\\") { bs++; bpos--; }
        if (isEscKey ? (bs % 4 === 1) : (bs % 2 === 0)) {
          const dec = sekansDecodeQuotedKeyForCheck(str.slice(k + 1, contentEnd));
          return sekansIsSensitiveFieldKey(dec) ? (sekansIsLineScopedHeaderKey(dec) ? 2 : 1) : 0;
        }
      }
    }
    return 0;
  }
  const keyEnd = p;
  let k = keyEnd;
  while (k > plainStart) {
    const pb = str[k - 1];
    if (/[A-Za-z0-9_.-]/.test(pb)) k--;
    else if (pb === "]") {
      let bk = k - 1;
      while (bk > plainStart && (/[A-Za-z0-9_.\-"'\\{}]/.test(str[bk - 1]) || sekansIsHorizWs(str[bk - 1]))) bk--;
      if (bk <= k - 1 && bk > plainStart && str[bk - 1] === "[") {
        k = bk - 1;
        while (k > plainStart && sekansIsHorizWs(str[k - 1])) k--;
      } else break;
    } else break;
  }
  if (k === keyEnd) return 0;
  const dec1 = sekansDecodeKeyUnicodeEscapes(str.slice(k, keyEnd));
  if (sekansIsSensitiveFieldKey(dec1)) return sekansIsLineScopedHeaderKey(dec1) ? 2 : 1;
  let ws = k;
  while (ws > plainStart && sekansIsHorizWs(str[ws - 1])) ws--;
  if (ws < k && ws > plainStart) {
    let k2 = ws;
    while (k2 > plainStart && /[A-Za-z0-9_.-]/.test(str[k2 - 1])) k2--;
    if (k2 < ws) {
      const dec2 = sekansDecodeKeyUnicodeEscapes(str.slice(k2, keyEnd));
      if (sekansIsSensitiveFieldKey(dec2)) return sekansIsLineScopedHeaderKey(dec2) ? 2 : 1;
    }
  }
  return 0;
}
function sekansPrecededBySensitiveAssignment(str, plainStart, pos) {
  return sekansPrecededBySensitiveAssignmentKind(str, plainStart, pos) > 0;
}
function sekansRedactText(raw) {
  function startsSensitiveFieldKey(str, idx) {
    let k = idx + 1;
    if (k >= str.length) return false;
    const next = str[k];
    let q = null;
    if (next === "'" || next === '"') { q = next; k++; }
    const start = k;
    while (k < str.length && /[A-Za-z0-9_.-]/.test(str[k])) k++;
    if (k === start) return false;
    const key = str.slice(start, k);
    if (q) { if (str[k] !== q) return false; k++; }
    while (k < str.length && /\s/.test(str[k])) k++;
    if (str[k] !== "=" && str[k] !== ":") return false;
    return sekansIsSensitiveFieldKey(key);
  }
  function isHardUnquotedSepDomain(str, idx, prefixIsDomain, isUserinfoLike) {
    const nextIdx = idx + 1;
    if (nextIdx >= str.length) return true;
    const next = str[nextIdx];
    if (/[\r\n\f\v]/.test(next) || '"`{}<>'.includes(next)) return true;
    if ((next === " " || next === "\t") && !isUserinfoLike) return true;
    return prefixIsDomain && startsSensitiveFieldKey(str, idx);
  }
  function makeAuthState() {
    return { onlyDom: true, sawDot: false, hostLen: 0, colons: 0, onlyPort: true, portLen: 0 };
  }
  function pushAuthState(st, c) {
    if (st.colons === 0) {
      if (c === ":") st.colons = 1;
      else {
        st.hostLen++;
        if (c === ".") st.sawDot = true;
        else if (!/[A-Za-z0-9-]/.test(c)) st.onlyDom = false;
      }
    } else if (c === ":") {
      st.colons = 2;
      st.onlyPort = false;
    } else if (st.colons === 1) {
      st.portLen++;
      if (!(c >= "0" && c <= "9")) st.onlyPort = false;
    }
  }
  function cloneAuthState(st) {
    return { onlyDom: st.onlyDom, sawDot: st.sawDot, hostLen: st.hostLen, colons: st.colons, onlyPort: st.onlyPort, portLen: st.portLen };
  }
  function authHostIsDom(st, str, authStart) {
    return st.onlyDom && st.hostLen > 0 && (st.sawDot || (st.hostLen === 9 && str.slice(authStart, authStart + 9).toLowerCase() === "localhost"));
  }
  function authPrefixIsDom(st, str, authStart) {
    return st.colons === 0 && authHostIsDom(st, str, authStart);
  }
  function authIsUserinfoLike(st, str, authStart) {
    if (st.colons === 0) return false;
    if (st.colons === 1 && authHostIsDom(st, str, authStart) && st.onlyPort && st.portLen > 0) return false;
    return true;
  }
  function findNextAtInAuthority(str, start, authStart, escapedSlashes, quoteDelim, initSt) {
    const st = cloneAuthState(initSt);
    for (let k = start; k < str.length; k++) {
      const c = str[k];
      if (c === "/" || (escapedSlashes && c === "\\" && str[k + 1] === "/") || c === "?" || c === "#" || /[\r\n\f\v]/.test(c)) return -1;
      if ((c === " " || c === "\t") && !authIsUserinfoLike(st, str, authStart)) return -1;
      if ('"`<>'.includes(c) && (quoteDelim === c || authPrefixIsDom(st, str, authStart))) return -1;
      if ((c === "," || c === ";") && isHardUnquotedSepDomain(str, k, authPrefixIsDom(st, str, authStart), authIsUserinfoLike(st, str, authStart))) return -1;
      if (c === "@") return k;
      pushAuthState(st, c);
    }
    return -1;
  }
  function isClosingSingleQuote(str, idx, inAuth, prefixIsDomain, inQuery, hasLaterAt) {
    const next = idx + 1;
    if (next >= str.length) return true;
    const c = str[next];
    if (inAuth) {
      if ((c === "," || c === ";") && isHardUnquotedSepDomain(str, next, prefixIsDomain, false)) return true;
      if (hasLaterAt) return false;
    }
    if (inQuery) {
      if (c === "," || c === ";") {
        const after = next + 1;
        return after >= str.length || /\s/.test(str[after]) || "'\"{}])".includes(str[after]);
      }
      if (")]}".includes(c) || c === ">") {
        const after = next + 1;
        if (after >= str.length || /\s/.test(str[after]) || "'\")]}>".includes(str[after]) || str[after] === '"') return true;
        if (",;.".includes(str[after])) {
          const after2 = after + 1;
          return after2 >= str.length || /\s/.test(str[after2]) || "'\"{}])".includes(str[after2]);
        }
        return false;
      }
      return /\s/.test(c);
    }
    return /\s/.test(c) || ",;)]}>:=".includes(c);
  }
  function scanRelativeQueryOrFragAt(str, start) {
    if (start >= str.length || !/[A-Za-z0-9._~?#-]/.test(str[start])) return [false, start];
    let k = start;
    while (k < str.length) {
      const c = str[k];
      if (c === "?" || c === "#") {
        let q = k + 1, sawEq = false;
        while (q < str.length) {
          const qc = str[q];
          if (qc === "=") { sawEq = true; q++; }
          else if (/[A-Za-z0-9._~%\[\]&+\/:#?!$*@()-]/.test(qc)) q++;
          else if ((qc === "," || qc === ";") && q + 1 < str.length && !/\s/.test(str[q + 1]) && !"'\"{}])".includes(str[q + 1])) q++;
          else if (qc === "'" && q + 1 < str.length && !/\s/.test(str[q + 1]) && !",;)]}>".includes(str[q + 1])) q++;
          else break;
        }
        return [sawEq, q];
      }
      if (/[A-Za-z0-9._~\/-]/.test(c) || (c.charCodeAt(0) > 127 && !/\s/.test(c))) {
        k += (str.codePointAt(k) > 0xffff) ? 2 : 1;
      } else {
        return [false, k];
      }
    }
    return [false, k];
  }
  function decodeQuotedKeyForCheck(keySlice) {
    if (keySlice.includes("\\u") || keySlice.includes("\\U")) {
      try { return JSON.parse('"' + keySlice + '"'); } catch (_) {}
    }
    return keySlice;
  }
  function scanLineHeaderEnd(str, start) {
    const len = str.length;
    let k = start, braceDepth = 0, inQ = null;
    while (k < len) {
      const ch = str[k];
      if (ch === "\r" || ch === "\n") break;
      if (inQ) {
        if (ch === "\\") { k += (k + 1 < len) ? 2 : 1; continue; }
        if (ch === inQ) inQ = null;
      } else if (ch === '"' || ch === "'") {
        inQ = ch;
      } else if (ch === "{") {
        braceDepth++;
      } else if (ch === "}") {
        if (braceDepth > 0) braceDepth--;
        else break;
      }
      k++;
    }
    return k;
  }
  function redactSensitiveKeyValues(str) {
    const len = str.length;
    let res = "";
    let i = 0;
    let noPlainDqUntil = 0, noPlainSqUntil = 0, noEscDqUntil = 0;
    while (i < len) {
      let matched = null;
      const isEscOpen = str[i] === "\\" && i + 1 < len && str[i + 1] === '"';
      const isPlainQ = (str[i] === '"' || str[i] === "'") && !(i > 0 && str[i - 1] === "\\");
      const canScanQ = isEscOpen ? (i >= noEscDqUntil) : (isPlainQ ? (str[i] === '"' ? i >= noPlainDqUntil : i >= noPlainSqUntil) : false);
      if (canScanQ) {
        const qCh = isEscOpen ? '"' : str[i];
        const keyStart = isEscOpen ? i + 2 : i + 1;
        let k = keyStart, closeEnd = -1;
        while (k < len) {
          const cb = str[k];
          if (cb === "\r" || cb === "\n") break;
          if (isEscOpen) {
            if (cb === "\\") {
              let bs = 0;
              while (k + bs < len && str[k + bs] === "\\") bs++;
              if (str[k + bs] === '"') {
                if (bs % 4 === 1) { closeEnd = k + bs + 1; break; }
                k = k + bs + 1;
                continue;
              }
              k += bs;
              continue;
            }
            if (cb === '"') break;
          } else {
            if (cb === "\\") {
              let bs = 0;
              while (k + bs < len && str[k + bs] === "\\") bs++;
              k += (bs % 2 === 1 && k + bs < len) ? bs + 1 : bs;
              continue;
            }
            if (cb === qCh) { closeEnd = k + 1; break; }
          }
          k++;
        }
        if (closeEnd >= 0) {
          const keySlice = str.slice(keyStart, k);
          let p = closeEnd;
          while (p < len) {
            if (sekansIsWs(str[p])) { p++; continue; }
            if (isEscOpen && str[p] === "\\") {
              let bs = 0;
              while (p + bs < len && str[p + bs] === "\\") bs++;
              if (p + bs < len && (str[p + bs] === "n" || str[p + bs] === "r" || str[p + bs] === "t")) { p += bs + 1; continue; }
            }
            break;
          }
          const decQKey = sekansDecodeQuotedKeyForCheck(keySlice);
          if (p < len && (str[p] === ":" || str[p] === "=") && sekansIsSensitiveFieldKey(decQKey)) {
            matched = [i, p, qCh, isEscOpen, sekansIsLineScopedHeaderKey(decQKey)];
          }
        } else if (isEscOpen) noEscDqUntil = k;
        else if (qCh === '"') noPlainDqUntil = k;
        else noPlainSqUntil = k;
      }

      if (!matched) {
        const c = str[i];
        const prevBlocks = i > 0 && (/[A-Za-z0-9_-]/.test(str[i - 1]) || (str[i - 1] === "." && i >= 2 && /[A-Za-z0-9_-]/.test(str[i - 2])));
        const isIdent = /[A-Za-z0-9_-]/.test(c) && !prevBlocks;
        if (isIdent) {
          let keyEnd = i + 1;
          while (keyEnd < len) {
            const kc = str[keyEnd];
            if (/[A-Za-z0-9_-]/.test(kc)) keyEnd++;
            else if (kc === "." && keyEnd + 1 < len && /[A-Za-z0-9_-]/.test(str[keyEnd + 1])) keyEnd++;
            else if (kc === "[" || (sekansIsHorizWs(kc) && (() => {
              let s0 = keyEnd + 1;
              while (s0 < len && sekansIsHorizWs(str[s0])) s0++;
              return s0 < len && str[s0] === "[";
            })())) {
              let brOpen = keyEnd;
              while (brOpen < len && sekansIsHorizWs(str[brOpen])) brOpen++;
              let bk = brOpen + 1;
              while (bk < len && (/[A-Za-z0-9_.\-"'\\{}]/.test(str[bk]) || sekansIsHorizWs(str[bk]))) bk++;
              if (bk >= brOpen + 1 && str[bk] === "]") keyEnd = bk + 1;
              else break;
            } else break;
          }
          const key = str.slice(i, keyEnd);
          let p = keyEnd;
          while (p < len && sekansIsHorizWs(str[p])) p++;
          const sepValid = p < len && (str[p] === "=" || (str[p] === ":" && !str.startsWith("://", p) && !str.startsWith(":\\/\\/", p)));
          const decBare = sekansDecodeKeyUnicodeEscapes(key);
          if (sepValid && sekansIsSensitiveFieldKey(decBare)) {
            matched = [i, p, null, false, sekansIsLineScopedHeaderKey(decBare)];
          } else {
            if (p > keyEnd && p < len && /[A-Za-z0-9_]/.test(str[p])) {
              let w2End = p + 1;
              while (w2End < len && (/[A-Za-z0-9_-]/.test(str[w2End]) || (str[w2End] === "." && w2End + 1 < len && /[A-Za-z0-9]/.test(str[w2End + 1])))) w2End++;
              let p2 = w2End;
              while (p2 < len && sekansIsHorizWs(str[p2])) p2++;
              const sep2Valid = p2 < len && (str[p2] === "=" || (str[p2] === ":" && !str.startsWith("://", p2) && !str.startsWith(":\\/\\/", p2)));
              const decW2 = sekansDecodeKeyUnicodeEscapes(str.slice(i, w2End));
              if (sep2Valid && sekansIsSensitiveFieldKey(decW2)) {
                matched = [i, p2, null, false, sekansIsLineScopedHeaderKey(decW2)];
              }
            }
            if (!matched) { res += key; i = keyEnd; continue; }
          }
        }
      }

      if (!matched) { res += str[i++]; continue; }

      const [emitStart, sepPos, openQ, isEscJson, isLineHeader] = matched;
      const sepCh = str[sepPos];
      let p = sepPos + 1;
      while (p < len) {
        if (sekansIsWs(str[p])) { p++; continue; }
        if (str[p] === "\\") {
          let bs = 0;
          while (p + bs < len && str[p + bs] === "\\") bs++;
          if (p + bs < len && (str[p + bs] === "n" || str[p + bs] === "r" || str[p + bs] === "t")) {
            p += bs + 1;
            continue;
          }
        }
        break;
      }
      if (p >= len) { res += str.slice(emitStart, p); i = p; continue; }

      res += str.slice(emitStart, p);
      const valStart = p;

      let escOpenEnd = -1;
      if (str[valStart] === "\\") {
        let q = valStart;
        while (q < len && str[q] === "\\") q++;
        if (str[q] === '"' && (q - valStart) % 4 === 1) escOpenEnd = q + 1;
      }
      if (escOpenEnd >= 0) {
        let k = escOpenEnd;
        while (k < len) {
          if (str[k] === "\\") {
            let bs = 0;
            while (k + bs < len && str[k + bs] === "\\") bs++;
            if (str[k + bs] === '"') {
              if (bs % 2 === 0) { k += bs; break; }
              k = k + bs + 1;
              if (bs % 4 === 1) break;
              continue;
            }
            k += bs;
            continue;
          }
          if (str[k] === '"' || str[k] === "\r" || str[k] === "\n") break;
          k++;
        }
        res += '\\"[REDACTED]\\"';
        i = k;
        continue;
      }

      const vc = str[valStart];
      if (vc === '"' || vc === "'" || vc === "`") {
        let k = valStart + 1;
        while (k < len) {
          if (str[k] === "\\") {
            let bs = 0;
            while (k + bs < len && str[k + bs] === "\\") bs++;
            k += (bs % 2 === 1 && k + bs < len) ? bs + 1 : bs;
            continue;
          }
          if (str[k] === vc) { k++; break; }
          k++;
        }
        res += vc + "[REDACTED]" + vc;
        i = k;
        continue;
      }

      if (str.startsWith("[REDACTED]", valStart)) {
        let k = valStart + 10;
        if (isLineHeader) {
          k = scanLineHeaderEnd(str, k);
        } else {
          let unqBr = 0, unqBrace = 0;
          while (k < len) {
            const ch = str[k];
            if (sekansIsWs(ch) || '&;,"`'.includes(ch) || (ch === "]" && unqBr === 0) || (ch === "}" && unqBrace === 0)) break;
            if (ch === "[") unqBr++;
            else if (ch === "]") unqBr--;
            else if (ch === "{") unqBrace++;
            else if (ch === "}") unqBrace--;
            k++;
          }
        }
        res += "[REDACTED]";
        i = k;
        continue;
      }

      if (vc === "[" || vc === "{") {
        const closeCh = vc === "[" ? "]" : "}";
        let k = valStart + 1, depth = 1, inQ = null, inEscQ = false;
        while (k < len && depth > 0) {
          const ch = str[k];
          if (isEscJson) {
            if (ch === "\\") {
              let bs = 0;
              while (k + bs < len && str[k + bs] === "\\") bs++;
              if (str[k + bs] === '"') {
                if (bs % 2 === 0) { k += bs; break; }
                if (bs % 4 === 1) inEscQ = !inEscQ;
                k = k + bs + 1;
                continue;
              }
              k += bs;
              continue;
            }
            if (!inEscQ) {
              if (ch === '"') break;
              if (ch === vc) depth++;
              else if (ch === closeCh) depth--;
            }
            k++;
          } else {
            if (inQ) {
              if (ch === "\\") {
                let bs = 0;
                while (k + bs < len && str[k + bs] === "\\") bs++;
                k += (bs % 2 === 1 && k + bs < len) ? bs + 1 : bs;
                continue;
              }
              if (ch === inQ) inQ = null;
            } else if (ch === '"' || ch === "'") {
              inQ = ch;
            } else if (ch === vc) {
              depth++;
            } else if (ch === closeCh) {
              depth--;
            }
            k++;
          }
        }
        while (!isEscJson && k < len) {
          const ch = str[k];
          if (sekansIsWs(ch) || '&;,"\'`}]'.includes(ch)) break;
          k++;
        }
        res += isEscJson ? '\\"[REDACTED]\\"' : '"[REDACTED]"';
        i = k;
        continue;
      }

      let k = valStart;
      if (isLineHeader) {
        k = scanLineHeaderEnd(str, valStart);
      } else {
        let unqBr = 0, unqBrace = 0;
        while (k < len) {
          const ch = str[k];
          if (sekansIsWs(ch) || '&;,"`'.includes(ch) || (ch === "]" && unqBr === 0) || (ch === "}" && unqBrace === 0)) break;
          if (ch === "[") unqBr++;
          else if (ch === "]") unqBr--;
          else if (ch === "{") unqBrace++;
          else if (ch === "}") unqBrace--;
          k++;
        }
      }
      if (k === valStart) { i = valStart; continue; }
      if (isEscJson) res += '\\"[REDACTED]\\"';
      else if (openQ === '"' && sepCh === ":" && !isLineHeader) res += '"[REDACTED]"';
      else res += "[REDACTED]";
      i = k;
    }
    return res;
  }

  function sanitizeEmbeddedUrls(s) {
    const len = s.length;
    let out = "";
    let i = 0;
    let noSchemeUntil = 0;
    let noRelQfUntil = 0;
    function isEmbeddedUrlStart(pos, urlStart) {
      if (pos <= urlStart || pos >= len) return false;
      const prev = s[pos - 1];
      if (s.startsWith("//", pos)) {
        return prev !== ":" && prev !== "/" && pos + 2 < len && !/\s/.test(s[pos + 2]) && s[pos + 2] !== "/";
      }
      if (!/[A-Za-z]/.test(prev) && /[A-Za-z]/.test(s[pos]) && pos >= noSchemeUntil) {
        let j = pos + 1;
        while (j < len && /[A-Za-z0-9+.-]/.test(s[j])) j++;
        if (s.startsWith("://", j) || s.startsWith(":\\/\\/", j)) return true;
        noSchemeUntil = j;
      }
      return false;
    }
    while (i < len) {
      const prev = i > 0 ? s[i - 1] : "";
      const isSchemeBoundary = i === 0 || !/[A-Za-z]/.test(prev);
      const isSlashBoundary = i === 0 || !/[A-Za-z0-9._~-]/.test(prev);
      const quoteDelim = (prev === '"' || prev === "'" || prev === "`") ? prev : null;
      const parenEnc = prev === "(";
      const bracketEnc = prev === "[";
      let kind = null;
      if (s.startsWith("//", i)) {
        if (isSlashBoundary && prev !== ":" && i + 2 < len && !/\s/.test(s[i + 2]) && s[i + 2] !== "/") kind = [true, i + 2, false];
      } else if (s[i] === "/") {
        if (isSlashBoundary) kind = [false, i + 1, false];
      } else if (isSchemeBoundary && /[A-Za-z]/.test(s[i])) {
        if (i >= noSchemeUntil) {
          let j = i + 1;
          while (j < len && /[A-Za-z0-9+.-]/.test(s[j])) j++;
          if (s.startsWith("://", j)) {
            let ap = j + 3;
            while (ap < len && s[ap] === "/") ap++;
            kind = [true, ap, false];
          } else if (s.startsWith(":\\/\\/", j)) {
            let ap = j + 5;
            while (ap + 1 < len && s[ap] === "\\" && s[ap + 1] === "/") ap += 2;
            kind = [true, ap, true];
          } else noSchemeUntil = j;
        }
        if (!kind && isSlashBoundary && i >= noRelQfUntil) {
          const [matched, end] = scanRelativeQueryOrFragAt(s, i);
          if (matched) kind = [false, i, false];
          else noRelQfUntil = end;
        }
      } else if (isSlashBoundary && i >= noRelQfUntil) {
        const [matched, end] = scanRelativeQueryOrFragAt(s, i);
        if (matched) kind = [false, i, false];
        else noRelQfUntil = end;
      }
      if (kind) {
        const [hasAuth, afterPrefix, escSlashes] = kind;
        let j = afterPrefix;
        let authAt = -1;
        let sawAmbiguousSep = false;
        if (hasAuth) {
          let pDepth = 0, bDepth = 0, braceDepth = 0;
          let authSt = makeAuthState();
          let cachedNextAt = undefined;
          const hasLaterAt = (from, curSt) => {
            if (cachedNextAt !== undefined) {
              if (cachedNextAt === -1) return false;
              if (cachedNextAt >= from) return true;
            }
            cachedNextAt = findNextAtInAuthority(s, from, afterPrefix, escSlashes, quoteDelim, curSt);
            return cachedNextAt >= 0;
          };
          while (j < len) {
            const c = s[j];
            if (c === "/" || (escSlashes && c === "\\" && s[j + 1] === "/") || c === "?" || c === "#" || /[\r\n\f\v]/.test(c) || isEmbeddedUrlStart(j, afterPrefix)) break;
            const prefixIsDomain = authPrefixIsDom(authSt, s, afterPrefix);
            const userinfoLike = authIsUserinfoLike(authSt, s, afterPrefix);
            const nextSt = cloneAuthState(authSt);
            pushAuthState(nextSt, c);
            if ((c === " " || c === "\t") && (authAt >= 0 || !userinfoLike || !hasLaterAt(j + 1, nextSt))) break;
            if ('"`<>'.includes(c) && (quoteDelim === c || prefixIsDomain || !hasLaterAt(j + 1, nextSt))) break;
            if (c === "{") {
              if (braceDepth > 0 || hasLaterAt(j + 1, nextSt)) braceDepth++;
              else break;
            } else if (c === "}") {
              if (braceDepth > 0) braceDepth--;
              else if (!hasLaterAt(j + 1, nextSt)) break;
            }
            if (quoteDelim) {
              if (c === quoteDelim && (quoteDelim !== "'" || isClosingSingleQuote(s, j, true, prefixIsDomain, false, hasLaterAt(j + 1, nextSt)))) break;
              if ((c === "," || c === ";") && startsSensitiveFieldKey(s, j)) sawAmbiguousSep = true;
            } else {
              if (c === "(") pDepth++;
              else if (c === ")") { if (pDepth > 0) pDepth--; else if (parenEnc && !hasLaterAt(j + 1, nextSt)) break; }
              else if (c === "[") bDepth++;
              else if (c === "]") { if (bDepth > 0) bDepth--; else if (bracketEnc && !hasLaterAt(j + 1, nextSt)) break; }
              if (c === "," || c === ";") {
                if (
                  isHardUnquotedSepDomain(s, j, prefixIsDomain, userinfoLike) ||
                  ((s[j + 1] === " " || s[j + 1] === "\t") && (authAt >= 0 || !hasLaterAt(j + 1, nextSt))) ||
                  (authAt >= 0 && !hasLaterAt(j + 1, nextSt))
                ) break;
                if (startsSensitiveFieldKey(s, j)) sawAmbiguousSep = true;
              }
              if (c === "'" && (j + 1 >= len || /[ \t\r\n\f\v]/.test(s[j + 1]) || (("}>".includes(s[j + 1]) || authAt >= 0) && !hasLaterAt(j + 1, nextSt)))) break;
            }
            if (c === "@") authAt = j;
            authSt = nextSt;
            j += (s.codePointAt(j) > 0xffff) ? 2 : 1;
          }
        }
        let qPos = -1;
        const canScanPath = !hasAuth || (j < len && ("/?#".includes(s[j]) || (escSlashes && s[j] === "\\" && s[j + 1] === "/")));
        if (canScanPath) {
          while (j < len) {
            const c = s[j];
            if (/\s/.test(c) || '<>"`{}^'.includes(c) || isEmbeddedUrlStart(j, afterPrefix)) break;
            if (quoteDelim) { if (c === quoteDelim && (quoteDelim !== "'" || isClosingSingleQuote(s, j, false, false, false, false))) break; }
            else {
              if ((parenEnc && c === ")") || (bracketEnc && c === "]")) break;
              if ((c === "," || c === ";") && isHardUnquotedSepDomain(s, j, true, false)) break;
            }
            if (c === "?" || c === "#") { qPos = j; break; }
            j += (s.codePointAt(j) > 0xffff) ? 2 : 1;
          }
        }
        const prefixEnd = qPos >= 0 ? qPos : j;
        if (authAt >= 0 || qPos >= 0) {
          if (authAt >= 0) {
            if (sawAmbiguousSep) {
              out += s.slice(i, afterPrefix) + "[REDACTED]";
            } else {
              out += s.slice(i, afterPrefix) + "[REDACTED]@" + s.slice(authAt + 1, prefixEnd);
            }
          } else {
            out += s.slice(i, prefixEnd);
          }
          if (qPos >= 0) {
            let k = qPos + 1, pDepth = 0, bDepth = 0, braceDepth = 0, inNestedDq = false;
            while (k < len) {
              const c = s[k];
              if (c === "\r" || c === "\n") break;
              if (inNestedDq) {
                if (c === "\\") { k += (k + 1 < len) ? 2 : 1; continue; }
                if (c === '"') inNestedDq = false;
                k += (s.codePointAt(k) > 0xffff) ? 2 : 1;
                continue;
              }
              if ("<>`".includes(c)) break;
              if (/[ \t\r\n\f\v]/.test(c) && braceDepth === 0 && bDepth === 0 && pDepth === 0 && !(quoteDelim && (c === " " || c === "\t"))) break;
              const isQuotedQueryParam = k > qPos + 1 && "=,[{(".includes(s[k - 1]);
              const isNestedDqInDq = quoteDelim === '"' && c === '"' && (braceDepth > 0 || bDepth > 0 || pDepth > 0) && k > qPos + 1 && k + 1 < len && ("=,[{(:".includes(s[k - 1]) || sekansIsWs(s[k - 1]));
              if ((c === '"' && ((quoteDelim === '"' && !isNestedDqInDq) || (!quoteDelim && braceDepth === 0 && bDepth === 0 && pDepth === 0 && !isQuotedQueryParam))) || (c === "}" && quoteDelim !== "'" && braceDepth === 0)) break;
              if (isNestedDqInDq || (quoteDelim !== '"' && c === '"' && (braceDepth > 0 || bDepth > 0 || pDepth > 0 || isQuotedQueryParam))) inNestedDq = true;
              else if (quoteDelim !== '"' && c === "{") braceDepth++;
              else if (quoteDelim !== '"' && c === "}" && braceDepth > 0) braceDepth--;
              else if (quoteDelim) {
                if (c === quoteDelim && (quoteDelim !== "'" || isClosingSingleQuote(s, k, false, false, true, false))) break;
                if (quoteDelim === "'" || quoteDelim === '"') {
                  if (c === "[") bDepth++;
                  else if (c === "]" && bDepth > 0) bDepth--;
                  else if (c === "{") braceDepth++;
                  else if (c === "}" && braceDepth > 0) braceDepth--;
                  else if (c === "(") pDepth++;
                  else if (c === ")" && pDepth > 0) pDepth--;
                }
              }
              else if (c === "(") pDepth++;
              else if (c === ")") {
                if (pDepth > 0) pDepth--;
                else if (parenEnc) {
                  let runEnd = k + 1;
                  while (runEnd < len && s[runEnd] === ")") runEnd++;
                  const nc = s[runEnd];
                  const closes = runEnd >= len || /\s/.test(nc) || '"\'>}]'.includes(nc)
                    || (",;.".includes(nc) && (runEnd + 1 >= len || /\s/.test(s[runEnd + 1]) || '"\'}])'.includes(s[runEnd + 1])))
                    || (nc === "(" && isEmbeddedUrlStart(runEnd + 1, runEnd + 1));
                  if (closes) break;
                  k = runEnd;
                  continue;
                }
              }
              else if (c === "[") bDepth++;
              else if (c === "]") {
                if (bDepth > 0) bDepth--;
                else if (bracketEnc) {
                  let runEnd = k + 1;
                  while (runEnd < len && s[runEnd] === "]") runEnd++;
                  const nc = s[runEnd];
                  const closes = runEnd >= len || /\s/.test(nc) || '"\'>})'.includes(nc)
                    || (",;.".includes(nc) && (runEnd + 1 >= len || /\s/.test(s[runEnd + 1]) || '"\'}])'.includes(s[runEnd + 1])))
                    || (nc === "[" && isEmbeddedUrlStart(runEnd + 1, runEnd + 1));
                  if (closes) break;
                  k = runEnd;
                  continue;
                }
              }
              k += (s.codePointAt(k) > 0xffff) ? 2 : 1;
            }
            i = k;
          } else {
            i = prefixEnd;
          }
          continue;
        } else if (prefixEnd > i) {
          out += s.slice(i, prefixEnd);
          i = prefixEnd;
          continue;
        }
      }
      out += s[i++];
    }
    return out;
  }

  function redactEscapedJsonStringLiterals(str, depth) {
    if (!str.includes("\\")) return str;
    const len = str.length;
    let out = "", i = 0, noDqUntil = 0;
    while (i < len) {
      if (str[i] === '"' && !(i > 0 && str[i - 1] === "\\") && i >= noDqUntil) {
        let p = i + 1, hasAnyEsc = false, validEnd = -1;
        while (p < len) {
          const cc = str.charCodeAt(p);
          if (cc === 34) { validEnd = p + 1; break; }
          if (cc < 0x20) break;
          if (cc === 92) {
            if (p + 1 >= len) break;
            const nx = str[p + 1];
            if ('/"\\bfnrt'.includes(nx)) { hasAnyEsc = true; p += 2; }
            else if (nx === "u" && p + 6 <= len && /^[0-9a-fA-F]{4}$/.test(str.slice(p + 2, p + 6))) {
              hasAnyEsc = true; p += 6;
            } else break;
          } else p++;
        }
        if (validEnd >= 0) {
          if (hasAnyEsc && !sekansPrecededBySensitiveAssignment(str, 0, i)) {
            try {
              const unescaped = JSON.parse(str.slice(i, validEnd));
              const redacted = depth < 6 ? redactInner(unescaped, depth + 1) : "[REDACTED]";
              if (redacted !== unescaped) {
                out += JSON.stringify(redacted);
                i = validEnd;
                continue;
              }
            } catch (_) {}
          }
          out += str.slice(i, validEnd);
          i = validEnd;
          continue;
        } else {
          if (hasAnyEsc && !sekansPrecededBySensitiveAssignment(str, 0, i) && p > i + 1) {
            try {
              const unescaped = JSON.parse(str.slice(i, p) + '"');
              const redacted = depth < 6 ? redactTrailingTruncatedAuthority(redactInner(unescaped, depth + 1)) : "[REDACTED]";
              if (redacted !== unescaped) {
                const enc = JSON.stringify(redacted);
                if (enc.endsWith('"')) {
                  out += enc.slice(0, -1);
                  i = p;
                  continue;
                }
              }
            } catch (_) {}
          }
          noDqUntil = p;
        }
      }
      out += str[i++];
    }
    return out;
  }

  function precededBySensitiveAssignment(str, plainStart, pos) {
    return sekansPrecededBySensitiveAssignment(str, plainStart, pos);
  }

  function skipSensitiveValueEnd(str, pos) {
    const len = str.length;
    if (pos >= len) return len;
    const c = str[pos];
    if (c === "\\") {
      let q = pos;
      while (q < len && str[q] === "\\") q++;
      if (str[q] === '"' && (q - pos) % 4 === 1) {
        let k = q + 1;
        while (k < len) {
          if (str[k] === "\\") {
            let bs = 0;
            while (k + bs < len && str[k + bs] === "\\") bs++;
            if (str[k + bs] === '"') {
              if (bs % 2 === 0) return k + bs;
              if (bs % 4 === 1) return k + bs + 1;
              k = k + bs + 1;
              continue;
            }
            k += bs;
            continue;
          }
          if (str[k] === '"' || str[k] === "\r" || str[k] === "\n") return k;
          k++;
        }
        return len;
      }
    }
    if (c === '"' || c === "'" || c === "`") {
      let k = pos + 1;
      while (k < len) {
        if (str[k] === "\\") {
          let bs = 0;
          while (k + bs < len && str[k + bs] === "\\") bs++;
          k += (bs % 2 === 1 && k + bs < len) ? bs + 1 : bs;
          continue;
        }
        if (str[k] === c) return k + 1;
        k++;
      }
      return len;
    }
    if (c === "{" || c === "[") {
      const closeCh = c === "[" ? "]" : "}";
      let k = pos + 1, depth = 1, inQ = null;
      while (k < len && depth > 0) {
        const ch = str[k];
        if (inQ) {
          if (ch === "\\") {
            let bs = 0;
            while (k + bs < len && str[k + bs] === "\\") bs++;
            k += (bs % 2 === 1 && k + bs < len) ? bs + 1 : bs;
            continue;
          }
          if (ch === inQ) inQ = null;
        } else if (ch === '"' || ch === "'") {
          inQ = ch;
        } else if (ch === c) {
          depth++;
        } else if (ch === closeCh) {
          depth--;
        }
        k++;
      }
      while (k < len) {
        const ch = str[k];
        if (sekansIsWs(ch) || '&;,"\'`}]'.includes(ch)) break;
        k++;
      }
      return k;
    }
    let k = pos, unqBr = 0, unqBrace = 0;
    while (k < len) {
      const ch = str[k];
      if (sekansIsWs(ch) || '&;,"`'.includes(ch) || (ch === "]" && unqBr === 0) || (ch === "}" && unqBrace === 0)) break;
      if (ch === "[") unqBr++;
      else if (ch === "]") unqBr--;
      else if (ch === "{") unqBrace++;
      else if (ch === "}") unqBrace--;
      k++;
    }
    return Math.max(k, pos + 1);
  }

  function redactPlainText(s, depth) {
    let out = redactEscapedJsonStringLiterals(s, depth);
    out = sanitizeEmbeddedUrls(out);
    out = out.replace(/(")((?:authorization|(?:set-)?cookie)[\s\u0085]*[:=][\s\u0085]*)(?:\\.|[^"\\\r\n])+/gi, "$1$2[REDACTED]");
    out = out.replace(/(')((?:authorization|(?:set-)?cookie)[\s\u0085]*[:=][\s\u0085]*)(?:\\.|[^'\\\r\n])+/gi, "$1$2[REDACTED]");
    out = redactSensitiveKeyValues(out);
    out = out.replace(/\b(bearer|basic|token)[\s\u0085]+[A-Za-z0-9\-._~+/]+=*/gi, "$1 [REDACTED]");
    out = out.replace(/\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b/g, "[REDACTED_JWT]");
    out = out.replace(/\b(sk-[A-Za-z0-9_-]{12,}|gh[pousr]_[A-Za-z0-9]{16,}|xox[baprs]-[A-Za-z0-9-]{10,})\b/g, "[REDACTED_KEY]");
    return out;
  }

  function tryRedactJsonAt(str, startPos, strDepth, budgetBox) {
    const len = str.length;
    function charge(n) {
      if (budgetBox.v < n) { budgetBox.v = 0; return false; }
      budgetBox.v -= n;
      return true;
    }
    function skipWs(p) {
      const s0 = p;
      while (p < len && (str[p] === " " || str[p] === "\t" || str[p] === "\r" || str[p] === "\n")) p++;
      return charge(Math.max(1, p - s0)) ? p : -1;
    }
    function scanString(pos) {
      if (pos >= len || str[pos] !== '"') return -1;
      let p = pos + 1;
      while (p < len) {
        if (!charge(1)) return -1;
        const cc = str.charCodeAt(p);
        if (cc === 34) return p + 1;
        if (cc < 0x20) return -1;
        if (cc === 92) {
          if (p + 1 >= len) return -1;
          const nx = str[p + 1];
          if ('"\\/bfnrt'.includes(nx)) p += 2;
          else if (nx === "u") {
            if (p + 6 > len || !/^[0-9a-fA-F]{4}$/.test(str.slice(p + 2, p + 6))) return -1;
            p += 6;
          } else return -1;
        } else p++;
      }
      return -1;
    }
    function scanNumber(pos) {
      let p = pos;
      if (p < len && str[p] === "-") p++;
      if (p >= len) return -1;
      if (str[p] === "0") p++;
      else if (str[p] >= "1" && str[p] <= "9") { p++; while (p < len && str[p] >= "0" && str[p] <= "9") p++; }
      else return -1;
      if (p < len && str[p] === ".") {
        p++;
        if (p >= len || !(str[p] >= "0" && str[p] <= "9")) return -1;
        while (p < len && str[p] >= "0" && str[p] <= "9") p++;
      }
      if (p < len && (str[p] === "e" || str[p] === "E")) {
        p++;
        if (p < len && (str[p] === "+" || str[p] === "-")) p++;
        if (p >= len || !(str[p] >= "0" && str[p] <= "9")) return -1;
        while (p < len && str[p] >= "0" && str[p] <= "9") p++;
      }
      return charge(p - pos) ? p : -1;
    }
    function skipVal(pos, jd) {
      if (jd > 32 || pos >= len || !charge(1)) return -1;
      const c = str[pos];
      if (c === '"') return scanString(pos);
      if (c === "{") {
        let p = skipWs(pos + 1); if (p < 0) return -1;
        if (str[p] === "}") return p + 1;
        while (true) {
          p = scanString(p); if (p < 0) return -1;
          p = skipWs(p); if (p < 0 || str[p] !== ":") return -1;
          p = skipWs(p + 1); if (p < 0) return -1;
          p = skipVal(p, jd + 1); if (p < 0) return -1;
          p = skipWs(p); if (p < 0) return -1;
          if (str[p] === ",") { p = skipWs(p + 1); if (p < 0) return -1; continue; }
          if (str[p] === "}") return p + 1;
          return -1;
        }
      }
      if (c === "[") {
        let p = skipWs(pos + 1); if (p < 0) return -1;
        if (str[p] === "]") return p + 1;
        while (true) {
          p = skipVal(p, jd + 1); if (p < 0) return -1;
          p = skipWs(p); if (p < 0) return -1;
          if (str[p] === ",") { p = skipWs(p + 1); if (p < 0) return -1; continue; }
          if (str[p] === "]") return p + 1;
          return -1;
        }
      }
      if (c === "t") return str.startsWith("true", pos) ? pos + 4 : -1;
      if (c === "f") return str.startsWith("false", pos) ? pos + 5 : -1;
      if (c === "n") return str.startsWith("null", pos) ? pos + 4 : -1;
      if (c === "-" || (c >= "0" && c <= "9")) return scanNumber(pos);
      return -1;
    }
    function redactVal(pos, jd, parts) {
      if (jd > 32 || pos >= len || !charge(1)) return -1;
      const c = str[pos];
      if (c === '"') {
        const end = scanString(pos); if (end < 0) return -1;
        const rawLit = str.slice(pos, end);
        let unescaped;
        try { unescaped = JSON.parse(rawLit); } catch (_) { return -1; }
        let red;
        if (strDepth < 6) {
          red = redactInner(unescaped, strDepth + 1);
        } else {
          const probe = unescaped.replace(/\[REDACTED(?:_JWT|_KEY)?\]/g, "");
          if (probe.includes("{") || probe.includes("[") || probe.includes('\\"') || probe.includes("\\/") || probe.includes("\\u")) {
            red = "[REDACTED]";
          } else {
            red = redactPlainText(unescaped, strDepth);
          }
        }
        if (red !== unescaped) {
          parts.push(JSON.stringify(red));
          return end;
        }
        parts.push(rawLit);
        return end;
      }
      if (c === "{") {
        parts.push("{");
        let p = skipWs(pos + 1); if (p < 0) return -1;
        parts.push(str.slice(pos + 1, p));
        if (str[p] === "}") { parts.push("}"); return p + 1; }
        const seenKeys = new Set();
        const nextSuffix = Object.create(null);
        while (true) {
          const ks = p, ke = scanString(ks); if (ke < 0) return -1;
          const rawKey = str.slice(ks, ke);
          let unescapedKey;
          try { unescapedKey = JSON.parse(rawKey); } catch (_) { return -1; }
          const isSens = sekansIsSensitiveFieldKey(unescapedKey);
          const sanitizedKey = strDepth < 6 ? redactInner(unescapedKey, strDepth + 1) : redactPlainText(unescapedKey, strDepth);
          let finalKey = sanitizedKey;
          if (seenKeys.has(finalKey)) {
            let n = nextSuffix[sanitizedKey] || 2;
            while (seenKeys.has(`${sanitizedKey} [${n}]`)) n++;
            finalKey = `${sanitizedKey} [${n}]`;
            nextSuffix[sanitizedKey] = n + 1;
          }
          seenKeys.add(finalKey);
          parts.push(finalKey !== unescapedKey ? JSON.stringify(finalKey) : rawKey);
          const ws1 = ke; p = skipWs(ws1); if (p < 0) return -1;
          parts.push(str.slice(ws1, p));
          if (str[p] !== ":") return -1;
          parts.push(":"); p++;
          const ws2 = p; p = skipWs(ws2); if (p < 0) return -1;
          parts.push(str.slice(ws2, p));
          if (isSens) {
            p = skipVal(p, jd + 1); if (p < 0) return -1;
            parts.push('"[REDACTED]"');
          } else {
            p = redactVal(p, jd + 1, parts); if (p < 0) return -1;
          }
          const ws3 = p; p = skipWs(ws3); if (p < 0) return -1;
          parts.push(str.slice(ws3, p));
          if (str[p] === ",") {
            parts.push(",");
            const ws4 = p + 1; p = skipWs(ws4); if (p < 0) return -1;
            parts.push(str.slice(ws4, p));
            continue;
          }
          if (str[p] === "}") { parts.push("}"); return p + 1; }
          return -1;
        }
      }
      if (c === "[") {
        parts.push("[");
        let p = skipWs(pos + 1); if (p < 0) return -1;
        parts.push(str.slice(pos + 1, p));
        if (str[p] === "]") { parts.push("]"); return p + 1; }
        while (true) {
          p = redactVal(p, jd + 1, parts); if (p < 0) return -1;
          const ws1 = p; p = skipWs(ws1); if (p < 0) return -1;
          parts.push(str.slice(ws1, p));
          if (str[p] === ",") {
            parts.push(",");
            const ws2 = p + 1; p = skipWs(ws2); if (p < 0) return -1;
            parts.push(str.slice(ws2, p));
            continue;
          }
          if (str[p] === "]") { parts.push("]"); return p + 1; }
          return -1;
        }
      }
      if (c === "t" && str.startsWith("true", pos)) { parts.push("true"); return pos + 4; }
      if (c === "f" && str.startsWith("false", pos)) { parts.push("false"); return pos + 5; }
      if (c === "n" && str.startsWith("null", pos)) { parts.push("null"); return pos + 4; }
      if (c === "-" || (c >= "0" && c <= "9")) {
        const end = scanNumber(pos); if (end < 0) return -1;
        parts.push(str.slice(pos, end));
        return end;
      }
      return -1;
    }
    const parts = [];
    const end = redactVal(startPos, 0, parts);
    return end >= 0 ? [end, parts.join("")] : null;
  }

  function redactTrailingTruncatedAuthority(out) {
    return sekansRedactTrailingTruncatedAuthority(out);
  }

  function redactInner(input, depth) {
    const s = String(input || "");
    const len = s.length;
    let out = "";
    let plainStart = 0;
    let i = 0;
    const budgetBox = { v: len * 4 + 256 };
    let inQueryToken = false, inUrlAuth = false, urlAuthStart = 0, qBraceDepth = 0, qBracketDepth = 0, qParenDepth = 0, qInDq = false;
    while (i < len) {
      const c = s[i];
      const isAsciiWs = /[ \t\r\n\f\v]/.test(c);
      const isWs = sekansIsWs(c);
      if (inQueryToken && qInDq) {
        if (c === "\r" || c === "\n") { inQueryToken = false; inUrlAuth = false; qBraceDepth = 0; qBracketDepth = 0; qParenDepth = 0; qInDq = false; }
        else if (c === "\\") { i += (i + 1 < len) ? 2 : 1; continue; }
        else { if (c === '"') qInDq = false; i++; continue; }
      } else if (inQueryToken && (qBraceDepth > 0 || qBracketDepth > 0 || qParenDepth > 0) && (c === "\r" || c === "\n")) {
        inQueryToken = false; inUrlAuth = false; qBraceDepth = 0; qBracketDepth = 0; qParenDepth = 0; qInDq = false;
      } else if (isAsciiWs && !(inQueryToken && (qBraceDepth > 0 || qBracketDepth > 0 || qParenDepth > 0))) {
        inQueryToken = false; inUrlAuth = false; qBraceDepth = 0; qBracketDepth = 0; qParenDepth = 0; qInDq = false;
      } else if (inQueryToken) {
        if (c === "{") qBraceDepth++;
        else if (c === "}" && qBraceDepth > 0) qBraceDepth--;
        else if (c === "[") qBracketDepth++;
        else if (c === "]" && qBracketDepth > 0) qBracketDepth--;
        else if (c === "(") qParenDepth++;
        else if (c === ")" && qParenDepth > 0) qParenDepth--;
        else if (c === '"') {
          if (qBraceDepth > 0 || qBracketDepth > 0 || qParenDepth > 0 || (i > 0 && "=,[{(".includes(s[i - 1]))) qInDq = true;
          else { inQueryToken = false; inUrlAuth = false; }
        } else if (c === "'" && qBraceDepth === 0 && qBracketDepth === 0 && qParenDepth === 0 && isClosingSingleQuote(s, i, false, false, true, false)) {
          inQueryToken = false; inUrlAuth = false;
        }
      } else if (c === "?" || c === "#") { inQueryToken = true; inUrlAuth = false; qBraceDepth = 0; qBracketDepth = 0; qParenDepth = 0; qInDq = false; }
      else if (s.startsWith("://", i)) { inUrlAuth = true; let ap = i + 3; while (ap < len && s[ap] === "/") ap++; urlAuthStart = ap; }
      else if (s.startsWith(":\\/\\/", i)) { inUrlAuth = true; let ap = i + 5; while (ap + 1 < len && s[ap] === "\\" && s[ap + 1] === "/") ap += 2; urlAuthStart = ap; }
      else if (s.startsWith("//", i) && (i === 0 || !/[A-Za-z0-9._~:-]/.test(s[i - 1]))) { inUrlAuth = true; urlAuthStart = i + 2; }
      else if (inUrlAuth && i >= urlAuthStart && (c === "/" || (c === "\\" && s[i + 1] === "/") || '"`<>'.includes(c))) {
        inUrlAuth = false;
      }
      if (!inQueryToken && !inUrlAuth && !isWs && i > plainStart && (s[i - 1] === ":" || s[i - 1] === "=" || sekansIsWs(s[i - 1]))) {
        const sensKind = sekansPrecededBySensitiveAssignmentKind(s, plainStart, i);
        if (sensKind > 0) {
          if (sensKind === 2 && !'"\'`\\[{'.includes(c)) {
            i = Math.max(scanLineHeaderEnd(s, i), i + 1);
          } else {
            i = skipSensitiveValueEnd(s, i);
          }
          continue;
        }
      }
      const isSubscriptBracket = c === "[" && i > 0 && /[A-Za-z0-9_\-\]]/.test(s[i - 1]);
      if (!inQueryToken && !inUrlAuth && (c === "{" || c === "[") && !isSubscriptBracket && budgetBox.v > 0) {
        const res = tryRedactJsonAt(s, i, depth, budgetBox);
        if (res) {
          let followedByAssign = false;
          if (c === "[") {
            let p = res[0];
            while (p < len && sekansIsHorizWs(s[p])) p++;
            if (p < len && (s[p] === "=" || s[p] === ":" || s[p] === "[" || s[p] === ".")) followedByAssign = true;
          }
          if (!followedByAssign) {
            if (plainStart < i) out += redactPlainText(s.slice(plainStart, i), depth);
            out += res[1];
            i = res[0];
            plainStart = res[0];
            inQueryToken = false; inUrlAuth = false; qBraceDepth = 0; qBracketDepth = 0; qParenDepth = 0; qInDq = false;
            continue;
          }
        }
      }
      i++;
    }
    if (plainStart === 0) return redactPlainText(s, depth);
    if (plainStart < len) out += redactPlainText(s.slice(plainStart), depth);
    return out;
  }

  return redactInner(raw, 0);
}
function sekansRedactTrailingTruncatedAuthority(out) {
  const plainIdx = out.lastIndexOf("//");
  const escIdx = out.lastIndexOf("\\/\\/");
  let uniAfterIdx = -1, uniStartIdx = -1;
  if (out.includes("\\u") || out.includes("\\U")) {
    const uniRe = /\\u002f\\u002f/gi;
    let m;
    while ((m = uniRe.exec(out)) !== null) {
      uniStartIdx = m.index;
      uniAfterIdx = uniRe.lastIndex;
    }
  }
  const cands = [];
  if (plainIdx >= 0) cands.push([plainIdx + 2, plainIdx]);
  if (escIdx >= 0) cands.push([escIdx + 4, escIdx]);
  if (uniAfterIdx >= 0) cands.push([uniAfterIdx, uniStartIdx]);
  if (cands.length > 0) {
    cands.sort((a, b) => b[0] - a[0]);
    let [afterIdx, slashStart] = cands[0];
    while (afterIdx < out.length && out[afterIdx] === "/") afterIdx++;
    const after = out.slice(afterIdx);
    const hardTerminated = after.length === 0 || after.includes("\\/") || /\\u002f/i.test(after) || /[\r\n\f\v\/?#]/.test(after);
    let terminated = hardTerminated;
    if (!terminated) {
      const wsPos = after.search(/[ \t]/);
      if (wsPos >= 0) {
        const firstTok = after.slice(0, wsPos);
        if (!firstTok.includes(":") || sekansIsHostOrHostPort(firstTok)) terminated = true;
      }
    }
    if (!terminated) {
      let urlStart = slashStart;
      if (urlStart > 0 && out[urlStart - 1] === ":") {
        let s = urlStart - 1;
        while (s > 0 && /[A-Za-z0-9+.-]/.test(out[s - 1])) s--;
        if (s < urlStart - 1) urlStart = s;
      }
      const prevCh = urlStart > 0 ? out[urlStart - 1] : "";
      const closeCh = prevCh === '"' ? '"' : prevCh === "`" ? "`" : prevCh === "<" ? ">" : "";
      const closedWrapper = closeCh !== "" && after.includes(closeCh);
      const isClosedHostPort = (str) => {
        let end = str.length;
        while (end > 0 && "\"}>'`".includes(str[end - 1])) end--;
        if (end === str.length) return false;
        const trimmed = str.slice(0, end);
        const ci = trimmed.indexOf(":");
        if (ci <= 0 || trimmed.indexOf(":", ci + 1) >= 0) return false;
        const host = trimmed.slice(0, ci), port = trimmed.slice(ci + 1);
        return /^[A-Za-z0-9.-]+$/.test(host) && (host.includes(".") || host.toLowerCase() === "localhost") && /^[0-9]+$/.test(port);
      };
      const shouldRedact = closedWrapper
        ? false
        : after.includes(":")
          ? !isClosedHostPort(after)
          : !/["<>`{}]/.test(after);
      if (shouldRedact) {
        return out.slice(0, afterIdx) + "[REDACTED]";
      }
    }
  }
  return out;
}
function sekansRedactTruncated(raw, wasTruncated) {
  const out = sekansRedactText(raw);
  return wasTruncated ? sekansRedactTrailingTruncatedAuthority(out) : out;
}
"##;
