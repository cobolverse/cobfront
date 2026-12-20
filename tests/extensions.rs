//! Each extension: off, the program is refused; on, it reads as documented.

use cobfront::ast::*;
use cobfront::{parse_source, Extensions, MemLoader, Options, Parsed};

fn parse(src: &str, ext: Extensions) -> Parsed {
    let opts = Options {
        ext,
        ..Default::default()
    };
    parse_source(src, "t.cbl", &mut MemLoader::default(), &opts)
}

/// A fixed-format program with `data` in WORKING-STORAGE and `body` as its
/// procedure division (each line indented to area B).
fn program(data: &str, body: &str) -> String {
    let mut s = String::from(
        "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       DATA DIVISION.\n       WORKING-STORAGE SECTION.\n",
    );
    for l in data.lines() {
        s.push_str(&format!("       {}\n", l));
    }
    s.push_str("       PROCEDURE DIVISION.\n       MAIN.\n");
    for l in body.lines() {
        s.push_str(&format!("           {}\n", l));
    }
    s.push_str("           STOP RUN.\n");
    s
}

fn ok(src: &str, ext: Extensions) -> Program {
    let p = parse(src, ext);
    assert!(!p.has_errors(), "{:?}\n{}", p.render_diagnostics(), src);
    p.unit.programs[0].clone()
}

fn refused(src: &str) {
    let p = parse(src, Extensions::none());
    assert!(p.has_errors(), "accepted without extensions:\n{}", src);
}

fn stmts(p: &Program) -> Vec<Stmt> {
    p.statements().iter().map(|s| s.stmt.clone()).collect()
}

fn both(data: &str, body: &str, ext: Extensions) -> Program {
    let src = program(data, body);
    refused(&src);
    ok(&src, ext)
}

const AB: &str = "01 A PIC 99 VALUE 1.\n01 B PIC 99 VALUE 2.\n01 C PIC 99.";

#[test]
fn star_comment_in_area_b() {
    let p = both(
        AB,
        "DISPLAY A\n* a comment, not a multiplication\nDISPLAY B",
        Extensions::ferrobol(),
    );
    assert_eq!(stmts(&p).len(), 3);
}

#[test]
fn past_column_72() {
    // cobc stops reading at column 72, so B is not there
    let src = program(AB, &format!("DISPLAY A{}B", " ".repeat(60)));
    let count = |p: &Program| match &stmts(p)[0] {
        Stmt::Display { items, .. } => items.len(),
        _ => panic!(),
    };
    assert_eq!(count(&ok(&src, Extensions::none())), 1);
    assert_eq!(count(&ok(&src, Extensions::ferrobol())), 2);
}

/// `program(...)` as 80-column cards: every line padded to 80, with `tag`
/// in columns 73-80 where `tagged(line number)` says so.
fn cards(src: &str, tag: &str, tagged: impl Fn(usize) -> bool) -> String {
    src.lines()
        .enumerate()
        .map(|(i, l)| {
            let area = if tagged(i) { tag } else { "" };
            format!("{:<72}{:<8}\n", l, area)
        })
        .collect()
}

fn display_count(p: &Program) -> usize {
    match &stmts(p)[0] {
        Stmt::Display { items, .. } => items.len(),
        _ => panic!(),
    }
}

#[test]
fn card_identification_area_is_not_code() {
    // CardDemo: lines padded to 80, change tags in columns 73-80
    let src = cards(&program(AB, "DISPLAY A B"), "  E", |i| i % 3 == 0);
    for ext in [Extensions::none(), Extensions::ferrobol(), Extensions::cobol2rust()] {
        assert_eq!(display_count(&ok(&src, ext)), 2);
    }
    // sequence numbers right after column 72, abutting the code
    let body = format!("DISPLAY A{}B", " ".repeat(51));
    let src = cards(&program(AB, &body), "00010000", |_| true);
    assert!(src.lines().any(|l| l.as_bytes()[71] == b'B'));
    assert_eq!(display_count(&ok(&src, Extensions::ferrobol())), 2);
    // not padded, but blanks between the code and columns 73-80
    let src: String = program(AB, "DISPLAY A B")
        .lines()
        .map(|l| format!("{:<73}X\n", l))
        .collect();
    assert_eq!(display_count(&ok(&src, Extensions::ferrobol())), 2);
}

#[test]
fn code_running_past_column_72_within_80() {
    // a word across columns 72-73 on a line under 80 columns: read whole
    let body = format!("DISPLAY A{}BB", " ".repeat(51));
    let src = program(AB.replace("01 B ", "01 BB ").as_str(), &body);
    assert!(src.lines().any(|l| l.len() == 73 && l.ends_with("BB")));
    refused(&src);
    assert_eq!(display_count(&ok(&src, Extensions::ferrobol())), 2);
    // a literal still open at column 72
    let body = format!("DISPLAY A \"{}XY\"", " ".repeat(50));
    let src = program(AB, &body);
    let p = ok(&src, Extensions::cobol2rust());
    let Stmt::Display { items, .. } = &stmts(&p)[0] else {
        panic!()
    };
    assert!(matches!(&items[1], Operand::Literal { lit } if lit.value.ends_with("XY")));
}

#[test]
fn copybooks_decide_column_72_for_themselves() {
    let opts = Options {
        ext: Extensions::ferrobol(),
        ..Default::default()
    };
    // a card-image copybook under a program whose lines run past 72
    let main = program("COPY CARDS.", &format!("DISPLAY A{}B", " ".repeat(70)));
    let book = cards(
        "       01 A PIC 99 VALUE 1.\n       01 B PIC 99 VALUE 2.\n",
        "  E",
        |_| true,
    );
    let mut l = MemLoader::default();
    l.add("CARDS", &book);
    let p = parse_source(&main, "t.cbl", &mut l, &opts);
    assert!(!p.has_errors(), "{:?}", p.render_diagnostics());
    assert_eq!(display_count(&p.unit.programs[0]), 2);
    // a copybook whose lines run past 72 under a card-image program
    let main = cards(&program("COPY LONG.", "DISPLAY A B"), "  E", |_| true);
    let book = format!(
        "       01 A PIC 99 VALUE 1.\n       01 B PIC 99{}VALUE 2.\n",
        " ".repeat(60)
    );
    let mut l = MemLoader::default();
    l.add("LONG", &book);
    let p = parse_source(&main, "t.cbl", &mut l, &opts);
    assert!(!p.has_errors(), "{:?}", p.render_diagnostics());
    let b = &p.unit.programs[0].data.working_storage[1];
    assert!(b.value.is_some());
}

#[test]
fn dash_comments() {
    let p = both(
        AB,
        "DISPLAY A -- the rest is a comment B\nDISPLAY B",
        Extensions::cobol2rust(),
    );
    let Stmt::Display { items, .. } = &stmts(&p)[0] else {
        panic!()
    };
    assert_eq!(items.len(), 1);
}

#[test]
fn free_star_comment() {
    let src = "      >>SOURCE FORMAT FREE\n\
      * a comment in column 7\n\
* and one in column 1\n\
IDENTIFICATION DIVISION.\nPROGRAM-ID. T.\nPROCEDURE DIVISION.\n    DISPLAY 'X'.\n    STOP RUN.\n";
    refused(src);
    let p = ok(src, Extensions::cobol2rust());
    assert_eq!(stmts(&p).len(), 2);
}

#[test]
fn bang_equals() {
    let p = both(AB, "IF A != B DISPLAY A END-IF", Extensions::cobol2rust());
    let Stmt::If {
        cond: Cond::Relation { op, .. },
        ..
    } = &stmts(&p)[0]
    else {
        panic!()
    };
    assert_eq!(*op, RelOp::Ne);
}

#[test]
fn status_as_a_name_and_value_any() {
    let p = both(
        "01 STATUS PIC 99 VALUE 10.\n   88 ANY-STATE VALUE ANY.",
        "EVALUATE STATUS WHEN 10 DISPLAY \"x\" END-EVALUATE\nIF ANY-STATE DISPLAY \"y\" END-IF",
        Extensions::ferrobol(),
    );
    let st = &p.data.working_storage[0];
    assert_eq!(st.name.as_deref(), Some("STATUS"));
    assert!(st.children[0].condition_any);
}

#[test]
fn implicit_functions() {
    let p = both(
        "01 N PIC X(10) VALUE \"COBOL\".\n01 L PIC 99.",
        "COMPUTE L = LENGTH(N) + MAX(1, 2)",
        Extensions::ferrobol(),
    );
    let Stmt::Compute {
        expr: Expr::Binary { left, right, .. },
        ..
    } = &stmts(&p)[0]
    else {
        panic!()
    };
    let fname = |e: &Expr| match e {
        Expr::Operand {
            operand: Operand::Function { call },
        } => call.name.clone(),
        _ => panic!("{:?}", e),
    };
    assert_eq!(fname(left), "LENGTH");
    assert_eq!(fname(right), "MAX");
}

#[test]
fn a_data_item_named_like_a_function_is_still_data() {
    let p = ok(
        &program("01 MAX PIC 9 OCCURS 3.\n01 L PIC 9.", "MOVE MAX(2) TO L"),
        Extensions::ferrobol(),
    );
    let Stmt::Move {
        from: Operand::Ident { ident },
        ..
    } = &stmts(&p)[0]
    else {
        panic!()
    };
    assert_eq!(ident.name, "MAX");
}

#[test]
fn top_level_05_items() {
    let p = both("05 A PIC 9.\n05 B PIC 9.", "DISPLAY A B", Extensions::ferrobol());
    assert_eq!(p.data.working_storage.len(), 2);
}

#[test]
fn fd_in_working_storage_with_status() {
    let src = "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       DATA DIVISION.\n       WORKING-STORAGE SECTION.\n       01 ST PIC XX.\n       FD F STATUS IS ST.\n       01 R PIC X(10).\n       PROCEDURE DIVISION.\n           OPEN OUTPUT F\n           WRITE R\n           CLOSE F\n           STOP RUN.\n";
    refused(src);
    let p = ok(src, Extensions::ferrobol());
    assert_eq!(p.data.files.len(), 1);
    assert_eq!(p.data.files[0].file_status.as_ref().unwrap().name, "ST");
    assert_eq!(p.data.files[0].records[0].name.as_deref(), Some("R"));
}

#[test]
fn repeated_occurs_and_chained_subscripts() {
    let p = both(
        "01 G PIC 99 OCCURS 2 TIMES OCCURS 3 TIMES.",
        "MOVE 5 TO G(1)(2)\nDISPLAY G(1)(2)(1:1)",
        Extensions::ferrobol(),
    );
    let g = &p.data.working_storage[0];
    assert_eq!(g.occurs.as_ref().unwrap().max, 2);
    assert_eq!(g.inner_occurs[0].max, 3);
    let Stmt::Move { to, .. } = &stmts(&p)[0] else { panic!() };
    assert_eq!(to[0].subscripts.len(), 2);
    let Stmt::Display { items, .. } = &stmts(&p)[1] else {
        panic!()
    };
    let Operand::Ident { ident } = &items[0] else { panic!() };
    assert_eq!(ident.subscripts.len(), 2);
    assert!(ident.refmod.is_some());
}

#[test]
fn subtract_without_from_and_multiply_into() {
    let p = both(
        AB,
        "SUBTRACT A B GIVING C\nMULTIPLY A INTO B GIVING C",
        Extensions::ferrobol(),
    );
    let s = stmts(&p);
    let Stmt::Subtract {
        operands, from, giving, ..
    } = &s[0]
    else {
        panic!()
    };
    assert_eq!((operands.len(), from.len(), giving.len()), (2, 0, 1));
    let Stmt::Multiply { by_operand, giving, .. } = &s[1] else {
        panic!()
    };
    assert!(by_operand.is_some() && giving.len() == 1);
    // the reprint is standard COBOL
    let text =
        cobfront::printer::print_unit(&parse(&program(AB, "SUBTRACT A B GIVING C"), Extensions::ferrobol()).unit);
    assert!(text.contains("FROM 0 GIVING C"), "{}", text);
}

#[test]
fn compute_trailing_rounded() {
    let p = both(AB, "COMPUTE C = A / 3 ROUNDED", Extensions::cobol2rust());
    let Stmt::Compute { targets, .. } = &stmts(&p)[0] else {
        panic!()
    };
    assert!(targets[0].rounded.is_some());
}

#[test]
fn when_alternatives() {
    for (body, ext) in [
        (
            "EVALUATE A WHEN 1, 2 DISPLAY \"x\" END-EVALUATE",
            Extensions::ferrobol(),
        ),
        (
            "EVALUATE A WHEN 1 ALSO 2 DISPLAY \"x\" END-EVALUATE",
            Extensions::cobol2rust(),
        ),
    ] {
        let p = both(AB, body, ext);
        let Stmt::Evaluate { whens, .. } = &stmts(&p)[0] else {
            panic!()
        };
        assert_eq!(whens.len(), 1);
        assert_eq!(whens[0].conditions.len(), 2, "{}", body);
    }
}

#[test]
fn when_condition() {
    let p = both(
        AB,
        "EVALUATE A WHEN 6 IS GREATER THAN OR EQUAL TO 5 DISPLAY \"x\" END-EVALUATE",
        Extensions::cobol2rust(),
    );
    let Stmt::Evaluate { whens, .. } = &stmts(&p)[0] else {
        panic!()
    };
    assert!(matches!(
        &whens[0].conditions[0][0],
        EvalObject::Cond {
            cond: Cond::Relation { op: RelOp::Ge, .. }
        }
    ));
}

#[test]
fn unstring_by_size_and_counts() {
    let p = both(
        "01 S PIC X(6) VALUE \"AB-CD\".\n01 P PIC XX.\n01 Q PIC XX.",
        "UNSTRING S DELIMITED BY SIZE INTO P Q",
        Extensions::ferrobol(),
    );
    let Stmt::Unstring { delimiters, .. } = &stmts(&p)[0] else {
        panic!()
    };
    assert!(delimiters[0].value.is_none());
    let p = both(
        "01 S PIC X(6).\n01 P PIC XX.\n01 Q PIC XX.\n01 C1 PIC 9.\n01 C2 PIC 9.",
        "UNSTRING S DELIMITED BY \"-\" INTO P Q COUNTS IN C1 C2 END-UNSTRING",
        Extensions::cobol2rust(),
    );
    let Stmt::Unstring { into, counts, .. } = &stmts(&p)[0] else {
        panic!()
    };
    assert_eq!((into.len(), counts.len()), (2, 2));
}

#[test]
fn at_end_paragraph() {
    let src = "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       DATA DIVISION.\n       FILE SECTION.\n       FD F.\n       01 R PIC X(4).\n       PROCEDURE DIVISION.\n       MAIN.\n           OPEN INPUT F\n           READ F AT END EOFP END-READ\n           STOP RUN.\n       EOFP.\n           STOP RUN.\n";
    refused(src);
    let p = ok(src, Extensions::cobol2rust());
    let Stmt::Read { handlers, .. } = &stmts(&p)[1] else {
        panic!()
    };
    assert!(matches!(&handlers[0].body[0].stmt, Stmt::GoTo { targets, .. } if targets == &["EOFP".to_string()]));
}

#[test]
fn at_end_one_statement() {
    let src = "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       DATA DIVISION.\n       FILE SECTION.\n       FD F.\n       01 R PIC X(4).\n       WORKING-STORAGE SECTION.\n       01 E PIC 9.\n       PROCEDURE DIVISION.\n           OPEN INPUT F\n           READ F AT END MOVE 1 TO E\n           DISPLAY R\n           STOP RUN.\n";
    let count = |ext| {
        let p = ok(src, ext);
        let pd = p.procedure.as_ref().unwrap();
        pd.sections[0].paragraphs[0].sentences[0].statements.len()
    };
    // standard: DISPLAY and STOP RUN are part of AT END
    assert_eq!(count(Extensions::none()), 2);
    assert_eq!(count(Extensions::ferrobol()), 4);
}

#[test]
fn test_after_last() {
    let p = both(
        AB,
        "PERFORM UNTIL A > 3 WITH TEST AFTER\n ADD 1 TO A\nEND-PERFORM",
        Extensions::cobol2rust(),
    );
    let Stmt::Perform {
        kind: PerformKind::Until { test_after, .. },
        ..
    } = &stmts(&p)[0]
    else {
        panic!()
    };
    assert!(*test_after);
}

#[test]
fn size_error_on_string() {
    let p = both(
        AB,
        "STRING A DELIMITED BY SIZE INTO C ON SIZE ERROR DISPLAY \"o\" NOT ON SIZE ERROR DISPLAY \"k\" END-STRING",
        Extensions::cobol2rust(),
    );
    let Stmt::String { handlers, .. } = &stmts(&p)[0] else {
        panic!()
    };
    assert_eq!(handlers.len(), 2);
    assert!(handlers.iter().all(|h| h.kind == HandlerKind::Overflow));
}

#[test]
fn search_where_and_lenient() {
    let d = "01 T PIC X(4) OCCURS 3.\n01 I PIC 9.";
    let p = both(
        d,
        "SEARCH T VARYING I WHERE T(I) = \"A\" DISPLAY I AT END DISPLAY \"none\" END-SEARCH",
        Extensions::cobol2rust(),
    );
    let Stmt::Search { whens, at_end, .. } = &stmts(&p)[0] else {
        panic!()
    };
    assert_eq!(whens.len(), 1);
    assert!(at_end.is_some());
    let p = both(
        d,
        "SEARCH ALL T VARYING I WHEN T(I) = \"A\" DISPLAY 1 WHEN T(I) = \"B\" DISPLAY 2 AT END DISPLAY 3 END-SEARCH",
        Extensions::cobol2rust(),
    );
    let Stmt::Search { whens, at_end, .. } = &stmts(&p)[0] else {
        panic!()
    };
    assert_eq!(whens.len(), 2);
    assert!(at_end.is_some());
}

#[test]
fn paragraph_ends_sentence() {
    let p = both(
        AB,
        "ADD 1 TO A\nGO TO P2\n       P2.\nDISPLAY A",
        Extensions::ferrobol(),
    );
    let pd = p.procedure.as_ref().unwrap();
    let names: Vec<&str> = pd.sections[0].paragraphs.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["MAIN", "P2"]);
    let Stmt::Add { to, .. } = &stmts(&p)[0] else { panic!() };
    assert_eq!(to.len(), 1);
}

#[test]
fn statement_end_positions() {
    let p = ok(
        &program(AB, "IF A = 1\n  DISPLAY A\nEND-IF\nDISPLAY B"),
        Extensions::none(),
    );
    let pd = p.procedure.as_ref().unwrap();
    let st = &pd.sections[0].paragraphs[0].sentences[0].statements;
    // the IF runs from its own line to END-IF, two lines below
    assert_eq!(st[0].end.line, st[0].pos.line + 2);
    assert_eq!(st[1].end.line, st[1].pos.line);
}

#[test]
fn presets_dont_change_standard_programs() {
    // the same AST with and without extensions for a program cobc accepts
    let src = program(
        AB,
        "IF A = 1 OR 2 DISPLAY A END-IF\nPERFORM WITH TEST AFTER UNTIL A > 3 ADD 1 TO A END-PERFORM",
    );
    let a = ok(&src, Extensions::none());
    let b = ok(&src, Extensions::all());
    assert_eq!(a, b);
}

#[test]
fn exit_section_is_a_statement_not_a_header() {
    // `EXIT SECTION.` once read as the header of a section named EXIT
    let p = ok(&program(AB, "DISPLAY A\nEXIT SECTION.\nDISPLAY B"), Extensions::none());
    let pd = p.procedure.as_ref().unwrap();
    assert_eq!(pd.sections.len(), 1);
    assert!(matches!(
        stmts(&p)[1],
        Stmt::Exit {
            kind: ExitKind::Section
        }
    ));
}

#[test]
fn an_index_name_does_not_start_a_paragraph() {
    let p = ok(
        &program(
            "01 T.\n   05 E PIC X OCCURS 3 INDEXED BY IX.",
            "SET IX TO 1\nDISPLAY \"at \" IX.",
        ),
        Extensions::cobol2rust(),
    );
    let pd = p.procedure.as_ref().unwrap();
    assert_eq!(pd.sections[0].paragraphs.len(), 1);
    let Stmt::Display { items, .. } = &stmts(&p)[1] else {
        panic!()
    };
    assert_eq!(items.len(), 2);
}
