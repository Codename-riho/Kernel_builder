#![forbid(unsafe_code)]
// susfs_stat_fix.rs - adaptasi hunk fs/stat.c (vfs_statx) pada patch SUSFS.
//
// Kernel 5.10.275+ / 5.15.226+ menambahkan `if (error) goto <label>;` setelah vfs_getattr()
// di vfs_statx(). Hunk SUSFS yang digenerate dari kernel lama tidak punya baris itu sebagai
// konteks, jadi hunk ditolak: `fname` jadi unused (-Werror) dan ksu_handle_stat + SUS_KSTAT hilang.
// Patcher ini menyalin baris konteks apa adanya dari fs/stat.c sumber ke hunk, lalu menghitung
// ulang jumlah baris pada header hunk. Tidak bergantung pada nama label atau teks header hunk.
//
// Dikompilasi (rustc, tanpa cargo/crate eksternal) dan dijalankan dari root source kernel.
// Pemakaian: susfs_stat_fix <patch-susfs> [fs/stat.c]
// Exit: 0 = diadaptasi / tidak perlu / sudah sesuai / hunk tidak ada (dry-run yang menentukan),
//       1 = galat baca/tulis file.
//
// File dibaca per-byte (Latin-1 <-> char 1:1) supaya isi non-UTF-8 tetap utuh saat ditulis kembali.
use std::{env, fs, process};

const GETATTR: &str = "\terror = vfs_getattr(&path, stat, request_mask, flags);";
const MNT_ID: &str = "\tstat->mnt_id = real_mount(path.mnt)->mnt_id;";
const IF_ERR: &str = "\tif (error)";

enum Outcome {
    Adapted(usize),
    Already,
    NoHunk,
}

fn read_latin1(p: &str) -> std::io::Result<String> {
    Ok(fs::read(p)?.iter().map(|&b| b as char).collect())
}

fn write_latin1(p: &str, s: &str) -> std::io::Result<()> {
    let bytes: Vec<u8> = s.chars().map(|c| c as u32 as u8).collect();
    let tmp = format!("{p}.tmp");
    fs::write(&tmp, &bytes)?;
    fs::set_permissions(&tmp, fs::metadata(p)?.permissions())?;
    fs::rename(&tmp, p) // atomik
}

fn is_goto(l: &str) -> bool {
    l.strip_prefix("\t\tgoto ")
        .and_then(|r| r.strip_suffix(';'))
        .map_or(false, |lab| {
            !lab.is_empty() && lab.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// Baris di antara vfs_getattr() dan stat->mnt_id pada vfs_statx() sumber, sebagai konteks diff.
/// None jika sumber tidak punya `if (error) goto ...;` di situ (kernel lama, atau bentuk lain).
fn early_exit_context(src: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = src.lines().collect();
    let start = lines.iter().position(|l| l.starts_with("static int vfs_statx("))?;
    let end = start + lines[start..].iter().position(|l| *l == "}")?;
    let g = (start..end).find(|&i| lines[i] == GETATTR)?;
    let m = (g + 1..end).find(|&i| lines[i] == MNT_ID)?;
    let mid = &lines[g + 1..m];

    // hanya baris kosong atau pasangan `if (error)` + `goto label;`
    let mut i = 0;
    while i < mid.len() {
        if mid[i].trim().is_empty() {
            i += 1;
        } else if mid[i] == IF_ERR && i + 1 < mid.len() && is_goto(mid[i + 1]) {
            i += 2;
        } else {
            return None;
        }
    }
    if !mid.contains(&IF_ERR) {
        return None;
    }
    Some(mid.iter().map(|l| format!(" {l}")).collect())
}

/// "@@ -218,12 +282,38 @@ tail" -> ("218", "282", " tail")
fn parse_header(l: &str) -> Option<(String, String, String)> {
    let rest = l.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(" +")?;
    let (new, tail) = rest.split_once(" @@")?;
    let start = |r: &str| r.split(',').next().unwrap_or("").to_string();
    Some((start(old), start(new), tail.to_string()))
}

fn is_blank_context(l: &str) -> bool {
    l.is_empty() || (l.starts_with(' ') && l[1..].trim().is_empty())
}

fn adapt(patch: &str, ctx: &[String]) -> (String, Outcome) {
    let mut lines: Vec<String> = patch.lines().map(String::from).collect();
    let trailing_nl = patch.ends_with('\n');

    let Some(s) = lines.iter().position(|l| l.starts_with("diff --git a/fs/stat.c ")) else {
        return (patch.to_string(), Outcome::NoHunk);
    };
    let e = (s + 1..lines.len())
        .find(|&i| lines[i].starts_with("diff --git "))
        .unwrap_or(lines.len());

    let get_ctx = format!(" {GETATTR}");
    let mnt_ctx = format!(" {MNT_ID}");
    let (mut adapted, mut seen) = (0, false);
    let mut i = s + 1;
    let mut end = e;

    while i < end {
        if !lines[i].starts_with("@@ -") {
            i += 1;
            continue;
        }
        let j = (i + 1..end)
            .find(|&k| lines[k].starts_with("@@ ") || lines[k].starts_with("diff --git "))
            .unwrap_or(end);
        let body: Vec<String> = lines[i + 1..j].to_vec();
        let g = body.iter().position(|l| *l == get_ctx);
        let m = g.and_then(|g| (g + 1..body.len()).find(|&k| body[k] == mnt_ctx));
        let (Some(g), Some(m)) = (g, m) else {
            i = j;
            continue;
        };
        seen = true;
        if body[g + 1..m].iter().any(|l| l.starts_with(' ') && l.contains("if (error)")) {
            i = j;
            continue; // konteks sudah ada
        }
        let Some((a, b, tail)) = parse_header(&lines[i]) else {
            i = j;
            continue;
        };

        // buang baris kosong konteks tepat setelah vfs_getattr(); diganti konteks dari sumber
        let mut k = g + 1;
        while k < m && is_blank_context(&body[k]) {
            k += 1;
        }
        let mut nb: Vec<String> = body[..=g].to_vec();
        nb.extend(ctx.iter().cloned());
        nb.extend_from_slice(&body[k..]);

        let old_cnt = nb.iter().filter(|l| l.is_empty() || l.starts_with([' ', '-'])).count();
        let new_cnt = nb.iter().filter(|l| l.is_empty() || l.starts_with([' ', '+'])).count();
        lines[i] = format!("@@ -{a},{old_cnt} +{b},{new_cnt} @@{tail}");

        let diff = nb.len() as isize - body.len() as isize;
        lines.splice(i + 1..j, nb);
        end = (end as isize + diff) as usize;
        i = (j as isize + diff) as usize;
        adapted += 1;
    }

    if adapted == 0 {
        let out = if seen { Outcome::Already } else { Outcome::NoHunk };
        return (patch.to_string(), out);
    }
    let mut out = lines.join("\n");
    if trailing_nl {
        out.push('\n');
    }
    (out, Outcome::Adapted(adapted))
}

fn run() -> std::io::Result<i32> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("pemakaian: susfs_stat_fix <patch-susfs> [fs/stat.c]");
        return Ok(1);
    }
    let patch_path = &args[1];
    let stat_path = args.get(2).map(String::as_str).unwrap_or("fs/stat.c");

    let src = read_latin1(stat_path)?;
    let Some(ctx) = early_exit_context(&src) else {
        println!("ℹ️ fs/stat.c: tidak perlu adaptasi SUSFS");
        return Ok(0);
    };

    let patch = read_latin1(patch_path)?;
    let (out, outcome) = adapt(&patch, &ctx);
    match outcome {
        Outcome::Adapted(n) => {
            write_latin1(patch_path, &out)?;
            println!(
                "🩹 fs/stat.c: hunk vfs_statx diadaptasi untuk kernel ini ({n} hunk, +{} baris konteks)",
                ctx.len()
            );
        }
        Outcome::Already => println!("ℹ️ fs/stat.c: hunk vfs_statx sudah sesuai"),
        Outcome::NoHunk => println!(
            "ℹ️ fs/stat.c: hunk vfs_statx tidak ditemukan di patch, dry-run yang menentukan"
        ),
    }
    Ok(0)
}

fn main() {
    process::exit(run().unwrap_or_else(|e| {
        eprintln!("❌ {e}");
        1
    }));
}
