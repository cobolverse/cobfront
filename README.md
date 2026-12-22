# cobfront

One COBOL front end for the whole family: [ferrobol](https://github.com/cobolverse/ferrobol),
[cobol2rust](https://github.com/cobolverse/cobol2rust), [crustsmith](https://github.com/cobolverse/crustsmith)
and whatever comes next. Each of them used to read COBOL its own way, and none of them did
`COPY ... REPLACING`. cobfront does the reading once:

```
bytes --source--> program text --lexer--> text-words --preprocess--> tokens --parser--> AST
       fixed/free/variable,       literals, PICTURE,    COPY ... REPLACING,             one tree, JSON
       continuation lines,        EXEC ... END-EXEC,    REPLACE [ALSO|LAST|OFF],        if you want it
       >>SOURCE, $SET             comment entries       LEADING/TRAILING, :TAG:
```

**Try it in your browser: [cobolverse.github.io/cobfront](https://cobolverse.github.io/cobfront/)**. The
playground there is this parser compiled to WebAssembly, with the examples below and the test programs.

It is a Rust library with no dependencies (serde is an optional feature, so it builds for
`wasm32-unknown-unknown` the way ferrobol's playground needs) and a command-line tool that
prints the AST as JSON for tools that aren't written in Rust.

## How do we know it reads COBOL correctly?

By asking GnuCOBOL. Two differential checks run in CI:

- **The preprocessor against `cobc -E`.** After COPY and REPLACE, cobfront's tokens must be the
  same text-words as GnuCOBOL's own preprocessor gives. They are for all 106 files that cobc accepts
  across ferrobol, cobol2rust, cobolc, cobsmith, crustsmith and couple-relay, and for the COPY/REPLACE
  torture tests in `tests/pp` (partial words, LEADING/TRAILING, `OF library`, nested copybooks
  with replacing at both levels, REPLACE ALSO / LAST OFF, literal and word continuation).
- **The parser by round trip.** `cobfront print` writes the AST back out as COBOL, with every
  expression and condition fully parenthesised and every scope terminator explicit. Compile the
  original and the reprint with cobc, run both: same output, same exit code. Printing is also
  checked to be a fixpoint. Results as of the first release:

  | Corpus | Programs | Same output |
  |---|---|---|
  | Every runnable program in the six repos above | 99 | 99 |
  | crustsmith, seeds 1000-1199, 2000-2599 (120 statements), 5000-5099 (`--std cobol85`) | 900 | 897; the other 3 are not deterministic under cobc itself (2 loop forever, 1 reads uninitialised storage) |
  | `tests/programs`, `tests/pp` (in CI) | 5 | 5 |

  So when the tree says `IF A = 1 OR 2 OR > B`, it says `(A = 1) OR (A = 2) OR (A > B)`, and
  cobc agrees by running it.

Every file in those repos that cobc accepts also parses without a diagnostic, including cobolc's
10,000-line translator (`src/cobolc.cob`).

## Using it

```
cargo install --path .
cobfront check  prog.cbl -I copybooks     # diagnostics, exit 1 on errors
cobfront parse  prog.cbl --compact        # JSON: programs, copybooks used, directives, diagnostics
cobfront print  prog.cbl                  # the AST as free-format COBOL
cobfront preprocess prog.cbl              # after COPY/REPLACE, like cobc -E
cobfront deps   prog.cbl                  # copybook files, for a Makefile
cobfront check  prog.cbl --ext ferrobol   # also accept ferrobol's extensions (see below)
```

Copybooks are looked up next to the including file, then in each `-I` directory, then in
`$COBCPY`, as written, uppercase and lowercase, with no extension or `.cpy .CPY .cbl .CBL .cob
.COB .copy`. `COPY X OF LIB` also tries `LIB/X` and, Micro Focus style, the directory in `$LIB`.

From Rust:

```rust
let parsed = cobfront::parse_file(Path::new("prog.cbl"), &[PathBuf::from("copybooks")], &Default::default())?;
if parsed.has_errors() {
    for d in parsed.render_diagnostics() { eprintln!("{d}"); }   // file:line:col: error: ...
    std::process::exit(1);
}
for prog in &parsed.unit.programs {
    for st in prog.statements() { /* st.pos, st.stmt */ }
}
```

`cobfront::parse_source(text, name, &mut loader, &opts)` takes text instead of a path, and any
[`CopyLoader`](src/preprocess.rs): `FsLoader` reads the disk, `MemLoader` holds copybooks in
memory (a browser, a test).

## The AST

[`src/ast.rs`](src/ast.rs) is the whole contract. It describes what the source *says*, not what
a back end makes of it:

- names are uppercase; literals keep their text as written (`X'4142'`, `"IT""S"`, `-12.5`)
  next to their value;
- a PICTURE comes with its analysis: category, size, digits, scale, sign
  (`S9(5)V99` is numeric, 7 digits, scale 2; `$$,$$9.99-` is numeric-edited with 6 digits);
- data items are a tree by level number; 88s and 66s are children of the item they belong to;
- conditions are explicit: abbreviated combined relations are expanded, `NOT >` is `<=`, and a
  lone name is a condition name only if the DATA DIVISION declares one;
- every statement has a position (`file`, `line`, `col`; the file table includes copybooks) and
  an `end`, where its last token starts (its END-IF, say), so a reducer can cut it out whole;
- conditional phrases are uniform: `handlers: [{kind: SizeError, not: false, body: [...]}]`.

What a dialect decides (storage sizes, `COMP` truncation, `binary-size`, the evaluation of
intermediate results) is left to the compiler.

## Fail loudly

Nothing is skipped silently. A statement the parser can't read becomes `Stmt::Unparsed` with an
error diagnostic naming the problem, and the parser carries on at the next verb, so a linter or a
language server still gets the rest of the tree. A compiler should stop when `has_errors()`.

Not supported yet, each with its own error message:

- conditional compilation (`>>IF`, `>>DEFINE`, `>>EVALUATE`): run `cobc -E` first;
- screen I/O phrases on ACCEPT and DISPLAY (`AT`, `LINE`, `COL`, `WITH` attributes); SCREEN SECTION
  entries are kept as words, not interpreted;
- REPORT and COMMUNICATION sections (kept as text) and their statements (GENERATE, INITIATE...);
- object orientation (INVOKE, CLASS-ID), JSON/XML GENERATE and PARSE;
- `OPEN ... SHARING` / `WITH LOCK`.

`EXEC SQL ... END-EXEC` and friends are kept whole, as `Stmt::Exec { language, body }`.

Names are resolved the way cobc resolves them: a data name, paragraph or section, or file that the
program uses but never declares is an error (`MOVE ZZ TO A`, `PERFORM NOPARA`). Special registers,
SPECIAL-NAMES and names from containing programs count as declared. `Options::resolve_names = false`
turns it off; [`cobfront::visit`](src/visit.rs) is the walk it uses, for any tool that wants to know
what a program touches.

## Extensions

By default cobfront reads what cobc reads. ferrobol and cobol2rust each grew their own dialect
before cobfront existed, with tests that depend on it, so each extension is a switch in
[`Extensions`](src/ext.rs) (`Options::ext`), off by default, and `--ext ferrobol`, `--ext cobol2rust`
or `--ext all` turns on a tool's set. Where an extension has a standard meaning, the AST holds the
standard form, so a back end needs no special case and `cobfront print` writes COBOL cobc accepts.

| Switch | Accepts | In the AST | Preset |
|---|---|---|---|
| `star_comment_any_column` | `*` comment lines indented anywhere | dropped, like column-7 `*` | ferrobol |
| `no_column_72` | fixed-format lines past column 72 | read whole (variable format), unless the file is 80-column cards (columns 73-80 an identification area: no code runs on across column 72, or most long lines padded to 80) | both |
| `dash_comments` | `--` comments, whole-line or after code | dropped | cobol2rust |
| `free_star_comment` | free format: `*` comment lines starting in column 1 or 7 | dropped | cobol2rust |
| `bang_equals` | `IF A != B` | `RelOp::Ne` | cobol2rust |
| `nonreserved` | `STATUS` as a data name | a data name | ferrobol |
| `implicit_functions` | `LENGTH(X)`, `MAX`, `MIN`, `SUM`, `MEAN`, `INTEGER`, `NUMVAL` without `FUNCTION` | `Operand::Function` (a data item of that name wins) | ferrobol |
| `top_level_any_level` | `05 A PIC 9.` with no 01 above it | a record of its own | ferrobol |
| `fd_anywhere` | FD entries in WORKING-STORAGE | `DataDivision::files` | ferrobol |
| `fd_status` | `FD F STATUS IS S` | `FileDescription::file_status` | ferrobol |
| `value_any` | `88 C VALUE ANY` | `DataItem::condition_any` | ferrobol |
| `repeated_occurs` | `OCCURS 3 TIMES OCCURS 4 TIMES` | `occurs` + `inner_occurs` | ferrobol |
| `chained_subscripts` | `T(I)(J)` | `T(I, J)` | ferrobol |
| `subtract_without_from` | `SUBTRACT A B GIVING C` | `from` empty: 0 - A - B | ferrobol |
| `multiply_into_giving` | `MULTIPLY A INTO B GIVING C` | `MULTIPLY A BY B GIVING C` | ferrobol |
| `compute_trailing_rounded` | `COMPUTE X = A / 3 ROUNDED` | every target ROUNDED | both |
| `when_alternatives` | `WHEN 20, 30`; `WHEN 1 ALSO 2` with one subject | one condition line each | both |
| `when_condition` | `WHEN 6 IS GREATER THAN 5` under a value subject | `EvalObject::Cond` | cobol2rust |
| `unstring_by_size` | `UNSTRING X DELIMITED BY SIZE` | a delimiter with no value | ferrobol |
| `unstring_counts` | `INTO A B COUNTS IN C1 C2` (Ci = 1 if field i got data) | `Unstring::counts` | cobol2rust |
| `at_end_paragraph` | `READ F AT END P` | `GO TO P` | cobol2rust |
| `at_end_one_statement` | `AT END MOVE 1 TO E` then more statements | AT END holds only the one statement | ferrobol |
| `test_after_last` | `PERFORM UNTIL C WITH TEST AFTER` | `test_after` | cobol2rust |
| `size_error_on_string` | `ON SIZE ERROR` on STRING/UNSTRING | `HandlerKind::Overflow` | cobol2rust |
| `search_where` | `SEARCH T VARYING I WHERE cond ...` | one `SearchWhen` | cobol2rust |
| `search_lenient` | AT END after the WHENs | `at_end` | cobol2rust |
| `paragraph_ends_sentence` | `GO TO A` then `B.` with no period between | paragraph B (cobc reads a second GO TO name) | both |

Every ferrobol test program parses with `--ext ferrobol` and every cobol2rust example with
`--ext cobol2rust` (the negative tests that must fail still fail), and `tests/extensions.rs` checks
each switch both ways. With `Extensions::none()`, the AST of a program cobc accepts is the same as
with `Extensions::all()`.

## Adopting it

- **ferrobol** keeps its own semantic pass and back ends; its `lexer.rs`, `parser.rs` and COPY
  expansion (which has no REPLACING) become a lowering from `cobfront::ast` to ferrobol's AST.
  Build it with `default-features = false` to stay dependency-free and wasm32-ready.
- **cobol2rust** is Python: `cobfront parse --compact prog.cbl` gives it the same tree as JSON,
  with COPY ... REPLACING done (its line-based `expand_copies` only does whole-line `COPY name.`).
- **crustsmith** can run `cobfront check` over what it generates, and `tools/fuzz-crustsmith.sh`
  runs the round trip on its programs. A test-case minimiser can shrink a program through the AST
  and `cobfront print` rather than through text.

### Keeping them on the newest cobfront

cobolpp, cobls, crustsmith, ferrobol, cobredef and cobol2rust each have a `cobfront-bump` workflow
that runs [`.github/actions/bump-dependent`](.github/actions/bump-dependent) once a day and on
demand. It moves the pin (the `rev` in `Cargo.toml`, or only `Cargo.lock` where there's no `rev`)
to the head of cobfront's `main`, runs `cargo check --locked`, and opens or updates one pull request
from the `cobfront-bump` branch, with the cobfront commits it brings in. A failing check opens it as
a draft, and once the tool's default branch has caught up the pull request closes itself.
`notify-dependents.yml` starts those runs as soon as `main` moves, given a `DEPENDENTS_DISPATCH_TOKEN`.
To see what it would change, run `MANIFESTS=Cargo.toml DRY_RUN=true path/to/cobfront/.github/actions/bump-dependent/bump.sh`
in a tool's checkout.

## Things GnuCOBOL taught us on the way

- A literal continued onto the next line, right after a `COPY` statement, makes cobc 3.1.2 report
  "continuation character expected" *in the copybook*. `tests/pp/pp1.cbl` keeps its continued
  literal above the COPY for that reason.
- A copybook is read in the source format in effect at its COPY statement, not its own guess:
  cobolc's free-format runtime copies `cobolc-fop.cpy`, which looks like fixed format.
- A continued literal keeps the trailing spaces of its first line up to column 72.

## The site

`web/site` is the GitHub Pages site and `web/wasm` wraps the library for the browser (plain
`extern "C"` functions, JSON in and out, no bindings generator). `tools/web/build-site.sh` builds both
into `build/site`; `tools/web/check-site.mjs` parses every example with the WebAssembly build and checks
that each reprint parses again to the same text; `tools/web/check-examples.sh` checks the hand-written
examples' output under cobc. `.github/workflows/pages.yml` deploys `main` (Settings > Pages > Source:
GitHub Actions). To look at it locally: `tools/web/build-site.sh && python3 -m http.server -d build/site`.

## License

MIT
