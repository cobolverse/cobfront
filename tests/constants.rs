//! Level-78 and `CONSTANT AS` names where GnuCOBOL takes them: OCCURS
//! counts, PICTURE repetitions and VALUE literals. The AST holds the
//! constant's value, so a tool that reads `Occurs::max` or a VALUE literal
//! needs nothing new; the name is kept for printing.

use cobfront::ast::*;
use cobfront::{parse_source, MemLoader, Options, Parsed};

fn parse(data: &str, loader: &mut MemLoader) -> Parsed {
    let src = format!(
        "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. T.\n       DATA DIVISION.\n       WORKING-STORAGE SECTION.\n{}\n       PROCEDURE DIVISION.\n           STOP RUN.\n",
        data.lines().map(|l| format!("       {}\n", l)).collect::<String>()
    );
    parse_source(&src, "t.cbl", loader, &Options::default())
}

fn items(data: &str) -> Vec<DataItem> {
    let p = parse(data, &mut MemLoader::default());
    assert!(!p.has_errors(), "{:?}", p.render_diagnostics());
    p.unit.programs[0].data.working_storage.clone()
}

fn find<'a>(items: &'a [DataItem], name: &str) -> &'a DataItem {
    let mut found = None;
    for it in items {
        it.walk(&mut |d| {
            if d.name.as_deref() == Some(name) {
                found = Some(d);
            }
        });
    }
    found.unwrap_or_else(|| panic!("no item {}", name))
}

#[test]
fn occurs_count_is_a_level_78_name() {
    let ws = items(
        "78 PLAYER-CAPACITY VALUE 100.\n\
         01 PLAYERS.\n\
            02 PLAYER OCCURS PLAYER-CAPACITY TIMES.\n\
               03 PLAYER-ID PIC 9(4).",
    );
    let o = find(&ws, "PLAYER").occurs.clone().unwrap();
    assert_eq!((o.min, o.max), (100, 100));
    assert_eq!(o.max_name.as_deref(), Some("PLAYER-CAPACITY"));
}

#[test]
fn occurs_depending_on_with_constant_bounds() {
    let ws = items(
        "78 MIN-X VALUE 1.\n\
         01 MAX-X CONSTANT AS 16.\n\
         01 N PIC 99.\n\
         01 T.\n\
            02 X PIC X OCCURS MIN-X TO MAX-X TIMES DEPENDING ON N.\n\
            02 Y PIC X OCCURS 0 TO MAX-X DEPENDING ON N.",
    );
    let x = find(&ws, "X").occurs.clone().unwrap();
    assert_eq!((x.min, x.max), (1, 16));
    assert_eq!(x.min_name.as_deref(), Some("MIN-X"));
    assert_eq!(x.max_name.as_deref(), Some("MAX-X"));
    assert_eq!(x.depending_on.unwrap().name, "N");
    let y = find(&ws, "Y").occurs.clone().unwrap();
    assert_eq!((y.min, y.max, y.min_name), (0, 16, None));
}

#[test]
fn constant_from_a_copybook() {
    let mut l = MemLoader::default();
    l.add("DD-CLIENTS", "       78 CLIENT-CAPACITY VALUE 50.\n       01 CLIENTS.\n          02 CLIENT OCCURS CLIENT-CAPACITY TIMES PIC X.\n");
    let p = parse("COPY DD-CLIENTS.", &mut l);
    assert!(!p.has_errors(), "{:?}", p.render_diagnostics());
    let ws = &p.unit.programs[0].data.working_storage;
    assert_eq!(find(ws, "CLIENT").occurs.as_ref().unwrap().max, 50);
}

#[test]
fn constant_arithmetic() {
    let ws = items(
        "78 SECTOR-BYTES VALUE 4096.\n\
         78 SECTOR-INTS VALUE SECTOR-BYTES / 4.\n\
         78 TWICE VALUE (SECTOR-INTS + 1) * 2.\n\
         01 T.\n\
            02 A PIC 9 OCCURS SECTOR-INTS TIMES.\n\
            02 B PIC 9 OCCURS TWICE TIMES.",
    );
    assert_eq!(find(&ws, "A").occurs.as_ref().unwrap().max, 1024);
    assert_eq!(find(&ws, "B").occurs.as_ref().unwrap().max, 2050);
}

#[test]
fn picture_repetition_is_a_constant() {
    let ws = items(
        "78 RECEIVE-BUFFER-LENGTH VALUE 2100000.\n\
         01 BUF PIC X(RECEIVE-BUFFER-LENGTH) BASED.",
    );
    let pic = find(&ws, "BUF").picture.clone().unwrap();
    assert_eq!(pic.text, "X(RECEIVE-BUFFER-LENGTH)");
    assert_eq!(pic.size, 2_100_000);
}

#[test]
fn value_is_a_constant() {
    let ws = items(
        "78 GAME-VERSION-STRING VALUE \"1.21.4\".\n\
         78 STATE-NONE VALUE -1.\n\
         78 HOTBAR-START VALUE 37.\n\
         01 VER PIC X(10) VALUE GAME-VERSION-STRING.\n\
         01 ST PIC S9 VALUE STATE-NONE.\n\
         01 SLOT PIC 99 VALUE ZERO.\n\
            88 IN-HOTBAR VALUE HOTBAR-START THRU 45.\n\
            88 HOTBAR-EDGE VALUE HOTBAR-START 45.",
    );
    let Some(Value::Literal { lit }) = &find(&ws, "VER").value else {
        panic!()
    };
    assert_eq!(
        (lit.text.as_str(), lit.kind, lit.value.as_str()),
        ("GAME-VERSION-STRING", LitKind::Alphanumeric, "1.21.4")
    );
    let Some(Value::Literal { lit }) = &find(&ws, "ST").value else {
        panic!()
    };
    assert_eq!((lit.kind, lit.value.as_str()), (LitKind::Numeric, "-1"));
    let cv = &find(&ws, "IN-HOTBAR").condition_values;
    let Value::Literal { lit } = &cv[0].from else { panic!() };
    assert_eq!(lit.value, "37");
    assert!(cv[0].thru.is_some());
    assert_eq!(find(&ws, "HOTBAR-EDGE").condition_values.len(), 2);
}

#[test]
fn unknown_or_non_integer_names_are_still_errors() {
    for data in [
        "01 T.\n   02 A PIC 9 OCCURS NO-SUCH-CONSTANT TIMES.",
        "78 HALF VALUE 0.5.\n01 T.\n   02 A PIC 9 OCCURS HALF TIMES.",
        "78 NAME-STR VALUE \"AB\".\n01 T.\n   02 A PIC 9 OCCURS NAME-STR TIMES.",
        "01 V PIC X VALUE NO-SUCH-CONSTANT.",
    ] {
        let p = parse(data, &mut MemLoader::default());
        assert!(p.has_errors(), "{} should not parse", data);
    }
}

#[test]
fn printing_keeps_the_names() {
    let p = parse(
        "78 CAP VALUE 3.\n78 VER VALUE \"X\".\n01 N PIC 9.\n01 T.\n   02 A PIC X(CAP) OCCURS 1 TO CAP DEPENDING ON N VALUE VER.",
        &mut MemLoader::default(),
    );
    assert!(!p.has_errors(), "{:?}", p.render_diagnostics());
    let out = cobfront::printer::print_unit(&p.unit);
    assert!(
        out.contains("PIC X(CAP) OCCURS 1 TO CAP TIMES DEPENDING ON N VALUE VER"),
        "{}",
        out
    );
}
