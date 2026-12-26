use resources::{Archive, Entry, parse};
use std::{collections::BTreeMap, env, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let mut dir = None;
    let mut sample = None;
    while let Some(arg) = args.next() {
        if arg == "--sample" {
            let Some(v) = args.next().and_then(|s| s.parse::<usize>().ok()) else {
                eprintln!("usage: tanita-inspect <Data_dir> [--sample N]");
                return ExitCode::FAILURE;
            };
            sample = Some(v.max(1));
        } else if dir.is_none() {
            dir = Some(arg);
        } else {
            eprintln!("usage: tanita-inspect <Data_dir> [--sample N]");
            return ExitCode::FAILURE;
        }
    }
    let Some(dir) = dir else {
        eprintln!("usage: tanita-inspect <Data_dir> [--sample N]");
        return ExitCode::FAILURE;
    };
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
