       >>SOURCE FORMAT FREE
*> Nothing is skipped silently. A statement the parser can't read becomes
*> Stmt::Unparsed with an error, and parsing carries on at the next verb,
*> so a linter or a language server still gets the rest of the tree.
IDENTIFICATION DIVISION.
PROGRAM-ID. LOUD.
DATA DIVISION.
WORKING-STORAGE SECTION.
01 X PIC 9(4) VALUE 1.
PROCEDURE DIVISION.
    DISPLAY "BEFORE".
    FROBNICATE X WITH EXTREME PREJUDICE.
    COPY MISSINGBOOK.
    ADD 1 TO X
    DISPLAY "AFTER: " X
    STOP RUN.
