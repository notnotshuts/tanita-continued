use resources::{Archive, Entry, parse, texture};
use std::{collections::BTreeMap, env, fs, path::Path, process::ExitCode};

fn export_textures(data_dir: &str, out_dir: &str, limit: Option<usize>) -> ExitCode {
    let archive = match Archive::open(data_dir) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("failed to open archive {data_dir}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut entries: Vec<&Entry> = archive
        .index()
        .entries()
        .filter(|e| e.id.kind == 1)
        .collect();
    entries.sort_by_key(|e| (e.id.directory, e.id.frame));
    let out_root = Path::new(out_dir);
    let mut exported = 0usize;
    let mut failed = 0usize;
    for entry in entries {
        if limit.is_some_and(|n| exported >= n) {
            break;
        }
        let dir = out_root.join(format!("{:08x}", entry.id.directory));
        if let Err(e) = fs::create_dir_all(&dir) {
            eprintln!("mkdir {}: {e}", dir.display());
            return ExitCode::FAILURE;
        }
        let fname = match entry.id.frame {
            Some(f) => format!("{f}.png"),
            None => "single.png".into(),
        };
        let res = archive
            .load(entry.id)
            .and_then(|bytes| texture(&bytes))
            .and_then(|tex| {
                let [bw, bh] = tex.bounds;
                let (w, h) = tex.pixels.dimensions();
                if bw > 0 && bh > 0 && bw <= w && bh <= h && (bw != w || bh != h) {
                    image::imageops::crop_imm(&tex.pixels, 0, 0, bw, bh)
                        .to_image()
                        .save(dir.join(&fname))
                        .map_err(std::io::Error::other)
                } else {
                    tex.pixels
                        .save(dir.join(&fname))
                        .map_err(std::io::Error::other)
                }
            });
        match res {
            Ok(()) => exported += 1,
            Err(e) => {
                failed += 1;
                if failed <= 5 {
                    eprintln!("export {:?}: {e}", entry.id);
                }
            }
        }
    }
    println!("exported={exported} failed={failed} out={out_dir}");
    if failed > 0 && exported == 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(first) = args.next() else {
        eprintln!(
            "usage: tanita-inspect <Data_dir> [--sample N]\n       tanita-inspect export-textures <Data_dir> <out_dir> [--limit N]"
        );
        return ExitCode::FAILURE;
    };
    if first == "export-textures" {
        let (Some(data_dir), Some(out_dir)) = (args.next(), args.next()) else {
            eprintln!("usage: tanita-inspect export-textures <Data_dir> <out_dir> [--limit N]");
            return ExitCode::FAILURE;
        };
        let mut limit = None;
        while let Some(a) = args.next() {
            if a == "--limit" {
                let Some(n) = args.next().and_then(|s| s.parse::<usize>().ok()) else {
                    eprintln!("--limit requires a positive integer");
                    return ExitCode::FAILURE;
                };
                limit = Some(n);
            } else {
                eprintln!("unexpected argument: {a}");
                return ExitCode::FAILURE;
            }
        }
        return export_textures(&data_dir, &out_dir, limit);
    }
    let dir = first;
    let mut sample = None;
    while let Some(arg) = args.next() {
        if arg == "--sample" {
            let Some(v) = args.next().and_then(|s| s.parse::<usize>().ok()) else {
                eprintln!("usage: tanita-inspect <Data_dir> [--sample N]");
                return ExitCode::FAILURE;
            };
            sample = Some(v.max(1));
        } else {
            eprintln!("usage: tanita-inspect <Data_dir> [--sample N]");
            return ExitCode::FAILURE;
        }
    }
    let archive = match Archive::open(&dir) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("failed to open archive {dir}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut entries: Vec<&Entry> = archive.index().entries().collect();
    entries.sort_by_key(|e| (e.pack, e.offset));
    let total = entries.len();
    let step = sample.unwrap_or(1);
    let mut counts: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
    let mut errors = Vec::new();
    for (idx, entry) in entries.into_iter().enumerate() {
        if idx % step != 0 {
            continue;
        }
        let res = archive
            .load(entry.id)
            .and_then(|bytes| parse(entry.id.kind, bytes));
        let slot = counts.entry(entry.id.kind).or_default();
        match res {
            Ok(_) => slot.0 += 1,
            Err(err) => {
                slot.1 += 1;
                if errors.len() < 5 {
                    errors.push(format!("{:?}: {err}", entry.id));
                }
            }
        }
    }
    println!(
        "packs={} total_entries={total} step={step}",
        archive.index().packs
    );
    let mut failed = 0usize;
    for (kind, (ok, err)) in counts {
        println!("kind={kind} ok={ok} err={err}");
        failed += err;
    }
    for e in errors {
        eprintln!("error: {e}");
    }
    if failed > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
