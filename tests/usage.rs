//! USAGE words that are other names for ones the AST already has.

use cobfront::ast::*;
use cobfront::{parse_source, MemLoader, Options};

fn usage_of(data: &str) -> Option<Usage> {
    let src = format!(
        "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       DATA DIVISION.\n       WORKING-STORAGE SECTION.\n       {}\n       PROCEDURE DIVISION.\n           STOP RUN.\n",
        data
    );
    let p = parse_source(&src, "t.cbl", &mut MemLoader::default(), &Options::default());
    assert!(!p.has_errors(), "{:?}", p.render_diagnostics());
    p.unit.programs[0].data.working_storage[0].usage.clone()
}

#[test]
fn binary_long_long_is_binary_double() {
    for (data, signed) in [
        ("01 X BINARY-LONG-LONG.", true),
        ("01 X BINARY-LONG-LONG SIGNED.", true),
        ("01 X USAGE BINARY-LONG-LONG UNSIGNED.", false),
    ] {
        assert_eq!(
            usage_of(data),
            Some(Usage::FixedBinary {
                word: "BINARY-DOUBLE".into(),
                signed
            }),
            "{}",
            data
        );
    }
}

fn body(stmt: &str) -> Vec<Stmt> {
    let src = format!(
        "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       DATA DIVISION.\n       WORKING-STORAGE SECTION.\n       01 A PIC 99.\n       01 R PIC 99.\n       PROCEDURE DIVISION.\n           {}\n           STOP RUN.\n",
        stmt
    );
    let p = parse_source(&src, "t.cbl", &mut MemLoader::default(), &Options::default());
    assert!(!p.has_errors(), "{}: {:?}", stmt, p.render_diagnostics());
    p.unit.programs[0].statements().iter().map(|s| s.stmt.clone()).collect()
}

#[test]
fn add_to_a_literal_giving() {
    // CardDemo: ADD 8 TO ZERO GIVING APPL-RESULT. The TO operand is one more
    // addend, as in ADD 8 ZERO GIVING R.
    for (stmt, n) in [
        ("ADD 8 TO ZERO GIVING R.", 2),
        ("ADD A TO 5 GIVING R.", 2),
        ("ADD A 1 TO 5 GIVING R ROUNDED.", 3),
    ] {
        let Stmt::Add {
            operands, to, giving, ..
        } = &body(stmt)[0]
        else {
            panic!("{}", stmt)
        };
        assert_eq!((operands.len(), to.len(), giving.len()), (n, 0, 1), "{}", stmt);
    }
    let Stmt::Add { operands, to, .. } = &body("ADD 1 TO A GIVING R.")[0] else {
        panic!()
    };
    assert_eq!((operands.len(), to.len()), (1, 1));
    // without GIVING a literal can't receive the sum
    let src =
        "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       PROCEDURE DIVISION.\n           ADD 1 TO 5.\n";
    let p = parse_source(src, "t.cbl", &mut MemLoader::default(), &Options::default());
    assert!(p.has_errors());
}
