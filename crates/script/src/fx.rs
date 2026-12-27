//! Single-pass HLSL `.fx` pixel-shader translator targeting GLSL ES 1.00.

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
            out.push(' ');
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

fn rewrite_saturate(src: &str, budget: usize) -> Option<String> {
    if budget == 0 {
        return None;
    }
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
                    let inner = rewrite_saturate(&src[start_inner..k - 1], budget - 1)?;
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
    Some(out)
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
    let mut search = 0;
    while let Some(pos) = lower[search..].find("technique") {
        let start = search + pos;
        let next_ok = src
            .as_bytes()
            .get(start + "technique".len())
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'{');
        if next_ok
            && let Some(brace) = src[start..].find('{').map(|i| start + i)
            && (technique.is_empty()
                || src[start + "technique".len()..brace]
                    .trim()
                    .eq_ignore_ascii_case(technique))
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
                    if src[k..brace].contains(';') {
                        off = after_name;
                        continue;
                    }
                    let close = find_matching_brace(src, brace)?;
                    return Some((params, src[brace + 1..close].to_owned()));
                }
            }
            off = after_name;
        }
        None
    };

    if let Some(name) = preferred {
        return find_named(name);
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

// Keep sampler state blocks with their declarations. Skip functions and techniques.
fn globals(src: &str) -> Option<Vec<&str>> {
    let mut rest = src;
    let mut result = Vec::new();
    while let Some(i) = rest.find([';', '{']) {
        if rest.as_bytes()[i] == b';' {
            result.push(rest[..i].trim());
            rest = &rest[i + 1..];
        } else {
            let end = find_matching_brace(rest, i)?;
            if rest[..i].contains("sampler_state") {
                result.push(rest[..=end].trim());
            }
            rest = &rest[end + 1..];
        }
    }
    Some(result)
}

fn types(src: &str) -> String {
    let mut out = src.to_owned();
    for (from, to) in [
        ("half4", "vec4"),
        ("half3", "vec3"),
        ("half2", "vec2"),
        ("half", "float"),
        ("float4x4", "mat4"),
        ("float4", "vec4"),
        ("float3", "vec3"),
        ("float2", "vec2"),
        ("tex2D", "texture2D"),
        ("lerp", "mix"),
        ("frac", "fract"),
        ("rsqrt", "inversesqrt"),
        ("ddx", "dFdx"),
        ("ddy", "dFdy"),
    ] {
        out = replace_ident(&out, from, to);
    }
    out
}

pub fn translate_fx_to_glsl(source: &str, technique: &str, bound: &[&str]) -> Option<String> {
    let cleaned = strip_comments(source.trim_start_matches('\u{feff}'));
    let lower = cleaned.to_ascii_lowercase();
    let preferred = extract_pixel_fn_name(&cleaned, technique);
    if lower.contains("technique") && preferred.is_none() {
        return None;
    }
    let normalized = replace_ident(&cleaned, "half4", "float4");
    let (params, mut body) = find_fn_body(&normalized, preferred.as_deref())?;
    if !body.contains("return") {
        return None;
    }
    let mut declarations = String::new();
    let mut seen = std::collections::HashSet::new();
    let mut primary = None;
    let mut samplers = Vec::new();
    for stmt in globals(&cleaned)? {
        let mut words = stmt
            .split_whitespace()
            .skip_while(|x| matches!(*x, "uniform" | "extern" | "shared" | "static"));
        let Some(ty) = words.next() else { continue };
        if ty == "const" {
            declarations.push_str(&format!(
                "{};\n",
                types(stmt.trim_start_matches("static ").trim())
            ));
            continue;
        }
        let Some(raw) = words.next() else { continue };
        let name = raw.split([':', '=', '[', '(']).next()?;
        if name.is_empty() || !name.bytes().all(is_ident_char) {
            continue;
        }
        let semantic = stmt
            .split_once(':')
            .and_then(|(_, v)| v.split_whitespace().next())
            .unwrap_or("")
            .to_ascii_uppercase();
        match ty {
            "texture" | "texture2D" => {
                if semantic == "TEXTURE" {
                    primary = Some(name);
                }
                continue;
            }
            "sampler" | "sampler2D" => {
                let tex = stmt
                    .split_once('<')
                    .and_then(|(_, v)| v.split_once('>'))
                    .map(|(v, _)| v.trim());
                samplers.push((name, tex));
                continue;
            }
            _ => {}
        }
        let glsl = types(ty);
        if !matches!(
            glsl.as_str(),
            "int" | "bool" | "float" | "vec2" | "vec3" | "vec4" | "mat4"
        ) {
            continue;
        }
        let common = match semantic.as_str() {
            "TIME" | "TIME_DELTA" => Some(semantic.as_str()),
            "TEXTURE_SIZE" | "TEXTURESIZE" if glsl == "vec4" => {
                Some("vec4(TEXTURE_SIZE, 0.0, 0.0)")
            }
            "TEXTURE_SIZE" | "TEXTURESIZE" => Some("TEXTURE_SIZE"),
            _ => None,
        };
        if let Some(builtin) = common {
            body = replace_ident(&body, name, builtin);
        } else if !matches!(name, "TIME" | "TIME_DELTA" | "TEXTURE_SIZE" | "Texture")
            && seen.insert(name)
        {
            declarations.push_str(&format!("uniform {glsl} {name};\n"));
        }
    }
    let mut default_used = false;
    for (name, tex) in samplers {
        let target = if bound.contains(&name) {
            name
        } else if let Some(t) = tex.filter(|t| bound.contains(t)) {
            t
        } else if tex == primary && primary.is_some() || !default_used && primary.is_none() {
            default_used = true;
            "Texture"
        } else {
            tex.unwrap_or(name)
        };
        if target != "Texture" && seen.insert(target) {
            declarations.push_str(&format!("uniform sampler2D {target};\n"));
        }
        body = replace_ident(&body, name, target);
    }
    for param in params.split(',') {
        let lhs = param.split(':').next()?.trim();
        let Some(name) = lhs.split_whitespace().last() else {
            continue;
        };
        if !name.bytes().all(is_ident_char) {
            return None;
        }
        if param.to_ascii_lowercase().contains("texcoord") {
            body = replace_ident(&body, name, "uv");
        } else if lhs.contains("sampler") {
            body = replace_ident(&body, name, "Texture");
        }
    }
    let body = rewrite_saturate(&types(&body), 64)?;
    // D3DX matrices arrive in row-major order, uploaded as GLSL columns.
    // Reversing the product accounts for this transpose.
    if body.contains("mul(") || body.contains("mul ") {
        declarations.push_str("vec4 mul(mat4 a, vec4 b) { return b * a; }\nvec4 mul(vec4 a, mat4 b) { return b * a; }\nmat4 mul(mat4 a, mat4 b) { return b * a; }\n");
    }
    let derivatives = if body.contains("dFdx") || body.contains("dFdy") {
        "#extension GL_OES_standard_derivatives : enable\n"
    } else {
        ""
    };
    Some(format!(
        "#version 100\n{derivatives}precision mediump float;
varying lowp vec2 uv;
uniform sampler2D Texture;
uniform float TIME;
uniform float TIME_DELTA;
uniform vec2 TEXTURE_SIZE;
{declarations}vec4 tanitaPixel() {{
{body}
}}
void main() {{ gl_FragColor = tanitaPixel(); }}
"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    const MULTI: &str = r#"
        texture frame : TEXTURE;
        texture mask;
        sampler image = sampler_state { Texture = <frame>; };
        sampler coverage = sampler_state { Texture = <mask>; };
        float clockTime : TIME;
        float delta : TIME_DELTA;
        float2 size : TEXTURE_SIZE;
        float3 tint;
        float4x4 transform;
        float4 other() : COLOR { return float4(0.0); }
        half4 shade(float2 tc : TEXCOORD0) : COLOR {
            half4 c = tex2D(image,tc); if (c.a < delta) return c;
            c.rgb *= tint * tex2D(coverage,tc + 1.0/size).r;
            return mul(saturate(c * frac(clockTime)), transform);
        }
        technique RenderLarge {pass P {PixelShader = compile ps_2_0 other();}}
        technique   Render {pass P {PixelShader = compile ps_2_0 shade();}}
    "#;
    #[test]
    fn exact_technique_semantics_and_bindings() {
        let glsl = translate_fx_to_glsl(MULTI, "Render", &["mask"]).unwrap();
        for part in [
            "uniform sampler2D mask;",
            "texture2D(Texture,uv)",
            "texture2D(mask,uv + 1.0/TEXTURE_SIZE)",
            "if (c.a < TIME_DELTA) return c;",
            "fract(TIME)",
            "vec4 mul(vec4 a, mat4 b)",
            "uniform vec3 tint;",
        ] {
            assert!(glsl.contains(part), "{glsl}");
        }
        assert!(!glsl.contains("return vec4(0.0)"));
        assert!(translate_fx_to_glsl(MULTI, "Missing", &[]).is_none());
        assert!(
            translate_fx_to_glsl(&MULTI.replace("shade();", "missing();"), "Render", &[]).is_none()
        );
    }
    #[test]
    fn nested_expressions_and_named_sampler() {
        let src = "sampler2D s; float4 ps_main(float2 uv:TEXCOORD0):COLOR{return saturate(saturate(tex2D(s,uv)));}";
        let glsl = translate_fx_to_glsl(src, "Render", &["s"]).unwrap();
        assert!(glsl.contains("clamp(clamp(texture2D(s,uv)"));
        assert!(glsl.contains("uniform sampler2D s;"));
        assert!(
            translate_fx_to_glsl(
                &src.replace(
                    "tex2D(s,uv)",
                    &format!("{}1.0{}", "saturate(".repeat(80), ")".repeat(80))
                ),
                "Render",
                &[]
            )
            .is_none()
        );
    }
}
