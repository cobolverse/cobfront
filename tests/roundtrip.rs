//! Every program under tests/programs and tests/pp must parse without
//! diagnostics, and printing is a fixpoint: print(parse(print(parse(src))))
//! == print(parse(src)). With cobc on PATH, the printed program must also
//! compile and print exactly the recorded `NAME.out`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn programs() -> Vec<PathBuf> {
    let mut v = vec![];
    for dir in ["tests/programs", "tests/pp"] {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "cbl").unwrap_or(false) {
                v.push(p);
            }
        }
    }
    v.sort();
    v
}

fn print(path: &Path) -> String {
    let parsed = cobfront::parse_file(path, &[], &cobfront::Options::default()).unwrap();
    assert!(
        parsed.diagnostics.is_empty(),
        "{}: {:?}",
        path.display(),
        parsed.render_diagnostics()
    );
    cobfront::printer::print_unit(&parsed.unit)
}

#[test]
fn printing_is_a_fixpoint() {
    let tmp = std::env::temp_dir().join(format!("cobfront-fix-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    for p in programs() {
        let once = print(&p);
        let f = tmp.join(p.file_name().unwrap());
        std::fs::write(&f, &once).unwrap();
        let twice = print(&f);
        assert_eq!(once, twice, "{} is not a fixpoint", p.display());
    }
    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn printed_programs_behave_like_the_originals() {
    if Command::new("cobc").arg("--version").output().is_err() {
        eprintln!("cobc not found; skipping (apt install gnucobol3)");
        return;
    }
    for p in programs() {
        let out = p.with_extension("out");
        if !out.exists() {
            continue;
        }
        let tmp = std::env::temp_dir().join(format!(
            "cobfront-rt-{}-{}",
            std::process::id(),
            p.file_stem().unwrap().to_string_lossy()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let src = tmp.join("printed.cob");
        std::fs::write(&src, print(&p)).unwrap();
        let st = Command::new("cobc")
            .arg("-x")
            .arg("-o")
            .arg(tmp.join("prog"))
            .arg(&src)
            .output()
            .unwrap();
        assert!(
            st.status.success(),
            "{}: cobc failed on the printed program:\n{}",
            p.display(),
            String::from_utf8_lossy(&st.stderr)
        );
        let run = Command::new(tmp.join("prog")).current_dir(&tmp).output().unwrap();
        let expected = std::fs::read(&out).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&expected),
            "{}",
            p.display()
        );
        std::fs::remove_dir_all(&tmp).ok();
    }
}
