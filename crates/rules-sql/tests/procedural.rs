//! Procedural code: handlers, loops, variables, cursors and routines.

mod common;

use common::example;
use tx0_sql::Dialect;

#[test]
fn when_others_then_null() {
    example(
        "when-others-then-null",
        Dialect::PlSql,
        r#"
BEGIN
  UPDATE t SET a = 1 WHERE id = 2;
EXCEPTION
  WHEN NO_DATA_FOUND THEN NULL;
  WHEN OTHERS THEN NULL; -- want "this handler discards every error"
END;
/
"#,
    );
}

#[test]
fn exception_swallowed() {
    example(
        "exception-swallowed",
        Dialect::PlSql,
        r#"
BEGIN
  UPDATE t SET a = 1 WHERE id = 2;
EXCEPTION
  WHEN OTHERS THEN -- want "this handler hides the error from the caller"
    dbms_output.put_line(SQLERRM);
END;
/
BEGIN
  UPDATE t SET a = 1 WHERE id = 2;
EXCEPTION
  WHEN OTHERS THEN
    log_error(SQLERRM);
    RAISE;
END;
/
"#,
    );
}

#[test]
fn empty_catch_block() {
    example(
        "empty-catch-block",
        Dialect::TSql,
        r#"
BEGIN TRY
    DELETE FROM t WHERE id = 1;
END TRY
BEGIN CATCH -- want "this `CATCH` block discards every error"
END CATCH
"#,
    );
}

#[test]
fn commit_in_loop() {
    example(
        "commit-in-loop",
        Dialect::PlSql,
        r#"
BEGIN
  FOR r IN (SELECT id FROM t) LOOP
    UPDATE t SET done = 1 WHERE id = r.id;
    COMMIT; -- want "this `COMMIT` runs once per iteration of the loop"
  END LOOP;
  COMMIT;
END;
/
"#,
    );
}

#[test]
fn commit_in_trigger() {
    example(
        "commit-in-trigger",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE TRIGGER t_audit AFTER INSERT ON t FOR EACH ROW
BEGIN
  INSERT INTO audit (id) VALUES (:NEW.id);
  COMMIT; -- want "a trigger cannot end the transaction"
END;
/
CREATE OR REPLACE TRIGGER t_log AFTER INSERT ON t FOR EACH ROW
DECLARE
  PRAGMA AUTONOMOUS_TRANSACTION;
BEGIN
  INSERT INTO log (id) VALUES (:NEW.id);
  COMMIT;
END;
/
"#,
    );
}

#[test]
fn unused_declarations() {
    example(
        "unused-variable",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE PROCEDURE p (p_id IN NUMBER) IS
  v_used NUMBER;
  v_unused NUMBER; -- want "`v_unused` is declared but never used"
BEGIN
  SELECT a INTO v_used FROM t WHERE id = p_id;
END p;
/
"#,
    );
    example(
        "unused-variable",
        Dialect::TSql,
        r#"
CREATE PROCEDURE p AS
BEGIN
    DECLARE @used INT = 1, @unused INT; -- want "`@unused` is declared but never used"
    SELECT @used
END
"#,
    );
    example(
        "unused-parameter",
        Dialect::TSql,
        r#"
CREATE PROCEDURE p @id INT, @flag BIT AS -- want "the parameter `@flag` is never used"
BEGIN
    SELECT * FROM t WHERE id = @id
END
"#,
    );
    example(
        "unused-cursor",
        Dialect::PlSql,
        r#"
DECLARE
  CURSOR c_used IS SELECT id FROM t;
  CURSOR c_unused IS SELECT id FROM u; -- want "the cursor `c_unused` is never used"
BEGIN
  FOR r IN c_used LOOP
    NULL;
  END LOOP;
END;
/
"#,
    );
    example(
        "unused-exception",
        Dialect::PlSql,
        r#"
DECLARE
  e_used EXCEPTION;
  e_unused EXCEPTION; -- want "the exception `e_unused` is never raised or handled"
BEGIN
  RAISE e_used;
EXCEPTION
  WHEN e_used THEN NULL;
END;
/
"#,
    );
}

#[test]
fn undeclared_variable() {
    example(
        "undeclared-variable",
        Dialect::TSql,
        r#"
DECLARE @n INT = 1
SELECT @n
GO
SELECT @n -- want "`@n` is not declared in this batch or routine"
EXEC dbo.p @param = 1
SELECT @@ROWCOUNT
"#,
    );
}

#[test]
fn function_without_return() {
    example(
        "function-without-return",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE FUNCTION f (p NUMBER) RETURN NUMBER IS -- want "the function `f` never returns a value"
BEGIN
  UPDATE t SET a = p;
END f;
/
CREATE OR REPLACE FUNCTION g (p NUMBER) RETURN NUMBER IS
BEGIN
  RETURN p + 1;
END g;
/
"#,
    );
}

#[test]
fn unreachable_code() {
    example(
        "unreachable-code",
        Dialect::PlSql,
        r#"
BEGIN
  RETURN;
  UPDATE t SET a = 1; -- want "this statement never runs"
END;
/
BEGIN
  GOTO done;
  <<done>>
  NULL;
END;
/
"#,
    );
}

#[test]
fn loop_without_exit() {
    example(
        "loop-without-exit",
        Dialect::PlSql,
        r#"
BEGIN
  LOOP -- want "this loop never ends"
    UPDATE t SET a = a + 1;
  END LOOP;
  LOOP
    EXIT WHEN x > 1;
  END LOOP;
END;
/
"#,
    );
    example(
        "loop-without-exit",
        Dialect::TSql,
        r#"
WHILE 1 = 1 -- want "this loop never ends"
BEGIN
    PRINT 'x'
END
WHILE 1 = 1
BEGIN
    IF @x > 1 BREAK
END
"#,
    );
}

#[test]
fn if_branches() {
    example(
        "identical-if-branches",
        Dialect::PlSql,
        r#"
BEGIN
  IF a > 1 THEN -- want "both branches of this `IF` do the same"
    x := 1;
  ELSE
    x := 1;
  END IF;
END;
/
"#,
    );
    example(
        "duplicate-if-condition",
        Dialect::MySql,
        r#"
CREATE PROCEDURE p(a INT)
BEGIN
  IF a > 1 THEN
    SET @x = 1;
  ELSEIF a > 1 THEN -- want "this condition was already tested by an earlier branch"
    SET @x = 2;
  END IF;
END;
"#,
    );
    example(
        "empty-then-branch",
        Dialect::PlSql,
        r#"
BEGIN
  IF a > 1 THEN -- want "the `THEN` branch does nothing"
    NULL;
  ELSE
    x := 1;
  END IF;
END;
/
"#,
    );
}

#[test]
fn goto_statement() {
    example(
        "goto-statement",
        Dialect::TSql,
        "GOTO done -- want \"`GOTO` makes the flow hard to follow\"\ndone:\nPRINT 1\n",
    );
}

#[test]
fn application_error_range() {
    example(
        "application-error-range",
        Dialect::PlSql,
        r#"
BEGIN
  raise_application_error(-1, 'bad'); -- want "-1 is outside the range"
  raise_application_error(-20001, 'bad');
END;
/
"#,
    );
}

#[test]
fn end_name_mismatch() {
    example(
        "end-name-mismatch",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE PACKAGE BODY pkg AS
  PROCEDURE a IS
  BEGIN
    NULL;
  END b; -- want "`END b` ends `a`"
  PROCEDURE c IS
  BEGIN
    NULL;
  END c;
END pkg;
/
"#,
    );
}

#[test]
fn in_parameter_assigned() {
    example(
        "in-parameter-assigned",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE PROCEDURE p (p_in IN NUMBER, p_out OUT NUMBER) IS
BEGIN
  p_in := 1; -- want "`p_in` is an `IN` parameter and cannot be assigned"
  p_out := 2;
END p;
/
"#,
    );
}

#[test]
fn label_mismatch() {
    example(
        "label-mismatch",
        Dialect::PlSql,
        r#"
BEGIN
  <<outer_loop>>
  LOOP
    EXIT outer_loop;
  END LOOP inner_loop; -- want "`END LOOP inner_loop` ends the loop labeled `outer_loop`"
END;
/
"#,
    );
}

#[test]
fn others_handler_not_last() {
    example(
        "others-handler-not-last",
        Dialect::PlSql,
        r#"
BEGIN
  NULL;
EXCEPTION
  WHEN OTHERS THEN RAISE; -- want "`WHEN OTHERS` must come last"
  WHEN NO_DATA_FOUND THEN NULL;
END;
/
"#,
    );
    example(
        "duplicate-exception-handler",
        Dialect::PlSql,
        r#"
BEGIN
  NULL;
EXCEPTION
  WHEN NO_DATA_FOUND THEN NULL;
  WHEN NO_DATA_FOUND THEN RAISE; -- want "`NO_DATA_FOUND` is already handled"
END;
/
"#,
    );
}

#[test]
fn cursors_and_transactions() {
    example(
        "cursor-not-closed",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE PROCEDURE p IS
  CURSOR c IS SELECT id FROM t;
  v NUMBER;
BEGIN
  OPEN c; -- want "the cursor `c` is never closed in this routine"
  FETCH c INTO v;
END p;
/
"#,
    );
    example(
        "transaction-not-committed",
        Dialect::TSql,
        r#"
CREATE PROCEDURE p AS
BEGIN
    BEGIN TRANSACTION -- want "this transaction is never committed or rolled back"
    UPDATE t SET a = 1 WHERE id = 1
END
"#,
    );
}

#[test]
fn case_statement_without_else() {
    example(
        "case-statement-without-else",
        Dialect::PlSql,
        r#"
BEGIN
  CASE kind -- want "without `ELSE`, a value no branch matches raises an error"
    WHEN 1 THEN x := 1;
  END CASE;
END;
/
"#,
    );
}

#[test]
fn reverse_loop_bounds() {
    example(
        "reverse-loop-bounds",
        Dialect::PlSql,
        r#"
BEGIN
  FOR i IN REVERSE 10 .. 1 LOOP -- want "`10 .. 1` is empty"
    NULL;
  END LOOP;
  FOR i IN REVERSE 1 .. 10 LOOP
    NULL;
  END LOOP;
END;
/
"#,
    );
}

#[test]
fn constants_and_not_null() {
    example(
        "constant-assigned",
        Dialect::PlSql,
        r#"
DECLARE
  c_max CONSTANT NUMBER := 10;
BEGIN
  c_max := 20; -- want "`c_max` is a constant and cannot be assigned"
END;
/
"#,
    );
    example(
        "not-null-variable-without-value",
        Dialect::PlSql,
        r#"
DECLARE
  v NUMBER NOT NULL; -- want "a `NOT NULL` variable needs an initial value"
  w NUMBER NOT NULL := 1;
BEGIN
  v := w;
END;
/
"#,
    );
}

#[test]
fn loop_index_and_reraise() {
    example(
        "loop-index-assigned",
        Dialect::PlSql,
        r#"
BEGIN
  FOR i IN 1 .. 10 LOOP
    i := i + 1; -- want "the loop index `i` cannot be assigned"
  END LOOP;
END;
/
"#,
    );
    example(
        "reraise-outside-handler",
        Dialect::PlSql,
        r#"
BEGIN
  RAISE; -- want "there is no current error to raise again"
EXCEPTION
  WHEN OTHERS THEN RAISE;
END;
/
"#,
    );
}

#[test]
fn unused_label() {
    example(
        "unused-label",
        Dialect::PlSql,
        r#"
BEGIN
  <<unused>> -- want "the label `unused` is never used"
  NULL;
  <<outer_loop>>
  LOOP
    EXIT outer_loop;
  END LOOP;
END;
/
"#,
    );
}

#[test]
fn missing_end_name() {
    example(
        "missing-end-name",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE PACKAGE BODY pkg AS
  PROCEDURE a IS
  BEGIN
    NULL;
  END; -- want "write `END a`"
  PROCEDURE b IS
  BEGIN
    NULL;
  END b;
END pkg;
/
"#,
    );
}

#[test]
fn transaction_control_in_function() {
    example(
        "transaction-control-in-function",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE FUNCTION f RETURN NUMBER IS
BEGIN
  COMMIT; -- want "a function cannot end the caller's transaction"
  RETURN 1;
END f;
/
"#,
    );
}

#[test]
fn return_value_in_procedure() {
    example(
        "return-value-in-procedure",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE PROCEDURE p IS
BEGIN
  RETURN 1; -- want "a procedure cannot return a value"
END p;
/
"#,
    );
}

#[test]
fn select_into_count_mismatch() {
    example(
        "select-into-count-mismatch",
        Dialect::PlSql,
        r#"
DECLARE
  a NUMBER;
  b NUMBER;
BEGIN
  SELECT x, y, z INTO a, b FROM t WHERE id = 1; -- want "3 values go into 2 variables"
  SELECT x, y INTO a, b FROM t WHERE id = 1;
END;
/
"#,
    );
}

#[test]
fn row_reference_in_statement_trigger() {
    example(
        "row-reference-in-statement-trigger",
        Dialect::PlSql,
        r#"
CREATE OR REPLACE TRIGGER t_stmt AFTER UPDATE ON t
BEGIN
  INSERT INTO log (id) VALUES (:NEW.id); -- want "`:NEW` and `:OLD` need a `FOR EACH ROW` trigger"
END;
/
"#,
    );
}

#[test]
fn declaration_order() {
    example(
        "declaration-order",
        Dialect::MySql,
        r#"
CREATE PROCEDURE p()
BEGIN
  DECLARE a INT DEFAULT 0;
  SET a = 1;
  DECLARE b INT DEFAULT 0; -- want "declarations come first"
END;
"#,
    );
}
