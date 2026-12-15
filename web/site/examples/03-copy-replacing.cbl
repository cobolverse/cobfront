       IDENTIFICATION DIVISION.
       PROGRAM-ID. COPYDEMO.
      * COPY ... REPLACING with a :TAG:, LEADING and TRAILING, and
      * REPLACE in the procedure division. Edit the CUSTREC tab.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       COPY CUSTREC REPLACING ==:PFX:== BY ==CUST==
                              LEADING ==TMP== BY ==SAVED==.
       COPY CUSTREC REPLACING ==:PFX:== BY ==PREV==.
       PROCEDURE DIVISION.
           REPLACE ==SHOW-ALL== BY ==DISPLAY CUST-ID " " PREV-ID==
                   ==TOTAL== BY ==SAVED-TOTAL==.
           MOVE 42 TO CUST-ID
           MOVE CUST-REC TO PREV-REC
           MOVE 7 TO TOTAL
           SHOW-ALL
           DISPLAY TOTAL
           REPLACE OFF.
           STOP RUN.
