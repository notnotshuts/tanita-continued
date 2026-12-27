//! Minimal HLSL `.fx` pixel-shader translator targeting GLSL ES 1.00.

fn strip_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            let ch = src[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn replace_ident(src: &str, old: &str, new: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let bytes = src.as_bytes();
    let old_b = old.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(old_b) {
            let prev_ok = i == 0 || !is_ident_char(bytes[i - 1]);
            let next_i = i + old_b.len();
            let next_ok = next_i >= bytes.len() || !is_ident_char(bytes[next_i]);
            if prev_ok && next_ok {
                out.push_str(new);
                i = next_i;
                continue;
            }
        }
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn rewrite_saturate(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let bytes = src.as_bytes();
    let needle = b"saturate";
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(needle) {
            let prev_ok = i == 0 || !is_ident_char(bytes[i - 1]);
            let mut j = i + needle.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if prev_ok && j < bytes.len() && bytes[j] == b'(' {
                let start_inner = j + 1;
                let mut depth = 1usize;
                let mut k = start_inner;
                while k < bytes.len() && depth > 0 {
                    match bytes[k] {
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    k += 1;
                }
                if depth == 0 {
                    let inner = rewrite_saturate(&src[start_inner..k - 1]);
                    out.push_str("clamp(");
                    out.push_str(inner.trim());
                    out.push_str(", 0.0, 1.0)");
                    i = k;
                    continue;
                }
            }
        }
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn find_matching_brace(src: &str, open_idx: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut depth = 0usize;
    for (i, &b) in bytes.iter().enumerate().skip(open_idx) {
        match b {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn extract_pixel_fn_name(src: &str, technique: &str) -> Option<String> {
    let scan_block = |block: &str| -> Option<String> {
        let lower = block.to_ascii_lowercase();
        let mut off = 0;
        while let Some(pos) = lower[off..].find("pixelshader") {
            let p = off + pos;
            let rest = &block[p..];
            let end = rest.find(';').unwrap_or(rest.len());
            let stmt = &rest[..end];
            if let Some(ci) = stmt.to_ascii_lowercase().find("compile") {
                let after = stmt[ci + "compile".len()..].trim();
                let mut parts = after.split_whitespace();
                let _profile = parts.next()?;
                let fn_part = parts.next()?;
                let name = fn_part.split('(').next()?.trim();
                if !name.is_empty() && name.bytes().all(is_ident_char) {
                    return Some(name.to_owned());
                }
            }
            off = p + end;
        }
        None
    };

    let lower = src.to_ascii_lowercase();
    let tech_needle = format!("technique {}", technique.to_ascii_lowercase());
    if !technique.is_empty() {
        let mut search = 0;
        while let Some(pos) = lower[search..].find(&tech_needle) {
            let start = search + pos;
            if let Some(brace) = src[start..].find('{').map(|i| start + i)
                && let Some(close) = find_matching_brace(src, brace)
                && let Some(name) = scan_block(&src[brace + 1..close])
            {
                return Some(name);
            }
            search = start + tech_needle.len();
        }
    }
    let mut search = 0;
    while let Some(pos) = lower[search..].find("technique") {
        let start = search + pos;
        let next_ok = src
            .as_bytes()
            .get(start + "technique".len())
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'{');
        if next_ok
            && let Some(brace) = src[start..].find('{').map(|i| start + i)
            && let Some(close) = find_matching_brace(src, brace)
            && let Some(name) = scan_block(&src[brace + 1..close])
        {
            return Some(name);
        }
        search = start + "technique".len();
    }
    None
}

fn find_fn_body(src: &str, preferred: Option<&str>) -> Option<(String, String)> {
    let find_named = |name: &str| -> Option<(String, String)> {
        let mut off = 0;
        while let Some(pos) = src[off..].find(name) {
            let p = off + pos;
            let prev_ok = p == 0 || !is_ident_char(src.as_bytes()[p - 1]);
            let after_name = p + name.len();
            if !prev_ok {
                off = after_name;
                continue;
            }
            let prefix = src[..p].trim_end();
            let is_float4 = prefix.ends_with("float4")
                && prefix
                    .len()
                    .checked_sub(6)
                    .is_some_and(|k| k == 0 || !is_ident_char(prefix.as_bytes()[k - 1]));
            let mut j = after_name;
            while j < src.len() && src.as_bytes()[j].is_ascii_whitespace() {
                j += 1;
            }
            if is_float4 && src.as_bytes().get(j) == Some(&b'(') {
                let mut depth = 1usize;
                let mut k = j + 1;
                while k < src.len() && depth > 0 {
                    match src.as_bytes()[k] {
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    k += 1;
                }
                if depth == 0 {
                    let params = src[j + 1..k - 1].to_owned();
                    let brace = src[k..].find('{').map(|b| k + b)?;
                    let close = find_matching_brace(src, brace)?;
                    return Some((params, src[brace + 1..close].to_owned()));
                }
            }
            off = after_name;
        }
        None
    };

    if let Some(name) = preferred
        && let Some(found) = find_named(name)
    {
        return Some(found);
    }
    if let Some(found) = find_named("ps_main") {
        return Some(found);
    }
    let mut off = 0;
    while let Some(pos) = src[off..].find("float4") {
        let p = off + pos;
        let prev_ok = p == 0 || !is_ident_char(src.as_bytes()[p - 1]);
        let mut j = p + "float4".len();
        while j < src.len() && src.as_bytes()[j].is_ascii_whitespace() {
            j += 1;
        }
        let name_start = j;
        while j < src.len() && is_ident_char(src.as_bytes()[j]) {
            j += 1;
        }
        if prev_ok && j > name_start {
            let name = &src[name_start..j];
            if let Some(found) = find_named(name) {
                return Some(found);
            }
        }
        off = p + "float4".len();
    }
    None
}

fn parse_uniforms(src: &str) -> (Vec<(String, String)>, Option<String>) {
    let mut uniforms = Vec::new();
    let mut default_sampler = None;
    let mut seen = std::collections::HashSet::new();
    let mut brace_depth = 0usize;
    let mut buf = String::new();
    for ch in src.chars() {
        match ch {
            '{' => {
                if brace_depth == 0 && default_sampler.is_none() {
                    let stmt = buf.trim().to_owned();
                    let mut tokens = stmt.split_whitespace();
                    if let Some(mut ty) = tokens.next() {
                        if matches!(ty, "uniform" | "extern" | "shared") {
                            ty = tokens.next().unwrap_or("");
                        }
                        if matches!(ty, "sampler" | "sampler2D")
                            && let Some(raw_name) = tokens.next()
                        {
                            let name = raw_name
                                .split([':', '=', ';', '[', '('])
                                .next()
                                .unwrap_or("")
                                .trim();
                            if !name.is_empty() && name.bytes().all(is_ident_char) {
                                default_sampler = Some(name.to_owned());
                            }
                        }
                    }
                }
                brace_depth += 1;
                buf.clear();
            }
            '}' => {
                brace_depth = brace_depth.saturating_sub(1);
                buf.clear();
            }
            ';' if brace_depth == 0 => {
                let stmt = buf.trim().to_owned();
                buf.clear();
                let mut tokens = stmt.split_whitespace();
                let Some(mut ty) = tokens.next() else {
                    continue;
                };
                if matches!(ty, "uniform" | "extern" | "shared" | "const") {
                    let Some(next_ty) = tokens.next() else {
                        continue;
                    };
                    if ty == "const" {
                        continue;
                    }
                    ty = next_ty;
                }
                let Some(raw_name) = tokens.next() else {
                    continue;
                };
                let name = raw_name
                    .split([':', '=', ';', '[', '('])
                    .next()
                    .unwrap_or("")
                    .trim();
                if name.is_empty() || !name.bytes().all(is_ident_char) {
                    continue;
                }
                let glsl_ty = match ty {
                    "float" => "float",
                    "int" => "int",
                    "bool" => "int",
                    "float2" => "vec2",
                    "float3" => "vec3",
                    "float4" => "vec4",
                    "float4x4" => "mat4",
                    "sampler" | "sampler2D" => {
                        if default_sampler.is_none() {
                            default_sampler = Some(name.to_owned());
                        }
                        continue;
                    }
                    "texture" => continue,
                    _ => continue,
                };
                if !matches!(name, "TIME" | "TIME_DELTA" | "TEXTURE_SIZE" | "Texture")
                    && seen.insert(name.to_owned())
                {
                    uniforms.push((glsl_ty.to_owned(), name.to_owned()));
                }
            }
            _ if brace_depth == 0 => buf.push(ch),
            _ => {}
        }
    }
    (uniforms, default_sampler)
}

pub fn translate_fx_to_glsl(source: &str, technique: &str) -> Option<String> {
    let cleaned = strip_comments(source);
    let lower = cleaned.to_ascii_lowercase();
    if lower.contains("asm {")
        || lower.contains("asm{")
        || lower.contains("asm\n")
        || lower.contains("ps_1_")
        || lower.contains("vs_1_")
    {
        return None;
    }
    let preferred = extract_pixel_fn_name(&cleaned, technique);
    let (params, raw_body) = find_fn_body(&cleaned, preferred.as_deref())?;
    let (uniforms, default_sampler) = parse_uniforms(&cleaned);

    let mut body = raw_body;
    // Map input UV parameter (e.g. `float2 tc : TEXCOORD0`) to built-in varying `uv`.
    for param in params.split(',') {
        let p_low = param.to_ascii_lowercase();
        if p_low.contains("texcoord") {
            let lhs = param.split(':').next().unwrap_or("").trim();
            if let Some(pname) = lhs.split_whitespace().last()
                && !pname.is_empty()
                && pname != "uv"
                && pname.bytes().all(is_ident_char)
            {
                body = replace_ident(&body, pname, "uv");
            }
        }
        if p_low.contains("sampler")
            && let Some(sname) = param.split_whitespace().last()
            && !sname.is_empty()
            && sname != "Texture"
            && sname.bytes().all(is_ident_char)
        {
            body = replace_ident(&body, sname, "Texture");
        }
    }
    if let Some(sampler_name) = default_sampler
        && sampler_name != "Texture"
    {
        body = replace_ident(&body, &sampler_name, "Texture");
    }
    for (hlsl, glsl) in [
        ("float4x4", "mat4"),
        ("float4", "vec4"),
        ("float3", "vec3"),
        ("float2", "vec2"),
        ("tex2D", "texture2D"),
        ("lerp", "mix"),
        ("frac", "fract"),
        ("rsqrt", "inversesqrt"),
    ] {
        body = replace_ident(&body, hlsl, glsl);
    }
    body = rewrite_saturate(&body);
    let mut translated_lines = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("return")
            && rest
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_whitespace() || c == '(')
        {
            translated_lines.push(format!("    gl_FragColor ={rest}"));
        } else {
            translated_lines.push(line.to_owned());
        }
    }

    let mut out = String::from(
        "#version 100\n\
         precision mediump float;\n\
         varying lowp vec2 uv;\n\
         uniform sampler2D Texture;\n\
         uniform float TIME;\n\
         uniform float TIME_DELTA;\n\
         uniform vec2 TEXTURE_SIZE;\n",
    );
    for (ty, name) in uniforms {
        out.push_str(&format!("uniform {ty} {name};\n"));
    }
    out.push_str("void main() {\n");
    for line in translated_lines {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("}\n");
    Some(out)
}
